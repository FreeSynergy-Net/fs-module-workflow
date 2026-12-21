//! Pattern: Visitor over the `do` list of a file – makes nested `do` bodies FLAT steps with ids that depend only on the path of names
//! in the file, never on a counter or a position (same file = same ids; an unrelated step added later changes none of them).
//!
//! Rules (one place, tested with `tests/fixtures/nested.yaml`):
//! * A step of a nested `do` gets the id `<parent id>.<own id>`; deeper levels go on the same way (`a.b.c`). Top-level ids are unchanged.
//! * The flat steps follow their parent at once, depth first, in file order; the parent keeps its `do` list, now naming the flat ids.
//! * A `then` and the test of a `switch` case (`$context.<id>.answer`) of a nested step that name a SIBLING are rewritten to the flat
//!   id of that sibling; any other name is left as written (it points to an outer step).
//!
//! Nothing is evaluated; an entry that is not `{id: task}` is left untouched, so the walker refuses it as before (fail closed).

use std::collections::BTreeSet;

use serde_norway::{Mapping, Value};

/// The flat form of a `do` list.
#[must_use]
pub fn flatten(list: &[Value]) -> Vec<Value> {
    let mut out = Vec::new();
    flatten_into(list, "", &mut out);
    out
}

/// Whether a raw id of this list or of a nested `do` holds a `.`: the dot only joins a flat id, so `a` + `b.c` and `a.b` + `c`
/// would both give `a.b.c`. A walk of the flat form refuses such a file.
#[must_use]
pub fn has_dotted_id(list: &[Value]) -> bool {
    list.iter().filter_map(one_entry).any(|(id, body)| {
        id.contains('.')
            || body
                .get("do")
                .and_then(Value::as_sequence)
                .is_some_and(|nested| has_dotted_id(nested))
    })
}

fn one_entry(entry: &Value) -> Option<(&str, &Value)> {
    let map = entry.as_mapping()?;
    let mut it = map.iter();
    match (it.next(), it.next()) {
        (Some((key, body)), None) => Some((key.as_str()?, body)),
        _ => None,
    }
}

fn entry(id: &str, body: Value) -> Value {
    let mut one = Mapping::new();
    one.insert(Value::String(id.to_owned()), body);
    Value::Mapping(one)
}

fn flatten_into(list: &[Value], prefix: &str, out: &mut Vec<Value>) {
    for item in list {
        let Some((id, body)) = one_entry(item) else {
            out.push(item.clone());
            continue;
        };
        let flat_id = format!("{prefix}{id}");
        let mut body = body.clone();
        let nested = body
            .get("do")
            .and_then(Value::as_sequence)
            .filter(|seq| seq.iter().all(|e| one_entry(e).is_some()))
            .cloned();
        let Some(children) = nested else {
            out.push(entry(&flat_id, body));
            continue;
        };
        let siblings: BTreeSet<String> = children
            .iter()
            .filter_map(|c| one_entry(c).map(|(k, _)| k.to_owned()))
            .collect();
        let child_prefix = format!("{flat_id}.");
        let requalified: Vec<Value> = children
            .iter()
            .filter_map(|c| one_entry(c))
            .map(|(k, b)| {
                let mut b = b.clone();
                requalify(&mut b, &siblings, &child_prefix);
                entry(k, b)
            })
            .collect();
        let members: Vec<Value> = siblings_in_order(&requalified)
            .map(|k| {
                entry(
                    &format!("{child_prefix}{k}"),
                    Value::Mapping(Mapping::new()),
                )
            })
            .collect();
        if let Value::Mapping(m) = &mut body {
            m.insert(Value::String("do".to_owned()), Value::Sequence(members));
        }
        out.push(entry(&flat_id, body));
        flatten_into(&requalified, &child_prefix, out);
    }
}

fn siblings_in_order(list: &[Value]) -> impl Iterator<Item = &str> {
    list.iter().filter_map(|e| one_entry(e).map(|(k, _)| k))
}

/// Rewrites the names of siblings in the flow parts of one nested task.
fn requalify(body: &mut Value, siblings: &BTreeSet<String>, prefix: &str) {
    let Value::Mapping(task) = body else { return };
    point(task, siblings, prefix);
    if let Some(Value::Sequence(cases)) = task.get_mut("switch") {
        for case in cases {
            let Value::Mapping(one) = case else { continue };
            for case_body in one.values_mut() {
                let Value::Mapping(case_task) = case_body else {
                    continue;
                };
                point(case_task, siblings, prefix);
                if let Some(Value::String(when)) = case_task.get_mut("when") {
                    *when = requalify_test(when, siblings, prefix);
                }
            }
        }
    }
}

fn point(task: &mut Mapping, siblings: &BTreeSet<String>, prefix: &str) {
    if let Some(Value::String(then)) = task.get_mut("then")
        && siblings.contains(then.as_str())
    {
        *then = format!("{prefix}{then}");
    }
}

/// `$context.<sibling>.` becomes `$context.<prefix><sibling>.`, in ONE pass (a result is never scanned again).
fn requalify_test(text: &str, siblings: &BTreeSet<String>, prefix: &str) -> String {
    const MARK: &str = "$context.";
    let mut out = String::with_capacity(text.len() + prefix.len());
    let mut rest = text;
    while let Some(at) = rest.find(MARK) {
        let (before, after) = rest.split_at(at + MARK.len());
        out.push_str(before);
        let name_end = after.find('.').unwrap_or(after.len());
        if siblings.contains(&after[..name_end]) {
            out.push_str(prefix);
        }
        rest = after;
    }
    out.push_str(rest);
    out
}
