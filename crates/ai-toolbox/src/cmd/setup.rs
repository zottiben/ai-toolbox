//! `ai-toolbox setup` - this machine, one step at a time.
//!
//! The steps only ever change [`Choices`]. Everything is planned again after each answer,
//! so what a step prints is always what would happen.

use std::collections::BTreeSet;
use std::io::{IsTerminal, Write};

use ai_toolbox_core::setup::{self, Act, Applied, Choices, Host, Item, Kind, Record};
use ai_toolbox_core::Catalogue;

use crate::cli::Setup as Action;
use crate::cmd::install::Options;
use crate::out;

pub struct Asked<'a> {
    pub profile: &'a [String],
    pub skip: &'a [String],
    pub accept: &'a [String],
    pub yes: bool,
}

const STEPS: [(&str, &[Kind]); 3] = [
    (
        "Pi settings and packages",
        &[Kind::Setting, Kind::Package, Kind::Extension],
    ),
    ("MCP servers", &[Kind::Adapter, Kind::Mcp]),
    (
        "Instructions and skills",
        &[Kind::Instructions, Kind::Skill],
    ),
];

pub fn run(
    catalogue: &Catalogue,
    action: Option<&Action>,
    asked: &Asked<'_>,
    options: Options,
) -> anyhow::Result<()> {
    let host = Host::current();
    if let Some(Action::Save { ids, to }) = action {
        return save(&host, catalogue, ids, to, options);
    }

    let mut choices = choices(&host, asked)?;
    let mut plan = setup::plan(&host, catalogue, &choices)?;
    check_ids(&plan, asked)?;
    if matches!(action, Some(Action::Status)) {
        if options.json {
            println!("{}", serde_json::to_string_pretty(&plan)?);
            return Ok(());
        }
        print_profiles(&plan);
        for (title, kinds) in STEPS {
            out::heading(title);
            print_items(&plan, kinds, false);
        }
        out::heading("What 'ai-toolbox setup' would change");
        review(&plan);
        return Ok(());
    }

    let guided = !asked.yes && !options.json && !options.dry_run;
    if guided {
        if !std::io::stdin().is_terminal() {
            anyhow::bail!(
                "not a tty - pass --yes to apply without asking, or --dry-run to see the changes."
            );
        }
        if let Some(reason) = &plan.blocked {
            anyhow::bail!("{reason}");
        }
        plan = guide(&host, catalogue, &mut choices, plan)?;
    }

    if options.json {
        let applied = match options.dry_run {
            true => None,
            false => Some(apply(&host, &plan, true)?),
        };
        println!(
            "{}",
            serde_json::to_string_pretty(&serde_json::json!({
                "setup": plan,
                "applied": applied,
            }))?
        );
        return failed(applied.as_ref());
    }

    if guided {
        out::heading(&format!("{0} of {0}  Review", STEPS.len() + 2));
    }
    review(&plan);
    if options.dry_run {
        out::info(&format!(
            "--dry-run: {} change(s) not applied.",
            plan.changes.len()
        ));
        return Ok(());
    }
    if guided
        && !plan.is_noop()
        && !crate::confirm(&format!("Make {} change(s)?", plan.changes.len()))?
    {
        out::info("Nothing changed.");
        return Ok(());
    }
    let applied = apply(&host, &plan, false)?;
    if let Some(backup) = &applied.backup {
        out::info(&format!("The originals are in {}", backup.display()));
    }
    if !plan.is_noop() {
        out::heading("Left for you");
        for line in &plan.after {
            println!("  - {line}");
        }
    }
    failed(Some(&applied))
}

fn choices(host: &Host, asked: &Asked<'_>) -> anyhow::Result<Choices> {
    let mut choices = Record::read(host)?
        .as_ref()
        .map(Choices::from)
        .unwrap_or_default();
    if !asked.profile.is_empty() {
        choices.profiles = profiles(asked.profile.iter().map(String::as_str));
    }
    choices.decline.extend(asked.skip.iter().cloned());
    for id in asked.accept {
        if !asked.skip.contains(id) {
            choices.decline.remove(id);
        }
        choices.accept.insert(id.clone());
    }
    Ok(choices)
}

fn profiles<'a>(names: impl Iterator<Item = &'a str>) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for name in names.map(str::trim).filter(|n| !n.is_empty()) {
        if name != setup::BASE && !out.iter().any(|known| known == name) {
            out.push(name.to_string());
        }
    }
    out
}

/// A mistyped id would otherwise be remembered and do nothing, without a word.
fn check_ids(plan: &setup::Setup, asked: &Asked<'_>) -> anyhow::Result<()> {
    for id in asked.skip.iter().chain(asked.accept) {
        if !plan.items.iter().any(|item| &item.id == id) {
            anyhow::bail!("no such item here: {id} (see 'ai-toolbox setup status')");
        }
    }
    Ok(())
}

fn guide(
    host: &Host,
    catalogue: &Catalogue,
    choices: &mut Choices,
    mut plan: setup::Setup,
) -> anyhow::Result<setup::Setup> {
    let steps = STEPS.len() + 2;
    out::heading(&format!("1 of {steps}  Profiles"));
    loop {
        print_profiles(&plan);
        let now = match choices.profiles.is_empty() {
            true => "the base only".to_string(),
            false => choices.profiles.join(", "),
        };
        let answer = ask(&format!(
            "Profiles for this machine, comma-separated, or 'base' (Enter for {now}): "
        ))?;
        if answer.is_empty() {
            break;
        }
        let previous = std::mem::replace(&mut choices.profiles, profiles(answer.split(',')));
        match setup::plan(host, catalogue, choices) {
            Ok(next) => {
                plan = next;
                break;
            }
            Err(error) => {
                out::warn(&error.to_string());
                choices.profiles = previous;
            }
        }
    }

    for (at, (title, kinds)) in STEPS.iter().enumerate() {
        out::heading(&format!("{} of {steps}  {title}", at + 2));
        loop {
            print_items(&plan, kinds, true);
            let answer = ask("Numbers to change, or Enter to go on: ")?;
            if answer.is_empty() {
                break;
            }
            let items = items(&plan, kinds);
            let numbers: BTreeSet<&str> = answer
                .split([',', ' '])
                .filter(|part| !part.is_empty())
                .collect();
            for number in numbers {
                let item = number
                    .parse::<usize>()
                    .ok()
                    .and_then(|n| items.get(n.checked_sub(1)?));
                match item {
                    Some(item) if item.toggle.is_some() => choices.toggle(item),
                    Some(item) => out::warn(&format!("{} cannot be changed here", item.name)),
                    None => out::warn(&format!("{number} is not one of the numbers above")),
                }
            }
            plan = setup::plan(host, catalogue, choices)?;
            println!();
        }
    }
    Ok(plan)
}

fn ask(question: &str) -> anyhow::Result<String> {
    print!("{question}");
    std::io::stdout().flush()?;
    let mut answer = String::new();
    if std::io::stdin().read_line(&mut answer)? == 0 {
        anyhow::bail!("stopped - nothing changed.");
    }
    Ok(answer.trim().to_string())
}

fn print_profiles(plan: &setup::Setup) {
    for profile in &plan.profiles {
        let mark = if profile.chosen { "[x]" } else { "[ ]" };
        println!(
            "  {mark} {:<8} {}",
            profile.name,
            out::dim(&profile.summary)
        );
    }
}

fn items<'a>(plan: &'a setup::Setup, kinds: &[Kind]) -> Vec<&'a Item> {
    plan.items
        .iter()
        .filter(|item| kinds.contains(&item.kind))
        .collect()
}

fn print_items(plan: &setup::Setup, kinds: &[Kind], numbered: bool) {
    let items = items(plan, kinds);
    if items.is_empty() {
        println!("  {}", out::none());
    }
    let width = items
        .iter()
        .map(|i| i.name.chars().count())
        .max()
        .unwrap_or(0);
    for (at, item) in items.iter().enumerate() {
        let number = match numbered {
            true => format!("{:>2}  ", at + 1),
            false => String::new(),
        };
        let status = match &item.detail {
            Some(detail) => format!("{} ({detail})", item.status),
            None => item.status.to_string(),
        };
        let painted = match item.act {
            Act::Keep => out::yellow(&status),
            Act::None => out::dim(&status),
            _ => out::green(&status),
        };
        let offer = match (&item.toggle, numbered) {
            (Some(toggle), true) => out::dim(&format!("  ({})", toggle.label)),
            _ => String::new(),
        };
        println!("  {number}{:<width$}  {painted}{offer}", item.name);
        let indent = if numbered { "      " } else { "  " };
        if let (Some(yours), Some(ours)) = (&item.yours, &item.ours) {
            println!("  {indent}{} {yours}", out::dim("yours"));
            println!("  {indent}{} {ours}", out::dim("setup"));
        }
        if let (Some(program), true) = (&item.needs, item.chosen) {
            println!(
                "  {indent}{}",
                out::yellow(&format!(
                    "{program} is not on this machine, so it cannot start"
                ))
            );
        }
    }
}

fn review(plan: &setup::Setup) {
    for change in &plan.changes {
        match change.act {
            Act::Remove => println!("  {} {}", out::red("-"), change.summary),
            Act::Update => println!("  {} {}", out::yellow("~"), change.summary),
            _ => println!("  {} {}", out::green("+"), change.summary),
        }
    }
    if plan.is_noop() {
        out::ok("This machine matches its setup.");
    }
    for warning in &plan.warnings {
        out::warn(warning);
    }
    if let Some(reason) = &plan.blocked {
        out::warn(reason);
    }
}

fn apply(host: &Host, plan: &setup::Setup, quiet: bool) -> anyhow::Result<Applied> {
    let applied = setup::apply(host, plan, |command| {
        if !quiet {
            out::info(&format!("{}...", command.line()));
        }
        let ran = setup::run(host, command);
        if !quiet {
            match ran.ok {
                true => out::ok(&ran.line),
                false => out::warn(&format!("{} failed:\n{}", ran.line, ran.output)),
            }
        }
        ran
    })?;
    if !quiet {
        for path in &applied.stale {
            out::warn(&format!(
                "{} changed while this was being prepared - left alone. Run it again.",
                path.display()
            ));
        }
        if applied.files > 0 {
            out::ok(&format!("{} file(s) written", applied.files));
        }
    }
    Ok(applied)
}

fn failed(applied: Option<&Applied>) -> anyhow::Result<()> {
    let Some(applied) = applied else {
        return Ok(());
    };
    let packages = applied.commands.iter().filter(|ran| !ran.ok).count();
    if packages > 0 || !applied.stale.is_empty() {
        anyhow::bail!("not everything went in. Run 'ai-toolbox setup' again to finish it.");
    }
    Ok(())
}

fn save(
    host: &Host,
    catalogue: &Catalogue,
    ids: &[String],
    to: &str,
    options: Options,
) -> anyhow::Result<()> {
    let found = setup::local(host, catalogue)?;
    if ids.is_empty() {
        if options.json {
            println!("{}", serde_json::to_string_pretty(&found)?);
            return Ok(());
        }
        if found.is_empty() {
            out::ok("The catalogue has everything this machine does.");
            return Ok(());
        }
        out::heading("On this machine and not in the catalogue");
        for item in &found {
            let note = match (&item.blocked, &item.replaces) {
                (Some(reason), _) => out::yellow(&format!("cannot be saved: {reason}")),
                (None, Some(profile)) => out::dim(&format!("changes {profile}  {}", item.detail)),
                (None, None) => out::dim(&item.detail),
            };
            println!("  {}  {note}", item.id);
        }
        out::info("Save some of them with: ai-toolbox setup save <id...> [--to <profile>]");
        return Ok(());
    }
    if options.dry_run {
        anyhow::bail!("run 'ai-toolbox setup save' without ids to see what could be saved.");
    }
    let saved = setup::save(host, catalogue, ids, to)?;
    if options.json {
        println!("{}", serde_json::to_string_pretty(&saved)?);
        return Ok(());
    }
    for file in &saved.files {
        out::ok(file);
    }
    let root = saved.root.display();
    out::info(&format!(
        "Everyone who can read this catalogue can read these. Check them, then commit and push:\n  git -C {root} diff\n  git -C {root} status"
    ));
    Ok(())
}
