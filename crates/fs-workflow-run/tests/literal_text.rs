//! `Arg::literal_text`: the typed answer for a writer. A literal gives its text byte for byte; an input or context reference gives `None`
//! (a reference is never a literal, whatever its shown text looks like).

use fs_workflow::{ContextRef, InputRef};
use fs_workflow_run::Arg;

#[test]
fn a_literal_gives_its_text_byte_for_byte() {
    let text = "say \"hi\" \\ a = b\nnext line";
    assert_eq!(Arg::literal("p", text).literal_text(), Some(text));
}

#[test]
fn a_reference_is_no_literal_even_when_a_literal_looks_like_one() {
    let input = Arg::input("p", InputRef::parse("${ .input.repo }").unwrap());
    assert_eq!(input.literal_text(), None);
    let context = Arg::context("p", ContextRef::parse("${ $context.check.round }").unwrap());
    assert_eq!(context.literal_text(), None);
    // a literal that merely reads like a reference is still a literal: the type decides, not the text
    assert_eq!(
        Arg::literal("p", "${ .input.repo }").literal_text(),
        Some("${ .input.repo }")
    );
}
