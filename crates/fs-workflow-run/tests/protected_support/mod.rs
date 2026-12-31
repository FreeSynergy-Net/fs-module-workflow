//! The shared fake of the protected-check rows: the port with two checks, a target that squats the namespace, a plain target, builders.

#![allow(dead_code)]

use std::cell::RefCell;
use std::sync::{Arc, Mutex};

use fs_kernel_interfaces::module::{Applied, Refusal, Value, kinds};
use fs_kernel_interfaces::object::{Dispatch, Keyed};
use fs_workflow::CallRef;
use fs_workflow_import_swf::Walker;
use fs_workflow_run::{
    CHECK_NAMESPACE, CallTarget, CallTargets, Called, Calling, CheckTarget, Plan, ProtectedChecks,
    RequiredChecks,
};

/// The fake port: two checks; `verify-row` says no when it is given the value `row = bad`; every run is noted.
pub struct Fake(pub Arc<Mutex<Vec<String>>>);

impl ProtectedChecks for Fake {
    fn names(&self) -> &[&'static str] {
        &["verify-row", "verify-signature"]
    }

    fn run<'a>(&'a self, name: &'a str, with: &'a [Value]) -> Calling<'a> {
        self.0.lock().unwrap().push(name.to_owned());
        let bad = with.iter().any(|v| v.path == "row" && v.text == "bad");
        Box::pin(async move {
            if bad {
                Err(Refusal::saying(&kinds::FORBIDDEN, "row-not-landable"))
            } else {
                Ok(Called::applied(Applied::default()))
            }
        })
    }
}

/// A plain target that wants the reserved namespace.
pub struct Squatter;

impl Keyed for Squatter {
    fn key(&self) -> &'static str {
        CHECK_NAMESPACE
    }
}

impl CallTarget for Squatter {
    fn call<'a>(&'a self, _: &'a CallRef, _: &'a [Value], _: &'a dyn Dispatch) -> Calling<'a> {
        Box::pin(async { Ok(Called::applied(Applied::default())) })
    }
}

/// A plain target `rec` that notes it ran.
pub struct Rec(pub RefCell<u32>);

impl Keyed for Rec {
    fn key(&self) -> &'static str {
        "rec"
    }
}

impl CallTarget for Rec {
    fn call<'a>(&'a self, _: &'a CallRef, _: &'a [Value], _: &'a dyn Dispatch) -> Calling<'a> {
        *self.0.borrow_mut() += 1;
        Box::pin(async { Ok(Called::applied(Applied::default())) })
    }
}

pub fn plan(flow: Option<&str>, steps: &str) -> Plan {
    let metadata = flow.map_or(String::new(), |kind| {
        format!("  metadata:\n    freesynergy.net:flow: {kind}\n")
    });
    let text = format!(
        "document:\n  dsl: 1.0.3\n  namespace: freesynergy.net\n  name: flow\n  version: 0.0.1\n{metadata}do:\n{steps}"
    );
    let workflow = Walker
        .walk(&text, "flow.yaml")
        .expect("a workflow")
        .workflow;
    Plan::read(&workflow).expect("a plan")
}

pub fn targets(noted: &Arc<Mutex<Vec<String>>>) -> CallTargets {
    let mut targets = CallTargets::new();
    targets
        .register(Box::new(CheckTarget::new(Box::new(Fake(noted.clone())))))
        .expect("the check target takes its namespace");
    targets
}

pub fn required() -> RequiredChecks {
    RequiredChecks::new()
        .kind("library", &["verify-signature"])
        .kind("landing", &["verify-row", "verify-signature"])
        .kind("draft", &[])
}

pub const SIGNED: &str = "  - sig:\n      call: verify-signature:1@check\n";
