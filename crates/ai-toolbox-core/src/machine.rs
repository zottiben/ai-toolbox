//! The once-per-machine facts, which are not properties of any repo.
//!
//! Three things live at this level: whether each harness has the always-on charter in its
//! global config, whether Pi can speak MCP at all, and whether Pi has the extension that
//! holds local models to the usual checks. All three are reported per repo in the
//! CLI's status output, which makes them easy to mistake for repo state - they are not,
//! and fixing them in one repo fixes them everywhere.

use std::path::{Path, PathBuf};

use crate::harness::{self, Harness};

/// The marker `ai-toolbox base-charter` wraps its block in, so appending twice is a
/// no-op and removing it by hand is detectable.
pub const CHARTER_MARKER: &str = "<!-- ai-toolbox:base-charter -->";

#[derive(Debug, Clone, serde::Serialize)]
pub struct Machine {
    pub home: PathBuf,
    pub pi_agent_dir: PathBuf,
    pub charters: Vec<Charter>,
    pub pi_mcp: PiMcp,
    pub pi_extension: PiExtension,
    /// Whether ai-local's own Pi extension is installed beside ours.
    pub ailocal_pi_extension: bool,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct Charter {
    pub harness: Harness,
    pub path: PathBuf,
    pub installed: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum PiMcp {
    /// The package is installed and registered - Pi can load MCP servers.
    Ready,
    /// Pi 0.99+ can use MCP without the adapter.
    Native,
    /// Pi is on the machine but the adapter is not set up. `ai-toolbox pi-init` fixes it.
    Missing,
    /// No Pi here, so the question does not arise.
    NoPi,
}

/// What is at Pi's `extensions/ai-toolbox.ts`.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "kebab-case", tag = "state")]
pub enum PiExtension {
    /// A link, as `ai-toolbox pi-init` makes, to wherever it points.
    Linked { target: PathBuf, resolves: bool },
    /// Nothing. `ai-toolbox pi-init` links it.
    Missing,
    /// A file of that name that is not a link, so somebody else's: left alone.
    Foreign,
    /// No Pi here, so the question does not arise.
    NoPi,
}

impl Machine {
    pub fn read() -> Machine {
        let home = home();
        let pi_agent_dir = pi_agent_dir(&home);
        Machine {
            charters: harness::ALL
                .iter()
                .map(|&h| {
                    let path = h.charter_path(&home, &pi_agent_dir);
                    Charter {
                        harness: h,
                        installed: has_charter(&path),
                        path,
                    }
                })
                .collect(),
            pi_mcp: pi_mcp(&home, &pi_agent_dir, native_pi_version()),
            pi_extension: pi_extension(&home, &pi_agent_dir),
            ailocal_pi_extension: std::fs::symlink_metadata(
                pi_agent_dir.join(crate::paths::AILOCAL_PI_EXTENSION),
            )
            .is_ok(),
            home,
            pi_agent_dir,
        }
    }

    pub fn charter(&self, harness: Harness) -> Option<&Charter> {
        self.charters.iter().find(|c| c.harness == harness)
    }
}

pub fn home() -> PathBuf {
    std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("/"))
}

/// Pi keeps its agent config here, overridable for anyone running more than one.
pub fn pi_agent_dir(home: &Path) -> PathBuf {
    std::env::var_os("PI_CODING_AGENT_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| home.join(".pi/agent"))
}

fn has_charter(path: &Path) -> bool {
    std::fs::read_to_string(path).is_ok_and(|text| text.contains(CHARTER_MARKER))
}

/// Both halves have to hold: the package present on disk *and* registered in Pi's
/// settings. Either alone is a half-install that fails at connect time with a message
/// that does not mention either.
fn pi_mcp(home: &Path, agent_dir: &Path, native: Option<semver::Version>) -> PiMcp {
    if native.is_none() && !home.join(".pi").is_dir() && !agent_dir.is_dir() {
        return PiMcp::NoPi;
    }
    let context = crate::mcp::Context {
        home: home.into(),
        agent_dir: agent_dir.into(),
        backend: crate::mcp::Backend::Native,
        adapter_manifest: None,
    };
    match context.detected(None) {
        Ok(context) if context.backend == crate::mcp::Backend::Adapter => PiMcp::Ready,
        Ok(_) if native.is_some_and(|v| v >= semver::Version::new(0, 99, 0)) => PiMcp::Native,
        _ => PiMcp::Missing,
    }
}

fn pi_extension(home: &Path, agent_dir: &Path) -> PiExtension {
    let link = agent_dir.join(crate::paths::PI_EXTENSION_LINK);
    match std::fs::symlink_metadata(&link) {
        Ok(meta) if meta.file_type().is_symlink() => PiExtension::Linked {
            target: std::fs::read_link(&link).unwrap_or_default(),
            resolves: link.is_file(),
        },
        Ok(_) => PiExtension::Foreign,
        Err(_) if !home.join(".pi").is_dir() && !agent_dir.is_dir() => PiExtension::NoPi,
        Err(_) => PiExtension::Missing,
    }
}

/// Inspect an installed npm package through PATH, without executing Pi or loading extensions.
pub(crate) fn native_pi_version() -> Option<semver::Version> {
    let path = std::env::var_os("PATH")?;
    std::env::split_paths(&path)
        .filter_map(|directory| directory.join("pi").canonicalize().ok())
        .find_map(|binary| pi_version(&binary))
}

/// The version of the Pi package behind `binary`. npm links the binary from inside the
/// package, so the package is a few directories up. Pi's own installer puts a launcher
/// at `<agent dir>/bin/pi` instead, which runs the release named in
/// `<agent dir>/install/current-version` and has no package above it.
pub(crate) fn pi_version(binary: &Path) -> Option<semver::Version> {
    let managed = binary.parent().and_then(Path::parent).and_then(|agent| {
        let version = std::fs::read_to_string(agent.join("install/current-version")).ok()?;
        Some(
            agent
                .join("install/releases")
                .join(version.trim())
                .join("node_modules/@earendil-works/pi-coding-agent"),
        )
    });
    binary
        .ancestors()
        .skip(1)
        .take(3)
        .map(Path::to_path_buf)
        .chain(managed)
        .find_map(|dir| {
            let text = std::fs::read_to_string(dir.join("package.json")).ok()?;
            let value = serde_json::from_str::<serde_json::Value>(&text).ok()?;
            if value["name"] != "@earendil-works/pi-coding-agent"
                && value["name"] != "@mariozechner/pi-coding-agent"
            {
                return None;
            }
            value["version"]
                .as_str()
                .and_then(|v| semver::Version::parse(v).ok())
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::paths;

    #[test]
    fn a_charter_is_found_by_its_marker_not_by_the_file_existing() {
        let home = tempfile::tempdir().unwrap();
        let path = home.path().join(".claude/CLAUDE.md");
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();

        std::fs::write(&path, "# my own rules\n").unwrap();
        assert!(
            !has_charter(&path),
            "a file without the marker is not a charter"
        );

        std::fs::write(&path, format!("# my own rules\n{CHARTER_MARKER}\nbody\n")).unwrap();
        assert!(has_charter(&path));
    }

    #[test]
    fn pi_mcp_needs_the_package_and_the_registration() {
        let home = tempfile::tempdir().unwrap();
        let agent = home.path().join(".pi/agent");
        std::fs::create_dir_all(&agent).unwrap();

        assert_eq!(pi_mcp(home.path(), &agent, None), PiMcp::Missing);

        std::fs::create_dir_all(agent.join("npm/node_modules").join(paths::PI_MCP_PACKAGE))
            .unwrap();
        assert_eq!(
            pi_mcp(home.path(), &agent, None),
            PiMcp::Missing,
            "on disk but unregistered is still a half-install"
        );

        std::fs::write(
            agent.join("settings.json"),
            format!(r#"{{"packages":["npm:{}"]}}"#, paths::PI_MCP_PACKAGE),
        )
        .unwrap();
        std::fs::write(
            agent.join("npm/node_modules/pi-mcp-adapter/package.json"),
            r#"{"name":"pi-mcp-adapter","version":"5.3.0"}"#,
        )
        .unwrap();
        assert_eq!(pi_mcp(home.path(), &agent, None), PiMcp::Ready);
    }

    #[test]
    fn the_pi_extension_is_ours_only_as_a_link() {
        let home = tempfile::tempdir().unwrap();
        let agent = home.path().join(".pi/agent");
        assert_eq!(pi_extension(home.path(), &agent), PiExtension::NoPi);

        std::fs::create_dir_all(agent.join("extensions")).unwrap();
        assert_eq!(pi_extension(home.path(), &agent), PiExtension::Missing);

        let link = agent.join(paths::PI_EXTENSION_LINK);
        let source = home.path().join("clone").join(paths::PI_EXTENSION);
        std::os::unix::fs::symlink(&source, &link).unwrap();
        assert_eq!(
            pi_extension(home.path(), &agent),
            PiExtension::Linked {
                target: source.clone(),
                resolves: false
            }
        );
        std::fs::create_dir_all(source.parent().unwrap()).unwrap();
        std::fs::write(&source, "// the extension\n").unwrap();
        assert_eq!(
            pi_extension(home.path(), &agent),
            PiExtension::Linked {
                target: source,
                resolves: true
            }
        );

        std::fs::remove_file(&link).unwrap();
        std::fs::write(&link, "// someone's own\n").unwrap();
        assert_eq!(pi_extension(home.path(), &agent), PiExtension::Foreign);
    }

    fn package(dir: &Path, version: &str) {
        std::fs::create_dir_all(dir).unwrap();
        std::fs::write(
            dir.join("package.json"),
            format!(r#"{{"name":"@earendil-works/pi-coding-agent","version":"{version}"}}"#),
        )
        .unwrap();
    }

    #[test]
    fn pi_is_found_where_npm_installs_it() {
        let root = tempfile::tempdir().unwrap();
        let dir = root
            .path()
            .join("lib/node_modules/@earendil-works/pi-coding-agent");
        package(&dir, "1.6.1");
        std::fs::create_dir_all(dir.join("dist")).unwrap();
        std::fs::write(dir.join("dist/cli.js"), "").unwrap();
        assert_eq!(
            pi_version(&dir.join("dist/cli.js")),
            Some(semver::Version::new(1, 6, 1))
        );
    }

    #[test]
    fn pi_is_found_where_its_own_installer_puts_it() {
        let agent = tempfile::tempdir().unwrap();
        let launcher = agent.path().join("bin/pi");
        std::fs::create_dir_all(launcher.parent().unwrap()).unwrap();
        std::fs::write(&launcher, "#!/bin/sh\n").unwrap();
        assert_eq!(pi_version(&launcher), None);

        std::fs::create_dir_all(agent.path().join("install")).unwrap();
        std::fs::write(agent.path().join("install/current-version"), "1.7.0\n").unwrap();
        package(
            &agent
                .path()
                .join("install/releases/1.6.1/node_modules/@earendil-works/pi-coding-agent"),
            "1.6.1",
        );
        package(
            &agent
                .path()
                .join("install/releases/1.7.0/node_modules/@earendil-works/pi-coding-agent"),
            "1.7.0",
        );
        assert_eq!(pi_version(&launcher), Some(semver::Version::new(1, 7, 0)));
    }

    #[test]
    fn no_pi_on_the_machine_is_not_a_missing_install() {
        let home = tempfile::tempdir().unwrap();
        assert_eq!(
            pi_mcp(home.path(), &home.path().join(".pi/agent"), None),
            PiMcp::NoPi
        );
    }
}
