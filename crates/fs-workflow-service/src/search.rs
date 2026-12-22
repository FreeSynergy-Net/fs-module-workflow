//! The search of the list: the filter leaf `workflow.name`, "the name or the title contains this text".
//!
//! Pattern: Specification built by a Factory Method in a Registry (`ConditionMaker`); the wrapper asks it about the values it
//! has already cut for the asker, so a hidden value answers `Open` and is never found.

use fs_kernel_interfaces::module::{Refusal, kinds};
use fs_kernel_interfaces::object::{
    Answer, Answering, Bound, Condition, ConditionMaker, Dispatch, Keyed, Makers, Registry,
};
use fs_kernel_types::Utc;

use crate::names::SEARCH_LEAF;

const TEXT: &str = "text";
/// The shown values the wrapper says about a record (the fields `name` and `title`).
const LOOKED_AT: [&str; 2] = ["about.value.name", "about.value.title"];

/// The filter leaves of the list of the workflows.
pub(crate) fn makers() -> Registry<dyn ConditionMaker> {
    let mut makers: Registry<dyn ConditionMaker> = Registry::new();
    makers
        .register(Box::new(Search))
        .expect("one maker under one constant key");
    makers
}

struct Search;

struct Found(Answer);

impl Condition for Found {
    fn fulfilled<'a>(&'a self, _: &'a dyn Dispatch, _: Utc) -> Answering<'a> {
        Box::pin(std::future::ready(self.0))
    }
}

impl Keyed for Search {
    fn key(&self) -> &'static str {
        SEARCH_LEAF
    }
}

impl ConditionMaker for Search {
    fn make(&self, bound: &Bound, _: &dyn Makers) -> Result<Box<dyn Condition>, Refusal> {
        let bad = || {
            Refusal::saying(
                &kinds::BAD_ARGUMENTS,
                "workflow.name takes one `text` and no parts",
            )
        };
        let [text] = bound.args() else {
            return Err(bad());
        };
        if !bound.parts().is_empty() || text.path != TEXT || text.text.is_empty() {
            return Err(bad());
        }
        let wanted = text.text.to_lowercase();
        let mut said = LOOKED_AT.iter().filter_map(|n| bound.fact(n)).peekable();
        let answer = if said.peek().is_none() {
            Answer::Open
        } else if said.any(|v| v.to_lowercase().contains(&wanted)) {
            Answer::Yes
        } else {
            Answer::No
        };
        Ok(Box::new(Found(answer)))
    }
}
