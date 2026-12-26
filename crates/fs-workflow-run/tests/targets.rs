//! The call targets of the namespaces: the module command goes over the link with the declared kind and activity; an operator asks.

use std::cell::RefCell;

use fs_kernel_interfaces::module::{
    Applied, CommandFacts, Declaration, Page, PageQuery, Refusal, kinds,
};
use fs_kernel_interfaces::object::{
    Command, CommandKey, Dispatch, Keyed, KindName, Node, Reply, TreeAsk,
};
use fs_kernel_types::CheckedName;
use fs_kernel_types::WorkflowName;
use fs_workflow::{Plan, TaskStep};
use fs_workflow_run::kit::exec::block_on;
use fs_workflow_run::kit::fake::{AskTarget, call, id};
use fs_workflow_run::{
    Answer, CallTarget, CallTargets, CommandTarget, Namespace, OperatorTarget, Sort, TaskRegistry,
    UnknownTask, namespaces,
};

/// A link that keeps the whole command it was given.
#[derive(Default)]
struct Recording(RefCell<Vec<Command>>);

impl Dispatch for Recording {
    fn send(&self, command: Command) -> Reply<'_, Applied> {
        self.0.borrow_mut().push(command);
        Box::pin(async { Ok(Applied::default()) })
    }
    fn page<'a>(&'a self, _: &'a KindName, _: PageQuery) -> Reply<'a, Page> {
        Box::pin(async { Err(Refusal::saying(&kinds::UNSUPPORTED, "page")) })
    }
    fn tree(&self, _: TreeAsk) -> Reply<'_, Node> {
        Box::pin(async { Err(Refusal::saying(&kinds::UNSUPPORTED, "tree")) })
    }
}

fn declaration() -> Declaration {
    let fact = |key: &str, kind: &str, activity: &str| {
        CommandFacts::new(
            CommandKey::parse(key).expect("a key"),
            KindName::parse(kind).expect("a kind"),
            activity,
        )
    };
    Declaration::of(vec![
        fact("workflow.create", "Workflow", "Create"),
        fact("workflow.delete", "Workflow", "Delete"),
    ])
    .expect("a declaration")
}

#[test]
fn the_namespaces_are_data_and_each_gets_a_target() {
    let listed = namespaces();
    let keys: Vec<_> = listed.iter().map(|n| n.key).collect();
    assert_eq!(
        keys,
        ["fs", "build", "forms", "notification", "operator", "scene"]
    );
    let mut targets = CallTargets::new();
    for Namespace { key, sort, .. } in listed {
        let target: Box<dyn CallTarget> = match sort {
            Sort::Command => Box::new(CommandTarget::new(key, declaration())),
            Sort::Operator => Box::new(OperatorTarget::new(key, Box::new(AskTarget(Answer::Yes)))),
        };
        targets.register(target).expect("distinct");
    }
    for key in keys {
        assert!(targets.has(&call(&format!("x:1@{key}"))), "{key}");
    }
    assert!(!targets.has(&call("x:1@other")));
}

#[test]
fn a_command_goes_out_with_the_kind_and_activity_of_its_declaration() {
    let link = Recording::default();
    let target = CommandTarget::new("fs", declaration());
    let with = [
        fs_kernel_interfaces::module::Value::new("id", "rec-1"),
        fs_kernel_interfaces::module::Value::new("title", "T"),
    ];
    let called =
        block_on(target.call(&call("workflow.delete:0.0.1@fs"), &with, &link)).expect("applied");
    assert_eq!(called.answer, Answer::Yes);
    let sent = link.0.borrow();
    let command = &sent[0];
    assert_eq!(command.kind.as_str(), "Workflow");
    assert_eq!(command.activity, "Delete");
    assert_eq!(command.what.command, "workflow.delete");
    assert_eq!(command.what.record.as_deref(), Some("rec-1"));
    assert_eq!(command.what.args.len(), 1);
    assert_eq!(command.what.args[0].path, "title");
}

#[test]
fn a_word_finds_the_command_of_the_subject_kind() {
    let link = Recording::default();
    let target = CommandTarget::new("fs", declaration()).for_subject("workflow");
    block_on(target.call(&call("create:0.0.1@fs"), &[], &link)).expect("applied");
    assert_eq!(link.0.borrow()[0].what.command, "workflow.create");
}

#[test]
fn an_undeclared_command_is_refused_and_nothing_is_sent() {
    let link = Recording::default();
    let target = CommandTarget::new("fs", declaration());
    let why = block_on(target.call(&call("create:0.0.1@fs"), &[], &link)).expect_err("refused");
    assert_eq!(Keyed::key(why.kind()), Keyed::key(kinds::UNKNOWN_COMMAND));
    assert!(link.0.borrow().is_empty());
}

#[test]
fn an_operator_target_asks_a_decision_and_the_plan_check_demands_a_switch() {
    let mut targets = CallTargets::new();
    targets
        .register(Box::new(CommandTarget::new("fs", declaration())))
        .expect("distinct");
    targets
        .register(Box::new(OperatorTarget::new(
            "operator",
            Box::new(AskTarget(Answer::No)),
        )))
        .expect("distinct");
    assert!(targets.decides(&call("confirm:1@operator")));
    assert!(!targets.decides(&call("workflow.delete:1@fs")));
    let plan = Plan::new(
        WorkflowName::parse("t").expect("a name"),
        vec![
            TaskStep::call(id("ask"), call("confirm:1@operator"), vec![]),
            TaskStep::call(id("act"), call("workflow.delete:1@fs"), vec![]),
        ],
    );
    assert!(matches!(
        TaskRegistry::standard().check(&plan, &targets),
        Err(UnknownTask::DecisionNotSwitched { .. })
    ));
}
