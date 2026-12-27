//! Pattern: Specification – the plan check of the decision steps: what a `switch` over an operator may name, and that it leaves nowhere
//! open.
//!
//! One pure function over the rows of a workflow and the declarations of the installed modules; it reads nothing else and writes
//! nothing. It runs when a workflow is made or loaded, never first at run time: a plan that fails here never runs.
//!
//! * `not-an-operator`: a test that names the answer of a step that is not a call to a DECLARED operator (a word whose declaration
//!   says `outcome`), or of a step that does not come before the switch. An ordinary output `yes` never steers a run.
//! * `switch-mixed-subjects`: the answer tests of one switch name one step only; `switch-repeated-kind`: no kind is named twice alone.
//! * `switch-incomplete`: a switch with an answer test must name each of the four outcome kinds in a case of its own, or have an
//!   `otherwise` (a case with no test row). A missing kind is refused here, never a fall-through at run time.

use crate::ports::CommandDeclarations;
use crate::rows::{OutcomeKind, PlanRows, TestKind};

/// Why the decision steps of a workflow are refused.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DecisionRefused {
    /// A switch tests the answer of a step that is not a declared operator call before it (`not-an-operator`).
    NotAnOperator {
        /// The switch step.
        step: String,
    },
    /// The answer tests of one switch name more than one step: the totality of the four kinds would be counted across different
    /// questions (`switch-mixed-subjects`).
    MixedSubjects {
        /// The switch step.
        step: String,
    },
    /// Two cases of one switch name the same outcome kind alone: the first would win and the second never runs
    /// (`switch-repeated-kind`).
    RepeatedKind {
        /// The switch step.
        step: String,
        /// The kind named twice.
        kind: OutcomeKind,
    },
    /// A switch over an outcome misses kinds and has no `otherwise` (`switch-incomplete`).
    SwitchIncomplete {
        /// The switch step.
        step: String,
        /// The kinds no case names, in the order of [`OutcomeKind::ALL`].
        missing: Vec<OutcomeKind>,
    },
}

impl DecisionRefused {
    /// The stable code.
    #[must_use]
    pub const fn code(&self) -> &'static str {
        match self {
            Self::NotAnOperator { .. } => "not-an-operator",
            Self::MixedSubjects { .. } => "switch-mixed-subjects",
            Self::RepeatedKind { .. } => "switch-repeated-kind",
            Self::SwitchIncomplete { .. } => "switch-incomplete",
        }
    }
}

/// Checks every `switch` step of `rows` that tests an answer.
///
/// # Errors
/// [`DecisionRefused`] for the first switch, in step order, that breaks a rule.
pub fn check_decisions<D: CommandDeclarations>(
    rows: &PlanRows,
    declarations: &D,
) -> Result<(), DecisionRefused> {
    for (at, switch) in rows.steps.iter().enumerate() {
        if switch.task != "switch" {
            continue;
        }
        let cases: Vec<_> = rows
            .cases
            .iter()
            .filter(|case| case.step == switch.id)
            .collect();
        let mut asked: Option<&str> = None;
        let mut asks = false;
        let mut named: Vec<OutcomeKind> = Vec::new();
        let mut otherwise = false;
        for case in &cases {
            let tests: Vec<_> = rows
                .tests
                .iter()
                .filter(|test| test.case_key == case.key)
                .collect();
            if tests.is_empty() {
                otherwise = true;
            }
            for test in &tests {
                let TestKind::Answer(kind) = &test.kind else {
                    continue;
                };
                asks = true;
                if asked.is_some_and(|first| first != test.of) {
                    return Err(DecisionRefused::MixedSubjects {
                        step: switch.id.clone(),
                    });
                }
                asked = Some(test.of.as_str());
                if !is_operator_before(rows, at, &test.of, declarations) {
                    return Err(DecisionRefused::NotAnOperator {
                        step: switch.id.clone(),
                    });
                }
                if tests.len() == 1 {
                    if named.contains(kind) {
                        return Err(DecisionRefused::RepeatedKind {
                            step: switch.id.clone(),
                            kind: *kind,
                        });
                    }
                    named.push(*kind);
                }
            }
        }
        if asks && !otherwise {
            let missing: Vec<OutcomeKind> = OutcomeKind::ALL
                .into_iter()
                .filter(|kind| !named.contains(kind))
                .collect();
            if !missing.is_empty() {
                return Err(DecisionRefused::SwitchIncomplete {
                    step: switch.id.clone(),
                    missing,
                });
            }
        }
    }
    Ok(())
}

/// Whether `of` is a call step before position `before` whose word is a declared operator.
fn is_operator_before<D: CommandDeclarations>(
    rows: &PlanRows,
    before: usize,
    of: &str,
    declarations: &D,
) -> bool {
    rows.steps[..before]
        .iter()
        .find(|step| step.id == of)
        .filter(|step| step.task == "call")
        .and_then(|step| Some((step.module.as_ref()?, step.word.as_ref()?)))
        .and_then(|(module, word)| declarations.declaration(module, word))
        .is_some_and(|declaration| declaration.outcome)
}
