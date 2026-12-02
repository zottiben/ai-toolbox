//! Pi's extension for local models: linked from the catalogue once per machine, and
//! never put in the place of an extension somebody wrote.

use ai_toolbox_core::{action, install, paths, testing};

fn plan(agent: &std::path::Path) -> install::Plan {
    let mut plan = install::Plan::default();
    install::pi_extension(&mut plan, &testing::catalogue(), agent).unwrap();
    plan
}

#[test]
fn the_extension_is_a_link_to_the_catalogue_and_linking_twice_changes_nothing() {
    let agent = tempfile::tempdir().unwrap();
    let link = agent.path().join(paths::PI_EXTENSION_LINK);
    let source = testing::catalogue_root().join(paths::PI_EXTENSION);

    let first = plan(agent.path());
    assert_eq!(first.changes(), 1);
    action::apply(&first.actions).unwrap();
    assert_eq!(std::fs::read_link(&link).unwrap(), source);
    assert_eq!(
        std::fs::read_to_string(&link).unwrap(),
        std::fs::read_to_string(&source).unwrap()
    );

    assert!(plan(agent.path()).is_noop());
}

#[test]
fn a_link_to_another_clone_is_pointed_at_this_one() {
    let agent = tempfile::tempdir().unwrap();
    let link = agent.path().join(paths::PI_EXTENSION_LINK);
    std::fs::create_dir_all(link.parent().unwrap()).unwrap();
    std::os::unix::fs::symlink("/gone/clone/pi/ai-toolbox.ts", &link).unwrap();

    let relink = plan(agent.path());
    assert_eq!(relink.changes(), 1);
    action::apply(&relink.actions).unwrap();
    assert_eq!(
        std::fs::read_link(&link).unwrap(),
        testing::catalogue_root().join(paths::PI_EXTENSION)
    );
}

#[test]
fn an_extension_somebody_wrote_is_left_alone_and_said_so() {
    let agent = tempfile::tempdir().unwrap();
    let link = agent.path().join(paths::PI_EXTENSION_LINK);
    std::fs::create_dir_all(link.parent().unwrap()).unwrap();
    std::fs::write(&link, "// my own\n").unwrap();

    let plan = plan(agent.path());
    assert!(plan.actions.is_empty());
    assert_eq!(plan.warnings.len(), 1);
    assert!(
        plan.warnings[0].contains("left alone"),
        "{}",
        plan.warnings[0]
    );
    assert_eq!(std::fs::read_to_string(&link).unwrap(), "// my own\n");
}
