//! The initiator kind: an AI seat or a bot never starts a plan that calls a `human_only` word (nor, for an AI, an `ai_forbidden` one);
//! the refusal comes before the header, so no run is begun. A person is never refused here.

mod support;

use fs_core_value::{CheckedName as _, CommandWord, KindName, ModuleName, Reference};
use fs_workflow_runner::{
    CommandDeclaration, CommandDeclarations, InitiatorKind, Origin, ReadRefused, Runner,
    StartRefused, Wire, WireError, check_initiator,
};
use support::*;

/// Declares every word; `human` words are human-only, `no_ai` words are forbidden to AI seats.
struct Barred {
    human: &'static [&'static str],
    no_ai: &'static [&'static str],
}

impl CommandDeclarations for Barred {
    fn declaration(&self, _module: &ModuleName, w: &CommandWord) -> Option<CommandDeclaration> {
        Some(CommandDeclaration {
            word: w.clone(),
            kind: KindName::parse("Task").expect("a kind"),
            activity: "Create".to_owned(),
            outcome: false,
            human_only: self.human.contains(&w.as_str()),
            ai_forbidden: self.no_ai.contains(&w.as_str()),
        })
    }
}

struct Seat(InitiatorKind);

impl Wire<Seat> for Line {
    type Link = Open;

    fn connect(&self, module: &ModuleName, run: &Reference, _: &Seat) -> Result<Open, WireError> {
        self.connect(module, run, &Call("person:a"))
    }
}

impl Origin for Seat {
    fn principal(&self) -> Reference {
        Reference::parse("person:a").expect("a reference")
    }

    fn kind(&self) -> InitiatorKind {
        self.0
    }
}

fn runner_with(
    human: &'static [&'static str],
    no_ai: &'static [&'static str],
) -> Runner<Line, Log, Barred> {
    Runner::new(Line::default(), Log::default(), Barred { human, no_ai })
}

fn flow() -> fs_workflow_runner::RunPlan {
    plan(vec![
        step("take", vec![]),
        step("create", vec![]),
        step("link", vec![]),
    ])
}

#[test]
fn a_person_starts_a_plan_with_a_human_only_word() {
    let r = runner_with(&["take"], &[]);
    let report = r
        .run(&Seat(InitiatorKind::Person), &flow(), &start(&[], false))
        .expect("runs");
    assert_eq!(r.log().began.borrow().len(), 1);
    assert_eq!(r.wire().seen().sent.borrow().len(), 3);
    assert_eq!(report.state, fs_workflow_runner::RunState::Done);
}

#[test]
fn an_ai_seat_is_refused_the_whole_plan_naming_the_step_and_no_header_is_written() {
    let r = runner_with(&["take"], &[]);
    let refused = r
        .run(&Seat(InitiatorKind::Ai), &flow(), &start(&[], false))
        .expect_err("refused");
    assert_eq!(refused, StartRefused::InitiatorRefused { position: 1 });
    assert_eq!(refused.code(), "initiator-refused");
    assert!(r.log().began.borrow().is_empty());
    assert!(r.wire().seen().connected.borrow().is_empty());
    assert!(r.wire().seen().sent.borrow().is_empty());
}

#[test]
fn a_bot_is_refused_the_same_way() {
    let r = runner_with(&["take"], &[]);
    let refused = r
        .run(&Seat(InitiatorKind::Bot), &flow(), &start(&[], false))
        .expect_err("refused");
    assert_eq!(refused.code(), "initiator-refused");
    assert!(r.log().began.borrow().is_empty());
}

#[test]
fn an_ai_seat_starts_a_plan_without_human_only_words() {
    let r = runner_with(&[], &[]);
    r.run(&Seat(InitiatorKind::Ai), &flow(), &start(&[], false))
        .expect("runs");
    assert_eq!(r.log().began.borrow().len(), 1);
}

#[test]
fn a_human_only_word_in_the_middle_refuses_an_ai_seat_before_anything_is_sent() {
    let r = runner_with(&["create"], &[]);
    let refused = r
        .run(&Seat(InitiatorKind::Ai), &flow(), &start(&[], false))
        .expect_err("refused");
    assert_eq!(refused, StartRefused::InitiatorRefused { position: 2 });
    assert!(r.log().began.borrow().is_empty());
    assert!(r.wire().seen().sent.borrow().is_empty());
}

#[test]
fn an_ai_forbidden_word_refuses_an_ai_seat_but_not_a_person() {
    let r = runner_with(&[], &["link"]);
    let refused = r
        .run(&Seat(InitiatorKind::Ai), &flow(), &start(&[], false))
        .expect_err("refused");
    assert_eq!(refused, StartRefused::InitiatorRefused { position: 3 });
    assert!(r.log().began.borrow().is_empty());
    r.run(&Seat(InitiatorKind::Person), &flow(), &start(&[], false))
        .expect("a person runs");
    assert_eq!(r.log().began.borrow().len(), 1);
}

#[test]
fn the_plan_check_names_the_step_and_the_word() {
    let declarations = Barred {
        human: &["create"],
        no_ai: &[],
    };
    let why = check_initiator(&flow(), &declarations, InitiatorKind::Bot).expect_err("refused");
    assert_eq!(why.code(), "initiator-refused");
    assert_eq!(
        why,
        ReadRefused::InitiatorRefused {
            position: 2,
            word: CommandWord::parse("create").expect("a word"),
        }
    );
    assert_eq!(
        check_initiator(&flow(), &declarations, InitiatorKind::Person),
        Ok(())
    );
}
