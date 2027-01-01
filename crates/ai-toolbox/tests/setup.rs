//! `ai-toolbox setup` as a person or a script runs it, against the shipped setup, with an
//! isolated home and a stand-in `pi` that only notes what it was asked.
use ai_toolbox_core::testing::{self, Fixture};
use serde_json::{json, Value};
use std::os::unix::fs::PermissionsExt;
use std::process::{Command, Output};

fn machine() -> Fixture {
    let home = Fixture::bare();
    stand_in(&home, "exit 0");
    home
}

fn stand_in(home: &Fixture, ending: &str) {
    home.write(
        "bin/pi",
        &format!("#!/bin/sh\necho \"$@\" >> \"$HOME/pi.log\"\n{ending}\n"),
    );
    let path = home.path().join("bin/pi");
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755)).unwrap();
}

fn setup(home: &Fixture, args: &[&str]) -> Output {
    let path = format!(
        "{}:{}",
        home.path().join("bin").display(),
        std::env::var("PATH").unwrap_or_default()
    );
    Command::new(env!("CARGO_BIN_EXE_ai-toolbox"))
        .env("HOME", home.path())
        .env("PI_CODING_AGENT_DIR", home.path().join(".pi/agent"))
        .env("AI_TOOLBOX", testing::catalogue_root())
        .env("PATH", path)
        .arg("setup")
        .args(args)
        .stdin(std::process::Stdio::null())
        .output()
        .unwrap()
}

/// Pi lists what it installs in its settings, which the stand-in does not.
fn register_packages(home: &Fixture) {
    let log = std::fs::read_to_string(home.path().join("pi.log")).unwrap();
    let installed: Vec<&str> = log
        .lines()
        .filter_map(|line| line.strip_prefix("install "))
        .collect();
    let mut settings = read(home, ".pi/agent/settings.json");
    settings["packages"] = json!(installed);
    home.write_json(".pi/agent/settings.json", settings);
}

fn ok(output: Output) -> String {
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout).unwrap()
}

fn read(home: &Fixture, relative: &str) -> Value {
    serde_json::from_str(&std::fs::read_to_string(home.path().join(relative)).unwrap()).unwrap()
}

fn servers(home: &Fixture) -> Vec<String> {
    read(home, ".pi/agent/mcp-adapter.json")["mcpServers"]
        .as_object()
        .unwrap()
        .keys()
        .cloned()
        .collect()
}

#[test]
fn a_profile_is_remembered_and_leaving_it_takes_its_servers_away() {
    let home = machine();
    ok(setup(&home, &["--yes", "--profile", "work"]));
    for name in ["clickup", "datadog", "figma", "herd", "context7"] {
        assert!(servers(&home).contains(&name.to_string()), "{name}");
    }
    let log = std::fs::read_to_string(home.path().join("pi.log")).unwrap();
    assert!(log.contains("install npm:pi-mcp-adapter"));
    register_packages(&home);

    let again: Value = serde_json::from_str(&ok(setup(&home, &["status", "--json"]))).unwrap();
    assert_eq!(again["profiles"][1]["name"], "work");
    assert_eq!(again["profiles"][1]["chosen"], true);

    ok(setup(&home, &["--yes", "--profile", "base"]));
    for name in ["clickup", "datadog", "figma", "herd"] {
        assert!(!servers(&home).contains(&name.to_string()), "{name}");
    }
    assert!(servers(&home).contains(&"context7".to_string()));
}

#[test]
fn a_new_machine_gets_the_checks_for_local_models() {
    let home = machine();
    ok(setup(&home, &["--yes"]));
    let link = home.path().join(".pi/agent/extensions/ai-toolbox.ts");
    assert_eq!(
        link.canonicalize().unwrap(),
        testing::catalogue_root().join("pi/ai-toolbox.ts")
    );
}

#[test]
fn looking_writes_nothing() {
    let home = machine();
    let shown = ok(setup(&home, &["--dry-run"]));
    assert!(shown.contains("add MCP server context7 to ~/.pi/agent/mcp-adapter.json"));
    ok(setup(&home, &["status"]));
    ok(setup(&home, &["save"]));
    let refused = setup(&home, &[]);
    assert!(!refused.status.success());
    assert!(String::from_utf8_lossy(&refused.stderr).contains("--yes"));
    for path in [".pi", ".agents", ".ai-toolbox", "pi.log"] {
        assert!(!home.path().join(path).exists(), "{path} was written");
    }
}

#[test]
fn a_package_that_fails_is_named_and_the_command_fails() {
    let home = machine();
    stand_in(
        &home,
        "case \"$2\" in *limit-watch) echo no access >&2; exit 1;; esac",
    );
    let output = setup(&home, &["--yes"]);
    assert!(!output.status.success());
    let said = String::from_utf8_lossy(&output.stderr);
    assert!(said.contains("limit-watch failed") && said.contains("no access"));
    assert!(said.contains("gh auth login"), "{said}");
    assert!(servers(&home).contains(&"context7".to_string()));
}

#[test]
fn an_item_can_be_skipped_or_removed_by_id_and_a_wrong_id_says_so() {
    let home = machine();
    home.write_json(
        ".pi/agent/mcp.json",
        json!({"mcpServers": {"herd": {"command": "herd", "args": ["mcp"]}}}),
    );
    ok(setup(&home, &["--yes", "--skip", "mcp:excel"]));
    register_packages(&home);
    assert!(!servers(&home).contains(&"excel".to_string()));
    let status = ok(setup(&home, &["status"]));
    assert!(status.contains("skipped on this machine"));
    assert!(status.contains("not in this machine's profiles"));

    ok(setup(&home, &["--yes", "--accept", "mcp:herd"]));
    assert_eq!(read(&home, ".pi/agent/mcp.json")["mcpServers"], json!({}));
    assert!(!servers(&home).contains(&"excel".to_string()));

    let wrong = setup(&home, &["--yes", "--skip", "mcp:exel"]);
    assert!(!wrong.status.success());
    assert!(String::from_utf8_lossy(&wrong.stderr).contains("mcp:exel"));
}
