//! Pattern: Conformance test – every typed part of a step comes back equal from its wire text.

use fs_kernel_decision::Answer;
use fs_kernel_types::CheckedName as _;
use fs_workflow::{
    Arg, Case, Compare, ContextRef, FieldName, InputRef, MetadataValue, Next, SetPart, SetValue,
    Step, StepId, Test,
};

use crate::wire::{step_from_wire, step_to_wire};

#[test]
fn every_typed_part_of_a_step_comes_back_equal() {
    let mut step = Step::new(StepId::parse("one").expect("id"));
    step.with = vec![
        Arg::literal("a", "text"),
        Arg::input("b", InputRef::parse("${ .input.id }").expect("ref")),
        Arg::context("c", ContextRef::parse("${ $context.x.n }").expect("ref")),
    ];
    step.body = vec![StepId::parse("two").expect("id")];
    let of = StepId::parse("x").expect("id");
    step.cases = vec![
        Case {
            test: Test::And(vec![
                Test::Answer {
                    of: of.clone(),
                    on: Answer::Open,
                },
                Test::Field {
                    of: of.clone(),
                    field: FieldName::parse("n").expect("field"),
                    compare: Compare::AtLeast(3),
                    default: Some(MetadataValue::Whole(0)),
                },
            ]),
            then: Next::Goto(of.clone()),
        },
        Case {
            test: Test::Field {
                of,
                field: FieldName::parse("s").expect("field"),
                compare: Compare::NotEquals(MetadataValue::Text("t".into())),
                default: None,
            },
            then: Next::Continue,
        },
    ];
    step.set = Some(SetPart {
        field: FieldName::parse("k").expect("field"),
        value: SetValue::Literal(MetadataValue::Flag(true)),
    });
    step.then = Some(Next::End);
    step.unread_parts = vec!["with".to_owned()];
    let back = step_from_wire(&step_to_wire(&step)).expect("reads");
    assert_eq!(back, step);
}
