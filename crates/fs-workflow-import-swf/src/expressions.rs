//! Pattern: Value Object – the expressions (`${ ... }`) inside a step, collected as TEXT. Nothing here evaluates or parses them.

use serde_norway::Value;

/// Every string in `value` (any depth, values only) that holds `${`, in document order.
#[must_use]
pub fn expressions_in(value: &Value) -> Vec<String> {
    let mut found = Vec::new();
    collect(value, &mut found);
    found
}

fn collect(value: &Value, into: &mut Vec<String>) {
    match value {
        Value::String(s) if s.contains("${") => into.push(s.clone()),
        Value::Sequence(items) => items.iter().for_each(|v| collect(v, into)),
        Value::Mapping(map) => map.iter().for_each(|(_, v)| collect(v, into)),
        Value::Tagged(tagged) => collect(&tagged.value, into),
        _ => {}
    }
}
