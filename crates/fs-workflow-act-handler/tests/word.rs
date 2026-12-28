//! The Act handler started by a word: the word resolves to a bound workflow, gated like a workflow.

use fs_core_command::{CommandAnswer, Mode, RefusalCode};
use fs_core_connector::{Answer, Handler};
use fs_core_value::{BasicValue as _, CheckedName as _, ObjectId};

mod common;
use common::*;

#[test]
fn a_render_is_a_word_unknown_here() {
    let host = handler(Starts::default());
    let bytes = wire(Mode::Render, "object.delete.direct", &[]);
    assert_eq!(
        code_of(host.handle(
            &Call {
                owner: true,
                variant: None
            },
            &bytes
        )),
        RefusalCode::WordUnknown.as_text()
    );
}

#[test]
fn a_word_starts_the_workflow_bound_to_it_through_the_same_path() {
    let host = handler(Starts::default());
    let bytes = word_wire("objects", "delete", &[("subject", SUBJECT)]);
    let got = answer_of(host.handle(
        &Call {
            owner: true,
            variant: None,
        },
        &bytes,
    ));
    assert_eq!(
        got,
        CommandAnswer::Object(ObjectId::parse(RUN).expect("id"))
    );
    assert_eq!(
        host.starter().seen.borrow().as_slice(),
        ["object.delete.direct"]
    );
}

#[test]
fn a_word_nothing_is_bound_to_is_refused_and_starts_nothing() {
    let host = handler(Starts::default());
    let bytes = word_wire("objects", "rename", &[]);
    assert_eq!(
        code_of(host.handle(
            &Call {
                owner: true,
                variant: None
            },
            &bytes
        )),
        "no-workflow-for-word"
    );
    assert!(host.starter().seen.borrow().is_empty());
}

#[test]
fn a_word_is_gated_like_a_workflow() {
    let host = handler(Starts::default());
    let bytes = word_wire("objects", "delete", &[("subject", SUBJECT)]);
    assert_eq!(
        host.handle(
            &Call {
                owner: false,
                variant: None
            },
            &bytes
        ),
        Answer::Refused("not-owner")
    );
}

#[test]
fn the_callers_setting_chooses_between_two_bound_variants_and_the_default_runs_without_one() {
    let bytes = word_wire("objects", "delete", &[("subject", SUBJECT)]);
    for (variant, expected) in [
        (None, "object.delete.direct"),
        (Some("confirmed"), "object.delete.confirmed"),
        (Some("unknown-setting"), "object.delete.direct"),
    ] {
        let host = handler(Starts::default());
        let _ = host.handle(
            &Call {
                owner: true,
                variant,
            },
            &bytes,
        );
        assert_eq!(host.starter().seen.borrow().as_slice(), [expected]);
        let via = host.starter().via.borrow()[0]
            .clone()
            .expect("a word start carries its word");
        assert_eq!(
            (via.module.as_str(), via.word.as_str()),
            ("objects", "delete")
        );
        assert_eq!(
            via.setting.as_deref(),
            variant.filter(|v| *v == "confirmed")
        );
    }
}

#[test]
fn a_start_that_names_the_workflow_carries_no_word() {
    let host = handler(Starts::default());
    let bytes = wire(Mode::Act, "object.delete.direct", &[("subject", SUBJECT)]);
    let _ = host.handle(
        &Call {
            owner: true,
            variant: None,
        },
        &bytes,
    );
    assert_eq!(host.starter().via.borrow().as_slice(), [None]);
}
