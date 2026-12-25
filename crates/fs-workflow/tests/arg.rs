//! `Arg`: the shape of a `with` argument. A literal, an input reference and a context reference are three different things, even when a
//! literal is written like a reference; `Debug` names the reference and never more than the flow file holds.

use fs_kernel_types::CheckedName as _;
use fs_workflow::{Arg, ContextRef, InputRef};

#[test]
fn a_literal_written_like_a_reference_is_still_a_literal() {
    let text = "${ .input.repo }";
    let literal = Arg::literal("p", text);
    let input = Arg::input("p", InputRef::parse(text).expect("a reference"));
    assert_eq!(literal.literal_text(), Some(text));
    assert_eq!(input.literal_text(), None);
    assert_ne!(literal, input, "the kind is part of the argument");
    assert_eq!(literal.shown(), input.shown(), "both show the same text");
}

#[test]
fn only_an_input_counts_as_a_reference_and_only_a_context_names_a_step() {
    let context = Arg::context(
        "p",
        ContextRef::parse("${ $context.check.round }").expect("a reference"),
    );
    let input = Arg::input(
        "p",
        InputRef::parse("${ .input.repo }").expect("a reference"),
    );
    let literal = Arg::literal("p", "x");
    assert_eq!(
        [
            literal.references(),
            input.references(),
            context.references()
        ],
        [0, 1, 0]
    );
    assert_eq!(
        context.context_step().map(ToString::to_string),
        Some("check".to_owned())
    );
    assert!(input.context_step().is_none() && literal.context_step().is_none());
}

#[test]
fn debug_and_display_are_the_name_and_the_written_value() {
    let arg = Arg::input(
        "repo",
        InputRef::parse("${ .input.repo }").expect("a reference"),
    );
    assert_eq!(format!("{arg:?}"), "repo = ${ .input.repo }");
    assert_eq!(format!("{arg}"), format!("{arg:?}"));
}

#[test]
fn every_part_writes_itself_with_its_own_tags() {
    use fs_workflow::{Canonical, CanonicalOut, Next, StepId};
    fn bytes(part: &dyn Canonical) -> Vec<u8> {
        let mut out = CanonicalOut::new();
        part.write(&mut out);
        out.finish().expect("a known kind")
    }
    let literal = Arg::literal("p", "${ .input.repo }");
    let input = Arg::input(
        "p",
        InputRef::parse("${ .input.repo }").expect("a reference"),
    );
    assert_ne!(
        bytes(&literal),
        bytes(&input),
        "a literal and a reference that print the same differ"
    );
    assert_eq!(bytes(&Next::End), [2]);
    assert_eq!(bytes(&Next::Continue), [0]);
    let goto = Next::Goto(StepId::parse("a").expect("a step id"));
    assert_eq!(bytes(&goto)[0], 1);
}
