//! The conformance suite of the contract `module_v1` (crate `fs-module`, level 1) against the real service of this module over the
//! sample flows: the three forms and the two read commands (read only).
//!
//! Pattern: Template Method (the rules are the suite's; this file is the fixture: client, declared forms and commands from the
//! catalog files). A rule the fixture cannot set up is skipped by the suite, never passed.
#![cfg(unix)]

mod common;

use std::path::Path;

use common::serve;
use fs_kernel_interfaces::formsource_capnp::form_source;
use fs_kernel_module::conformance::run_conformance;
use fs_kernel_module::{
    CommandKind, DeclaredCommand, DeclaredForm, FormSourceFixture, ModuleCatalog, Sample,
};
use fs_workflow_service::{LEVEL, PROVIDER};
use serde_json::Value;
use tokio::task::LocalSet;

struct Workflows {
    client: form_source::Client,
}

impl FormSourceFixture for Workflows {
    fn client(&self) -> form_source::Client {
        self.client.clone()
    }

    fn level(&self) -> u32 {
        LEVEL
    }

    fn provider(&self) -> Option<&str> {
        Some(PROVIDER)
    }

    fn forms(&self) -> Vec<DeclaredForm> {
        let file: Value =
            serde_json::from_str(include_str!("../../../catalog/forms.json")).unwrap();
        file.as_array()
            .unwrap()
            .iter()
            .map(|f| {
                let key = format!(
                    "{}@{}",
                    f["name"].as_str().unwrap(),
                    f["version"].as_str().unwrap()
                );
                let fields: Vec<String> =
                    f["fields"].as_object().unwrap().keys().cloned().collect();
                let mut form = DeclaredForm::new(&key, fields);
                form.scope = match f["name"].as_str().unwrap() {
                    "single-record" => "program-new".into(),
                    "cards-in-columns" => "workflow:program-new".into(),
                    _ => String::new(),
                };
                form
            })
            .collect()
    }

    fn commands(&self) -> Vec<DeclaredCommand> {
        ModuleCatalog::parse(include_str!("../../../catalog/commands.json"))
            .unwrap()
            .declared_commands(|_| CommandKind::Record)
    }

    fn samples(&self) -> Vec<Sample> {
        Vec::new()
    }
}

#[tokio::test(flavor = "current_thread")]
async fn the_suite_of_module_v1_passes_on_the_workflow_service() {
    let flows = tempfile::tempdir().unwrap();
    let data = Path::new(env!("CARGO_MANIFEST_DIR")).join("data/sample");
    for file in std::fs::read_dir(data).unwrap().flatten() {
        std::fs::copy(file.path(), flows.path().join(file.file_name())).unwrap();
    }
    let dir = tempfile::Builder::new().prefix("fs").tempdir().unwrap();
    LocalSet::new()
        .run_until(async {
            let (socket, _stop) = serve(dir.path(), flows.path()).await;
            let source = fs_rpc::connect::<form_source::Client>(&socket)
                .await
                .unwrap();
            let fixture = Workflows {
                client: source.client.clone(),
            };
            let report = run_conformance(&fixture).await;
            assert!(report.failures().is_empty(), "{:#?}", report.failures());
            assert!(report.checked() > 5, "{}", report.checked());
        })
        .await;
}
