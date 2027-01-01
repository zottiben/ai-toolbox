use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use serde_json::{json, Map, Value};

use super::definition::{self, Profile, BASE};
use super::host::Host;
use super::merge::{merge, overlay, Merged};
use super::record::Record;
use crate::action::Action;
use crate::catalogue::{read_json, Catalogue, SkillDef};
use crate::convert::pi;
use crate::error::{Error, Result};
use crate::{hash, history, paths};

/// What a person decided, on top of what the files say.
#[derive(Debug, Clone, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Choices {
    /// Profiles beside the base.
    pub profiles: Vec<String>,
    /// Items this machine does not want. Remembered.
    pub decline: BTreeSet<String>,
    /// Changes to make that would otherwise be left to a person: replacing an edit,
    /// bringing back something removed by hand, or removing something the setup did not
    /// install. Never remembered, so each one is a decision about what is there now.
    pub accept: BTreeSet<String>,
}

impl From<&Record> for Choices {
    fn from(record: &Record) -> Choices {
        Choices {
            profiles: record.profiles.clone(),
            decline: record.declined.clone(),
            accept: BTreeSet::new(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, serde::Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Kind {
    Setting,
    Package,
    Extension,
    Adapter,
    Mcp,
    Instructions,
    Skill,
}

impl Kind {
    /// In planning order. Packages come before what depends on whether the MCP adapter is
    /// one of them.
    const ALL: [Kind; 7] = [
        Kind::Setting,
        Kind::Package,
        Kind::Extension,
        Kind::Adapter,
        Kind::Mcp,
        Kind::Instructions,
        Kind::Skill,
    ];

    pub fn key(self) -> &'static str {
        match self {
            Kind::Setting => "setting",
            Kind::Adapter => "adapter",
            Kind::Package => "package",
            Kind::Extension => "extension",
            Kind::Mcp => "mcp",
            Kind::Instructions => "instructions",
            Kind::Skill => "skill",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Kind::Setting => "Pi setting",
            Kind::Adapter => "MCP adapter setting",
            Kind::Package => "Pi package",
            Kind::Extension => "Pi extension",
            Kind::Mcp => "MCP server",
            Kind::Instructions => "instructions",
            Kind::Skill => "skill",
        }
    }

    pub(super) fn id(self, name: &str) -> String {
        format!("{}:{name}", self.key())
    }

    fn parse(id: &str) -> Option<(Kind, &str)> {
        let (key, name) = id.split_once(':')?;
        let kind = Kind::ALL.into_iter().find(|kind| kind.key() == key)?;
        Some((kind, name))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum State {
    InPlace,
    Missing,
    /// What is here is an older version of the setup's, untouched since.
    Outdated,
    /// What is here is somebody's own.
    Edited,
    /// The setup installed it and somebody has removed it since.
    Removed,
    /// Here, but not wanted by the profiles this machine uses.
    Leftover,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Act {
    None,
    Add,
    Update,
    Remove,
    /// Something differs and is left as it is, until a person accepts the change.
    Keep,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct Item {
    pub id: String,
    pub kind: Kind,
    pub name: String,
    /// The profiles that ask for it.
    pub from: Vec<String>,
    /// Asked for by a profile this machine uses, and not declined.
    pub chosen: bool,
    pub state: State,
    pub act: Act,
    /// `state` and `act` in words.
    pub status: &'static str,
    pub detail: Option<String>,
    pub yours: Option<String>,
    pub ours: Option<String>,
    /// A program it starts that is not on this machine.
    pub needs: Option<String>,
    /// The other thing that could be done about it, when there is one.
    pub toggle: Option<Toggle>,
    #[serde(skip)]
    limit: Limit,
}

/// What may be offered for an item, where that is less than its state suggests.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Limit {
    Free,
    /// Its text was here before the setup, which may mark it but not take it away.
    Mark,
    /// Something else on this machine already does it.
    Spare,
    /// Nothing may be done about it, whatever is asked.
    Locked,
}

/// One decision a person can change, as the choices that change it. Here rather than in
/// the terminal and the board, so the two offer the same things in the same words.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct Toggle {
    pub label: &'static str,
    pub decline: bool,
    pub accept: bool,
}

impl Choices {
    pub fn toggle(&mut self, item: &Item) {
        let Some(toggle) = &item.toggle else {
            return;
        };
        for (set, wanted) in [
            (&mut self.decline, toggle.decline),
            (&mut self.accept, toggle.accept),
        ] {
            if wanted {
                set.insert(item.id.clone());
            } else {
                set.remove(&item.id);
            }
        }
    }
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct Change {
    pub id: String,
    pub act: Act,
    pub summary: String,
}

/// A package change. Pi owns its packages, so it is asked to make them.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct Command {
    pub id: String,
    pub program: PathBuf,
    pub args: Vec<String>,
}

impl Command {
    pub fn line(&self) -> String {
        format!("pi {}", self.args.join(" "))
    }
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct ProfileChoice {
    pub name: String,
    pub label: String,
    pub summary: String,
    pub chosen: bool,
}

/// What to remember about an item, which depends on whether its change went in.
#[derive(Debug, Clone)]
pub(super) struct Settle {
    id: String,
    /// The actions and the command it depends on.
    files: Vec<usize>,
    command: Option<usize>,
    then: Option<Value>,
    otherwise: Option<Value>,
}

/// Everything the setup would do, and what it found.
#[derive(Debug, serde::Serialize)]
pub struct Setup {
    /// Identifies these exact changes, so that what is applied is what was shown.
    pub id: String,
    pub first_run: bool,
    pub profiles: Vec<ProfileChoice>,
    pub items: Vec<Item>,
    pub changes: Vec<Change>,
    pub commands: Vec<Command>,
    pub warnings: Vec<String>,
    /// What is left for a person once this is applied.
    pub after: Vec<String>,
    /// Why this cannot be applied.
    pub blocked: Option<String>,
    #[serde(skip)]
    pub(super) actions: Vec<Action>,
    #[serde(skip)]
    pub(super) settle: Vec<Settle>,
    /// What was asked for to get this.
    pub choices: Choices,
}

impl Setup {
    pub fn is_noop(&self) -> bool {
        self.changes.is_empty()
    }

    /// The record after applying, given which files and commands went in.
    pub(super) fn record(
        &self,
        file: impl Fn(&Path) -> bool,
        command: impl Fn(usize) -> bool,
    ) -> Record {
        let mut record = Record {
            profiles: self.choices.profiles.clone(),
            declined: self.choices.decline.clone(),
            ..Record::default()
        };
        for settle in &self.settle {
            let done = settle.files.iter().all(|at| file(&self.actions[*at].path))
                && settle.command.is_none_or(&command);
            let value = if done {
                &settle.then
            } else {
                &settle.otherwise
            };
            if let Some(value) = value {
                record.installed.insert(settle.id.clone(), value.clone());
            }
        }
        record
    }
}

const LOCAL_MODEL_CHECKS: &str = "local-model-checks";

enum Shipped<'a> {
    Value(Value),
    Package(String),
    Extension,
    Server {
        definition: &'a Value,
        direct: bool,
        eager: bool,
    },
    Instructions {
        relative: &'a str,
        body: String,
    },
    Skill(&'a SkillDef),
}

struct Entry<'a> {
    id: String,
    kind: Kind,
    name: String,
    from: Vec<String>,
    chosen: bool,
    shipped: Option<Shipped<'a>>,
}

pub fn plan(host: &Host, catalogue: &Catalogue, choices: &Choices) -> Result<Setup> {
    let profiles = definition::load(catalogue)?;
    for name in &choices.profiles {
        if name == BASE || !profiles.iter().any(|p| &p.name == name) {
            let known: Vec<&str> = profiles[1..].iter().map(|p| p.name.as_str()).collect();
            return Err(Error::Catalogue(format!(
                "no such profile: {name} (there is: {})",
                known.join(", ")
            )));
        }
    }
    let record = Record::read(host)?;
    let first_run = record.is_none();
    let record = record.unwrap_or_default();
    let mut entries = collect(&profiles, catalogue, choices, &record)?;

    let mut planner = Planner::new(host, catalogue, choices, &record)?;
    if planner.ailocal {
        for entry in entries.iter_mut().filter(|e| e.kind == Kind::Extension) {
            entry.chosen = false;
        }
    }
    for entry in &entries {
        planner.entry(entry)?;
    }
    let blocked = match &planner.pi {
        None => Some(
            "Pi is not installed. Install it first: curl -fsSL https://pi.dev/install.sh | sh"
                .to_string(),
        ),
        Some(_) => None,
    };
    let blocked = blocked.or(planner.write_documents()?);
    planner.advise(&entries);

    let used = |p: &Profile| p.name == BASE || choices.profiles.contains(&p.name);
    let mut after = planner.after;
    // Said once, when a profile is new here. Signing in again is not part of changing a
    // theme.
    let new = |p: &&Profile| {
        used(p) && (first_run || (p.name != BASE && !record.profiles.contains(&p.name)))
    };
    for line in profiles.iter().filter(new).flat_map(|p| &p.after) {
        if !after.contains(line) {
            after.push(line.clone());
        }
    }
    let mut setup = Setup {
        id: String::new(),
        first_run,
        profiles: profiles
            .iter()
            .map(|p| ProfileChoice {
                name: p.name.clone(),
                label: p.label.clone(),
                summary: p.summary.clone(),
                chosen: used(p),
            })
            .collect(),
        items: planner.items,
        changes: planner.changes,
        commands: planner.commands,
        warnings: planner.warnings,
        after,
        blocked,
        actions: planner.actions,
        settle: planner.settle,
        choices: choices.clone(),
    };
    setup.id = fingerprint(&setup);
    Ok(setup)
}

fn fingerprint(setup: &Setup) -> String {
    let mut text = format!("{:?}{:?}", setup.choices, setup.commands);
    for action in &setup.actions {
        text.push_str(&format!("{:?}{:?}", action.path, action.expect));
        if let crate::action::Kind::Write { contents, .. } = &action.kind {
            text.push_str(hash::bytes(contents).as_str());
        }
    }
    for change in &setup.changes {
        text.push_str(&change.summary);
    }
    hash::bytes(text.as_bytes()).to_string()
}

/// Everything any profile asks for, and everything installed that none asks for now.
fn collect<'a>(
    profiles: &'a [Profile],
    catalogue: &'a Catalogue,
    choices: &Choices,
    record: &Record,
) -> Result<Vec<Entry<'a>>> {
    let mut entries: Vec<Entry<'a>> = Vec::new();
    let used = |p: &&Profile| p.name == BASE || choices.profiles.contains(&p.name);
    // Profiles in use first, so an item two profiles ask for is described by one of them.
    let ordered = profiles
        .iter()
        .filter(used)
        .chain(profiles.iter().filter(|p| !used(p)));
    for profile in ordered {
        let in_use = used(&profile);
        let mut add = |kind: Kind, name: &str, shipped: Shipped<'a>| {
            let id = kind.id(name);
            if let Some(known) = entries.iter_mut().find(|e| e.id == id) {
                known.from.push(profile.name.clone());
                if let (true, Some(Shipped::Value(onto)), Shipped::Value(from)) =
                    (in_use, &mut known.shipped, &shipped)
                {
                    overlay(onto, from);
                }
                return;
            }
            let chosen = in_use && !choices.decline.contains(&id);
            let setting = matches!(shipped, Shipped::Value(_));
            entries.push(Entry {
                kind,
                name: name.to_string(),
                from: vec![profile.name.clone()],
                chosen,
                // A setting nobody wants is known only by what was installed, so that
                // taking it away never touches a value somebody chose for themselves.
                shipped: (chosen || !setting).then_some(shipped),
                id,
            });
        };

        for (key, value) in &profile.pi.settings {
            add(Kind::Setting, key, Shipped::Value(value.clone()));
        }
        for (key, value) in &profile.pi.adapter {
            add(Kind::Adapter, key, Shipped::Value(value.clone()));
        }
        for source in &profile.pi.packages {
            add(
                Kind::Package,
                &package_name(source),
                Shipped::Package(source.clone()),
            );
        }
        if profile.pi.local_model_checks {
            add(Kind::Extension, LOCAL_MODEL_CHECKS, Shipped::Extension);
        }
        for preset in profile.mcp.iter().filter_map(|name| catalogue.preset(name)) {
            for (server, definition) in &preset.servers {
                add(
                    Kind::Mcp,
                    server,
                    Shipped::Server {
                        definition,
                        direct: profile.pi.direct.contains(server),
                        eager: profile.pi.eager.contains(server),
                    },
                );
            }
        }
        for relative in &profile.instructions {
            let path = catalogue.root.join(relative);
            let body = std::fs::read_to_string(&path).map_err(|e| Error::io(&path, e))?;
            let name = path.file_stem().unwrap_or_default().to_string_lossy();
            add(
                Kind::Instructions,
                &name,
                Shipped::Instructions { relative, body },
            );
        }
        for skill in profile.skills.iter().filter_map(|key| catalogue.skill(key)) {
            add(Kind::Skill, &skill.name, Shipped::Skill(skill));
        }
    }
    for id in record.installed.keys() {
        if entries.iter().any(|e| &e.id == id) {
            continue;
        }
        let Some((kind, name)) = Kind::parse(id) else {
            continue;
        };
        entries.push(Entry {
            id: id.clone(),
            kind,
            name: name.to_string(),
            from: Vec::new(),
            chosen: false,
            shipped: None,
        });
    }
    entries.sort_by_key(|e| e.kind);
    Ok(entries)
}

/// A package's name without its version, so pinning one does not make it look missing.
pub(super) fn package_name(source: &str) -> String {
    if let Some(npm) = source.strip_prefix("npm:") {
        let end = npm.rfind('@').filter(|at| *at > 0).unwrap_or(npm.len());
        return format!("npm:{}", &npm[..end]);
    }
    let git = source
        .strip_prefix("git:")
        .or_else(|| source.starts_with("https://").then_some(source));
    if let Some(git) = git {
        let git = git.strip_prefix("https://").unwrap_or(git);
        let end = git
            .rfind('@')
            .filter(|at| git[*at..].find('/').is_none() && *at > 0)
            .unwrap_or(git.len());
        return format!("git:{}", git[..end].trim_end_matches(".git"));
    }
    source.to_string()
}

pub(super) fn package_source(package: &Value) -> Option<&str> {
    package.as_str().or_else(|| package["source"].as_str())
}

/// How what is on the machine compares with what the setup would put there.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Found {
    Nothing,
    Ours,
    /// An earlier version of ours.
    Former,
    Other,
}

fn decide(chosen: bool, found: Found, installed: bool, accept: bool) -> (State, Act) {
    match (chosen, found) {
        (true, Found::Nothing) if installed && !accept => (State::Removed, Act::Keep),
        (true, Found::Nothing) => (State::Missing, Act::Add),
        (true, Found::Ours) => (State::InPlace, Act::None),
        (true, Found::Former) => (State::Outdated, Act::Update),
        (true, Found::Other) if accept => (State::Edited, Act::Update),
        (_, Found::Other) => (State::Edited, Act::Keep),
        (false, Found::Nothing) => (State::Missing, Act::None),
        (false, _) if installed || accept => (State::Leftover, Act::Remove),
        (false, _) => (State::Leftover, Act::Keep),
    }
}

struct Document {
    path: PathBuf,
    before: Value,
    now: Value,
}

impl Document {
    fn read(path: PathBuf) -> Result<Document> {
        let value = if path.is_file() {
            read_json(&path)?
        } else {
            json!({})
        };
        if !value.is_object() {
            return Err(Error::Catalogue(format!(
                "{} must contain an object",
                path.display()
            )));
        }
        Ok(Document {
            path,
            before: value.clone(),
            now: value,
        })
    }

    fn server(&self, name: &str) -> Option<&Value> {
        self.now.get("mcpServers")?.get(name)
    }

    fn set_server(&mut self, name: &str, entry: Value) {
        let servers = self.now["mcpServers"].as_object_mut();
        match servers {
            Some(servers) => {
                servers.insert(name.to_string(), entry);
            }
            None => self.now["mcpServers"] = json!({ name: entry }),
        }
    }

    fn remove_server(&mut self, name: &str) {
        if let Some(servers) = self
            .now
            .get_mut("mcpServers")
            .and_then(Value::as_object_mut)
        {
            servers.shift_remove(name);
        }
    }

    fn set(&mut self, key: &str, value: Option<Value>) {
        let map = self.now.as_object_mut().expect("checked on read");
        match value {
            Some(value) => {
                map.insert(key.to_string(), value);
            }
            None => {
                map.shift_remove(key);
            }
        }
    }
}

struct Planner<'a> {
    host: &'a Host,
    catalogue: &'a Catalogue,
    choices: &'a Choices,
    record: &'a Record,
    pi: Option<PathBuf>,
    settings: Document,
    adapter: Document,
    native: Document,
    instructions: String,
    instructions_before: String,
    /// Whether sessions on this machine use pi-mcp-adapter once this is applied.
    uses_adapter: bool,
    /// Whether ai-local has put its own version of the local model checks here. With both,
    /// every check would run twice.
    ailocal: bool,
    items: Vec<Item>,
    changes: Vec<Change>,
    commands: Vec<Command>,
    warnings: Vec<String>,
    after: Vec<String>,
    actions: Vec<Action>,
    settle: Vec<Settle>,
    /// Settles waiting for the action that writes this document.
    waiting: Vec<(usize, PathBuf)>,
}

impl<'a> Planner<'a> {
    fn new(
        host: &'a Host,
        catalogue: &'a Catalogue,
        choices: &'a Choices,
        record: &'a Record,
    ) -> Result<Planner<'a>> {
        let settings = Document::read(host.settings())?;
        let path = host.instructions();
        let instructions = if path.is_file() {
            std::fs::read_to_string(&path).map_err(|e| Error::io(&path, e))?
        } else {
            String::new()
        };
        let uses_adapter = packages(&settings.now).iter().any(|package| {
            package_source(package).map(package_name) == Some(adapter_name())
                && package.get("extensions").is_none()
        });
        Ok(Planner {
            host,
            catalogue,
            choices,
            record,
            pi: host.which("pi"),
            settings,
            adapter: Document::read(host.agent_dir.join("mcp-adapter.json"))?,
            native: Document::read(host.agent_dir.join("mcp.json"))?,
            instructions_before: instructions.clone(),
            instructions,
            uses_adapter,
            ailocal: std::fs::symlink_metadata(host.agent_dir.join(paths::AILOCAL_PI_EXTENSION))
                .is_ok(),
            items: Vec::new(),
            changes: Vec::new(),
            commands: Vec::new(),
            warnings: Vec::new(),
            after: Vec::new(),
            actions: Vec::new(),
            settle: Vec::new(),
            waiting: Vec::new(),
        })
    }

    fn entry(&mut self, entry: &Entry<'_>) -> Result<()> {
        match entry.kind {
            Kind::Setting | Kind::Adapter => self.setting(entry),
            Kind::Package => self.package(entry),
            Kind::Extension => self.extension(entry)?,
            Kind::Mcp => self.server(entry),
            Kind::Instructions => self.instructions(entry)?,
            Kind::Skill => self.skill(entry)?,
        }
        Ok(())
    }

    fn installed(&self, entry: &Entry<'_>) -> Option<&'a Value> {
        self.record.installed.get(&entry.id)
    }

    fn accepts(&self, entry: &Entry<'_>) -> bool {
        self.choices.accept.contains(&entry.id)
    }

    /// List an item, unless it is something this machine neither has nor asked about.
    fn push(&mut self, entry: &Entry<'_>, mut item: Item) {
        let declined = self.choices.decline.contains(&entry.id);
        item.toggle = self.toggle(&item, declined);
        item.status = match (item.act, item.state) {
            (Act::Add, _) => "will be added",
            (Act::Update, _) => "will be updated",
            (Act::Remove, _) => "will be removed",
            _ if item.limit == Limit::Spare && !declined => "not needed here",
            (Act::Keep, State::Edited) => "yours, so it is kept",
            (Act::Keep, State::Removed) => "you removed it, so it stays out",
            (Act::Keep, _) => "here, but not in this machine's profiles",
            (Act::None, _) if declined => "skipped on this machine",
            (Act::None, _) => "in place",
        };
        let spare = item.limit == Limit::Spare;
        if item.chosen || declined || spare || item.state != State::Missing {
            self.items.push(item);
        }
    }

    fn toggle(&self, item: &Item, declined: bool) -> Option<Toggle> {
        let offer = |label, decline, accept| {
            Some(Toggle {
                label,
                decline,
                accept,
            })
        };
        if item.limit == Limit::Locked {
            return None;
        }
        if self.choices.accept.contains(&item.id) && !declined {
            return offer("leave it as it is", false, false);
        }
        if declined {
            return offer("include it", false, false);
        }
        match (item.chosen, item.state, item.act) {
            (true, State::Edited, _) => offer("use the setup's", false, true),
            (true, State::Removed, Act::Keep) => offer("bring it back", false, true),
            (false, State::Leftover, Act::Keep) => offer("remove it", false, true),
            (true, State::Missing, _) => offer("skip it", true, false),
            (true, ..) if item.limit == Limit::Mark => offer("leave it as it is", true, false),
            (true, ..) if matches!(item.kind, Kind::Setting | Kind::Adapter) => {
                offer("stop managing it", true, false)
            }
            // Accepted as well, because it may have been here before the setup was, and
            // then nothing but being asked would make the setup remove it.
            (true, ..) => offer("remove it", true, true),
            _ => None,
        }
    }

    fn item(&self, entry: &Entry<'_>, state: State, act: Act) -> Item {
        Item {
            id: entry.id.clone(),
            kind: entry.kind,
            name: entry.name.clone(),
            from: entry.from.clone(),
            chosen: entry.chosen,
            state,
            act,
            status: "",
            detail: None,
            yours: None,
            ours: None,
            needs: None,
            toggle: None,
            limit: Limit::Free,
        }
    }

    fn change(&mut self, entry: &Entry<'_>, act: Act, place: &str) {
        let (verb, preposition) = match act {
            Act::Add => ("add", "to"),
            Act::Update => ("update", "in"),
            Act::Remove => ("remove", "from"),
            Act::None | Act::Keep => return,
        };
        self.changes.push(Change {
            id: entry.id.clone(),
            act,
            summary: format!(
                "{verb} {} {} {preposition} {place}",
                entry.kind.label(),
                entry.name
            ),
        });
    }

    /// What to remember for an item whose change is `act`, made by writing `paths`.
    fn remember(&mut self, entry: &Entry<'_>, act: Act, ours: Option<Value>, paths: Vec<PathBuf>) {
        let installed = self.installed(entry).cloned();
        let then = match act {
            Act::Add | Act::Update => ours,
            Act::None if entry.chosen => ours,
            Act::Keep if entry.chosen => installed.clone(),
            _ => None,
        };
        if matches!(act, Act::Add | Act::Update | Act::Remove) {
            let waiting = paths.into_iter().map(|path| (self.settle.len(), path));
            self.waiting.extend(waiting);
        }
        self.settle.push(Settle {
            id: entry.id.clone(),
            files: Vec::new(),
            command: None,
            then,
            otherwise: installed,
        });
    }

    fn setting(&mut self, entry: &Entry<'_>) {
        // pi-mcp-adapter's file means nothing to a Pi that does not use it.
        if entry.kind == Kind::Adapter && !self.uses_adapter {
            return;
        }
        let document = match entry.kind {
            Kind::Adapter => &self.adapter,
            _ => &self.settings,
        };
        let path = document.path.clone();
        let current = document.now.get(&entry.name).cloned();
        let ours = match &entry.shipped {
            Some(Shipped::Value(value)) => Some(value),
            _ => None,
        };
        let declined = self.choices.decline.contains(&entry.id);
        let merged = if declined {
            Merged {
                value: current.clone(),
                ..Merged::default()
            }
        } else {
            merge(
                &entry.name,
                current.as_ref(),
                ours,
                self.installed(entry),
                self.accepts(entry),
            )
        };

        let state = match &merged {
            m if !m.conflicts.is_empty() => State::Edited,
            m if m.updated > 0 => State::Outdated,
            m if m.added > 0 => State::Missing,
            m if m.removed > 0 => State::Leftover,
            m if m.dropped > 0 => State::Removed,
            _ if current.is_none() => State::Missing,
            _ if declined => State::Edited,
            _ => State::InPlace,
        };
        let changed = merged.value != current;
        let act = match &merged {
            _ if !changed && (!merged.conflicts.is_empty() || merged.dropped > 0) => Act::Keep,
            _ if !changed => Act::None,
            _ if current.is_none() => Act::Add,
            _ if merged.value.is_none() => Act::Remove,
            _ => Act::Update,
        };
        let mut item = self.item(entry, state, act);
        item.detail = describe(&merged, changed);
        if let Some((at, yours, ours)) = merged.conflicts.first() {
            item.yours = Some(format!("{at}: {yours}"));
            item.ours = Some(format!("{at}: {ours}"));
        } else {
            item.ours = ours.filter(|v| !v.is_object()).map(Value::to_string);
        }
        if changed {
            self.change(entry, act, &self.host.tilde(&path));
            let document = match entry.kind {
                Kind::Adapter => &mut self.adapter,
                _ => &mut self.settings,
            };
            document.set(&entry.name, merged.value.clone());
            self.waiting.push((self.settle.len(), path));
        }
        self.settle.push(Settle {
            id: entry.id.clone(),
            files: Vec::new(),
            command: None,
            then: merged.record.clone(),
            otherwise: self.installed(entry).cloned(),
        });
        if !(ours.is_none() && !changed && !declined) {
            self.push(entry, item);
        }
    }

    fn package(&mut self, entry: &Entry<'_>) {
        let here = packages(&self.settings.before)
            .iter()
            .find(|p| package_source(p).map(package_name).as_deref() == Some(&entry.name))
            .and_then(package_source)
            .map(str::to_string);
        let found = match here {
            Some(_) => Found::Ours,
            None => Found::Nothing,
        };
        let installed = self.installed(entry).cloned();
        let (state, act) = decide(
            entry.chosen,
            found,
            installed.is_some(),
            self.accepts(entry),
        );
        let args = match (act, &entry.shipped, here) {
            (Act::Add, Some(Shipped::Package(source)), _) => vec!["install".into(), source.clone()],
            (Act::Remove, _, Some(source)) => vec!["remove".into(), source],
            _ => Vec::new(),
        };
        let mut settle = Settle {
            id: entry.id.clone(),
            files: Vec::new(),
            command: None,
            then: match act {
                Act::None | Act::Add if entry.chosen => Some(json!(true)),
                Act::Keep if entry.chosen => installed.clone(),
                _ => None,
            },
            otherwise: installed,
        };
        if !args.is_empty() {
            settle.command = Some(self.commands.len());
            self.commands.push(Command {
                id: entry.id.clone(),
                program: self.pi.clone().unwrap_or_else(|| PathBuf::from("pi")),
                args,
            });
            let line = self.commands.last().map(Command::line).unwrap_or_default();
            self.changes.push(Change {
                id: entry.id.clone(),
                act,
                summary: format!("run {line}"),
            });
        }
        self.settle.push(settle);
        if entry.name == adapter_name() {
            match act {
                Act::Add => self.uses_adapter = true,
                Act::Remove => self.uses_adapter = false,
                _ => {}
            }
        }
        let item = self.item(entry, state, act);
        self.push(entry, item);
    }

    fn server(&mut self, entry: &Entry<'_>) {
        let name = entry.name.as_str();
        // The adapter reads both files and its own wins. Pi's built-in MCP reads one.
        let layers: Vec<&Value> = if self.uses_adapter {
            vec![self.adapter.server(name), self.native.server(name)]
        } else {
            vec![self.native.server(name)]
        }
        .into_iter()
        .flatten()
        .collect();
        let launches: Vec<Value> = layers.iter().filter_map(|e| launch(e)).collect();
        let current = launches.first();
        let previous = layers.iter().find(|e| launch(e).is_some()).copied();
        let off = layers
            .iter()
            .any(|e| e["disabled"] == true || e["enabled"] == false);

        let installed = self.installed(entry);
        let ours = match &entry.shipped {
            Some(Shipped::Server { definition, .. }) => launch(definition),
            _ => None,
        };
        let is_ours = |value: &Value| {
            Some(value) == ours.as_ref() || installed == Some(&fingerprint_of(value))
        };
        let found = match current {
            None => Found::Nothing,
            Some(launch) if Some(launch) == ours.as_ref() => Found::Ours,
            Some(launch) if installed == Some(&fingerprint_of(launch)) => Found::Former,
            Some(_) => Found::Other,
        };
        // In the adapter's file with no adapter to read it: not removed, only out of use.
        let parked = !self.uses_adapter && self.adapter.server(name).is_some();
        let (state, mut act) = decide(
            entry.chosen,
            found,
            installed.is_some() && !(parked && found == Found::Nothing),
            self.accepts(entry),
        );

        let mut limit = Limit::Free;
        let mut detail = off.then(|| "turned off here".to_string());
        // Taking away only the top definition would uncover the one under it.
        if act == Act::Remove && !launches.iter().all(is_ours) {
            act = Act::Keep;
            limit = Limit::Locked;
            detail = Some(format!(
                "another definition of it is in {}",
                self.host.tilde(&self.native.path)
            ));
        }
        let mut item = self.item(entry, state, act);
        item.detail = detail;
        item.limit = limit;
        item.yours = (found == Found::Other)
            .then(|| current.map(launch_line))
            .flatten();
        item.ours = ours.as_ref().map(launch_line);
        item.needs = ours
            .as_ref()
            .and_then(|launch| launch["command"].as_str())
            .filter(|program| self.host.which(program).is_none())
            .map(str::to_string);

        let mut places = vec![match self.uses_adapter {
            true => self.adapter.path.clone(),
            false => self.native.path.clone(),
        }];
        if let (
            Act::Add | Act::Update,
            Some(Shipped::Server {
                definition,
                direct,
                eager,
            }),
        ) = (act, &entry.shipped)
        {
            let fresh = self.definition(name, definition, *direct, *eager, previous.cloned());
            if let Some(fresh) = fresh {
                match self.uses_adapter {
                    true => self.adapter.set_server(name, fresh),
                    false => self.native.set_server(name, fresh),
                }
            }
            if act == Act::Add && definition.get("url").is_some() {
                let sign_in = if self.uses_adapter {
                    "/mcp-auth"
                } else {
                    "/mcp"
                };
                self.after
                    .push(format!("{name}: sign in with `{sign_in} {name}` in Pi."));
            }
        }
        if act == Act::Remove {
            places.clear();
            for document in [&mut self.adapter, &mut self.native] {
                if document.server(name).is_some() {
                    document.remove_server(name);
                    places.push(document.path.clone());
                }
            }
        }
        let place: Vec<String> = places.iter().map(|path| self.host.tilde(path)).collect();
        self.change(entry, act, &place.join(" and "));
        let ours = ours.as_ref().map(fingerprint_of);
        self.remember(entry, act, ours, places);
        self.push(entry, item);
    }

    /// The entry to write for a server, keeping every choice already made about it.
    fn definition(
        &mut self,
        name: &str,
        definition: &Value,
        direct: bool,
        eager: bool,
        previous: Option<Value>,
    ) -> Option<Value> {
        let direct = direct || pi::DIRECT_BY_DEFAULT.contains(&name);
        let previous = previous.unwrap_or(Value::Null);
        let (mut fresh, defaults) = if self.uses_adapter {
            let (_, overrides, warnings) = pi::adapter(name, definition, true);
            self.warnings.extend(warnings);
            let mut fresh = definition.as_object().cloned().unwrap_or_default();
            fresh.shift_remove("headersHelper");
            fresh.extend(overrides);
            let mut defaults = Map::new();
            defaults.insert(
                "directTools".to_string(),
                if direct { json!(true) } else { json!("search") },
            );
            // Lazy is the adapter's own default, and these servers are in every session
            // rather than one repo's, so starting them all each time has a cost.
            if eager {
                defaults.insert("lifecycle".to_string(), json!("eager"));
            }
            (fresh, defaults)
        } else {
            let (converted, warnings) = pi::native(name, definition);
            self.warnings.extend(warnings);
            let mut defaults = Map::new();
            defaults.insert(
                "exposure".to_string(),
                json!(if direct { "direct" } else { "deferred" }),
            );
            (converted?, defaults)
        };
        let warnings = pi::carry(
            name,
            if self.uses_adapter {
                "mcp-adapter.json"
            } else {
                "mcp.json"
            },
            &previous,
            definition,
            &mut fresh,
        );
        self.warnings.extend(warnings);
        pi::fill(&mut fresh, Some(&Value::Object(defaults)), None);
        Some(Value::Object(fresh))
    }

    fn instructions(&mut self, entry: &Entry<'_>) -> Result<()> {
        let marker = format!("<!-- ai-toolbox:{} -->", entry.name);
        let path = self.host.instructions();
        let installed = self.installed(entry);
        let ours = match &entry.shipped {
            Some(Shipped::Instructions { body, .. }) => Some(body.trim()),
            _ => None,
        };
        let block = self.instructions.find(&marker).map(|start| {
            let inside = start + marker.len();
            let end = self.instructions[inside..]
                .find(&marker)
                .map(|at| inside + at);
            (start, inside, end)
        });

        let mut detail = None;
        // The text is there without the markers, as it is when it was copied in by hand.
        // Adding them is what lets a later version replace it rather than repeat it.
        let unmarked = match (block, ours) {
            (None, Some(body)) if entry.chosen => self
                .instructions
                .find(body)
                .map(|start| (start, start + body.len())),
            _ => None,
        };
        let found = match (block, ours) {
            (None, _) if unmarked.is_some() => Found::Former,
            (None, _) => Found::Nothing,
            (Some((_, _, None)), _) => {
                detail = Some(format!("its closing {marker} is missing"));
                Found::Other
            }
            (Some((_, inside, Some(end))), _) => {
                let text = self.instructions[inside..end].trim();
                let digest = hash::bytes(format!("{text}\n").as_bytes());
                let former = || match &entry.shipped {
                    Some(Shipped::Instructions { relative, .. }) => {
                        history::is_former_version(&self.catalogue.root, relative, &digest)
                    }
                    _ => false,
                };
                if Some(text) == ours {
                    Found::Ours
                } else if installed == Some(&json!(digest.as_str())) || former() {
                    Found::Former
                } else {
                    Found::Other
                }
            }
        };
        let broken = matches!(block, Some((_, _, None)));
        let (state, act) = decide(
            entry.chosen,
            found,
            installed.is_some() && !broken,
            self.accepts(entry) && !broken,
        );
        if unmarked.is_some() {
            detail = Some("already there; this marks it so it can be updated".to_string());
        }

        let wrapped = |body: &str| format!("{marker}\n{body}\n{marker}\n");
        match (act, ours, block, unmarked) {
            (Act::Add, Some(body), _, _) => {
                let kept = self.instructions.trim_end();
                let gap = if kept.is_empty() { "" } else { "\n\n" };
                self.instructions = format!("{kept}{gap}{}", wrapped(body));
            }
            (Act::Update, Some(body), _, Some((start, end))) => {
                let rest = self.instructions[end..].trim_start_matches('\n');
                let gap = if rest.is_empty() { "" } else { "\n" };
                self.instructions = format!(
                    "{}{}{gap}{rest}",
                    &self.instructions[..start],
                    wrapped(body)
                );
            }
            (Act::Update, Some(body), Some((start, _, Some(end))), _) => {
                let rest = self.instructions[end + marker.len()..].trim_start_matches('\n');
                let gap = if rest.is_empty() { "" } else { "\n" };
                self.instructions = format!(
                    "{}{}{gap}{rest}",
                    &self.instructions[..start],
                    wrapped(body)
                );
            }
            (Act::Remove, _, Some((start, _, Some(end))), _) => {
                let before = self.instructions[..start].trim_end();
                let rest = self.instructions[end + marker.len()..].trim_start();
                let gap = if before.is_empty() || rest.is_empty() {
                    ""
                } else {
                    "\n\n"
                };
                self.instructions = format!("{before}{gap}{rest}");
            }
            _ => {}
        }
        self.change(entry, act, &self.host.tilde(&path));
        let digest = ours.map(|body| json!(hash::bytes(format!("{body}\n").as_bytes()).as_str()));
        self.remember(entry, act, digest, vec![path]);
        let mut item = self.item(entry, state, act);
        item.detail = detail;
        item.limit = match (broken, unmarked) {
            (true, _) => Limit::Locked,
            (_, Some(_)) => Limit::Mark,
            _ => Limit::Free,
        };
        self.push(entry, item);
        Ok(())
    }

    fn extension(&mut self, entry: &Entry<'_>) -> Result<()> {
        let link = self.host.agent_dir.join(paths::PI_EXTENSION_LINK);
        let source = self.catalogue.root.join(paths::PI_EXTENSION);
        let installed = self.installed(entry).is_some();
        let mut detail = None;
        let mut limit = Limit::Free;
        let found = match std::fs::symlink_metadata(&link) {
            Err(_) => Found::Nothing,
            Ok(meta) if !meta.file_type().is_symlink() => {
                detail = Some("a file of that name is already here, so it is left alone".into());
                limit = Limit::Locked;
                Found::Other
            }
            Ok(_) => {
                let target = std::fs::read_link(&link).map_err(|e| Error::io(&link, e))?;
                let here = link.canonicalize().ok();
                if here.is_some() && here == source.canonicalize().ok() {
                    Found::Ours
                } else if target.ends_with(paths::PI_EXTENSION) {
                    Found::Former
                } else {
                    Found::Other
                }
            }
        };
        if self.ailocal && limit == Limit::Free {
            limit = Limit::Spare;
            detail = Some(
                "already done by ai-local's own version, and both would run every check twice"
                    .into(),
            );
        }
        let (state, act) = decide(
            entry.chosen,
            found,
            installed,
            self.accepts(entry) && limit != Limit::Locked,
        );
        match act {
            Act::Add | Act::Update => self.actions.push(Action::symlink(
                &link,
                source.to_string_lossy(),
                self.host.tilde(&link),
            )?),
            Act::Remove => {
                let summary = self.host.tilde(&link);
                self.actions.push(Action::remove(&link, summary)?);
            }
            Act::None | Act::Keep => {}
        }
        let place = link.parent().map(|dir| self.host.tilde(dir));
        self.change(entry, act, &place.unwrap_or_default());
        let ours = entry.shipped.as_ref().map(|_| json!(true));
        self.remember(entry, act, ours, vec![link]);
        let mut item = self.item(entry, state, act);
        item.detail = detail;
        item.limit = limit;
        item.ours = Some("local models run a project's checks before they push".into());
        self.push(entry, item);
        Ok(())
    }

    fn skill(&mut self, entry: &Entry<'_>) -> Result<()> {
        let path = self.host.skill(&entry.name);
        let installed = self.installed(entry);
        let shipped = match &entry.shipped {
            Some(Shipped::Skill(skill)) => Some(*skill),
            _ => None,
        };
        let mut detail = None;
        let mut locked = false;
        let found = match std::fs::symlink_metadata(&path) {
            Err(_) => Found::Nothing,
            Ok(meta) if !meta.is_dir() => {
                detail = Some("a link to somewhere else, so it is left alone".to_string());
                locked = true;
                Found::Other
            }
            Ok(_) => {
                let here = hash::dir(&path)?;
                let former = || {
                    shipped.is_some_and(|skill| {
                        let relative = skill.path.strip_prefix(&self.catalogue.root);
                        relative.is_ok_and(|relative| {
                            history::is_former_version(
                                &self.catalogue.root,
                                &relative.to_string_lossy(),
                                &here,
                            )
                        })
                    })
                };
                if shipped.is_some_and(|skill| skill.hash == here) {
                    Found::Ours
                } else if installed == Some(&json!(here.as_str())) || former() {
                    Found::Former
                } else {
                    Found::Other
                }
            }
        };
        let (state, act) = decide(
            entry.chosen,
            found,
            installed.is_some(),
            self.accepts(entry) && !locked,
        );
        let tilde = self.host.tilde(&path);
        match (act, shipped) {
            (Act::Add | Act::Update, Some(skill)) => {
                self.actions.push(Action::copy_tree(
                    &skill.path,
                    &path,
                    format!("skill {tilde}"),
                )?);
            }
            (Act::Remove, _) => self
                .actions
                .push(Action::remove(&path, format!("remove {tilde}"))?),
            _ => {}
        }
        let skills = path.parent().map(|dir| self.host.tilde(dir));
        self.change(entry, act, &skills.unwrap_or_default());
        self.remember(
            entry,
            act,
            shipped.map(|skill| json!(skill.hash.as_str())),
            vec![path],
        );
        let mut item = self.item(entry, state, act);
        item.detail = detail;
        item.limit = if locked { Limit::Locked } else { Limit::Free };
        self.push(entry, item);
        Ok(())
    }

    /// Turn the edited documents into one write each, and say why if one cannot be.
    fn write_documents(&mut self) -> Result<Option<String>> {
        let mut blocked = None;
        for document in [&self.settings, &self.adapter, &self.native] {
            if document.before == document.now {
                continue;
            }
            // Reading tolerates comments and writing would delete them.
            if let Err(error) = crate::install::read_json_or_empty(&document.path) {
                blocked = Some(error.to_string());
            }
            self.actions.push(Action::write(
                &document.path,
                crate::merge::to_string(&document.now),
                self.host.tilde(&document.path),
            )?);
        }
        if self.instructions != self.instructions_before {
            let path = self.host.instructions();
            let summary = self.host.tilde(&path);
            self.actions
                .push(Action::write(path, self.instructions.clone(), summary)?);
        }
        for (settle, path) in std::mem::take(&mut self.waiting) {
            if let Some(at) = self.actions.iter().position(|a| a.path == path) {
                self.settle[settle].files.push(at);
            }
        }
        Ok(blocked)
    }

    fn advise(&mut self, entries: &[Entry<'_>]) {
        let servers = entries.iter().any(|e| e.kind == Kind::Mcp && e.chosen);
        let version = self
            .pi
            .as_ref()
            .and_then(|pi| pi.canonicalize().ok())
            .and_then(|pi| crate::machine::pi_version(&pi));
        if servers
            && !self.uses_adapter
            && version.is_some_and(|v| v < semver::Version::new(0, 99, 0))
        {
            self.warnings.push(format!(
                "This Pi has no built-in MCP, so these servers need the {} package.",
                paths::PI_MCP_PACKAGE
            ));
        }
        if !self.changes.is_empty() {
            self.after
                .insert(0, "Restart Pi, or run `/reload` in it.".to_string());
        }
    }
}

fn adapter_name() -> String {
    format!("npm:{}", paths::PI_MCP_PACKAGE)
}

fn packages(settings: &Value) -> &[Value] {
    settings["packages"].as_array().map_or(&[], Vec::as_slice)
}

/// What a server starts or connects to. Two entries with the same one are the same
/// server, whatever each says about how its tools are shown.
pub(super) fn launch(entry: &Value) -> Option<Value> {
    if let Some(url) = entry.get("url") {
        return Some(json!({ "url": url }));
    }
    let command = entry.get("command")?;
    let args = entry.get("args").cloned().unwrap_or_else(|| json!([]));
    Some(json!({ "command": command, "args": args }))
}

fn launch_line(launch: &Value) -> String {
    if let Some(url) = launch["url"].as_str() {
        return url.to_string();
    }
    std::iter::once(&launch["command"])
        .chain(launch["args"].as_array().into_iter().flatten())
        .filter_map(Value::as_str)
        .collect::<Vec<_>>()
        .join(" ")
}

fn fingerprint_of(launch: &Value) -> Value {
    json!(hash::json(launch).as_str())
}

fn describe(merged: &Merged, changed: bool) -> Option<String> {
    let mut parts = Vec::new();
    if changed {
        for (count, what) in [
            (merged.added, "added"),
            (merged.updated, "updated"),
            (merged.removed, "removed"),
        ] {
            if count > 0 {
                parts.push(format!("{count} {what}"));
            }
        }
    }
    if merged.dropped > 0 {
        parts.push(format!("{} you removed", merged.dropped));
    }
    // One on its own is shown in full beside the item.
    if merged.conflicts.len() > 1 || (!parts.is_empty() && !merged.conflicts.is_empty()) {
        parts.push(format!("{} of your own kept", merged.conflicts.len()));
    }
    (!parts.is_empty()).then(|| parts.join(", "))
}
