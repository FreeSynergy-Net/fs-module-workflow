//! The call step: the same bytes as the command line, texts and lists, references to the context, and every refusal.
//!
//! Pattern: Conformance rows (the surfaces-workflow-step and surfaces-list-workflow-step rows of the format side).

use fs_core_command::{Command, Mode, Param, ParamList, ParamName, encode};
use fs_core_format_command_line::parse as command_line;
use fs_core_value::ContextRef;
use fs_workflow_notation::{Arg, Problem, WorkflowError, read_call_step};

fn problem(text: &str) -> Problem {
    read_call_step(text).expect_err(text).problem().clone()
}

fn no_context(_: &ContextRef) -> Option<Param> {
    None
}

fn command(text: &str) -> Command {
    read_call_step(text).unwrap().command(no_context).unwrap()
}

fn name(text: &str) -> ParamName {
    ParamName::parse(text).unwrap()
}

fn list(items: &[&str]) -> Param {
    Param::List(ParamList::new(items.iter().map(|i| (*i).to_owned()).collect()).unwrap())
}

#[test]
fn w1_a_step_gives_the_same_command_as_the_command_line() {
    let from_line = command_line([
        "fs:tasks.sync?programs.item=a&programs.item=b&since=3",
        "--act",
    ])
    .unwrap();
    let from_step =
        command("call = \"sync:1@tasks\"\n[with]\nprograms = [\"a\", \"b\"]\nsince = \"3\"\n");
    assert_eq!(from_step, from_line);
    assert_eq!(
        encode(&from_step).unwrap(),
        encode(&from_line).unwrap(),
        "the same canonical bytes"
    );
    assert_eq!(from_step.mode(), Mode::Act);
}

#[test]
fn w2_a_step_without_arguments_is_the_command_without_parameters() {
    let from_line = command_line(["fs:tasks.sync", "--act"]).unwrap();
    assert_eq!(command("call = \"sync:1@tasks\"\n"), from_line);
    assert_eq!(command("call = \"sync:1@tasks\"\n[with]\n"), from_line);
}

#[test]
fn w3_the_empty_list_is_the_empty_list_and_differs_from_no_parameter() {
    let empty = command("call = \"sync:1@tasks\"\n[with]\nprograms = []\n");
    let absent = command("call = \"sync:1@tasks\"\n");
    assert_ne!(empty, absent);
    assert_ne!(encode(&empty).unwrap(), encode(&absent).unwrap());
    assert_eq!(empty.params(), [(name("programs"), list(&[]))]);
    let from_line = command_line(["fs:tasks.sync?programs.item=", "--act"]).unwrap();
    assert_eq!(empty, from_line, "the empty marker of the command line");
}

#[test]
fn w4_the_order_of_a_list_is_kept() {
    let ab = command("call = \"sync:1@tasks\"\n[with]\np = [\"a\", \"b\"]\n");
    let ba = command("call = \"sync:1@tasks\"\n[with]\np = [\"b\", \"a\"]\n");
    assert_ne!(encode(&ab).unwrap(), encode(&ba).unwrap());
    assert_eq!(ab.params(), [(name("p"), list(&["a", "b"]))]);
}

#[test]
fn w5_an_empty_item_and_a_non_text_item_are_refused() {
    let empty = read_call_step("call = \"sync:1@tasks\"\n[with]\np = [\"a\", \"\"]\n").unwrap_err();
    assert!(matches!(empty.problem(), Problem::Command(_)), "{empty}");
    assert_eq!(empty.place(), Some("p"));
    for bad in [
        "[1]",
        "[true]",
        "[[\"a\"]]",
        "[{ x = \"a\" }]",
        "[\"a\", 2]",
    ] {
        let text = format!("call = \"sync:1@tasks\"\n[with]\np = {bad}\n");
        assert_eq!(problem(&text), Problem::ListItemNotText, "{bad}");
    }
}

#[test]
fn w6_an_argument_that_is_no_text_or_list_is_refused() {
    for bad in ["1", "true", "1.5", "{ a = \"b\" }", "1979-05-27"] {
        let text = format!("call = \"sync:1@tasks\"\n[with]\np = {bad}\n");
        assert_eq!(problem(&text), Problem::NotTextOrList, "{bad}");
    }
}

#[test]
fn w7_a_reference_is_a_reference_and_is_resolved_by_the_caller() {
    let step = read_call_step(
        "call = \"sync:1@tasks\"\n[with]\nnote = \"${ $context.fetch.title }\"\nplain = \"${ not a reference\"\n",
    )
    .unwrap();
    let [
        (_, Arg::Context(reference)),
        (_, Arg::Literal(Param::Text(plain))),
    ] = step.args()
    else {
        panic!("{:?}", step.args());
    };
    assert_eq!(reference.text(), ".step.fetch.title");
    assert_eq!(plain, "${ not a reference");
    let resolved = step
        .command(|r| Some(Param::Text(r.text().replace('.', "-"))))
        .unwrap();
    assert_eq!(
        resolved.params()[0],
        (name("note"), Param::Text("-step-fetch-title".to_owned()))
    );
    let refused = step.command(no_context).unwrap_err();
    assert_eq!(refused.problem(), &Problem::ContextUnresolved);
    assert_eq!(refused.place(), Some("note"));
}

#[test]
fn w8_a_reference_that_starts_like_one_but_is_not_well_formed_is_refused() {
    for bad in [
        "${ $context.fetch }",
        "${ $input.fetch.title }",
        "${ $context..title }",
        "${ $context.fe tch.title }",
        "${}",
    ] {
        let text = format!("call = \"sync:1@tasks\"\n[with]\nnote = \"{bad}\"\n");
        assert_eq!(problem(&text), Problem::ContextForm, "{bad}");
    }
}

#[test]
fn w9_the_call_text_is_read_by_one_scanner_and_names_only_a_word_a_version_and_a_module() {
    for (bad, want) in [
        ("sync@tasks", Problem::CallForm),
        ("sync:1", Problem::CallForm),
        ("Sync:1@tasks", Problem::CallWord),
        ("sync:1@Tasks", Problem::CallModule),
        ("${ $context.a.b }:1@tasks", Problem::CallWord),
        ("sync:@tasks", Problem::CallVersion),
        ("sync:1 2@tasks", Problem::CallVersion),
    ] {
        assert_eq!(problem(&format!("call = \"{bad}\"\n")), want, "{bad}");
    }
    let step = read_call_step("call = \"run-status:0.0.18@workflow\"\n").unwrap();
    assert_eq!(step.call().version(), "0.0.18");
}

#[test]
fn w10_the_shape_of_the_step_is_refused_when_wrong() {
    assert_eq!(problem(""), Problem::NoCall);
    assert_eq!(problem("call = 1\n"), Problem::CallNotText);
    assert_eq!(
        problem("call = \"sync:1@tasks\"\nwith = \"x\"\n"),
        Problem::WithNotTable
    );
    assert_eq!(
        problem("call = \"sync:1@tasks\"\nthen = \"end\"\n"),
        Problem::KeyUnknown
    );
    assert_eq!(
        problem("call = \"sync:1@tasks\"\n[with]\nBad = \"x\"\n"),
        Problem::ParamName
    );
    assert_eq!(
        problem("call = \"a:1@b\"\ncall = \"c:1@d\"\n"),
        Problem::NotToml
    );
    assert_eq!(problem("not toml ["), Problem::NotToml);
    let long = format!("call = \"sync:1@tasks\"\n# {}\n", "x".repeat(70_000));
    assert_eq!(problem(&long), Problem::StepTooLong);
}

#[test]
fn w11_a_refusal_names_the_place_and_is_the_workflow_syntax_refusal() {
    let error: WorkflowError =
        read_call_step("call = \"sync:1@tasks\"\n[with]\np = [1]\n").unwrap_err();
    let refusal = error.refusal();
    assert!(refusal.detail.as_deref().unwrap().contains("`p`"));
}

#[test]
fn w12_a_standards_name_in_the_call_is_the_canonical_word_and_gives_the_same_bytes() {
    let from_line = command_line(["fs:tasks.create?title=x", "--act"]).unwrap();
    for function in ["createItem", "createitem", "CREATEITEM", "create"] {
        let step = format!("call = \"{function}:1@tasks\"\n[with]\ntitle = \"x\"\n");
        let from_step = command(&step);
        assert_eq!(
            encode(&from_step).unwrap(),
            encode(&from_line).unwrap(),
            "{function}"
        );
    }
    // A name that is neither a standard's name nor a command word is still refused.
    assert_eq!(
        problem("call = \"Create_Item:1@tasks\"\n"),
        Problem::CallWord
    );
}

#[test]
fn w13_the_core_spellings_of_a_reference_are_read_and_give_the_core_type() {
    let step = read_call_step(
        "call = \"sync:1@tasks\"\n[with]\na = \"${ .subject }\"\nb = \"${ .input.title }\"\nc = \"${ .step.fetch.title.first }\"\nd = \"${ $context.fetch.title.first }\"\n",
    )
    .unwrap();
    let texts: Vec<String> = step
        .args()
        .iter()
        .map(|(_, arg)| match arg {
            Arg::Context(reference) => reference.text(),
            Arg::Literal(_) => panic!("a reference was expected"),
        })
        .collect();
    assert_eq!(
        texts,
        [
            ".subject",
            ".input.title",
            ".step.fetch.title.first",
            ".step.fetch.title.first"
        ]
    );
}
