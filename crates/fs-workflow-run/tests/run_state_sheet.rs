//! Row (card of Advisor1, run history slice 1): the run states exist twice, as the choices of the field `state` of the kind
//! `workflow-runs` in the module's sheet and as the enum [`RunState`]; both must name the same words.

use fs_workflow_run::RunState;

/// The word the sheet uses for a state. The match has no wildcard: a new variant does not compile until it is named here AND
/// the row below compares it with the sheet.
fn word(state: RunState) -> &'static str {
    match state {
        RunState::Running => "running",
        RunState::Waiting => "waiting",
        RunState::Done => "done",
        RunState::Failed => "failed",
        RunState::Refused => "refused",
        RunState::Lost => "lost",
    }
}

fn sheet_choices() -> Vec<String> {
    let sheet =
        std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../commands.toml"))
            .expect("the sheet of the module");
    let line = sheet
        .lines()
        .find(|l| l.contains("name = \"state\"") && l.contains("choices"))
        .expect("the field `state` with its choices");
    let list = line
        .split_once("choices = [")
        .and_then(|(_, rest)| rest.split_once(']'))
        .map(|(inside, _)| inside)
        .expect("a list of choices");
    list.split(',')
        .map(|w| w.trim().trim_matches('"').to_owned())
        .collect()
}

#[test]
fn the_sheet_choices_of_the_run_state_equal_the_enum() {
    let from_enum: Vec<String> = [
        RunState::Running,
        RunState::Waiting,
        RunState::Done,
        RunState::Failed,
        RunState::Refused,
        RunState::Lost,
    ]
    .into_iter()
    .map(|s| word(s).to_owned())
    .collect();
    // the ORDER is part of the sheet too: running, waiting, done, failed, refused, lost
    assert_eq!(
        from_enum,
        ["running", "waiting", "done", "failed", "refused", "lost"]
    );
    let from_sheet = sheet_choices();
    assert_eq!(from_enum, from_sheet);
}

/// Row M4: the run record is seen by its initiator only and no AI reads or writes it; the sheet still says so.
#[test]
fn the_sheet_still_says_initiator_only_and_no_ai() {
    let sheet =
        std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../commands.toml"))
            .expect("the sheet of the module");
    let start = sheet
        .find("kind = \"workflow-runs\"")
        .expect("the kind workflow-runs");
    let block = &sheet[start..];
    let end = block.find("[[kinds]]").unwrap_or(block.len());
    let block = &block[..end];
    let lines = |prefix: &str| -> Vec<String> {
        block
            .lines()
            .map(str::trim)
            .filter(|l| l.starts_with(prefix))
            .map(str::to_owned)
            .collect()
    };
    assert_eq!(lines("sees"), ["sees = [{ via = \"initiator\" }]"]);
    assert_eq!(lines("ai_access"), ["ai_access = \"no\""]);
}
