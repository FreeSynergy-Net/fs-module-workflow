//! `catalog/forms.json` says what the form catalog of fs-interfaces (`forms.txt`) says about the forms it names (a red test where
//! they drift apart), what the service draws is what the catalog declares, and nothing here writes.
//!
//! Pattern: Contract test - the file is the declaration, `fs_kernel_interfaces::forms` (the reader of forms.txt) is the contract. Every
//! channel the module maps exists, a required one is mapped, the count and the art of every field fit.

use fs_kernel_interfaces::forms::{Art, Channel, find_key};
use fs_kernel_types::BasicType;
use fs_workflow_service::{FORM_CARDS, FORM_RECORD, FORM_ROWS, SEARCH_LEAF};
use serde_json::Value;

fn catalog() -> Vec<Value> {
    serde_json::from_str::<Value>(include_str!("../../../catalog/forms.json"))
        .unwrap()
        .as_array()
        .unwrap()
        .clone()
}

fn key_of(f: &Value) -> String {
    format!(
        "{}@{}",
        f["name"].as_str().unwrap(),
        f["version"].as_str().unwrap()
    )
}

fn mapped(f: &Value, channel: &str) -> Vec<String> {
    match &f["map"][channel] {
        Value::String(s) => vec![s.clone()],
        Value::Array(a) => a.iter().map(|s| s.as_str().unwrap().to_owned()).collect(),
        _ => vec![],
    }
}

fn basic_name(word: &str) -> BasicType {
    match word {
        "number" => BasicType::Integer,
        "time" | "date-time" => BasicType::DateTime,
        _ => BasicType::Text,
    }
}

#[test]
fn the_catalog_agrees_with_forms_txt() {
    let forms = catalog();
    assert_eq!(forms.len(), 3, "the list, the record and the cards");
    for f in &forms {
        let key = key_of(f);
        let form = find_key(&key).unwrap_or_else(|| panic!("{key} is no form of forms.txt"));
        let map = f["map"].as_object().unwrap();
        for (name, _) in map {
            let channel: &Channel = form
                .channel(name)
                .unwrap_or_else(|| panic!("{key}: `{name}` is no channel of the form"));
            let fields = mapped(f, name);
            assert!(
                channel.count.allows(fields.len()),
                "{key}: `{name}` maps {} fields",
                fields.len()
            );
            assert!(
                !channel.accepts(Art::Command),
                "{key}: `{name}` is a command channel, nothing here writes"
            );
            if channel.accepts(Art::Records) {
                continue;
            }
            for field in &fields {
                let kind = f["fields"][field]
                    .as_str()
                    .unwrap_or_else(|| panic!("{key}: `{field}` has no type"));
                assert!(
                    channel.accepts_basic(basic_name(kind)),
                    "{key}: `{field}` ({kind}) does not fit `{name}`"
                );
            }
        }
        for c in form.required() {
            assert!(
                map.contains_key(&c.name),
                "{key}: required channel `{}` is not mapped",
                c.name
            );
        }
    }
}

#[test]
fn the_service_names_the_versions_the_catalog_declares() {
    let keys: Vec<String> = catalog().iter().map(key_of).collect();
    assert_eq!(keys, [FORM_ROWS, FORM_RECORD, FORM_CARDS]);
    let rows = &catalog()[0];
    assert_eq!(
        rows["filters"][0], SEARCH_LEAF,
        "the list declares the search leaf the service builds"
    );
}

/// Read only (the rule of this slice): no form maps a command, and the module declares none.
#[test]
fn nothing_writes() {
    for f in catalog() {
        for channel in [
            "open", "actions", "edit", "create", "remove", "move", "toggle",
        ] {
            assert!(
                f["map"].get(channel).is_none(),
                "{}: `{channel}` writes",
                key_of(&f)
            );
        }
    }
    let commands: Value =
        serde_json::from_str(include_str!("../../../catalog/commands.json")).unwrap();
    // The only commands are the two reads: no create, update, delete, run or trigger.
    let mut declared: Vec<(&str, &str, &str)> = commands["commands"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| {
            (
                c["capability"].as_str().unwrap(),
                c["access"].as_str().unwrap(),
                c["reads"].as_str().unwrap_or(""),
            )
        })
        .collect();
    declared.sort_unstable();
    assert_eq!(
        declared,
        [
            ("workflow.get", "read", "get"),
            ("workflow.list", "read", "list")
        ],
        "this slice declares the two reads and nothing else"
    );
}

/// The cards map the columns (person, AI, machine, other) and the order of the file, and the facts the spec names.
#[test]
fn the_cards_have_the_columns_the_order_and_the_four_facts() {
    let cards = catalog()
        .into_iter()
        .find(|f| f["name"] == "cards-in-columns")
        .unwrap();
    assert_eq!(mapped(&cards, "column"), ["column"]);
    assert_eq!(mapped(&cards, "column-label"), ["columnLabel"]);
    assert_eq!(mapped(&cards, "order"), ["position"]);
    assert_eq!(mapped(&cards, "title"), ["step"]);
    assert_eq!(mapped(&cards, "lane"), ["workflow"]);
    assert_eq!(
        mapped(&cards, "facts"),
        ["kindWord", "gate", "botSeat", "call"]
    );
}
