//! The words of the module: `texts/en.mf2` and `texts/de.mf2` pair up and cover exactly the own labels of `catalog/commands.json`
//! and the words of the forms (the column labels of the cards).
//!
//! Pattern: Coverage test – the labels come from the generated catalog (the one source), the words are the sources of `pack-texts`;
//! a missing word or a word without a label is red. The base labels `object.*` belong to fs-types and are left out.

use std::collections::BTreeSet;

use fs_kernel_mf2::{Source, check_pairs};

const EN: &str = include_str!("../../../texts/en.mf2");
const DE: &str = include_str!("../../../texts/de.mf2");
const CATALOG: &str = include_str!("../../../catalog/commands.json");

fn ids(text: &str) -> BTreeSet<String> {
    text.lines()
        .filter(|l| !l.starts_with(['#', ' ', '\t']) && !l.trim().is_empty())
        .filter_map(|l| l.split_once(" = ").map(|(id, _)| id.to_owned()))
        .collect()
}

fn labels() -> BTreeSet<String> {
    let v: serde_json::Value = serde_json::from_str(CATALOG).unwrap();
    let mut out = BTreeSet::new();
    for c in v["commands"].as_array().unwrap() {
        out.extend(c["label"].as_str().map(str::to_owned));
        // the help of a command is the NAME of a text object, never the text itself
        out.extend(c["help"]["text"].as_str().map(str::to_owned));
        for p in c["params"].as_array().unwrap() {
            out.extend(
                ["label", "hint"]
                    .iter()
                    .filter_map(|k| p[k].as_str().map(str::to_owned)),
            );
        }
    }
    for k in v["kinds"].as_array().unwrap() {
        out.extend(k["label"].as_str().map(str::to_owned));
        for f in k["fields"].as_array().unwrap() {
            let label = f["label"].as_str().unwrap();
            for c in f["choices"].as_array().into_iter().flatten() {
                out.insert(format!("{label}.{}", c.as_str().unwrap()));
            }
            out.insert(label.to_owned());
        }
    }
    out.retain(|l| !l.starts_with("object."));
    out
}

/// The words of the forms the service draws (the columns of the cards): not labels of a kind, but the service says them.
fn form_words() -> BTreeSet<String> {
    ["", ".person", ".ai", ".machine", ".other"]
        .iter()
        .map(|c| format!("step.column{c}"))
        .collect()
}

/// The words the shipped data workflows say: the `title` of each and the `text` of every `with`, each a text name. Read from their
/// Serverless Workflow form (the fixtures of `fs-workflow-short`): the shipped short TOML (`workflows/*.toml`) has no `title` key yet,
/// and the install path still reads the titles from that form.
fn workflow_words() -> BTreeSet<String> {
    let dir = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../fs-workflow-short/tests/fixtures/serverless-workflow"
    );
    let mut out = BTreeSet::new();
    for file in std::fs::read_dir(dir)
        .unwrap()
        .filter_map(Result::ok)
        .filter(|f| f.path().extension().is_some_and(|e| e == "yaml") && f.path().is_file())
    {
        for line in std::fs::read_to_string(file.path()).unwrap().lines() {
            let line = line.trim();
            out.extend(
                ["title: ", "text: "]
                    .iter()
                    .filter_map(|k| line.strip_prefix(k).map(str::to_owned)),
            );
        }
    }
    out
}

#[test]
fn the_two_languages_pair_up() {
    let sources = [
        Source {
            language: "en",
            text: EN,
        },
        Source {
            language: "de",
            text: DE,
        },
    ];
    assert_eq!(check_pairs(&sources), Vec::<String>::new());
}

#[test]
fn the_words_are_exactly_the_labels_of_the_catalog() {
    let (en, de, mut labels) = (ids(EN), ids(DE), labels());
    labels.extend(form_words());
    labels.extend(workflow_words());
    assert_eq!(en, labels, "en.mf2 against the labels of commands.json");
    assert_eq!(de, labels, "de.mf2 against the labels of commands.json");
}
