//! The importer fills the typed parts of a step (`with`, `do`, `switch`, `set`, `then`); a part outside the closed shapes is named in
//! `unread_parts` and stays whole in the raw part (lossless, never guessed).

use fs_kernel_types::BasicValue as _;
use fs_workflow::{Arg, Compare, Next, Test};
use fs_workflow_import_swf::Walker;

fn step_of(task: &str) -> fs_workflow::Step {
    let text = format!(
        "document:\n  dsl: 1.0.3\n  namespace: freesynergy.net\n  name: sample\n  version: 0.0.1\ndo:\n  - one:\n{task}"
    );
    let walked = Walker.walk(&text, "sample.yaml").expect("walks").workflow;
    walked.steps().first().expect("a step").clone()
}

#[test]
fn the_closed_parts_fill_the_typed_fields() {
    let step = step_of(
        "      call: a:1@fs\n      with:\n        n: 2\n        who: '${ .input.id }'\n      then: end\n",
    );
    assert_eq!(
        step.with,
        [
            Arg::literal("n", "2"),
            Arg::input(
                "who",
                fs_workflow::InputRef::parse("${ .input.id }").expect("ref")
            )
        ]
    );
    assert_eq!(step.then, Some(Next::End));
    assert_eq!(step.unread_parts, Vec::<String>::new());
    let switch = step_of(
        "      switch:\n        - a:\n            when: '${ $context.x.answer == \"yes\" && $context.x.n >= 3 }'\n            then: end\n",
    );
    assert!(matches!(&switch.cases[0].test, Test::And(parts) if parts.len() == 2));
    assert!(
        matches!(&switch.cases[0].test, Test::And(p) if matches!(&p[1], Test::Field { compare: Compare::AtLeast(3), .. }))
    );
}

#[test]
fn a_part_outside_the_closed_shapes_is_named_and_kept_whole() {
    let step = step_of("      call: a:1@fs\n      with:\n        id: '${ .id }'\n");
    assert_eq!(step.unread_parts, ["with"]);
    assert_eq!(step.with, Vec::<Arg>::new());
    assert!(step.foreign[0].source().canonical().contains("${ .id }"));
}

#[test]
fn an_arm_with_an_unknown_key_is_unread() {
    let step = step_of(
        "      switch:\n        - a:\n            when: '${ $context.x.answer == \"yes\" }'\n            then: end\n            extra: 1\n",
    );
    assert_eq!(step.unread_parts, ["switch"]);
    assert_eq!(step.cases, Vec::<fs_workflow::Case>::new());
}
