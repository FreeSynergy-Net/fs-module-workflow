//! The two read commands `workflow.list` and `workflow.get`, through the same client the starter uses (real socket, real door).
//!
//! Pattern: Scenario test (given the three sample flows, when the commands are sent, then the door answers them from the forms of
//! the module - the same pages the window reads - and nothing else is a command).
#![cfg(unix)]

mod common;

use std::path::Path;

use common::{invoke, with_client};

fn sample_dir() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let data = Path::new(env!("CARGO_MANIFEST_DIR")).join("data/sample");
    for file in std::fs::read_dir(data).unwrap().flatten() {
        std::fs::copy(file.path(), dir.path().join(file.file_name())).unwrap();
    }
    dir
}

#[tokio::test(flavor = "current_thread")]
async fn list_and_get_answer_from_the_forms() {
    let dir = sample_dir();
    with_client(dir.path().to_path_buf(), |source| async move {
        let all = invoke(&source, "workflow.list", "", &[]).await;
        assert!(!all.failed, "{all:?}");
        assert_eq!(all.text, "workflow-list:3");
        let two = invoke(&source, "workflow.list", "", &[("limit", "2")]).await;
        assert_eq!(two.text, "workflow-list:2:more", "{two:?}");
        let one = invoke(&source, "workflow.get", "program-new", &[]).await;
        assert!(!one.failed, "{one:?}");
        assert_eq!(one.text, "workflow-found");
        // the same answer for a workflow that is not there and for a word the command does not take
        let none = invoke(&source, "workflow.get", "no-such-flow", &[]).await;
        assert!(none.failed, "{none:?}");
        let text = invoke(&source, "workflow.list", "", &[("text", "tag")]).await;
        assert!(text.failed, "list takes only a limit: {text:?}");
    })
    .await;
}

/// The module offers no other command: nothing writes, runs or triggers.
#[tokio::test(flavor = "current_thread")]
async fn nothing_else_is_a_command() {
    let dir = sample_dir();
    with_client(dir.path().to_path_buf(), |source| async move {
        for command in [
            "workflow.create",
            "workflow.update",
            "workflow.delete",
            "workflow.run",
            "workflow.search",
        ] {
            let told = invoke(&source, command, "program-new", &[]).await;
            assert!(told.failed, "{command} must be refused: {told:?}");
        }
    })
    .await;
}
