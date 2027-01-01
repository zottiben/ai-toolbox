//! A machine with a stand-in `pi`, set up from a catalogue small enough to change.
//!
//! The shipped catalogue is checked too, but by what must hold for any version of it:
//! these would otherwise fail each time somebody changes their theme.

use std::path::{Path, PathBuf};

use serde_json::{json, Value};

use super::merge::merge;
use super::plan::{package_name, package_source};
use super::*;
use crate::testing::{self, Fixture};
use crate::Catalogue;

struct Machine {
    home: Fixture,
    clone: Fixture,
}

impl Machine {
    fn new() -> Machine {
        let home = Fixture::bare();
        home.write("bin/pi", "#!/bin/sh\n");
        home.write("bin/npx", "#!/bin/sh\n");
        home.write("bin/ours", "#!/bin/sh\n");
        let clone = Fixture::bare();
        for dir in ["hooks", "skills", "mcp/presets"] {
            std::fs::create_dir_all(clone.path().join(dir)).unwrap();
        }
        for (name, server) in [
            ("ours", json!({"command": "ours", "args": ["serve"]})),
            (
                "context7",
                json!({"command": "npx", "args": ["-y", "context7"]}),
            ),
            ("herd", json!({"command": "herd", "args": ["mcp"]})),
            (
                "clickup",
                json!({"type": "http", "url": "https://clickup.test/mcp"}),
            ),
        ] {
            clone.write_json(
                &format!("mcp/presets/{name}.json"),
                json!({"mcpServers": { name: server }}),
            );
        }
        clone.write("starters/charter.md", "# Charter\n\nBe careful.\n");
        clone.write("pi/ai-toolbox.ts", "export default () => {};\n");
        clone.write_skill("skills/review", "first");
        clone.write_json(
            "setup/base.json",
            json!({
                "label": "Base",
                "instructions": ["starters/charter.md"],
                "skills": ["review"],
                "mcp": ["ours", "context7"],
                "pi": {
                    "packages": ["npm:pi-mcp-adapter", "npm:pi-statusline"],
                    "eager": ["ours"],
                    "local_model_checks": true,
                    "settings": {
                        "theme": "dark",
                        "compaction": {"models": {"one": 1, "two": 2}}
                    },
                    "adapter": {"imports": ["claude-code"]}
                }
            }),
        );
        clone.write_json(
            "setup/work.json",
            json!({"label": "Work", "mcp": ["clickup", "herd"], "pi": {"direct": ["herd"]}}),
        );
        Machine { home, clone }
    }

    fn host(&self) -> Host {
        Host {
            home: self.home.path().to_path_buf(),
            agent_dir: self.home.path().join(".pi/agent"),
            path: vec![self.home.path().join("bin")],
        }
    }

    fn plan(&self, choices: &Choices) -> Setup {
        plan(
            &self.host(),
            &Catalogue::load(self.clone.path()).unwrap(),
            choices,
        )
        .unwrap()
    }

    fn apply(&self, choices: &Choices) -> Applied {
        apply(&self.host(), &self.plan(choices), |c| self.pi(c)).unwrap()
    }

    /// What this machine would do with what it chose last time.
    fn again(&self) -> Setup {
        self.plan(&self.remembered())
    }

    fn remembered(&self) -> Choices {
        Choices::from(&Record::read(&self.host()).unwrap().unwrap())
    }

    /// Pi keeps its package list in settings.json, so the stand-in does too.
    fn pi(&self, command: &Command) -> Ran {
        let mut settings = self.json(".pi/agent/settings.json");
        let mut packages = settings["packages"].as_array().cloned().unwrap_or_default();
        let source = json!(command.args[1]);
        match command.args[0].as_str() {
            "install" => packages.push(source),
            "remove" => packages.retain(|p| package_source(p) != source.as_str()),
            other => panic!("pi {other}"),
        }
        settings["packages"] = json!(packages);
        self.home.write_json(".pi/agent/settings.json", settings);
        Ran {
            line: command.line(),
            ok: true,
            output: String::new(),
        }
    }

    fn json(&self, relative: &str) -> Value {
        std::fs::read_to_string(self.home.path().join(relative))
            .map(|text| serde_json::from_str(&text).unwrap())
            .unwrap_or_else(|_| json!({}))
    }

    fn servers(&self) -> Vec<String> {
        let servers = self.json(".pi/agent/mcp-adapter.json")["mcpServers"].clone();
        servers
            .as_object()
            .map(|s| s.keys().cloned().collect())
            .unwrap_or_default()
    }

    fn text(&self, relative: &str) -> String {
        std::fs::read_to_string(self.home.path().join(relative)).unwrap()
    }
}

fn base() -> Choices {
    Choices::default()
}

fn work() -> Choices {
    Choices {
        profiles: vec!["work".into()],
        ..Choices::default()
    }
}

fn accept(choices: Choices, id: &str) -> Choices {
    Choices {
        accept: [id.to_string()].into(),
        ..choices
    }
}

fn item<'a>(setup: &'a Setup, id: &str) -> &'a Item {
    setup
        .items
        .iter()
        .find(|item| item.id == id)
        .unwrap_or_else(|| panic!("no {id} in {:#?}", setup.items))
}

fn summaries(setup: &Setup) -> Vec<&str> {
    setup.changes.iter().map(|c| c.summary.as_str()).collect()
}

const ADAPTER: &str = ".pi/agent/mcp-adapter.json";
const NATIVE: &str = ".pi/agent/mcp.json";
const SETTINGS: &str = ".pi/agent/settings.json";
const AGENTS: &str = ".pi/agent/AGENTS.md";

#[test]
fn a_new_machine_gets_the_base_and_none_of_the_work_servers() {
    let machine = Machine::new();
    let setup = machine.plan(&base());
    assert!(setup.first_run);
    assert!(
        !setup.items.iter().any(|i| i.id == "mcp:clickup"),
        "a profile this machine does not use is not part of its plan"
    );
    assert!(!machine.home.path().join(".pi").exists(), "planning wrote");

    let applied = machine.apply(&base());
    assert!(applied.commands.iter().all(|c| c.ok));
    assert_eq!(machine.servers(), ["ours", "context7"]);
    assert_eq!(machine.json(SETTINGS)["theme"], "dark");
    assert_eq!(
        machine.json(SETTINGS)["packages"],
        json!(["npm:pi-mcp-adapter", "npm:pi-statusline"])
    );
    assert_eq!(machine.json(ADAPTER)["imports"], json!(["claude-code"]));
    assert!(machine.text(AGENTS).contains("Be careful."));
    assert!(machine
        .text(".agents/skills/review/SKILL.md")
        .contains("first"));

    let again = machine.again();
    assert!(!again.first_run);
    assert!(again.is_noop(), "{:?}", summaries(&again));
}

#[test]
fn leaving_a_profile_takes_its_servers_away_and_nothing_else() {
    let machine = Machine::new();
    machine.apply(&work());
    assert_eq!(machine.servers(), ["ours", "context7", "clickup", "herd"]);

    let setup = machine.plan(&base());
    assert_eq!(
        summaries(&setup),
        [
            "remove MCP server clickup from ~/.pi/agent/mcp-adapter.json",
            "remove MCP server herd from ~/.pi/agent/mcp-adapter.json",
        ]
    );
    machine.apply(&base());
    assert_eq!(machine.servers(), ["ours", "context7"]);
    assert!(machine.again().is_noop());
}

/// How pi-setup left this machine: work servers in both of Pi's files and no record of
/// where they came from.
#[test]
fn a_server_somebody_else_installed_is_removed_only_when_asked() {
    let machine = Machine::new();
    let herd = json!({"mcpServers": {"herd": {"command": "herd", "args": ["mcp"]}}});
    machine.home.write_json(NATIVE, herd.clone());
    machine.home.write_json(ADAPTER, herd);

    machine.apply(&base());
    let setup = machine.again();
    let found = item(&setup, "mcp:herd");
    assert_eq!((found.state, found.act), (State::Leftover, Act::Keep));
    assert!(machine.servers().contains(&"herd".to_string()));

    let asked = accept(base(), "mcp:herd");
    assert_eq!(
        summaries(&machine.plan(&asked)),
        ["remove MCP server herd from ~/.pi/agent/mcp-adapter.json and ~/.pi/agent/mcp.json"]
    );
    machine.apply(&asked);
    assert!(!machine.servers().contains(&"herd".to_string()));
    assert_eq!(machine.json(NATIVE)["mcpServers"], json!({}));
    assert!(!machine.again().items.iter().any(|i| i.id == "mcp:herd"));
}

#[test]
fn removing_one_definition_never_uncovers_another() {
    let machine = Machine::new();
    machine.home.write_json(
        NATIVE,
        json!({"mcpServers": {"herd": {"command": "herd", "args": ["mcp", "--mine"]}}}),
    );
    machine.apply(&work());
    machine.apply(&accept(work(), "mcp:herd"));
    let setup = machine.plan(&base());
    let found = item(&setup, "mcp:herd");
    assert_eq!(found.act, Act::Keep);
    assert!(found.detail.as_ref().unwrap().contains("mcp.json"));
}

#[test]
fn what_was_removed_by_hand_stays_removed_until_asked_for() {
    let machine = Machine::new();
    machine.apply(&base());
    let mut adapter = machine.json(ADAPTER);
    adapter["mcpServers"]
        .as_object_mut()
        .unwrap()
        .shift_remove("context7");
    adapter["imports"] = json!([]);
    machine.home.write_json(ADAPTER, adapter);
    machine.home.remove(".agents/skills/review");
    machine.home.write(AGENTS, "");
    let mut settings = machine.json(SETTINGS);
    settings["packages"] = json!(["npm:pi-mcp-adapter"]);
    settings.as_object_mut().unwrap().shift_remove("theme");
    machine.home.write_json(SETTINGS, settings);

    let gone = [
        "mcp:context7",
        "adapter:imports",
        "skill:review",
        "instructions:charter",
        "package:npm:pi-statusline",
        "setting:theme",
    ];
    // Twice, because forgetting on the second run would bring them back on the third.
    for _ in 0..2 {
        let setup = machine.again();
        for id in gone {
            let found = item(&setup, id);
            assert_eq!(
                (found.state, found.act),
                (State::Removed, Act::Keep),
                "{id}"
            );
        }
        assert!(setup.is_noop(), "{:?}", summaries(&setup));
        machine.apply(&machine.remembered());
    }

    let all = Choices {
        accept: gone.iter().map(|id| id.to_string()).collect(),
        ..base()
    };
    machine.apply(&all);
    assert!(machine.servers().contains(&"context7".to_string()));
    assert_eq!(machine.json(SETTINGS)["theme"], "dark");
    assert!(machine.again().is_noop());
}

#[test]
fn a_later_catalogue_updates_what_is_untouched_and_leaves_what_was_edited() {
    let machine = Machine::new();
    machine.clone.write_skill("skills/other", "first");
    let mut setup = json_at(&machine.clone, "setup/base.json");
    setup["skills"] = json!(["review", "other"]);
    machine.clone.write_json("setup/base.json", setup.clone());
    machine.apply(&base());

    machine
        .home
        .append(".agents/skills/other/SKILL.md", "mine\n");
    let mut adapter = machine.json(ADAPTER);
    adapter["mcpServers"]["context7"]["args"] = json!(["-y", "context7", "--mine"]);
    adapter["mcpServers"]["ours"]["directTools"] = json!(["one"]);
    machine.home.write_json(ADAPTER, adapter);

    machine.clone.write_skill("skills/review", "second");
    machine.clone.write_skill("skills/other", "second");
    machine
        .clone
        .write("starters/charter.md", "# Charter\n\nBe more careful.\n");
    for (name, args) in [
        ("ours", json!(["serve", "--new"])),
        ("context7", json!(["new"])),
    ] {
        let command = if name == "ours" { "ours" } else { "npx" };
        machine.clone.write_json(
            &format!("mcp/presets/{name}.json"),
            json!({"mcpServers": { name: {"command": command, "args": args}}}),
        );
    }
    setup["pi"]["settings"]["theme"] = json!("light");
    machine.clone.write_json("setup/base.json", setup);

    let setup = machine.again();
    for (id, state, act) in [
        ("skill:review", State::Outdated, Act::Update),
        ("skill:other", State::Edited, Act::Keep),
        ("instructions:charter", State::Outdated, Act::Update),
        ("mcp:ours", State::Outdated, Act::Update),
        ("mcp:context7", State::Edited, Act::Keep),
        ("setting:theme", State::Outdated, Act::Update),
    ] {
        let found = item(&setup, id);
        assert_eq!((found.state, found.act), (state, act), "{id}");
    }
    let applied = machine.apply(&machine.remembered());
    let servers = machine.json(ADAPTER)["mcpServers"].clone();
    assert_eq!(servers["ours"]["args"], json!(["serve", "--new"]));
    assert_eq!(
        servers["ours"]["directTools"],
        json!(["one"]),
        "how its tools are shown is a choice, and outlives a new version"
    );
    assert_eq!(servers["context7"]["args"][2], "--mine");
    assert!(machine.text(AGENTS).contains("Be more careful."));
    assert!(!machine.text(AGENTS).contains("Be careful."));
    assert!(machine
        .text(".agents/skills/other/SKILL.md")
        .contains("mine"));

    let backup = applied.backup.unwrap();
    assert!(
        std::fs::read_to_string(backup.join(".agents/skills/review/SKILL.md"))
            .unwrap()
            .contains("first")
    );

    machine.apply(&accept(machine.remembered(), "skill:other"));
    assert!(!machine
        .text(".agents/skills/other/SKILL.md")
        .contains("mine"));
}

#[test]
fn settings_merge_value_by_value() {
    let machine = Machine::new();
    machine.home.write_json(
        SETTINGS,
        json!({"theme": "mine", "compaction": {"models": {"one": 9, "three": 3}}, "other": true}),
    );
    machine.apply(&base());
    let settings = machine.json(SETTINGS);
    assert_eq!(settings["theme"], "mine");
    assert_eq!(settings["other"], true);
    assert_eq!(
        settings["compaction"]["models"],
        json!({"one": 9, "three": 3, "two": 2})
    );
    let setup = machine.again();
    assert!(setup.is_noop());
    let theme = item(&setup, "setting:theme");
    assert_eq!((theme.state, theme.act), (State::Edited, Act::Keep));
    assert_eq!(theme.yours.as_deref(), Some(r#"theme: "mine""#));
    assert_eq!(theme.ours.as_deref(), Some(r#"theme: "dark""#));

    machine.apply(&accept(base(), "setting:theme"));
    assert_eq!(machine.json(SETTINGS)["theme"], "dark");
}

#[test]
fn a_setting_that_leaves_the_catalogue_takes_only_its_own_values() {
    let machine = Machine::new();
    machine.apply(&base());
    let mut settings = machine.json(SETTINGS);
    settings["compaction"]["models"]["mine"] = json!(5);
    machine.home.write_json(SETTINGS, settings);

    let mut setup = json_at(&machine.clone, "setup/base.json");
    setup["pi"]["settings"] = json!({});
    machine.clone.write_json("setup/base.json", setup);
    machine.apply(&machine.remembered());

    let settings = machine.json(SETTINGS);
    assert!(settings.get("theme").is_none());
    assert_eq!(settings["compaction"], json!({"models": {"mine": 5}}));
    assert!(machine.again().is_noop());
}

#[test]
fn a_declined_item_is_remembered_but_never_grounds_to_remove_your_own() {
    let machine = Machine::new();
    let choices = Choices {
        decline: ["mcp:context7".to_string(), "setting:theme".to_string()].into(),
        ..base()
    };
    machine.apply(&choices);
    assert_eq!(machine.servers(), ["ours"]);
    assert!(machine.json(SETTINGS).get("theme").is_none());
    assert_eq!(machine.remembered().decline, choices.decline);

    let mut adapter = machine.json(ADAPTER);
    adapter["mcpServers"]["context7"] = json!({"command": "npx", "args": ["-y", "context7"]});
    machine.home.write_json(ADAPTER, adapter);
    let setup = machine.again();
    assert!(setup.is_noop(), "{:?}", summaries(&setup));
    assert!(!item(&setup, "mcp:context7").chosen);
}

#[test]
fn declining_something_the_setup_installed_removes_it() {
    let machine = Machine::new();
    machine.apply(&base());
    machine.apply(&Choices {
        decline: [
            "mcp:context7".to_string(),
            "skill:review".to_string(),
            "instructions:charter".to_string(),
            "package:npm:pi-statusline".to_string(),
        ]
        .into(),
        ..base()
    });
    assert_eq!(machine.servers(), ["ours"]);
    assert!(!machine.home.path().join(".agents/skills/review").exists());
    assert_eq!(machine.text(AGENTS), "");
    assert_eq!(
        machine.json(SETTINGS)["packages"],
        json!(["npm:pi-mcp-adapter"])
    );
}

#[test]
fn servers_load_on_demand_unless_the_setup_says_otherwise() {
    let machine = Machine::new();
    machine.apply(&work());
    let servers = machine.json(ADAPTER)["mcpServers"].clone();
    assert_eq!(servers["context7"]["directTools"], true);
    assert_eq!(servers["ours"]["directTools"], "search");
    assert_eq!(servers["ours"]["lifecycle"], "eager");
    assert!(servers["context7"].get("lifecycle").is_none());
    assert_eq!(servers["herd"]["directTools"], true);
    assert_eq!(servers["clickup"]["url"], "https://clickup.test/mcp");
}

#[test]
fn without_the_adapter_servers_go_in_pis_own_file_and_format() {
    let machine = Machine::new();
    let choices = Choices {
        decline: ["package:npm:pi-mcp-adapter".to_string()].into(),
        ..work()
    };
    machine.apply(&choices);
    assert!(!machine.home.path().join(ADAPTER).exists());
    let servers = machine.json(NATIVE)["mcpServers"].clone();
    assert_eq!(servers["herd"]["exposure"], "direct");
    assert_eq!(servers["ours"]["exposure"], "deferred");
    assert_eq!(
        servers["clickup"],
        json!({"url": "https://clickup.test/mcp", "exposure": "deferred"})
    );
    assert!(machine.again().is_noop());
}

#[test]
fn servers_follow_when_the_adapter_goes() {
    let machine = Machine::new();
    machine.apply(&work());
    let mut settings = machine.json(SETTINGS);
    settings["packages"] = json!(["npm:pi-statusline"]);
    machine.home.write_json(SETTINGS, settings);

    let setup = machine.again();
    assert_eq!(item(&setup, "mcp:ours").act, Act::Add);
    machine.apply(&machine.remembered());
    assert_eq!(
        machine.json(NATIVE)["mcpServers"]["ours"]["exposure"],
        "deferred"
    );
    assert!(machine.again().is_noop());

    // Both files, or the adapter would bring the server back when it is installed again.
    machine.apply(&base());
    for file in [NATIVE, ADAPTER] {
        assert!(machine.json(file)["mcpServers"].get("herd").is_none());
    }
}

const CHECKS: &str = "extension:local-model-checks";
const LINK: &str = ".pi/agent/extensions/ai-toolbox.ts";
const AILOCAL: &str = ".pi/agent/extensions/ailocal.ts";

fn linked(machine: &Machine) -> Option<PathBuf> {
    std::fs::read_link(machine.home.path().join(LINK)).ok()
}

#[test]
fn local_models_are_held_to_the_checks_by_a_link_to_the_catalogue() {
    let machine = Machine::new();
    machine.apply(&base());
    let source = machine
        .clone
        .path()
        .canonicalize()
        .unwrap()
        .join("pi/ai-toolbox.ts");
    assert_eq!(
        machine.home.path().join(LINK).canonicalize().unwrap(),
        source,
        "a link, so that updating the catalogue updates the extension"
    );
    let setup = machine.again();
    let found = item(&setup, CHECKS);
    assert_eq!((found.state, found.act), (State::InPlace, Act::None));

    machine.home.remove(LINK);
    let setup = machine.again();
    assert_eq!(item(&setup, CHECKS).state, State::Removed);
    assert!(setup.is_noop());
}

#[test]
fn ai_locals_own_checks_are_enough() {
    let machine = Machine::new();
    machine.home.write(AILOCAL, "");
    machine.apply(&base());
    assert_eq!(linked(&machine), None);
    let setup = machine.again();
    let found = item(&setup, CHECKS);
    assert!(setup.is_noop() && !found.chosen && found.toggle.is_none());
    assert_eq!(found.status, "not needed here");
    assert!(found.detail.as_ref().unwrap().contains("ai-local"));

    machine.home.remove(AILOCAL);
    assert_eq!(item(&machine.again(), CHECKS).act, Act::Add);
    machine.apply(&machine.remembered());
    assert!(linked(&machine).is_some());

    // Both would run every check twice, so ours gives way when ai-local's arrives.
    machine.home.write(AILOCAL, "");
    assert_eq!(item(&machine.again(), CHECKS).act, Act::Remove);
    machine.apply(&machine.remembered());
    assert_eq!(linked(&machine), None);
    assert!(machine.home.path().join(AILOCAL).is_file());
    assert!(machine.clone.path().join("pi/ai-toolbox.ts").is_file());
    assert!(machine.again().is_noop());
}

#[test]
fn a_link_to_an_old_catalogue_is_moved_and_somebody_elses_file_is_not() {
    let machine = Machine::new();
    let link = machine.home.path().join(LINK);
    std::fs::create_dir_all(link.parent().unwrap()).unwrap();
    std::os::unix::fs::symlink("/gone/clone/pi/ai-toolbox.ts", &link).unwrap();
    assert_eq!(item(&machine.plan(&base()), CHECKS).act, Act::Update);
    machine.apply(&base());
    assert!(link.is_file(), "the link resolves again");

    let machine = Machine::new();
    machine.home.write(LINK, "mine");
    let choices = accept(base(), CHECKS);
    let setup = machine.plan(&choices);
    let found = item(&setup, CHECKS);
    assert_eq!((found.state, found.act), (State::Edited, Act::Keep));
    assert!(found.toggle.is_none());
    machine.apply(&choices);
    assert_eq!(machine.text(LINK), "mine");
}

#[test]
fn text_copied_in_by_hand_is_marked_rather_than_repeated() {
    let machine = Machine::new();
    let linked = machine.home.path().join(".agents/AGENTS.md");
    machine.home.write(
        ".agents/AGENTS.md",
        "intro\n\n# Charter\n\nBe careful.\n\n## Mine\n\nkeep\n",
    );
    std::fs::create_dir_all(machine.home.path().join(".pi/agent")).unwrap();
    std::os::unix::fs::symlink(&linked, machine.home.path().join(AGENTS)).unwrap();

    machine.apply(&base());
    assert_eq!(
        machine.text(AGENTS),
        "intro\n\n<!-- ai-toolbox:charter -->\n# Charter\n\nBe careful.\n\
         <!-- ai-toolbox:charter -->\n\n## Mine\n\nkeep\n"
    );
    assert!(
        std::fs::symlink_metadata(machine.home.path().join(AGENTS))
            .unwrap()
            .file_type()
            .is_symlink(),
        "the file behind the link is the one to edit"
    );
    assert!(machine.again().is_noop());

    machine.apply(&Choices {
        decline: ["instructions:charter".to_string()].into(),
        ..base()
    });
    assert_eq!(machine.text(AGENTS), "intro\n\n## Mine\n\nkeep\n");
}

#[test]
fn an_unclosed_marker_is_never_written_through() {
    let machine = Machine::new();
    let text = "<!-- ai-toolbox:charter -->\nmine\n";
    machine.home.write(AGENTS, text);
    let choices = accept(base(), "instructions:charter");
    let setup = machine.plan(&choices);
    assert_eq!(item(&setup, "instructions:charter").act, Act::Keep);
    machine.apply(&choices);
    assert_eq!(machine.text(AGENTS), text);
}

#[test]
fn a_linked_skill_is_left_alone_even_when_asked() {
    let machine = Machine::new();
    machine.home.write_skill("elsewhere/review", "mine");
    std::fs::create_dir_all(machine.home.path().join(".agents/skills")).unwrap();
    std::os::unix::fs::symlink(
        machine.home.path().join("elsewhere/review"),
        machine.home.path().join(".agents/skills/review"),
    )
    .unwrap();
    machine.apply(&accept(base(), "skill:review"));
    assert!(machine.text("elsewhere/review/SKILL.md").contains("mine"));
}

#[test]
fn nothing_is_written_without_pi_or_over_comments() {
    let machine = Machine::new();
    machine.home.remove("bin/pi");
    let setup = machine.plan(&base());
    assert!(setup
        .blocked
        .as_ref()
        .unwrap()
        .contains("Pi is not installed"));
    assert!(apply(&machine.host(), &setup, |_| panic!("ran a command")).is_err());
    assert!(!machine.home.path().join(".pi").exists());

    machine.home.write("bin/pi", "");
    let text = "{\n  // mine\n  \"theme\": \"x\"\n}\n";
    machine.home.write(SETTINGS, text);
    let setup = machine.plan(&base());
    assert!(setup.blocked.as_ref().unwrap().contains("comments"));
    assert!(apply(&machine.host(), &setup, |_| panic!("ran a command")).is_err());
    assert_eq!(machine.text(SETTINGS), text);
    assert!(!machine.home.path().join(AGENTS).exists());
}

#[test]
fn a_package_that_did_not_install_is_tried_again() {
    let machine = Machine::new();
    let setup = machine.plan(&base());
    let applied = apply(&machine.host(), &setup, |command| {
        if command.args[1].contains("statusline") {
            return Ran {
                line: command.line(),
                ok: false,
                output: "offline".into(),
            };
        }
        machine.pi(command)
    })
    .unwrap();
    assert!(!applied.commands.iter().all(|c| c.ok));
    assert_eq!(
        summaries(&machine.again()),
        ["run pi install npm:pi-statusline"]
    );
}

#[test]
fn a_file_changed_after_the_preview_is_left_and_offered_again() {
    let machine = Machine::new();
    machine.home.write_json(SETTINGS, json!({"packages": []}));
    let setup = machine.plan(&base());
    machine
        .home
        .write_json(SETTINGS, json!({"packages": [], "mine": 1}));
    let applied = apply(&machine.host(), &setup, |c| machine.pi(c)).unwrap();
    assert_eq!(applied.stale, [machine.home.path().join(SETTINGS)]);
    assert_eq!(machine.json(SETTINGS)["mine"], 1);
    let again = machine.again();
    assert_eq!(item(&again, "setting:theme").act, Act::Add);
    assert_ne!(again.id, setup.id);
}

#[test]
fn a_missing_program_is_named_before_the_server_fails_to_start() {
    let machine = Machine::new();
    let setup = machine.plan(&work());
    assert_eq!(item(&setup, "mcp:herd").needs.as_deref(), Some("herd"));
    assert_eq!(item(&setup, "mcp:ours").needs, None);
    assert!(setup.after.iter().any(|a| a.contains("/mcp-auth clickup")));
}

#[test]
fn what_is_left_to_do_is_said_when_it_is_new() {
    let machine = Machine::new();
    for (name, line) in [("base", "sign in to Pi"), ("work", "sign in to work")] {
        let path = format!("setup/{name}.json");
        let mut profile = json_at(&machine.clone, &path);
        profile["after"] = json!([line]);
        machine.clone.write_json(&path, profile);
    }
    assert!(machine
        .plan(&base())
        .after
        .contains(&"sign in to Pi".into()));
    machine.apply(&base());
    let after = machine.plan(&work()).after;
    assert!(after.contains(&"sign in to work".into()));
    assert!(!after.contains(&"sign in to Pi".into()), "{after:?}");
}

#[test]
fn an_unknown_profile_is_an_error_that_names_the_real_ones() {
    let machine = Machine::new();
    let choices = Choices {
        profiles: vec!["wrok".into()],
        ..base()
    };
    let error = plan(
        &machine.host(),
        &Catalogue::load(machine.clone.path()).unwrap(),
        &choices,
    )
    .unwrap_err();
    assert!(error.to_string().contains("work"), "{error}");
}

#[test]
fn a_mistake_in_a_profile_is_found_when_it_is_read() {
    for (setup, expected) in [
        (json!({"skills": ["nope"]}), "no such skill"),
        (json!({"mcp": ["nope"]}), "no such MCP preset"),
        (json!({"mcp": ["repo-only"]}), "needs a repo's .env"),
        (
            json!({"pi": {"eager": ["herd"]}}),
            "not one of this profile's",
        ),
        (json!({"instructions": ["nope.md"]}), "no such file"),
        (json!({"packages": []}), "unknown field"),
    ] {
        let machine = Machine::new();
        machine.clone.write_json(
            "mcp/presets/repo-only.json",
            json!({"mcpServers": {"x": {"command": ".agents/mcp/with-dotenv.sh"}}}),
        );
        machine.clone.write_json("setup/work.json", setup);
        let error = load(&Catalogue::load(machine.clone.path()).unwrap()).unwrap_err();
        assert!(error.to_string().contains(expected), "{error}");
    }
}

#[test]
fn a_record_from_a_newer_version_is_refused() {
    let machine = Machine::new();
    machine
        .home
        .write_json(".ai-toolbox/setup.json", json!({"version": 99}));
    assert!(Record::read(&machine.host()).is_err());
}

#[test]
fn package_names_ignore_versions_and_spellings() {
    for (source, name) in [
        ("npm:pi-statusline", "npm:pi-statusline"),
        ("npm:pi-statusline@1.2.3", "npm:pi-statusline"),
        ("npm:@scope/pkg", "npm:@scope/pkg"),
        ("npm:@scope/pkg@2", "npm:@scope/pkg"),
        ("git:github.com/a/b", "git:github.com/a/b"),
        ("git:github.com/a/b@v1", "git:github.com/a/b"),
        ("https://github.com/a/b.git", "git:github.com/a/b"),
        ("./local", "./local"),
    ] {
        assert_eq!(package_name(source), name);
    }
}

#[test]
fn a_conflict_inside_a_setting_does_not_hold_back_the_rest_of_it() {
    let merged = merge(
        "a",
        Some(&json!({"x": 1, "keep": true})),
        Some(&json!({"x": 2, "y": 3})),
        None,
        false,
    );
    assert_eq!(merged.value, Some(json!({"x": 1, "keep": true, "y": 3})));
    assert_eq!(merged.record, Some(json!({"y": 3})));
    assert_eq!(merged.conflicts, [("a.x".into(), json!(1), json!(2))]);
}

#[test]
fn every_offer_changes_something_and_can_be_taken_back() {
    let machine = Machine::new();
    machine.apply(&base());
    // One of each thing that can be offered: an edit, a removal, a leftover, one in place.
    machine
        .home
        .append(".agents/skills/review/SKILL.md", "mine\n");
    let mut adapter = machine.json(ADAPTER);
    let servers = adapter["mcpServers"].as_object_mut().unwrap();
    servers.shift_remove("context7");
    servers.insert("herd".into(), json!({"command": "herd", "args": ["mcp"]}));
    machine.home.write_json(ADAPTER, adapter);
    machine
        .home
        .write(AGENTS, "# Charter\n\nBe careful.\n\nmine\n");

    let start = machine.remembered();
    let setup = machine.plan(&start);
    let mut labels: Vec<&str> = Vec::new();
    for before in &setup.items {
        let mut choices = start.clone();
        choices.toggle(before);
        let toggled = machine.plan(&choices);
        let after = toggled.items.iter().find(|i| i.id == before.id).unwrap();
        assert_ne!(
            (before.act, before.chosen),
            (after.act, after.chosen),
            "{}: '{}' did nothing",
            before.id,
            before.toggle.as_ref().unwrap().label
        );
        let label = before.toggle.as_ref().unwrap().label;
        if label == "remove it" {
            assert_eq!(after.act, Act::Remove, "{} is not removed", before.id);
        }
        labels.push(label);
        choices.toggle(after);
        assert_eq!(choices, start, "{} could not be taken back", before.id);
    }
    for label in [
        "use the setup's",
        "bring it back",
        "remove it",
        "stop managing it",
    ] {
        assert!(labels.contains(&label), "{label} not in {labels:?}");
    }
}

#[test]
fn removing_something_that_was_here_first_takes_one_decision() {
    let machine = Machine::new();
    machine.home.write_json(
        ADAPTER,
        json!({"mcpServers": {"ours": {"command": "ours", "args": ["serve"]}}}),
    );
    let setup = machine.plan(&base());
    let mut choices = base();
    choices.toggle(item(&setup, "mcp:ours"));
    machine.apply(&choices);
    assert_eq!(machine.servers(), ["context7"]);
    assert!(machine.again().is_noop());
}

fn locals(machine: &Machine) -> Vec<Local> {
    local(
        &machine.host(),
        &Catalogue::load(machine.clone.path()).unwrap(),
    )
    .unwrap()
}

fn save_to(machine: &Machine, ids: &[&str], profile: &str) -> crate::Result<Saved> {
    let ids: Vec<String> = ids.iter().map(|id| id.to_string()).collect();
    save(
        &machine.host(),
        &Catalogue::load(machine.clone.path()).unwrap(),
        &ids,
        profile,
    )
}

#[test]
fn a_machine_that_matches_has_nothing_to_save() {
    let machine = Machine::new();
    machine.apply(&work());
    let mut settings = machine.json(SETTINGS);
    settings["lastChangelogVersion"] = json!("1.0.0");
    settings["extensions"] = json!(["-builtin:mcp"]);
    machine.home.write_json(SETTINGS, settings);
    assert!(locals(&machine).is_empty(), "{:#?}", locals(&machine));
}

#[test]
fn what_is_saved_here_is_what_another_machine_gets() {
    let machine = Machine::new();
    machine.apply(&base());
    let mut settings = machine.json(SETTINGS);
    settings["steering"] = json!("one");
    settings["compaction"]["models"]["three"] = json!(3);
    settings["packages"] = json!(["npm:pi-mcp-adapter", "npm:pi-statusline", "npm:extra@2"]);
    machine.home.write_json(SETTINGS, settings);
    let mut adapter = machine.json(ADAPTER);
    adapter["mcpServers"]["new"] = json!({
        "command": "ours", "args": ["new"], "directTools": true, "lifecycle": "eager"
    });
    adapter["mcpServers"]["remote"] = json!({"url": "https://r.test", "directTools": "search"});
    machine.home.write_json(ADAPTER, adapter);
    machine.home.write_skill(".agents/skills/mine", "new one");
    machine
        .home
        .append(".agents/skills/review/SKILL.md", "better\n");
    let agents = machine.text(AGENTS).replace("careful", "bold");
    machine.home.write(AGENTS, &agents);

    let ids: Vec<String> = locals(&machine).into_iter().map(|l| l.id).collect();
    let ids: Vec<&str> = ids.iter().map(String::as_str).collect();
    assert_eq!(
        ids,
        [
            "setting:compaction",
            "setting:steering",
            "package:npm:extra",
            "mcp:new",
            "mcp:remote",
            "skill:mine",
            "skill:review",
            "instructions:charter",
        ]
    );
    let saved = save_to(&machine, &ids, "home-lab").unwrap();
    assert!(saved.files.contains(&"setup/home-lab.json".to_string()));
    assert!(saved.files.contains(&"mcp/presets/new.json".to_string()));

    let profile = json_at(&machine.clone, "setup/home-lab.json");
    assert_eq!(profile["label"], "Home lab");
    assert_eq!(profile["mcp"], json!(["new", "remote"]));
    assert_eq!(profile["pi"]["direct"], json!(["new"]));
    assert_eq!(profile["pi"]["eager"], json!(["new"]));
    assert_eq!(profile["pi"]["packages"], json!(["npm:extra@2"]));
    assert_eq!(profile["pi"]["settings"], json!({"steering": "one"}));
    assert_eq!(
        json_at(&machine.clone, "setup/base.json")["pi"]["settings"]["compaction"]["models"]
            ["three"],
        3,
        "a change to something the base has goes back to the base"
    );
    assert_eq!(
        json_at(&machine.clone, "mcp/presets/new.json"),
        json!({"mcpServers": {"new": {"command": "ours", "args": ["new"]}}}),
        "how its tools are shown belongs to the profile, not to the preset"
    );
    assert!(locals(&machine).is_empty(), "{:#?}", locals(&machine));

    let other = Machine {
        home: Machine::new().home,
        clone: machine.clone,
    };
    other.apply(&Choices {
        profiles: vec!["home-lab".into()],
        ..base()
    });
    assert_eq!(other.servers(), ["ours", "context7", "new", "remote"]);
    assert!(other.text(AGENTS).contains("Be bold."));
    assert!(other
        .text(".agents/skills/review/SKILL.md")
        .contains("better"));
    assert_eq!(other.json(SETTINGS)["steering"], "one");
}

#[test]
fn nothing_private_or_local_to_one_machine_can_be_saved() {
    let machine = Machine::new();
    machine.apply(&base());
    let home = machine.home.path().display().to_string();
    let mut settings = machine.json(SETTINGS);
    settings["apiKey"] = json!("abc");
    settings["shell"] = json!(format!("{home}/bin/zsh"));
    settings["safe"] = json!({"token": "${TOKEN}"});
    settings["packages"] = json!(["npm:pi-mcp-adapter", "npm:pi-statusline", "../here"]);
    machine.home.write_json(SETTINGS, settings);
    let mut adapter = machine.json(ADAPTER);
    for (name, entry) in [
        ("env", json!({"command": "x", "env": {"A_TOKEN": "abc"}})),
        (
            "flag",
            json!({"command": "x", "args": ["--api-key", "abc"]}),
        ),
        ("joined", json!({"command": "x", "args": ["--api-key=abc"]})),
        ("query", json!({"url": "https://x.test/mcp?token=abc"})),
        (
            "header",
            json!({"url": "https://x.test", "headers": {"Authorization": "Bearer a"}}),
        ),
        ("path", json!({"command": format!("{home}/bin/x")})),
        ("other", json!({"command": "/Users/someone/bin/x"})),
        (
            "fine",
            json!({"command": "x", "env": {"A_TOKEN": "${A_TOKEN}"}}),
        ),
    ] {
        adapter["mcpServers"][name] = entry;
    }
    machine.home.write_json(ADAPTER, adapter);
    machine
        .home
        .write_skill(".agents/skills/leaky", "use ghp_0123456789abcdefghij");

    let found = locals(&machine);
    let allowed: Vec<&str> = found
        .iter()
        .filter(|l| l.blocked.is_none())
        .map(|l| l.id.as_str())
        .collect();
    assert_eq!(allowed, ["setting:safe", "mcp:fine"], "{found:#?}");
    for blocked in found.iter().filter(|l| l.blocked.is_some()) {
        assert!(save_to(&machine, &[&blocked.id], "base").is_err());
        assert!(
            !blocked.detail.contains("abc") && !blocked.detail.contains("ghp_"),
            "a listing is not a place to print a secret: {}",
            blocked.detail
        );
    }
}

#[test]
fn a_profile_name_cannot_leave_the_setup_directory() {
    let machine = Machine::new();
    for name in ["", "../x", "a/b", "A"] {
        assert!(save_to(&machine, &[], name).is_err(), "{name:?}");
    }
}

/// What must be true of the setup this repo ships, whatever is in it: the repo is public,
/// so nothing in it can be private or belong to one machine.
#[test]
fn the_shipped_setup_is_public_and_keeps_work_out_of_the_base() {
    let catalogue = testing::catalogue();
    let profiles = load(&catalogue).unwrap();
    for profile in &profiles {
        let text = serde_json::to_string(profile).unwrap();
        assert!(!text.contains("/Users/") && !text.contains("/home/"));
        for name in &profile.mcp {
            let preset = catalogue.preset(name).unwrap();
            assert!(
                preset.secrets.is_empty(),
                "{name} would need a secret on every machine"
            );
        }
    }
    let base = &profiles[0];
    for name in ["clickup", "datadog", "figma", "herd"] {
        assert!(!base.mcp.iter().any(|m| m == name), "{name} is for work");
    }
}

#[test]
fn the_shipped_setup_settles_after_one_run() {
    let home = Fixture::bare();
    home.write("bin/pi", "");
    let host = Host {
        home: home.path().to_path_buf(),
        agent_dir: home.path().join(".pi/agent"),
        path: vec![home.path().join("bin")],
    };
    let catalogue = testing::catalogue();
    let choices = work();
    let setup = plan(&host, &catalogue, &choices).unwrap();
    let mut installed = Vec::new();
    apply(&host, &setup, |command| {
        installed.push(command.args[1].clone());
        Ran {
            line: command.line(),
            ok: true,
            output: String::new(),
        }
    })
    .unwrap();
    let path: PathBuf = host.agent_dir.join("settings.json");
    let mut settings: Value = read(&path);
    settings["packages"] = json!(installed);
    std::fs::write(&path, settings.to_string()).unwrap();
    let again = plan(&host, &catalogue, &choices).unwrap();
    assert!(again.is_noop(), "{:?}", summaries(&again));
}

fn read(path: &Path) -> Value {
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

fn json_at(fixture: &Fixture, relative: &str) -> Value {
    read(&fixture.path().join(relative))
}
