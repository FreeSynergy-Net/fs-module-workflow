//! The plan check of the decision steps: a switch steers only on a declared operator, and it leaves nowhere open.

mod support;

use fs_core_command::WorkflowName;
use fs_core_value::{CheckedName as _, CommandWord, KindName, ModuleName};
use fs_workflow_runner::{
    CaseRow, CommandDeclaration, CommandDeclarations, DecisionRefused, FlowRow, OutcomeKind,
    PlanRows, StepRow, TestKind, TestRow, check_decisions,
};

/// `ask` is a declared operator, `make` is an ordinary word.
struct Words;

impl CommandDeclarations for Words {
    fn declaration(&self, _module: &ModuleName, word: &CommandWord) -> Option<CommandDeclaration> {
        let outcome = match word.as_str() {
            "ask" => true,
            "make" => false,
            _ => return None,
        };
        Some(CommandDeclaration {
            word: word.clone(),
            kind: KindName::parse("Task").unwrap(),
            activity: "View".to_owned(),
            outcome,
            human_only: false,
            ai_forbidden: false,
        })
    }
}

fn call(id: &str, word: &str) -> StepRow {
    StepRow {
        id: id.to_owned(),
        task: "call".to_owned(),
        module: Some(ModuleName::parse("decisions").unwrap()),
        word: Some(CommandWord::parse(word).unwrap()),
        flow: FlowRow::Continue,
        operator: None,
        seat: None,
    }
}

fn switch(id: &str) -> StepRow {
    StepRow {
        id: id.to_owned(),
        task: "switch".to_owned(),
        module: None,
        word: None,
        flow: FlowRow::End,
        operator: None,
        seat: None,
    }
}

fn case(step: &str, key: &str) -> CaseRow {
    CaseRow {
        step: step.to_owned(),
        key: key.to_owned(),
        flow: FlowRow::End,
    }
}

fn answer(case_key: &str, of: &str, kind: OutcomeKind) -> TestRow {
    TestRow {
        case_key: case_key.to_owned(),
        of: of.to_owned(),
        kind: TestKind::Answer(kind),
    }
}

fn rows(first: &str, cases: Vec<CaseRow>, tests: Vec<TestRow>) -> PlanRows {
    PlanRows {
        name: WorkflowName::parse("object.decide").unwrap(),
        program: None,
        kind: None,
        word: None,
        variant: None,
        steps: vec![call("q", first), switch("sw")],
        arguments: Vec::new(),
        cases,
        tests,
        members: 0,
        unread: Vec::new(),
    }
}

fn four() -> (Vec<CaseRow>, Vec<TestRow>) {
    (
        vec![
            case("sw", "a"),
            case("sw", "b"),
            case("sw", "c"),
            case("sw", "d"),
        ],
        vec![
            answer("a", "q", OutcomeKind::Yes),
            answer("b", "q", OutcomeKind::No),
            answer("c", "q", OutcomeKind::Nothing),
            answer("d", "q", OutcomeKind::NotYet),
        ],
    )
}

#[test]
fn a_switch_naming_the_four_kinds_over_a_declared_operator_is_accepted() {
    let (cases, tests) = four();
    assert_eq!(check_decisions(&rows("ask", cases, tests), &Words), Ok(()));
}

#[test]
fn an_ordinary_word_never_steers_a_switch() {
    let (cases, tests) = four();
    let refused = check_decisions(&rows("make", cases, tests), &Words);
    assert_eq!(
        refused,
        Err(DecisionRefused::NotAnOperator {
            step: "sw".to_owned()
        })
    );
    assert_eq!(refused.unwrap_err().code(), "not-an-operator");
}

#[test]
fn a_test_of_a_step_that_is_unknown_later_or_no_call_is_not_an_operator() {
    for of in ["nowhere", "sw"] {
        let (cases, mut tests) = four();
        tests[0].of = of.to_owned();
        assert_eq!(
            check_decisions(&rows("ask", cases, tests), &Words),
            Err(DecisionRefused::NotAnOperator {
                step: "sw".to_owned()
            }),
            "{of}"
        );
    }
    // A word the module does not declare at all.
    let (cases, tests) = four();
    assert!(matches!(
        check_decisions(&rows("ghost", cases, tests), &Words),
        Err(DecisionRefused::NotAnOperator { .. })
    ));
}

#[test]
fn a_missing_kind_without_otherwise_is_refused_naming_the_kinds() {
    let (mut cases, mut tests) = four();
    cases.pop();
    tests.pop();
    let refused = check_decisions(&rows("ask", cases, tests), &Words);
    assert_eq!(
        refused,
        Err(DecisionRefused::SwitchIncomplete {
            step: "sw".to_owned(),
            missing: vec![OutcomeKind::NotYet]
        })
    );
    assert_eq!(refused.unwrap_err().code(), "switch-incomplete");
}

#[test]
fn an_otherwise_case_makes_the_switch_total() {
    let cases = vec![case("sw", "a"), case("sw", "rest")];
    let tests = vec![answer("a", "q", OutcomeKind::Yes)];
    assert_eq!(check_decisions(&rows("ask", cases, tests), &Words), Ok(()));
}

#[test]
fn a_case_of_two_tests_does_not_cover_a_kind_alone() {
    let (mut cases, mut tests) = four();
    // The `no` arm also needs a second test: it no longer covers `no` on its own.
    tests.push(answer("b", "q", OutcomeKind::Yes));
    cases.truncate(4);
    assert_eq!(
        check_decisions(&rows("ask", cases, tests), &Words),
        Err(DecisionRefused::SwitchIncomplete {
            step: "sw".to_owned(),
            missing: vec![OutcomeKind::No]
        })
    );
}

#[test]
fn the_words_are_the_four_kinds_and_open_is_gone() {
    for (word, kind) in [
        ("yes", OutcomeKind::Yes),
        ("no", OutcomeKind::No),
        ("nothing", OutcomeKind::Nothing),
        ("not-yet", OutcomeKind::NotYet),
    ] {
        assert_eq!(OutcomeKind::parse(word), Some(kind));
    }
    assert_eq!(OutcomeKind::parse("open"), None);
    assert_eq!(OutcomeKind::parse("Yes"), None);
}

#[test]
fn the_four_kinds_must_be_asked_of_one_step() {
    let mut r = rows("ask", Vec::new(), Vec::new());
    r.steps.insert(1, call("q2", "ask"));
    let (cases, mut tests) = four();
    tests[2].of = "q2".to_owned();
    tests[3].of = "q2".to_owned();
    r.cases = cases;
    r.tests = tests;
    let refused = check_decisions(&r, &Words);
    assert_eq!(
        refused,
        Err(DecisionRefused::MixedSubjects {
            step: "sw".to_owned()
        })
    );
    assert_eq!(refused.unwrap_err().code(), "switch-mixed-subjects");
}

#[test]
fn a_kind_named_twice_alone_is_refused() {
    let (mut cases, mut tests) = four();
    cases.push(case("sw", "e"));
    tests.push(answer("e", "q", OutcomeKind::Yes));
    let refused = check_decisions(&rows("ask", cases, tests), &Words);
    assert_eq!(
        refused,
        Err(DecisionRefused::RepeatedKind {
            step: "sw".to_owned(),
            kind: OutcomeKind::Yes
        })
    );
    assert_eq!(refused.unwrap_err().code(), "switch-repeated-kind");
}
