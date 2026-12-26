//! Pattern: Value Object (analysis of a plan) – which steps are on EVERY path to another step.
//!
//! A reference `$context.<step>.<field>` may name only a step that dominates the reading step (R1): a step a `switch` can skip has no
//! result on the other branch. The graph is the plan's own flow: the next step, `then`, the targets of a `switch`, the members of a
//! `do` in order. An edge too many only removes dominators, so a doubtful flow refuses (fail closed).

use std::collections::BTreeSet;

use fs_workflow::Next;
use fs_workflow::Plan;

/// The steps that dominate each step of a plan (a step dominates itself).
#[derive(Debug)]
pub struct Dominators {
    sets: Vec<Option<BTreeSet<usize>>>,
}

impl Dominators {
    /// The dominators of every step reachable from the first one; an unreachable step has none (it never runs).
    #[must_use]
    pub fn of(plan: &Plan) -> Self {
        let n = plan.steps.len();
        let edges: Vec<Vec<usize>> = (0..n).map(|i| successors(plan, i)).collect();
        let mut sets: Vec<Option<BTreeSet<usize>>> = vec![None; n];
        let Some(entry) = plan.top_from(0) else {
            return Self { sets };
        };
        sets[entry] = Some(BTreeSet::from([entry]));
        let mut changed = true;
        while changed {
            changed = false;
            for from in 0..n {
                let Some(known) = sets[from].clone() else {
                    continue;
                };
                for &to in &edges[from] {
                    let mut through = known.clone();
                    through.insert(to);
                    let next = match &sets[to] {
                        None => through,
                        Some(old) => old.intersection(&through).copied().collect(),
                    };
                    if sets[to].as_ref() != Some(&next) {
                        sets[to] = Some(next);
                        changed = true;
                    }
                }
            }
        }
        Self { sets }
    }

    /// Whether `a` is on every path to `b` (and `b` is reachable). A step does not dominate itself for this purpose: its own result
    /// does not exist while it runs.
    #[must_use]
    pub fn before(&self, a: usize, b: usize) -> bool {
        a != b && self.sets[b].as_ref().is_some_and(|set| set.contains(&a))
    }
}

/// Where the run can go after step `i`.
fn successors(plan: &Plan, i: usize) -> Vec<usize> {
    let step = &plan.steps[i];
    let mut out = Vec::new();
    if step.key.to_string() == "do" {
        // a `do` enters its first member; the last member leaves to the step after the `do`
        if let Some(first) = step.body.first().and_then(|id| plan.index_of(id)) {
            out.push(first);
            return out;
        }
    }
    for case in &step.cases {
        out.extend(target(plan, i, &case.then));
    }
    out.extend(target(
        plan,
        i,
        step.then.as_ref().unwrap_or(&Next::Continue),
    ));
    out
}

fn target(plan: &Plan, i: usize, next: &Next) -> Option<usize> {
    match next {
        Next::Goto(id) => plan.index_of(id),
        Next::End => None,
        Next::Continue => natural(plan, i),
    }
}

/// The step after `i` when nothing says otherwise: the next member of the `do` that holds `i`, else the next top step.
fn natural(plan: &Plan, i: usize) -> Option<usize> {
    let id = &plan.steps[i].id;
    let holder = plan
        .steps
        .iter()
        .position(|s| s.body.iter().any(|member| member == id));
    match holder {
        Some(d) => {
            let body = &plan.steps[d].body;
            let at = body.iter().position(|member| member == id)?;
            body.get(at + 1)
                .and_then(|next| plan.index_of(next))
                .or_else(|| natural(plan, d))
        }
        None => plan.top_from(i + 1),
    }
}
