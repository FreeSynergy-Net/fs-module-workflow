//! The Act path reads exactly one shape of command and refuses everything else with a stable code.

use fs_core_command::{
    Command, FrontendName, Mode, Param, ParamList, ParamName, Target, WorkflowName, encode,
};
use fs_core_value::{CheckedName as _, CommandWord, ModuleName, ProgramName};
use fs_workflow_act::{ActRefusal, DeclaredInput, read_act, workflow_of};

fn optional(names: &[&str]) -> Vec<DeclaredInput> {
    names
        .iter()
        .map(|n| DeclaredInput::optional(ParamName::parse(n).expect("a name")))
        .collect()
}

const SUBJECT_ID: &str = "0193a5c0-7d3e-7000-8000-000000000001";

fn workflow(name: &str) -> Target {
    Target::Workflow {
        name: WorkflowName::parse(name).expect("a workflow name"),
    }
}

fn bytes(mode: Mode, target: Target, params: &[(&str, &str)]) -> Vec<u8> {
    let params = params
        .iter()
        .map(|(n, v)| {
            (
                ParamName::parse(&if *n == "subject" {
                    (*n).to_owned()
                } else {
                    format!("input-{n}")
                })
                .expect("a name"),
                Param::Text((*v).to_owned()),
            )
        })
        .collect();
    encode(&Command::new(mode, target, params).expect("a command")).expect("bytes")
}

#[test]
fn a_dotted_shipped_flow_with_declared_inputs_starts() {
    let wire = bytes(
        Mode::Act,
        workflow("object.create.direct"),
        &[("subject", SUBJECT_ID), ("title", "Buy milk")],
    );
    let start = read_act(&wire, &optional(&["title", "subject"])).expect("reads");
    assert_eq!(start.workflow.as_str(), "object.create.direct");
    assert_eq!(start.subject.expect("a subject").to_string(), SUBJECT_ID);
    let inputs: Vec<_> = start
        .inputs
        .iter()
        .map(|(n, v)| (n.as_str(), v.as_str()))
        .collect();
    assert_eq!(inputs, [("title", "Buy milk")]);
}

#[test]
fn a_command_without_parameters_starts() {
    let wire = bytes(Mode::Act, workflow("object.archive.direct"), &[]);
    let start = read_act(&wire, &optional(&[])).expect("reads");
    assert!(start.subject.is_none() && start.inputs.is_empty());
    assert_eq!(
        workflow_of(&wire).expect("named").as_str(),
        "object.archive.direct"
    );
}

#[test]
fn an_undeclared_parameter_is_refused_and_so_is_subject_when_not_declared() {
    let wire = bytes(
        Mode::Act,
        workflow("object.create.direct"),
        &[("extra", "1")],
    );
    assert_eq!(
        read_act(&wire, &optional(&["title"])),
        Err(ActRefusal::UndeclaredInput)
    );
    let wire = bytes(
        Mode::Act,
        workflow("object.create.direct"),
        &[("subject", SUBJECT_ID)],
    );
    assert_eq!(
        read_act(&wire, &optional(&["title"])),
        Err(ActRefusal::UndeclaredInput)
    );
}

#[test]
fn a_subject_that_is_not_an_object_id_is_refused() {
    for bad in [
        "",
        "task",
        "0193a5c0-7d3e-4000-8000-000000000001",
        "00000000-0000-0000-0000-000000000000",
    ] {
        let wire = bytes(
            Mode::Act,
            workflow("object.update.direct"),
            &[("subject", bad)],
        );
        assert_eq!(
            read_act(&wire, &optional(&["subject"])),
            Err(ActRefusal::BadSubject),
            "{bad:?}"
        );
    }
}

#[test]
fn a_render_and_a_target_that_is_not_a_workflow_are_refused() {
    let wire = bytes(Mode::Render, workflow("object.create.direct"), &[]);
    assert_eq!(read_act(&wire, &optional(&[])), Err(ActRefusal::NotAct));
    assert_eq!(workflow_of(&wire), Err(ActRefusal::NotAct));
    let word = Target::Word {
        module: ModuleName::parse("tasks").expect("module"),
        word: CommandWord::parse("create").expect("word"),
    };
    let wire = bytes(Mode::Act, word, &[]);
    assert_eq!(
        read_act(&wire, &optional(&[])),
        Err(ActRefusal::NotWorkflow)
    );
    let program = Target::Program {
        name: ProgramName::parse("tasks").expect("program"),
        frontend: Some(FrontendName::parse("window").expect("frontend")),
    };
    let wire = bytes(Mode::Act, program, &[]);
    assert_eq!(workflow_of(&wire), Err(ActRefusal::NotWorkflow));
}

#[test]
fn bytes_that_are_not_a_command_are_refused_and_the_codes_are_stable() {
    let good = bytes(Mode::Act, workflow("object.create.direct"), &[]);
    for broken in [&[][..], &[0xff, 0x01][..], &good[..good.len() - 1]] {
        assert_eq!(read_act(broken, &optional(&[])), Err(ActRefusal::Syntax));
    }
    let codes: Vec<_> = [
        ActRefusal::Syntax,
        ActRefusal::NotAct,
        ActRefusal::NotWorkflow,
        ActRefusal::UndeclaredInput,
        ActRefusal::BadSubject,
        ActRefusal::MissingInput,
        ActRefusal::ListInput,
    ]
    .map(ActRefusal::code)
    .into();
    assert_eq!(
        codes,
        [
            "command-syntax",
            "not-act",
            "not-workflow",
            "input-undeclared",
            "subject-bad",
            "input-missing",
            "input-list"
        ]
    );
}

#[test]
fn a_refusal_shows_its_code_and_is_an_error() {
    let refusal = ActRefusal::UndeclaredInput;
    assert_eq!(refusal.to_string(), "input-undeclared");
    let _: &dyn std::error::Error = &refusal;
}

#[test]
fn a_required_input_that_is_absent_is_refused_before_a_run_exists() {
    let required = vec![
        DeclaredInput::required(ParamName::parse("title").expect("a name")),
        DeclaredInput::optional(ParamName::parse("note").expect("a name")),
    ];
    let wire = bytes(
        Mode::Act,
        workflow("object.create.direct"),
        &[("note", "n")],
    );
    assert_eq!(read_act(&wire, &required), Err(ActRefusal::MissingInput));
    let wire = bytes(
        Mode::Act,
        workflow("object.create.direct"),
        &[("title", "t")],
    );
    assert!(read_act(&wire, &required).is_ok());
}

#[test]
fn the_subject_name_parses() {
    assert_eq!(
        fs_workflow_act::subject_name().as_str(),
        fs_workflow_act::SUBJECT
    );
}

#[test]
fn an_input_that_is_a_list_is_refused_a_text_is_all_an_act_takes() {
    let declared = vec![DeclaredInput::required(
        ParamName::parse("title").expect("a name"),
    )];
    let list = ParamList::new(vec!["a".to_owned(), "b".to_owned()]).expect("a list");
    let command = Command::new(
        Mode::Act,
        workflow("object.create.direct"),
        vec![(
            ParamName::parse("title").expect("a name"),
            Param::List(list),
        )],
    )
    .expect("a command");
    let wire = encode(&command).expect("bytes");
    assert_eq!(read_act(&wire, &declared), Err(ActRefusal::ListInput));
}

#[test]
fn an_input_rides_as_input_dash_name_and_a_plain_name_is_refused() {
    let declared = vec![
        DeclaredInput::required(ParamName::parse("title").expect("a name")),
        DeclaredInput::optional(ParamName::parse("subject").expect("a name")),
    ];
    // The plain name `title` is not an input of the start: it could meet the subject or a key of the command.
    let plain = Command::new(
        Mode::Act,
        workflow("object.create.direct"),
        vec![(
            ParamName::parse("title").expect("a name"),
            Param::Text("t".to_owned()),
        )],
    )
    .expect("a command");
    let wire = encode(&plain).expect("bytes");
    assert_eq!(read_act(&wire, &declared), Err(ActRefusal::UndeclaredInput));
    // An input called `subject` rides as `input-subject` and never becomes the subject.
    let sneaky = bytes(
        Mode::Act,
        workflow("object.create.direct"),
        &[("title", "t"), ("subject", SUBJECT_ID)],
    );
    let start = read_act(&sneaky, &declared).expect("reads");
    assert!(start.subject.is_some());
    let as_input = Command::new(
        Mode::Act,
        workflow("object.create.direct"),
        vec![(
            ParamName::parse("input-subject").expect("a name"),
            Param::Text(SUBJECT_ID.to_owned()),
        )],
    )
    .expect("a command");
    let wire = encode(&as_input).expect("bytes");
    assert_eq!(read_act(&wire, &declared), Err(ActRefusal::UndeclaredInput));
}
