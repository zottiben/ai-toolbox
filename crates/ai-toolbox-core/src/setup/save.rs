//! From this machine into the catalogue, which is how the other machines get it.
//!
//! The catalogue is shared, and for this repo public. So a save refuses what it can tell
//! does not belong there - credentials, and paths that exist only here - and never picks
//! anything by itself: it lists, and a person chooses.

use std::path::Path;

use serde_json::{json, Map, Value};

use super::definition::{self, Profile};
use super::host::Host;
use super::merge::overlay;
use super::plan::{launch, package_name, package_source, plan, Act, Choices, Kind, State};
use crate::action::{self, Action};
use crate::catalogue::{read_json, Catalogue};
use crate::error::{Error, Result};
use crate::{hash, install, paths};

/// Something on this machine that the catalogue does not have, or has differently.
#[derive(Debug, Clone, serde::Serialize)]
pub struct Local {
    pub id: String,
    pub kind: Kind,
    pub name: String,
    /// The profile that already has another version of it.
    pub replaces: Option<String>,
    pub detail: String,
    /// Why it cannot be shared.
    pub blocked: Option<String>,
    #[serde(skip)]
    value: Value,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct Saved {
    /// Files written, relative to the catalogue.
    pub files: Vec<String>,
    pub root: std::path::PathBuf,
}

/// Settings that describe this installation of Pi rather than how somebody likes it.
const MACHINE_KEYS: [&str; 3] = [
    "packages",
    "lastChangelogVersion",
    "extensionChangelogVersions",
];
/// pi-mcp-adapter adds this to `extensions` itself.
const ADAPTER_EXTENSION: &str = "-builtin:mcp";

pub fn local(host: &Host, catalogue: &Catalogue) -> Result<Vec<Local>> {
    let profiles = definition::load(catalogue)?;
    let settings = read(&host.settings())?;
    let adapter = read(&host.agent_dir.join("mcp-adapter.json"))?;
    let native = read(&host.agent_dir.join("mcp.json"))?;
    let mut out = Vec::new();

    for (key, value) in settings.as_object().into_iter().flatten() {
        let mut value = value.clone();
        if key == "extensions" {
            if let Some(list) = value.as_array_mut() {
                list.retain(|v| v != ADAPTER_EXTENSION);
                if list.is_empty() {
                    continue;
                }
            }
        }
        if !MACHINE_KEYS.contains(&key.as_str()) {
            value_item(host, &profiles, Kind::Setting, key, value, &mut out);
        }
    }
    for package in settings["packages"].as_array().into_iter().flatten() {
        let Some(source) = package_source(package) else {
            continue;
        };
        let name = package_name(source);
        let known = profiles
            .iter()
            .flat_map(|p| &p.pi.packages)
            .any(|p| package_name(p) == name);
        if known {
            continue;
        }
        let remote = ["npm:", "git:", "https://"]
            .iter()
            .any(|prefix| source.starts_with(prefix));
        out.push(Local {
            id: Kind::Package.id(&name),
            kind: Kind::Package,
            name,
            replaces: None,
            detail: source.to_string(),
            blocked: (!remote).then(|| "it is a folder on this machine".to_string()),
            value: json!(source),
        });
    }
    for (key, value) in adapter.as_object().into_iter().flatten() {
        if key != "mcpServers" {
            value_item(host, &profiles, Kind::Adapter, key, value.clone(), &mut out);
        }
    }
    let mut names: Vec<&String> = Vec::new();
    for document in [&adapter, &native] {
        for name in document["mcpServers"]
            .as_object()
            .into_iter()
            .flat_map(Map::keys)
        {
            if !names.contains(&name) {
                names.push(name);
            }
        }
    }
    for name in names {
        server_item(
            host,
            catalogue,
            &profiles,
            [&adapter, &native],
            name,
            &mut out,
        );
    }
    skill_items(host, catalogue, &profiles, &mut out)?;
    instruction_items(host, catalogue, &mut out)?;
    // What blocks an item can be the very value its detail would print.
    for item in out.iter_mut().filter(|item| item.blocked.is_some()) {
        item.detail.clear();
    }
    Ok(out)
}

fn value_item(
    host: &Host,
    profiles: &[Profile],
    kind: Kind,
    key: &str,
    value: Value,
    out: &mut Vec<Local>,
) {
    let shipped = |profile: &Profile| match kind {
        Kind::Adapter => profile.pi.adapter.get(key).cloned(),
        _ => profile.pi.settings.get(key).cloned(),
    };
    let holder = profiles.iter().find(|p| shipped(p).is_some());
    let mut merged = Value::Null;
    for profile in profiles {
        if let Some(value) = shipped(profile) {
            match merged.is_null() {
                true => merged = value,
                false => overlay(&mut merged, &value),
            }
        }
    }
    let before = merged.clone();
    match merged.is_null() {
        true => merged = value,
        false => overlay(&mut merged, &value),
    }
    if merged == before {
        return;
    }
    let text = merged.to_string();
    out.push(Local {
        id: kind.id(key),
        kind,
        name: key.to_string(),
        replaces: holder.map(|p| p.name.clone()),
        detail: match text.chars().count() > 80 {
            true => format!("{}…", text.chars().take(79).collect::<String>()),
            false => text,
        },
        blocked: private(host, key, &merged),
        value: merged,
    });
}

fn server_item(
    host: &Host,
    catalogue: &Catalogue,
    profiles: &[Profile],
    layers: [&Value; 2],
    name: &str,
    out: &mut Vec<Local>,
) {
    let layers = layers.map(|layer| &layer["mcpServers"][name]);
    let Some(entry) = layers.iter().find(|entry| launch(entry).is_some()) else {
        return;
    };
    let preset = catalogue.preset_for_server(name);
    let holder = preset.and_then(|preset| profiles.iter().find(|p| p.mcp.contains(&preset.name)));
    let same = preset.is_some_and(|preset| launch(&preset.servers[name]) == launch(entry));
    if holder.is_some() && same {
        return;
    }

    let mut definition = Map::new();
    if entry.get("url").is_some() {
        definition.insert("type".to_string(), json!("http"));
    }
    for key in ["type", "command", "args", "url", "headers", "env", "cwd"] {
        if let Some(value) = entry.get(key) {
            definition.insert(key.to_string(), value.clone());
        }
    }
    let definition = Value::Object(definition);
    let mut blocked = private(host, name, &definition);
    if preset.is_some_and(|preset| preset.servers.len() > 1) && !same {
        blocked = Some("its preset holds several servers, so edit that by hand".to_string());
    }
    let has = |key: &str, value: Value| layers.iter().any(|entry| entry[key] == value);
    out.push(Local {
        id: Kind::Mcp.id(name),
        kind: Kind::Mcp,
        name: name.to_string(),
        replaces: holder.map(|p| p.name.clone()),
        detail: launch(entry)
            .map(|launch| match launch["url"].as_str() {
                Some(url) => url.to_string(),
                None => format!("starts {}", launch["command"].as_str().unwrap_or("?")),
            })
            .unwrap_or_default(),
        blocked,
        value: json!({
            "definition": definition,
            "preset": preset.filter(|_| same).map(|preset| &preset.name),
            "direct": has("directTools", json!(true)) || has("exposure", json!("direct")),
            "eager": has("lifecycle", json!("eager")),
        }),
    });
}

fn skill_items(
    host: &Host,
    catalogue: &Catalogue,
    profiles: &[Profile],
    out: &mut Vec<Local>,
) -> Result<()> {
    let root = host.home.join(paths::AGENTS_SKILLS);
    let Ok(entries) = std::fs::read_dir(&root) else {
        return Ok(());
    };
    let mut dirs: Vec<_> = entries.flatten().map(|entry| entry.path()).collect();
    dirs.sort();
    for dir in dirs {
        if !dir.join("SKILL.md").is_file() {
            continue;
        }
        let name = dir
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned();
        let shipped = catalogue.skill(&name);
        let holder = shipped.and_then(|skill| {
            profiles.iter().find(|p| {
                p.skills
                    .iter()
                    .any(|key| *key == skill.key || *key == skill.name)
            })
        });
        let same = match shipped {
            Some(skill) => hash::dir(&dir)? == skill.hash,
            None => false,
        };
        if holder.is_some() && same {
            continue;
        }
        let blocked = if dir.is_symlink() {
            Some("it is a link to somewhere else".to_string())
        } else {
            private_files(host, &dir)?
        };
        out.push(Local {
            id: Kind::Skill.id(&name),
            kind: Kind::Skill,
            replaces: holder.map(|p| p.name.clone()),
            detail: host.tilde(&dir),
            blocked,
            value: json!({ "key": shipped.map(|skill| &skill.key), "same": same }),
            name,
        });
    }
    Ok(())
}

/// Only blocks the setup already owns. The rest of that file is somebody's own.
fn instruction_items(host: &Host, catalogue: &Catalogue, out: &mut Vec<Local>) -> Result<()> {
    let record = super::record::Record::read(host)?.unwrap_or_default();
    let setup = plan(host, catalogue, &Choices::from(&record))?;
    let path = host.instructions();
    let text = std::fs::read_to_string(&path).unwrap_or_default();
    for item in setup.items {
        if item.kind != Kind::Instructions
            || (item.state, item.act) != (State::Edited, Act::Keep)
            || item.toggle.is_none()
        {
            continue;
        }
        let marker = format!("<!-- ai-toolbox:{} -->", item.name);
        let Some(body) = text.split(&marker).nth(1) else {
            continue;
        };
        out.push(Local {
            id: item.id,
            kind: item.kind,
            name: item.name,
            replaces: item.from.first().cloned(),
            detail: host.tilde(&path),
            blocked: private_text(host, body),
            value: json!(body.trim()),
        });
    }
    Ok(())
}

/// Write the chosen items into the catalogue. Something a profile already has is updated
/// there; anything new goes in `profile`, which is created if there is none of that name.
pub fn save(host: &Host, catalogue: &Catalogue, ids: &[String], profile: &str) -> Result<Saved> {
    let usable = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-';
    if profile.is_empty() || !profile.chars().all(usable) {
        return Err(Error::Catalogue(format!(
            "{profile:?} is not a profile name: use lower case letters, digits and dashes"
        )));
    }
    let found = local(host, catalogue)?;
    let profiles = definition::load(catalogue)?;
    let mut files = Files::new(&catalogue.root);
    for id in ids {
        let item = found.iter().find(|item| &item.id == id).ok_or_else(|| {
            Error::Catalogue(format!("{id} is not something this machine could save"))
        })?;
        if let Some(reason) = &item.blocked {
            return Err(Error::Catalogue(format!("{id} was not saved: {reason}")));
        }
        let target = item.replaces.as_deref().unwrap_or(profile);
        if !files.has(target) {
            files.open(target, profiles.iter().any(|p| p.name == target))?;
        }
        store(host, catalogue, &profiles, item, target, &mut files)?;
    }
    files.write()
}

fn store(
    host: &Host,
    catalogue: &Catalogue,
    profiles: &[Profile],
    item: &Local,
    target: &str,
    files: &mut Files,
) -> Result<()> {
    match item.kind {
        Kind::Setting | Kind::Adapter => {
            let key = match item.kind {
                Kind::Adapter => "adapter",
                _ => "settings",
            };
            // Indexing makes each level that is not there yet.
            files.profile(target)["pi"][key][&item.name] = item.value.clone();
        }
        // It is the catalogue's own file, so there is never another version to save.
        Kind::Extension => {}
        Kind::Package => push(
            files.profile(target),
            &["pi", "packages"],
            &item.value,
            false,
        ),
        Kind::Mcp => {
            let preset = match item.value["preset"].as_str() {
                Some(preset) => preset.to_string(),
                None => {
                    let name = catalogue
                        .preset_for_server(&item.name)
                        .map_or(&item.name, |preset| &preset.name);
                    files.actions.push(Action::write(
                        catalogue.root.join(format!("mcp/presets/{name}.json")),
                        crate::merge::to_string(
                            &json!({ "mcpServers": { &item.name: item.value["definition"] } }),
                        ),
                        "preset",
                    )?);
                    name.clone()
                }
            };
            if item.replaces.is_none() {
                let name = json!(item.name);
                push(files.profile(target), &["mcp"], &json!(preset), true);
                if item.value["direct"] == true {
                    push(files.profile(target), &["pi", "direct"], &name, true);
                }
                if item.value["eager"] == true {
                    push(files.profile(target), &["pi", "eager"], &name, true);
                }
            }
        }
        Kind::Skill => {
            let key = item.value["key"].as_str().unwrap_or(&item.name);
            if item.value["same"] != true {
                files.actions.push(Action::copy_tree(
                    host.skill(&item.name),
                    catalogue.root.join("skills").join(key),
                    "skill",
                )?);
            }
            if item.replaces.is_none() {
                push(files.profile(target), &["skills"], &json!(key), true);
            }
        }
        Kind::Instructions => {
            let relative = profiles
                .iter()
                .flat_map(|p| &p.instructions)
                .find(|path| Path::new(path).file_stem() == Some(std::ffi::OsStr::new(&item.name)))
                .ok_or_else(|| Error::Catalogue(format!("no instructions named {}", item.name)))?;
            files.actions.push(Action::write(
                catalogue.root.join(relative),
                format!("{}\n", item.value.as_str().unwrap_or_default()),
                "instructions",
            )?);
        }
    }
    Ok(())
}

struct Files<'a> {
    root: &'a Path,
    profiles: Vec<(String, Value)>,
    actions: Vec<Action>,
}

impl<'a> Files<'a> {
    fn new(root: &'a Path) -> Files<'a> {
        Files {
            root,
            profiles: Vec::new(),
            actions: Vec::new(),
        }
    }

    fn path(&self, name: &str) -> std::path::PathBuf {
        self.root.join("setup").join(format!("{name}.json"))
    }

    fn has(&self, name: &str) -> bool {
        self.profiles.iter().any(|(known, _)| known == name)
    }

    fn open(&mut self, name: &str, exists: bool) -> Result<()> {
        let document = match exists {
            true => install::read_json_or_empty(&self.path(name))?,
            false => {
                let mut label = name.replace('-', " ");
                if let Some(first) = label.get_mut(..1) {
                    first.make_ascii_uppercase();
                }
                json!({ "label": label })
            }
        };
        self.profiles.push((name.to_string(), document));
        Ok(())
    }

    fn profile(&mut self, name: &str) -> &mut Value {
        let at = self
            .profiles
            .iter()
            .position(|(known, _)| known == name)
            .expect("opened before it is written to");
        &mut self.profiles[at].1
    }

    fn write(mut self) -> Result<Saved> {
        for (name, document) in &self.profiles {
            self.actions.push(Action::write(
                self.path(name),
                crate::merge::to_string(document),
                "profile",
            )?);
        }
        action::apply(&self.actions)?;
        Ok(Saved {
            files: self
                .actions
                .iter()
                .filter(|action| !action.noop)
                .filter_map(|action| action.path.strip_prefix(self.root).ok())
                .map(|path| path.to_string_lossy().into_owned())
                .collect(),
            root: self.root.to_path_buf(),
        })
    }
}

fn push(document: &mut Value, path: &[&str], value: &Value, sorted: bool) {
    let mut at = document;
    for key in path {
        at = &mut at[*key];
    }
    if !at.is_array() {
        *at = json!([]);
    }
    let list = at.as_array_mut().expect("just made one");
    if !list.contains(value) {
        list.push(value.clone());
    }
    if sorted {
        list.sort_by(|a, b| a.as_str().cmp(&b.as_str()));
    }
}

fn read(path: &Path) -> Result<Value> {
    match path.is_file() {
        true => read_json(path),
        false => Ok(json!({})),
    }
}

/// Why a value cannot go in a shared file, if it cannot.
fn private(host: &Host, key: &str, value: &Value) -> Option<String> {
    match value {
        Value::Object(map) => map
            .iter()
            .find_map(|(key, value)| private(host, key, value)),
        Value::Array(list) => {
            let flagged = list.windows(2).any(|pair| {
                let (Some(flag), Some(value)) = (pair[0].as_str(), pair[1].as_str()) else {
                    return false;
                };
                flag.starts_with('-') && is_secret_name(flag) && is_literal(value)
            });
            if flagged {
                return Some(format!("{key} holds a literal secret"));
            }
            list.iter().find_map(|value| private(host, key, value))
        }
        Value::String(text) => {
            let bearer = text
                .get(..7)
                .is_some_and(|start| start.eq_ignore_ascii_case("bearer "));
            let named = is_secret_name(key) && !text.is_empty();
            let inline = text
                .split(['?', '&', ' '])
                .filter_map(|part| part.split_once('='))
                .any(|(name, value)| is_secret_name(name) && is_literal(value));
            if inline || ((bearer || named) && is_literal(text)) {
                return Some(format!(
                    "{key} holds a literal secret. Use a ${{VARIABLE}} instead"
                ));
            }
            // Anybody's home, not only this one: configuration naming one works nowhere else.
            let elsewhere = ["/Users/", "/home/"]
                .iter()
                .find(|home| text.contains(*home));
            elsewhere
                .map(|home| format!("{key} names a folder in {home}, which is only on one machine"))
                .or_else(|| private_text(host, text))
        }
        _ => None,
    }
}

fn is_literal(text: &str) -> bool {
    let command = text.starts_with('!') && !text.starts_with("!!");
    !text.is_empty() && !command && !text.contains("${") && !text.contains("$env:")
}

fn is_secret_name(name: &str) -> bool {
    let name = name
        .trim_start_matches('-')
        .to_ascii_lowercase()
        .replace('-', "_");
    [
        "apikey",
        "token",
        "key",
        "secret",
        "password",
        "authorization",
    ]
    .contains(&name.as_str())
        || ["_key", "_token", "_secret", "_password"]
            .iter()
            .any(|end| name.ends_with(end))
}

fn private_text(host: &Host, text: &str) -> Option<String> {
    let home = host.home.to_string_lossy();
    if home.len() > 1 && text.contains(home.as_ref()) {
        return Some(format!("it names {home}, which is only on this machine"));
    }
    let token = text
        .split(|c: char| !(c.is_ascii_alphanumeric() || c == '-' || c == '_'))
        .any(looks_like_a_token);
    token.then(|| "it holds what looks like a credential".to_string())
}

/// The prefixes services put on their tokens so that they can be recognised.
fn looks_like_a_token(word: &str) -> bool {
    const PREFIXES: [&str; 9] = [
        "sk-",
        "ghp_",
        "gho_",
        "ghs_",
        "github_pat_",
        "glpat-",
        "xoxb-",
        "xoxp-",
        "AKIA",
    ];
    word.len() >= 20
        && word.chars().any(|c| c.is_ascii_digit())
        && PREFIXES.iter().any(|prefix| word.starts_with(prefix))
}

fn private_files(host: &Host, dir: &Path) -> Result<Option<String>> {
    for entry in std::fs::read_dir(dir).map_err(|e| Error::io(dir, e))? {
        let path = entry.map_err(|e| Error::io(dir, e))?.path();
        if path.is_dir() {
            if let Some(reason) = private_files(host, &path)? {
                return Ok(Some(reason));
            }
            continue;
        }
        let bytes = std::fs::read(&path).map_err(|e| Error::io(&path, e))?;
        if let Some(reason) = private_text(host, &String::from_utf8_lossy(&bytes)) {
            return Ok(Some(format!("{}: {reason}", host.tilde(&path))));
        }
    }
    Ok(None)
}
