use std::path::{Path, PathBuf};

use crate::machine;

/// The machine being set up. Passed in rather than read from the environment where it is
/// used, so a test can set up a machine that is not this one.
#[derive(Debug, Clone)]
pub struct Host {
    pub home: PathBuf,
    pub agent_dir: PathBuf,
    /// Where programs are looked for, in order.
    pub path: Vec<PathBuf>,
}

impl Host {
    pub fn current() -> Host {
        let home = machine::home();
        let agent_dir = machine::pi_agent_dir(&home);
        Host::at(home, agent_dir)
    }

    /// This machine's programs, with somebody else's home.
    pub fn at(home: PathBuf, agent_dir: PathBuf) -> Host {
        let mut path: Vec<PathBuf> = std::env::var_os("PATH")
            .map(|path| std::env::split_paths(&path).collect())
            .unwrap_or_default();
        // An app opened from Finder gets the system's PATH and not the shell's, which has
        // none of the places these programs are installed.
        for usual in [
            agent_dir.join("bin"),
            home.join(".local/bin"),
            home.join(".cargo/bin"),
            PathBuf::from("/opt/homebrew/bin"),
            PathBuf::from("/usr/local/bin"),
        ] {
            if !path.contains(&usual) {
                path.push(usual);
            }
        }
        Host {
            home,
            agent_dir,
            path,
        }
    }

    pub fn which(&self, program: &str) -> Option<PathBuf> {
        if program.contains('/') {
            let path = PathBuf::from(program);
            return path.is_file().then_some(path);
        }
        self.path
            .iter()
            .map(|dir| dir.join(program))
            .find(|candidate| candidate.is_file())
    }

    pub(super) fn state(&self, name: &str) -> PathBuf {
        self.home.join(".ai-toolbox").join(name)
    }

    pub(super) fn settings(&self) -> PathBuf {
        self.agent_dir.join("settings.json")
    }

    /// Pi's global instructions. Resolved, because pointing it at a shared file is a
    /// normal thing to do and the file behind the link is the one to edit.
    pub(super) fn instructions(&self) -> PathBuf {
        let path = self.agent_dir.join("AGENTS.md");
        path.canonicalize().unwrap_or(path)
    }

    pub(super) fn skill(&self, name: &str) -> PathBuf {
        self.home.join(crate::paths::AGENTS_SKILLS).join(name)
    }

    pub(super) fn tilde(&self, path: &Path) -> String {
        crate::install::display_home(path, &self.home)
    }
}
