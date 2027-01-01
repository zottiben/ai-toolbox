use super::{board, Board};
use serde_json::{json, Value};

/// Every package declined, so that nothing here can reach a real `pi`.
fn choices(board: &Board, profiles: &[&str]) -> Value {
    let setup = board.json("/api/setup");
    let packages: Vec<&str> = setup["items"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|item| item["kind"] == "package")
        .map(|item| item["id"].as_str().unwrap())
        .collect();
    assert!(!packages.is_empty());
    json!({"profiles": profiles, "decline": packages, "accept": []})
}

async fn ready() -> Board {
    let board = board().await;
    board._home.write(".pi/agent/bin/pi", "#!/bin/sh\nexit 1\n");
    // Not the adapter, so that declining it does not ask for it to be removed.
    board
        ._home
        .write_json(".pi/agent/settings.json", json!({"packages": []}));
    board
}

fn servers(board: &Board) -> Vec<String> {
    let path = board._home.path().join(".pi/agent/mcp.json");
    let document: Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    document["mcpServers"]
        .as_object()
        .unwrap()
        .keys()
        .cloned()
        .collect()
}

#[tokio::test(flavor = "multi_thread")]
async fn a_machine_is_set_up_from_the_plan_that_was_shown() {
    let board = ready().await;
    let choices = choices(&board, &["work"]);
    let plan = board.post_json("/api/setup/plan", choices.clone());
    assert_eq!(plan["first_run"], true);
    assert_eq!(plan["commands"], json!([]));
    assert_eq!(plan["choices"]["profiles"], json!(["work"]));
    assert!(!board._home.path().join(".ai-toolbox").exists());

    let applied = board.post_json(
        "/api/setup/apply",
        json!({"id": plan["id"], "choices": choices}),
    );
    assert!(applied["files"].as_u64().unwrap() > 0);
    assert!(servers(&board).contains(&"clickup".to_string()));

    let now = board.json("/api/setup");
    assert_eq!(now["first_run"], false);
    assert_eq!(now["changes"], json!([]));
    assert_eq!(now["choices"]["profiles"], json!(["work"]));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_plan_that_is_out_of_date_writes_nothing() {
    let board = ready().await;
    let choices = choices(&board, &[]);
    let plan = board.post_json("/api/setup/plan", choices.clone());
    let changed = json!({"packages": [], "theme": "mine"});
    board
        ._home
        .write_json(".pi/agent/settings.json", changed.clone());
    let (status, body) = board.post(
        "/api/setup/apply",
        json!({"id": plan["id"], "choices": choices}),
    );
    assert_eq!(status, 400, "{body}");
    assert!(body.contains("nothing was written"));
    let settings = std::fs::read_to_string(board._home.path().join(".pi/agent/settings.json"));
    assert_eq!(
        serde_json::from_str::<Value>(&settings.unwrap()).unwrap(),
        changed
    );
    assert!(!board._home.path().join(".pi/agent/mcp.json").exists());
}

#[tokio::test(flavor = "multi_thread")]
async fn setup_needs_the_token_and_never_takes_a_command() {
    let board = ready().await;
    for (method, path) in [
        ("GET", "/api/setup"),
        ("GET", "/api/setup/local"),
        ("POST", "/api/setup/plan"),
        ("POST", "/api/setup/apply"),
        ("POST", "/api/setup/save"),
    ] {
        assert_eq!(board.request(method, path, None, false).0, 401, "{path}");
    }
    let (status, _) = board.post(
        "/api/setup/apply",
        json!({"id": "x", "choices": {}, "commands": [["sh"]]}),
    );
    assert_eq!(status, 422);
}

#[tokio::test(flavor = "multi_thread")]
async fn what_cannot_be_shared_is_listed_with_the_reason_and_refused() {
    let board = ready().await;
    board._home.write_json(
        ".pi/agent/settings.json",
        json!({"packages": [], "apiKey": "abc"}),
    );
    let local = board.json("/api/setup/local");
    assert_eq!(local[0]["id"], "setting:apiKey");
    assert!(local[0]["blocked"].as_str().unwrap().contains("secret"));
    assert!(!local.to_string().contains("abc"));
    let (status, _) = board.post(
        "/api/setup/save",
        json!({"ids": ["setting:apiKey"], "profile": "base"}),
    );
    assert_eq!(status, 400);
}
