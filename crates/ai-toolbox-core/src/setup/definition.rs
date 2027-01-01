use std::collections::BTreeSet;
use std::path::Path;

use serde_json::{Map, Value};

use crate::catalogue::{read_json, Catalogue};
use crate::error::{Error, Result};

/// The profile every machine has.
pub const BASE: &str = "base";

/// One `setup/<name>.json`.
#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Profile {
    /// The file's name, so it is never written inside it.
    #[serde(skip_deserializing)]
    pub name: String,
    pub label: String,
    pub summary: String,
    /// Markdown files, relative to the catalogue, each kept as a marked block in the
    /// global instructions.
    pub instructions: Vec<String>,
    pub skills: Vec<String>,
    /// Presets from `mcp/presets/`.
    pub mcp: Vec<String>,
    pub pi: Pi,
    /// What a person still has to do by hand, such as signing in.
    pub after: Vec<String>,
}

#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Pi {
    pub packages: Vec<String>,
    /// Servers whose tools sit in the prompt from the first turn.
    pub direct: Vec<String>,
    /// Servers that start with every session, rather than when first used.
    pub eager: Vec<String>,
    /// Link the extension that holds local models to a project's own checks.
    pub local_model_checks: bool,
    /// Keys for Pi's `settings.json`.
    pub settings: Map<String, Value>,
    /// Top-level keys for pi-mcp-adapter's `mcp-adapter.json`.
    pub adapter: Map<String, Value>,
}

/// Every profile the catalogue defines, the base first.
pub fn load(catalogue: &Catalogue) -> Result<Vec<Profile>> {
    let dir = catalogue.root.join("setup");
    let mut profiles = Vec::new();
    for path in crate::catalogue::files_with_extension(&dir, "json")? {
        let value = read_json(&path)?;
        let mut profile: Profile =
            serde_json::from_value(value).map_err(|e| Error::json(&path, e))?;
        profile.name = path
            .file_stem()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned();
        check(&profile, catalogue, &path)?;
        profiles.push(profile);
    }
    profiles.sort_by_key(|p| (p.name != BASE, p.name.clone()));
    if profiles.first().is_none_or(|p| p.name != BASE) {
        return Err(Error::Catalogue(format!(
            "no {} - this catalogue has no machine setup. Run 'ai-toolbox update'.",
            dir.join("base.json").display()
        )));
    }
    Ok(profiles)
}

/// A name that resolves to nothing would otherwise surface halfway through a plan, on the
/// machine being set up rather than on the one where the mistake was made.
fn check(profile: &Profile, catalogue: &Catalogue, path: &Path) -> Result<()> {
    let bad = |what: String| Error::Catalogue(format!("{}: {what}", path.display()));
    for key in &profile.skills {
        if catalogue.skill(key).is_none() {
            return Err(bad(format!("no such skill: {key}")));
        }
    }
    for relative in &profile.instructions {
        if !catalogue.root.join(relative).is_file() {
            return Err(bad(format!("no such file: {relative}")));
        }
    }
    let mut servers = BTreeSet::new();
    for name in &profile.mcp {
        let preset = catalogue
            .preset(name)
            .ok_or_else(|| bad(format!("no such MCP preset: {name}")))?;
        for (server, definition) in &preset.servers {
            // These launchers read the `.env` of the repo they are in. A user-level
            // server has no repo, so it would fail at connect time without saying why.
            if definition.to_string().contains(crate::paths::AGENTS_MCP) {
                return Err(bad(format!(
                    "{name} needs a repo's .env, so it cannot be set up for a whole machine"
                )));
            }
            servers.insert(server.as_str());
        }
    }
    for server in profile.pi.direct.iter().chain(&profile.pi.eager) {
        if !servers.contains(server.as_str()) {
            return Err(bad(format!(
                "{server} is not one of this profile's servers"
            )));
        }
    }
    if profile.pi.local_model_checks && !catalogue.root.join(crate::paths::PI_EXTENSION).is_file() {
        return Err(bad(format!("no such file: {}", crate::paths::PI_EXTENSION)));
    }
    if profile.pi.settings.contains_key("packages") {
        return Err(bad("packages go in pi.packages, not pi.settings".into()));
    }
    if profile.pi.adapter.contains_key("mcpServers") {
        return Err(bad("servers go in mcp, not pi.adapter".into()));
    }
    Ok(())
}
