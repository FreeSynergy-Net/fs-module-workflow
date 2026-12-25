//! `Arg`: the shape of a `with` argument. A literal, an input reference and a context reference are three different things, even when a
//! literal is written like a reference; `Debug` names the reference and never more than the flow file holds.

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
