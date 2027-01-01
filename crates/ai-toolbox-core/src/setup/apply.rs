use std::path::{Path, PathBuf};

use super::host::Host;
use super::plan::{Command, Setup};
use crate::action;
use crate::error::{Error, Result};

/// How a command went.
#[derive(Debug, Clone, serde::Serialize)]
pub struct Ran {
    pub line: String,
    pub ok: bool,
    pub output: String,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct Applied {
    pub files: usize,
    /// Files that changed after the preview. Nothing was written to these.
    pub stale: Vec<PathBuf>,
    pub commands: Vec<Ran>,
    /// Where the originals are, when anything was replaced.
    pub backup: Option<PathBuf>,
}

/// Make the changes in `setup`. `run` performs each package command, which is the part
/// that differs between a terminal, a window and a test.
pub fn apply(host: &Host, setup: &Setup, mut run: impl FnMut(&Command) -> Ran) -> Result<Applied> {
    if let Some(reason) = &setup.blocked {
        return Err(Error::Catalogue(reason.clone()));
    }
    let backup = back_up(host, setup)?;
    let outcome = action::apply(&setup.actions)?;
    let commands: Vec<Ran> = setup.commands.iter().map(&mut run).collect();
    setup
        .record(
            |path| !outcome.stale.iter().any(|stale| stale == path),
            |at| commands[at].ok,
        )
        .write(host)?;
    Ok(Applied {
        files: outcome.applied,
        stale: outcome.stale,
        commands,
        backup,
    })
}

/// Run a package command and capture what it says.
pub fn run(host: &Host, command: &Command) -> Ran {
    let mut process = std::process::Command::new(&command.program);
    process
        .args(&command.args)
        .stdin(std::process::Stdio::null())
        // A private repository would otherwise wait for a password nobody can type.
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("PI_CODING_AGENT_DIR", &host.agent_dir);
    if let Ok(path) = std::env::join_paths(&host.path) {
        process.env("PATH", path);
    }
    let (ok, mut output) = match process.output() {
        Ok(out) => {
            let text = [out.stdout, out.stderr].concat();
            (
                out.status.success(),
                String::from_utf8_lossy(&text).trim().to_string(),
            )
        }
        Err(error) => (false, error.to_string()),
    };
    if !ok && command.args.iter().any(|arg| arg.starts_with("git:")) {
        output.push_str(
            "\nIf the repository is private, sign in first: gh auth login && gh auth setup-git",
        );
    }
    Ran {
        line: command.line(),
        ok,
        output,
    }
}

/// Copy everything about to be replaced or removed, at its path under the home directory.
fn back_up(host: &Host, setup: &Setup) -> Result<Option<PathBuf>> {
    let settings = host.settings();
    let mut originals: Vec<&Path> = setup
        .actions
        .iter()
        .filter(|action| !action.noop)
        .map(|action| action.path.as_path())
        .collect();
    // Pi rewrites its settings when it installs or removes a package.
    if !setup.commands.is_empty() && !originals.contains(&settings.as_path()) {
        originals.push(&settings);
    }
    originals.retain(|path| path.exists());
    if originals.is_empty() {
        return Ok(None);
    }

    let backups = host.state("backups");
    std::fs::create_dir_all(&backups).map_err(|e| Error::io(&backups, e))?;
    // A settings file can hold credentials, so the copy is as private as a temp dir is.
    let root = tempfile::Builder::new()
        .prefix(&format!("setup-{}-", stamp()))
        .tempdir_in(&backups)
        .map_err(|e| Error::io(&backups, e))?
        .keep();
    for path in originals {
        let inside = path
            .strip_prefix(&host.home)
            .or_else(|_| path.strip_prefix("/"))
            .unwrap_or(path);
        let target = root.join(inside);
        if path.is_dir() {
            action::copy_tree(path, &target)?;
            continue;
        }
        if let Some(parent) = target.parent() {
            std::fs::create_dir_all(parent).map_err(|e| Error::io(parent, e))?;
        }
        std::fs::copy(path, &target).map_err(|e| Error::io(path, e))?;
    }
    Ok(Some(root))
}

fn stamp() -> String {
    crate::registry::now()
        .chars()
        .filter(char::is_ascii_digit)
        .take(14)
        .collect()
}
