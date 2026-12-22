//! The forms the module draws: the list, one workflow, the steps of one workflow as cards.
//!
//! Pattern: Strategy in a Registry (`FormTable`, one object per form) + Adapter (values of the library as `RecordView`). A new
//! form is one more entry; no `match` on the form name. Read only: no page carries a command in `may`.

use fs_kernel_interfaces::module::{Page, PageQuery, RecordView, Refusal, kinds};
use fs_kernel_service_kit::forms::{FormKey, FormTable};

use fs_workflow::Workflow;

use crate::cards::card;
use crate::library::Library;
use crate::names::{FORM_CARDS, FORM_RECORD, FORM_ROWS, SCOPE_WORKFLOW};
use crate::record::record;
use crate::rows::row;

/// The most records of one page.
const PAGE: usize = 200;

/// Pattern: Strategy - what draws one form.
pub(crate) trait Drawn: Send + Sync {
    /// The page of this form.
    fn page(&self, library: &Library, query: &PageQuery) -> Result<Page, Refusal>;
}

/// One page of `all`; the cursor is the number of records before it.
fn cut(all: Vec<RecordView>, query: &PageQuery) -> Result<Page, Refusal> {
    let from: usize = if query.cursor.is_empty() {
        0
    } else {
        query
            .cursor
            .parse()
            .map_err(|_| Refusal::saying(&kinds::BAD_ARGUMENTS, "not a cursor"))?
    };
    let most = match usize::try_from(query.limit) {
        Ok(0) | Err(_) => PAGE,
        Ok(n) => n.min(PAGE),
    };
    let total = all.len();
    let mut page = Page::default();
    page.records = all.into_iter().skip(from).take(most).collect();
    page.total = u64::try_from(total).ok();
    let next = from.saturating_add(page.records.len());
    if next < total {
        page.next = next.to_string();
    }
    Ok(page)
}

fn no_workflow(name: &str) -> Refusal {
    Refusal::unknown_scope(&format!("no workflow named {name:?}"))
}

/// `rows`: every workflow, in the order of the files.
struct Rows;
/// `single-record`: the workflow its scope names.
struct One;
/// `cards-in-columns`: the steps of the workflow `workflow:<name>`, or of every workflow (empty scope).
struct Cards;

impl Drawn for Rows {
    fn page(&self, library: &Library, query: &PageQuery) -> Result<Page, Refusal> {
        if !query.scope.is_empty() {
            return Err(Refusal::unknown_scope("the list has no scope"));
        }
        cut(library.workflows().iter().map(row).collect(), query)
    }
}

impl Drawn for One {
    fn page(&self, library: &Library, query: &PageQuery) -> Result<Page, Refusal> {
        let workflow = library
            .find(&query.scope)
            .ok_or_else(|| no_workflow(&query.scope))?;
        let mut page = Page::default();
        page.records = vec![record(workflow)];
        page.total = Some(1);
        Ok(page)
    }
}

impl Drawn for Cards {
    fn page(&self, library: &Library, query: &PageQuery) -> Result<Page, Refusal> {
        // the empty scope is every workflow, one lane each (`lane` = the workflow); `workflow:<name>` is one
        let chosen: Vec<&Workflow> = if query.scope.is_empty() {
            library.workflows().iter().collect()
        } else {
            let name = query
                .scope
                .strip_prefix(SCOPE_WORKFLOW)
                .ok_or_else(|| Refusal::unknown_scope("the scope is empty or `workflow:<name>`"))?;
            vec![library.find(name).ok_or_else(|| no_workflow(name))?]
        };
        let cards = chosen
            .into_iter()
            .flat_map(|w| w.steps().iter().map(move |s| card(w, s)))
            .collect();
        cut(cards, query)
    }
}

/// The forms of the module: the ONE place of registration.
///
/// # Panics
/// Never in practice: the constants are form keys and differ (a test holds it).
pub(crate) fn forms() -> FormTable<Box<dyn Drawn>> {
    let all: [(&str, Box<dyn Drawn>); 3] = [
        (FORM_ROWS, Box::new(Rows)),
        (FORM_RECORD, Box::new(One)),
        (FORM_CARDS, Box::new(Cards)),
    ];
    let mut table = FormTable::new();
    for (form, drawn) in all {
        let key = FormKey::parse(form).expect("a constant form key");
        table.register(key, drawn).expect("two different forms");
    }
    table
}
