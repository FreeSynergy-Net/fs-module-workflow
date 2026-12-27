//! The columns of an argument row become a typed source in one place; a reference has one spelling and a row names one column.

use fs_core_value::{ContextRef, ValueProblem};
use fs_workflow_runner::{
    ColumnRefused, SeatRefused, SourceRow, seat_from_column, source_from_columns,
};

#[test]
fn a_literal_column_is_a_literal_even_when_it_looks_like_a_reference() {
    assert_eq!(
        source_from_columns(Some(".input.title"), None),
        Ok(SourceRow::Literal(".input.title".to_owned()))
    );
}

#[test]
fn the_three_roots_of_a_reference_column_are_read_typed() {
    for text in [
        ".subject",
        ".input.title",
        ".step.make.id",
        ".step.make.a.b",
    ] {
        let read = source_from_columns(None, Some(text)).expect("a source");
        assert_eq!(read, SourceRow::Context(ContextRef::parse(text).unwrap()));
        let SourceRow::Context(reference) = read else {
            panic!("a context");
        };
        assert_eq!(
            reference.text(),
            text,
            "the canonical text is the written text"
        );
    }
}

#[test]
fn both_columns_or_none_is_refused_and_an_empty_text_is_not_unset() {
    assert_eq!(
        source_from_columns(Some("x"), Some(".subject")),
        Err(ColumnRefused::Both)
    );
    assert_eq!(source_from_columns(None, None), Err(ColumnRefused::Neither));
    assert_eq!(
        source_from_columns(None, Some("")),
        Err(ColumnRefused::BadReference(ValueProblem::Empty))
    );
}

#[test]
fn a_second_spelling_is_refused_with_the_reason_of_the_value_crate() {
    for (text, why) in [
        ("subject", ValueProblem::UnknownRoot),
        (".subject.id", ValueProblem::TooManySegments),
        (".input", ValueProblem::Empty),
        (".input.a.b", ValueProblem::TooManySegments),
        (".step.make", ValueProblem::Empty),
        (".other.x", ValueProblem::UnknownRoot),
        (".input.Title", ValueProblem::Character),
        (" .subject", ValueProblem::UnknownRoot),
        (".input.title ", ValueProblem::Character),
    ] {
        assert_eq!(
            source_from_columns(None, Some(text)),
            Err(ColumnRefused::BadReference(why)),
            "{text:?}"
        );
    }
}

#[test]
fn a_seat_column_reads_only_as_a_reference_in_its_canonical_text() {
    let seat = seat_from_column("machine:a").expect("a seat");
    assert_eq!(seat.canonical(), "machine:a");
    assert!(matches!(
        seat_from_column(""),
        Err(SeatRefused::NotAReference(_))
    ));
    assert!(matches!(
        seat_from_column("not a reference"),
        Err(SeatRefused::NotAReference(_))
    ));
}
