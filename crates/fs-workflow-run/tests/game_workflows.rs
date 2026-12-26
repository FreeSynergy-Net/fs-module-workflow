//! The `game.*` and `encounter.*` workflows (CUT-3d-games-and-makers section 4, A2 M1 + M2) are DATA files of the module:
//! the state of a move is decided and committed as ONE unit; the show plays only AFTER the commit and never undoes it.
//! The files are TEST FIXTURES (`tests/fixtures/game/`), not shipped: the package carries only the generic `object.*` flows.

use std::cell::RefCell;
use std::fs;
use std::path::Path;

use fs_kernel_interfaces::module::{
    Applied, CommandFacts, Declaration, Page, PageQuery, Refusal, kinds,
};
use fs_kernel_interfaces::object::{
    Budget, Command, CommandKey, Dispatch, KindName, Node, Reply, STEPS, TreeAsk,
};
use fs_kernel_types::CheckedName;
use fs_workflow::Workflow;
use fs_workflow_import_swf::Walker;
use fs_workflow_run::kit::exec::block_on;
use fs_workflow_run::kit::fake::{AskTarget, NoSource};
use fs_workflow_run::{
    ActionBinding, Answer, CallTarget, CallTargets, CommandTarget, OperatorTarget, RunOutcome,
    Runner, Sort, TaskRegistry, namespaces, read_plan,
};

const WORKFLOWS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/game");

/// (file name, bound kind, word): the game rules are on a `Match`, the three encounter shows on an `Encounter`.
const GAME: [(&str, &str, &str); 4] = [
    ("game.start.direct", "Match", "start"),
    ("game.move.shown", "Match", "move"),
    ("game.end.direct", "Match", "end"),
    ("game.undo.direct", "Match", "undo"),
];
const ENCOUNTER: [(&str, &str, &str); 3] = [
    ("encounter.jump-on-head.shown", "Encounter", "jump-on-head"),
    (
        "encounter.fight-small-big.shown",
        "Encounter",
        "fight-small-big",
    ),
    ("encounter.sit-on.shown", "Encounter", "sit-on"),
];

fn all() -> impl Iterator<Item = (&'static str, &'static str, &'static str)> {
    GAME.into_iter().chain(ENCOUNTER)
}

fn load(name: &str) -> Workflow {
    let text = fs::read_to_string(Path::new(WORKFLOWS).join(format!("{name}.yaml")))
        .unwrap_or_else(|e| panic!("{name}.yaml: {e}"));
    Walker.walk(&text, name).expect("a workflow").workflow
}

/// Records every command; `fail` names a command that is refused.
#[derive(Default)]
struct Recording {
    sent: RefCell<Vec<String>>,
    fail: Option<&'static str>,
}

impl Dispatch for Recording {
    fn send(&self, command: Command) -> Reply<'_, Applied> {
        let word = command.what.command;
        self.sent.borrow_mut().push(word.clone());
        let refused = self.fail == Some(word.as_str());
        Box::pin(async move {
            if refused {
                Err(Refusal::saying(&kinds::UNSUPPORTED, "refused"))
            } else {
                Ok(Applied::default())
            }
        })
    }
    fn page<'a>(&'a self, _: &'a KindName, _: PageQuery) -> Reply<'a, Page> {
        Box::pin(async { Err(Refusal::saying(&kinds::UNSUPPORTED, "page")) })
    }
    fn tree(&self, _: TreeAsk) -> Reply<'_, Node> {
        Box::pin(async { Err(Refusal::saying(&kinds::UNSUPPORTED, "tree")) })
    }
}

fn targets(answer: Answer) -> CallTargets {
    let fact = |kind: &str, word: &str, activity: &str| {
        CommandFacts::new(
            CommandKey::parse(&format!("{}.{word}", kind.to_ascii_lowercase())).expect("a key"),
            KindName::parse(kind).expect("a kind"),
            activity,
        )
    };
    let declaration = || {
        let mut facts = Vec::new();
        for word in ["start", "move", "end", "reply", "undo"] {
            facts.push(fact("Match", word, "Update"));
        }
        for word in ["play", "path", "show"] {
            facts.push(fact("Scene", word, "Update"));
        }
        Declaration::of(facts).expect("a declaration")
    };
    let mut targets = CallTargets::new();
    for namespace in namespaces() {
        let target: Box<dyn CallTarget> = match namespace.sort {
            Sort::Command => {
                let subject = if namespace.key == "scene" {
                    "scene"
                } else {
                    "match"
                };
                Box::new(CommandTarget::new(namespace.key, declaration()).for_subject(subject))
            }
            Sort::Operator => Box::new(OperatorTarget::new(
                namespace.key,
                Box::new(AskTarget(answer)),
            )),
        };
        targets.register(target).expect("distinct");
    }
    targets
}

fn run(name: &str, answer: Answer, fail: Option<&'static str>) -> (RunOutcome, Vec<String>) {
    let (tasks, targets) = (TaskRegistry::standard(), targets(answer));
    let link = Recording {
        fail,
        ..Recording::default()
    };
    let runner = Runner::new(
        &tasks,
        &targets,
        &link,
        &NoSource,
        Budget::of([(STEPS, 30)]),
    );
    let report = block_on(runner.run_plan(&read_plan(&load(name)).expect("a plan")));
    (report.outcome, link.sent.take())
}

#[test]
fn each_is_bound_on_its_kind_with_its_word() {
    for (name, kind, word) in all() {
        let binding = ActionBinding::read(&load(name)).expect("a binding");
        assert_eq!(binding.kind.as_str(), kind, "{name}");
        assert_eq!(binding.word.as_str(), word, "{name}");
        assert_eq!(binding.workflow.as_str(), name);
    }
}

#[test]
fn each_passes_the_plan_check_with_only_the_three_task_keys() {
    for (name, _, _) in all() {
        let plan = read_plan(&load(name)).expect("a plan");
        for step in &plan.steps {
            assert!(
                matches!(step.key.as_str(), "call" | "do" | "switch"),
                "{name}: {}",
                step.key
            );
        }
        TaskRegistry::standard()
            .check(&plan, &targets(Answer::Yes))
            .unwrap_or_else(|why| panic!("{name}: {why:?}"));
    }
}

/// CUT section 5a (A2 M1+M2): the state is ONE command (`match.move`: every rule inside, all or nothing); `match.reply` is the
/// computer's state step (the end check lives inside `match.move` and `match.reply`; the end effects come from the change feed, A2 ruling): every state step comes BEFORE any picture; then the shows
/// play the committed moves in history order (the object itself answers
/// "nothing to do" when the computer is not next; nothing asks it from outside).
#[test]
fn a_move_is_one_state_command_then_every_state_step_then_the_shows() {
    let (outcome, sent) = run("game.move.shown", Answer::Yes, None);
    assert!(matches!(outcome, RunOutcome::Finished));
    assert_eq!(
        sent,
        ["match.move", "match.reply", "scene.show", "scene.show"]
    );
}

/// The workflow decides nothing: no switch, no operator question (every refusal is a named refusal of the command).
#[test]
fn the_move_workflow_has_no_rule_of_its_own() {
    let plan = read_plan(&load("game.move.shown")).expect("a plan");
    for step in &plan.steps {
        assert_eq!(
            step.key.as_str(),
            "call",
            "a rule outside the object: {}",
            step.key
        );
    }
}

/// A refused move (turn, side, reach, legality, stale revision, match over) shows nothing and replies nothing.
#[test]
fn a_refused_move_shows_nothing() {
    let (outcome, sent) = run("game.move.shown", Answer::Yes, Some("match.move"));
    assert!(
        !matches!(outcome, RunOutcome::Finished),
        "a refusal ended as finished"
    );
    assert_eq!(
        sent,
        ["match.move"],
        "something ran after a refused move: {sent:?}"
    );
}

/// A2 M1: a picture that fails skips nothing of the state: `match.reply` ran before any show.
#[test]
fn a_failed_show_skips_no_state_step() {
    let (_, sent) = run("game.move.shown", Answer::Yes, Some("scene.show"));
    assert_eq!(
        sent,
        ["match.move", "match.reply", "scene.show"],
        "every state step comes before the first show"
    );
}

/// A failed show never undoes the move: the state command is sent once and no other state command follows.
#[test]
fn a_failed_show_never_undoes_the_move() {
    let (_, sent) = run("game.move.shown", Answer::Yes, Some("scene.show"));
    assert_eq!(
        sent.iter().filter(|c| *c == "match.move").count(),
        1,
        "{sent:?}"
    );
    assert!(!sent.iter().any(|c| c.contains("undo")), "{sent:?}");
}

/// A2 M2: a match is a stored record and each move one short run: no loop and only a few steps.
#[test]
fn every_game_workflow_is_one_short_run() {
    for (name, _, _) in GAME {
        let plan = read_plan(&load(name)).expect("a plan");
        assert!(
            plan.steps.len() <= 6,
            "{name}: {} steps is not one short run",
            plan.steps.len()
        );
    }
}

/// An encounter show is built from scene words only: it never writes a match.
#[test]
fn an_encounter_show_sends_only_scene_words() {
    for (name, _, _) in ENCOUNTER {
        let (outcome, sent) = run(name, Answer::Yes, None);
        assert!(matches!(outcome, RunOutcome::Finished), "{name}");
        assert!(!sent.is_empty(), "{name}: a show with no step");
        assert!(
            sent.iter().all(|c| c.starts_with("scene.")),
            "{name}: {sent:?}"
        );
    }
}

/// The three shows differ (a new profile or kind is a new show, never a copy of another).
#[test]
fn the_three_shows_are_three_different_sequences() {
    let shows: Vec<_> = ENCOUNTER
        .iter()
        .map(|(n, _, _)| run(n, Answer::Yes, None).1)
        .collect();
    assert_ne!(shows[0], shows[1]);
    assert_ne!(shows[0], shows[2]);
    assert_ne!(shows[1], shows[2]);
}

/// `game.start`, `game.end` and `game.undo` are plain: one command each (undo = the host undo unit of the last move, CUT 5a step 7).
#[test]
fn start_and_end_send_their_one_command() {
    for (name, word) in [
        ("game.start.direct", "start"),
        ("game.end.direct", "end"),
        ("game.undo.direct", "undo"),
    ] {
        let (outcome, sent) = run(name, Answer::Yes, None);
        assert!(matches!(outcome, RunOutcome::Finished), "{name}");
        assert_eq!(sent, [format!("match.{word}")]);
    }
}
