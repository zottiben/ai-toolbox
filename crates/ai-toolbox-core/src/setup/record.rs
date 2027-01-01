use std::collections::{BTreeMap, BTreeSet};

use serde_json::Value;

use super::host::Host;
use crate::error::{Error, Result};

const FILE: &str = "setup.json";
const VERSION: u32 = 1;

/// What this machine chose, and what was installed on it.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Record {
    pub(super) version: u32,
    /// Profiles beside the base.
    pub profiles: Vec<String>,
    /// Items in those profiles that this machine does not want.
    pub declined: BTreeSet<String>,
    /// Item id to what was installed: a hash, or for a setting the values themselves,
    /// because settings merge value by value.
    pub(super) installed: BTreeMap<String, Value>,
}

impl Default for Record {
    fn default() -> Record {
        Record {
            version: VERSION,
            profiles: Vec::new(),
            declined: BTreeSet::new(),
            installed: BTreeMap::new(),
        }
    }
}

impl Record {
    /// `None` on a machine that has never been set up.
    pub fn read(host: &Host) -> Result<Option<Record>> {
        let path = host.state(FILE);
        if !path.is_file() {
            return Ok(None);
        }
        let record: Record = serde_json::from_value(crate::catalogue::read_json(&path)?)
            .map_err(|e| Error::json(&path, e))?;
        // Guessing at a newer file's meaning could remove things it says to keep.
        if record.version > VERSION {
            return Err(Error::Catalogue(format!(
                "{} was written by a newer ai-toolbox. Run 'ai-toolbox update'.",
                path.display()
            )));
        }
        Ok(Some(record))
    }

    pub(super) fn write(&self, host: &Host) -> Result<()> {
        use std::io::Write;
        let path = host.state(FILE);
        let dir = host.state("");
        std::fs::create_dir_all(&dir).map_err(|e| Error::io(&dir, e))?;
        let text = serde_json::to_string_pretty(self).map_err(|e| Error::json(&path, e))?;
        let mut file = tempfile::NamedTempFile::new_in(&dir).map_err(|e| Error::io(&dir, e))?;
        writeln!(file, "{text}").map_err(|e| Error::io(&path, e))?;
        file.persist(&path).map_err(|e| Error::io(&path, e.error))?;
        Ok(())
    }
}
