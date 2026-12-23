//! The pure half of the display's `ActionStarter`: the press becomes a request about its record; the report becomes the text names to show.

use fs_kernel_interfaces::module::RecordId;
use fs_kernel_interfaces::object::{KindName, OffersScope};
use fs_kernel_types::CheckedName as _;
use fs_workflow_client::{CommandWord, RunReport, Shown, WorkflowName, request_of, shown_of};

fn flow() -> WorkflowName {
    WorkflowName::parse("object.delete.confirmed").expect("a name")
}

fn word(text: &str) -> CommandWord {
    CommandWord::parse(text).expect("a word")
}

/// The workflow is the one the offer named; the input is about the record of the scope, or only the kind.
#[test]
fn a_press_is_a_request_about_its_record() {
    let kind = KindName::parse("Entry").expect("a kind");
    let record = RecordId::parse("urn:uuid:1").expect("an id");
    let (request, input) = request_of(
        &flow(),
        &OffersScope::of_record(kind.clone(), record.clone()),
    );
    assert_eq!(request.workflow(), &flow());
    let target = input.target().expect("a target");
    assert_eq!(target.kind().as_str(), "Entry");
    assert_eq!(target.record(), Some(&record));
    let (_, input) = request_of(&flow(), &OffersScope::of_kind(kind));
    assert_eq!(input.target().expect("a target").record(), None);
}

/// Done and Refused name the text object `<workflow>.<code>`; a wait is a wait.
#[test]
fn a_report_names_the_text_to_show() {
    let done = RunReport::Done {
        result: None,
        code: word("done"),
    };
    let refused = RunReport::Refused {
        code: word("forbidden"),
        params: Vec::new(),
    };
    let waiting = RunReport::Waiting {
        step: word("confirm"),
    };
    assert_eq!(
        shown_of(&flow(), &done),
        Shown::Done("object.delete.confirmed.done".into())
    );
    assert_eq!(
        shown_of(&flow(), &refused),
        Shown::Refused("object.delete.confirmed.forbidden".into())
    );
    assert_eq!(shown_of(&flow(), &waiting), Shown::Waiting);
}
