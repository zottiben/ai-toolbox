//! The command surface.
//!
//! Every command keeps the name, the arguments and the meaning it has in
//! `bin/ai-toolbox`, because the bash becomes a shim over this binary and anything that
//! shells out to `ai-toolbox <cmd>` - the skills included - must not notice the change.
//! `--json` is the one addition, and it is what the board reads.

use std::path::PathBuf;

use clap::{Parser, Subcommand};

use ai_toolbox_core::{harness, Harness};

#[derive(Debug, Parser)]
#[command(
    name = "ai-toolbox",
    version,
    about = "Set up the ai-toolbox hooks, MCP servers and skills in a repo."
)]
pub struct Cli {
    /// The repo to act on. Defaults to the working directory.
    #[arg(long, global = true, value_name = "PATH")]
    pub repo: Option<PathBuf>,

    /// claude|codex|pi|both|all, or a comma-separated list. Defaults to the harnesses
    /// this machine and repo already use.
    #[arg(long, global = true, value_name = "NAME")]
    pub harness: Option<String>,

    /// Show what would change and write nothing.
    #[arg(long, global = true)]
    pub dry_run: bool,

    /// Machine-readable output. The board reads this; so can you.
    #[arg(long, global = true)]
    pub json: bool,

    #[command(subcommand)]
    pub command: Command,
}

#[derive(Debug, Subcommand)]
pub enum Command {
    /// What this repo has installed, per harness.
    #[command(alias = "st")]
    Status,
    /// Everything the catalogue offers.
    #[command(alias = "ls")]
    List,
    /// What to install here, based on the stack.
    #[command(alias = "reco")]
    Recommend,
    /// Whether every worktree of this repo is configured the same way.
    Worktrees {
        /// Bring the ones that are behind into step with the main worktree.
        #[arg(long)]
        sync: bool,
    },
    /// What is broken here, and optionally put it right.
    Doctor {
        /// Repair what can be repaired. Anything that might be your own work is left.
        #[arg(long)]
        fix: bool,
    },

    /// Install hook scripts and wire them up. All of them when none is named.
    Hooks { names: Vec<String> },
    /// Add MCP presets to .mcp.json and each harness's config.
    Mcp {
        #[arg(required = true)]
        names: Vec<String>,
    },
    /// Inspect effective Pi MCP exposure offline; never connects servers.
    McpReport {
        #[arg(long, value_parser = ["adapter", "native"])]
        backend: Option<String>,
    },
    /// Preview, apply or roll back MCP exposure changes across explicit scopes.
    #[command(alias = "mcp-optimize")]
    McpOptimise {
        #[command(subcommand)]
        action: McpOptimise,
    },
    /// Install skills into .agents/skills.
    #[command(alias = "skills")]
    Skill {
        #[arg(required = true)]
        names: Vec<String>,
        /// Install into the home directory instead of the repo.
        #[arg(long)]
        user: bool,
        /// Copy into .claude/skills instead of linking it, for a filesystem without
        /// symlinks.
        #[arg(long)]
        no_symlink: bool,
    },
    /// Fold a per-harness repo onto the canonical .agents/ layout.
    Migrate,

    /// Print stack rule snippets to paste into AGENTS.md. Writes nothing.
    #[command(alias = "rule")]
    Rules {
        #[arg(required = true)]
        names: Vec<String>,
    },

    /// Detect the stack and install what it calls for.
    Bootstrap {
        /// Install without asking.
        #[arg(long, short = 'y')]
        yes: bool,
    },
    /// Scaffold AGENTS.md and CLAUDE.md, then bootstrap.
    Init {
        #[arg(long, short = 'y')]
        yes: bool,
    },

    /// Append the always-on charter to each harness's global config. Once per machine.
    BaseCharter {
        /// Write to this file instead of the harnesses' own.
        path: Option<PathBuf>,
    },
    /// Drop the .env launcher some presets shell out to.
    WithDotenv,
    /// Set Pi up once per machine: MCP (the adapter for older Pi), and the extension that
    /// holds local models to the usual checks.
    PiInit,

    /// Set up Pi on this machine: settings, packages, MCP servers, instructions, skills.
    Setup {
        #[command(subcommand)]
        action: Option<Setup>,
        /// Profiles to use beside the base, comma-separated. 'base' for none. Remembered.
        #[arg(long, value_name = "NAME", value_delimiter = ',')]
        profile: Vec<String>,
        /// Leave an item out on this machine, by id. Remembered.
        #[arg(long, value_name = "ID")]
        skip: Vec<String>,
        /// Make a change that is otherwise left to you, by id: replace your edit, bring
        /// back what you removed, or remove what the setup did not install.
        #[arg(long, value_name = "ID")]
        accept: Vec<String>,
        /// Apply without asking.
        #[arg(long, short = 'y')]
        yes: bool,
    },

    /// Update ai-toolbox itself to the latest stable release.
    Update {
        /// Check for a release without downloading or installing it.
        #[arg(long)]
        check: bool,
    },

    /// Open the board: every repo on this machine, in one window.
    Ui {
        /// 0 asks the OS for a free port, so two boards never fight over a number.
        #[arg(long, default_value_t = 0)]
        port: u16,
        /// Print the URL without opening a browser.
        #[arg(long)]
        no_open: bool,
    },

    /// The repos on this machine and how each one is doing.
    Projects {
        #[command(subcommand)]
        action: Option<Projects>,
    },
}

#[derive(Debug, Subcommand)]
pub enum Setup {
    /// Every item, whether it is in place, and what would change. Writes nothing.
    Status,
    /// Put something from this machine into the catalogue, for your other machines.
    /// Lists what it could save when no id is given.
    Save {
        ids: Vec<String>,
        /// The profile anything new goes in. Created if there is none of that name.
        #[arg(long, default_value = "base", value_name = "NAME")]
        to: String,
    },
}

#[derive(Debug, Subcommand)]
pub enum McpOptimise {
    /// Retain an exact preview; writes only private toolbox preview/backup state.
    Preview {
        #[arg(long, default_value = "project", value_parser = ["project", "worktrees", "all", "machine"])]
        scope: String,
        #[arg(long, value_delimiter = ',')]
        keep_direct: Vec<String>,
        /// Keep one validated cached tool direct, as SERVER:TOOL (repeatable).
        #[arg(long)]
        keep_tool: Vec<String>,
    },
    /// Apply precisely this retained preview, rejecting stale inputs.
    Apply { id: String },
    /// Restore originals only if no later edits would be overwritten.
    Rollback { id: String },
}

#[derive(Debug, Subcommand)]
pub enum Projects {
    /// Look for repos under the scan roots and remember what is found.
    Scan {
        /// Where to look. Remembered, so later scans need no flags. Defaults to ~/src.
        #[arg(long, value_name = "PATH")]
        root: Vec<PathBuf>,
    },
    /// Drop a repo from the list. Does not touch its files.
    Forget { path: Option<PathBuf> },
    /// Drop every repo whose directory is gone.
    Prune,
}

impl Cli {
    pub fn repo(&self) -> anyhow::Result<PathBuf> {
        let repo = match &self.repo {
            Some(path) => path.clone(),
            None => std::env::current_dir()?,
        };
        if !repo.is_dir() {
            anyhow::bail!("target repo not found: {}", repo.display());
        }
        Ok(repo.canonicalize()?)
    }

    /// The harnesses to write for: what `--harness` says, or the ones already in use.
    pub fn harnesses(&self, repo: &std::path::Path) -> anyhow::Result<Vec<Harness>> {
        match &self.harness {
            Some(spec) => harness::select(spec).map_err(|e| anyhow::anyhow!(e)),
            None => Ok(harness::detect(repo, &ai_toolbox_core::machine::home())),
        }
    }
}
