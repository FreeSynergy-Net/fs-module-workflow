//! The canonical bytes of a plan are what the digest of a workflow is made of: the same plan gives the same bytes, two plans that differ in
//! any part give different bytes, and the bytes of a fixed plan never move by accident.
//!
//! Pattern: Golden-master test – two fixed plans and their bytes as hex text; a row that fails after a change of `plan_canonical.rs` or
//! `canonical.rs` says the format changed, so raise the number in `PLAN_FORMAT` and write the new pin here, knowingly.

use fs_core_command::WorkflowName;
use fs_core_value::{CheckedName as _, ContextRef};
use fs_workflow_plan::{
    Arg, CallRef, Case, Compare, FieldName, Next, PLAN_FORMAT, Plan, PlanBinding, SetPart,
    SetValue, StepAnswer, StepId, StepKindWord, TaskStep, Test, TypedValue,
};

fn id(text: &str) -> StepId {
    StepId::parse(text).expect("a step id")
}

fn call(text: &str) -> CallRef {
    CallRef::parse(text).expect("a call")
}

fn field(text: &str) -> FieldName {
    FieldName::parse(text).expect("a field name")
}

fn reference(text: &str) -> ContextRef {
    ContextRef::parse(text).expect("a reference")
}

fn plan_named(name: &str, steps: Vec<TaskStep>) -> Plan {
    Plan::new(WorkflowName::parse(name).expect("a name"), steps)
}

fn bytes_of(plan: &Plan) -> Vec<u8> {
    plan.canonical().expect("bytes")
}

fn hex(bytes: &[u8]) -> String {
    use std::fmt::Write as _;
    bytes.iter().fold(String::new(), |mut out, byte| {
        let _ = write!(out, "{byte:02x}");
        out
    })
}

const CALL: &str = "act:1.0.0@rec";

fn one_call(step_id: &str, text: &str, with: Vec<Arg>) -> Plan {
    plan_named(
        "new-task",
        vec![TaskStep::call_with(id(step_id), call(text), with)],
    )
}

/// The pin of 28.12.2026 for the format `fs-workflow-plan/3`: the bytes of the plan `one_call("one", CALL, [])`, read from the code of
/// that day (`plan_canonical.rs`, `canonical.rs`): every count and length is 8 bytes big-endian, a text is its length and its bytes, an
/// absent part is the tag 0. In order: the format name, the workflow name, four absent binding keys, one step; the step is its id, its
/// task key `call`, the call (tag 1 and the text), then no argument, no body, no case, no set part and no `then` (counts 0, tags 0).
const ONE_CALL_PIN: &str = concat!(
    "000000000000001266732d776f726b666c6f772d706c616e2f33000000000000",
    "00086e65772d7461736b00000000000000000000000100000000000000036f6e",
    "65000000000000000463616c6c01000000000000000d6163743a312e302e3040",
    "7265630000000000000000000000000000000000000000000000000000"
);

/// The pin of 28.12.2026 for a WIDE plan that holds every typed part that writes itself: the four binding keys, a literal and an input
/// reference and a step reference as arguments, a switch with an answer test, an `&&` of three tests (answer, a field test with a default,
/// answer), `at least`, `not equals`, `goto` and `end`, and two `set` steps (a typed literal and a reference).
const WIDE_PIN: &str = concat!(
    "000000000000001266732d776f726b666c6f772d706c616e2f33000000000000",
    "0009776964652d706c616e01000000000000000470726f670100000000000000",
    "064f626a65637401000000000000000664656c65746501000000000000000664",
    "6972656374000000000000000500000000000000056669727374000000000000",
    "000463616c6c01000000000000000d6163743a312e302e304072656300000000",
    "0000000200000000000000036c697401000000000000000568656c6c6f000000",
    "000000000377686f02000000000000000b2e696e7075742e7265706f00000000",
    "000000000000000000000000000000000000000000067365636f6e6400000000",
    "0000000463616c6c01000000000000000d6163743a312e302e30407265630000",
    "00000000000100000000000000047072657602000000000000000d2e73746570",
    "2e66697273742e6e000000000000000000000000000000000000000000000000",
    "0004676174650000000000000006737769746368000000000000000000000000",
    "0000000000000000000000000401000000000000000566697273740101000000",
    "00000000046b6565700300000000000000030100000000000000056669727374",
    "0302000000000000000566697273740000000000000005726561647901030101",
    "0300010000000000000005666972737402000200000000000000056669727374",
    "00000000000000016e0300000000000000030002020000000000000005666972",
    "737400000000000000036f757402010000000000000001780001000000000000",
    "00056669727374000000000000000000046b6565700000000000000003736574",
    "0000000000000000000000000000000000000000000000000001000000000000",
    "0005636f756e7401020000000000000007000000000000000004636f70790000",
    "0000000000037365740000000000000000000000000000000000000000000000",
    "00000100000000000000016d02000000000000000d2e737465702e6669727374",
    "2e6e0102"
);

fn wide_plan() -> Plan {
    let first = TaskStep::call_with(
        id("first"),
        call(CALL),
        vec![
            Arg::literal("lit", "hello"),
            Arg::reference("who", reference(".input.repo")),
        ],
    );
    let second = TaskStep::call_with(
        id("second"),
        call(CALL),
        vec![Arg::reference("prev", reference(".step.first.n"))],
    );
    let answer = |on| Test::Answer {
        of: id("first"),
        on,
    };
    let case = |test, then| Case { test, then };
    let gate = TaskStep::switch(
        id("gate"),
        vec![
            case(answer(StepAnswer::Yes), Next::Goto(id("keep"))),
            case(
                Test::And(vec![
                    answer(StepAnswer::Open),
                    Test::Field {
                        of: id("first"),
                        field: field("ready"),
                        compare: Compare::Equals(TypedValue::Flag(true)),
                        default: Some(TypedValue::Flag(false)),
                    },
                    answer(StepAnswer::No),
                ]),
                Next::Continue,
            ),
            case(
                Test::Field {
                    of: id("first"),
                    field: field("n"),
                    compare: Compare::AtLeast(3),
                    default: None,
                },
                Next::End,
            ),
            case(
                Test::Field {
                    of: id("first"),
                    field: field("out"),
                    compare: Compare::NotEquals(TypedValue::Text("x".to_owned())),
                    default: None,
                },
                Next::Goto(id("first")),
            ),
        ],
    );
    let set = |name: &str, step_id: &str, value| {
        let mut step = TaskStep::bare(id(step_id), StepKindWord::parse("set").expect("a key"));
        step.set = Some(SetPart {
            field: field(name),
            value,
        });
        step
    };
    let keep = set("count", "keep", SetValue::Literal(TypedValue::Whole(7)));
    let copy = set("m", "copy", SetValue::Reference(reference(".step.first.n"))).then(Next::End);
    let mut plan = plan_named("wide-plan", vec![first, second, gate, keep, copy]);
    plan.binding = PlanBinding {
        program: Some("prog".to_owned()),
        kind: Some("Object".to_owned()),
        word: Some("delete".to_owned()),
        variant: Some("direct".to_owned()),
    };
    plan
}

#[test]
fn the_format_is_named_first_and_the_name_of_it_is_the_one_of_the_pin() {
    assert_eq!(PLAN_FORMAT, "fs-workflow-plan/3");
    let bytes = bytes_of(&one_call("one", CALL, Vec::new()));
    let mut head = Vec::new();
    let length = u64::try_from(PLAN_FORMAT.len()).expect("a length");
    head.extend_from_slice(&length.to_be_bytes());
    head.extend_from_slice(PLAN_FORMAT.as_bytes());
    assert!(bytes.starts_with(&head));
}

#[test]
fn the_bytes_of_a_fixed_plan_are_a_golden_value() {
    let plan = one_call("one", CALL, Vec::new());
    assert_eq!(hex(&bytes_of(&plan)), ONE_CALL_PIN);
    assert_eq!(bytes_of(&plan), bytes_of(&plan.clone()), "every time");
}

#[test]
fn the_bytes_of_a_wide_plan_are_a_golden_value() {
    assert_eq!(hex(&bytes_of(&wide_plan())), WIDE_PIN);
}

#[test]
fn a_changed_call_version_or_namespace_or_function_changes_the_bytes() {
    let base = bytes_of(&one_call("one", CALL, Vec::new()));
    for other in ["act:1.0.1@rec", "act:1.0.0@other", "do-it:1.0.0@rec"] {
        assert_ne!(
            base,
            bytes_of(&one_call("one", other, Vec::new())),
            "{other}"
        );
    }
}

#[test]
fn a_changed_step_id_or_order_or_count_changes_the_bytes() {
    let step = |name: &str| TaskStep::call_with(id(name), call(CALL), Vec::new());
    let of = |names: &[&str]| {
        bytes_of(&plan_named(
            "new-task",
            names.iter().map(|n| step(n)).collect(),
        ))
    };
    assert_ne!(of(&["one"]), of(&["one", "two"]), "the count");
    assert_ne!(of(&["one", "two"]), of(&["two", "one"]), "the order");
    assert_ne!(of(&["one"]), of(&["uno"]), "the id");
    assert_ne!(of(&["one"]), of(&["One"]), "the case of the id");
}

#[test]
fn a_changed_argument_changes_the_bytes_and_a_text_never_runs_into_the_next() {
    let with =
        |path: &str, text: &str| bytes_of(&one_call("one", CALL, vec![Arg::literal(path, text)]));
    let none = bytes_of(&one_call("one", CALL, Vec::new()));
    assert_ne!(
        with("ab", "c"),
        with("a", "bc"),
        "the split between the path and the value counts"
    );
    assert_ne!(with("a", "b"), with("a", "c"), "the value");
    assert_ne!(with("a", "b"), with("c", "b"), "the path");
    assert_ne!(with("a", "b"), none, "an argument against none");
    let two = |first: (&str, &str), second: (&str, &str)| {
        bytes_of(&one_call(
            "one",
            CALL,
            vec![
                Arg::literal(first.0, first.1),
                Arg::literal(second.0, second.1),
            ],
        ))
    };
    assert_ne!(
        two(("a", "b"), ("c", "d")),
        two(("c", "d"), ("a", "b")),
        "the order of the arguments"
    );
}
