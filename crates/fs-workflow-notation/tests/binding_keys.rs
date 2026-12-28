//! The keys of `[workflow]` that bind a flow to a command word (`for`, `kind`, `word`, `variant`) are read exactly. A key that only LOOKS
//! like one is refused with its name (never ignored, never normalized); a binding key whose value is no text is refused with the key; an
//! absent key and an empty one never share bytes.
//!
//! Pattern: Table-driven rows over `read_short` – the reader refuses every key outside the ONE key table, so a binding key can never be lost
//! silently. The old rows read document metadata of a YAML file (`freesynergy.net:kind`); the short form has plain keys, so the same
//! rules are written against these.

use fs_workflow_notation::{FlowProblem, Limits, read_short};
use fs_workflow_plan::Plan;

const STEP: &str = "[[step]]\nid = \"one\"\ncall = \"object.delete:0.0.1@operator\"\n";

fn source(head: &str) -> String {
    let end = if head.is_empty() || head.ends_with('\n') {
        ""
    } else {
        "\n"
    };
    format!("[workflow]\nname = \"keys\"\nprofile = \"data\"\n{head}{end}{STEP}")
}

fn plan_with(head: &str) -> Result<Plan, FlowProblem> {
    read_short(&source(head), &Limits::default()).map(|(plan, _)| plan)
}

/// The refusal of a head that must be refused: its code and its sentence, which must name `key`.
fn refused_naming(head: &str, key: &str) -> &'static str {
    let problem = plan_with(head).expect_err("must be refused");
    assert!(
        problem.to_string().contains(key),
        "`{problem}` does not name `{key}`"
    );
    problem.code()
}

#[test]
fn the_exact_keys_are_read_into_the_binding() {
    let plan =
        plan_with("for = \"prog\"\nkind = \"Entry\"\nword = \"delete\"\nvariant = \"confirmed\"\n")
            .expect("read");
    assert_eq!(plan.binding.program.as_deref(), Some("prog"));
    assert_eq!(plan.binding.kind.as_deref(), Some("Entry"));
    assert_eq!(plan.binding.word.as_deref(), Some("delete"));
    assert_eq!(plan.binding.variant.as_deref(), Some("confirmed"));
    let bare = plan_with("").expect("read");
    assert_eq!(bare.binding, fs_workflow_plan::PlanBinding::default());
    assert!(
        plan_with("version = \"0.0.1\"\n").is_ok(),
        "the other known key"
    );
}

#[test]
fn a_look_alike_of_a_binding_key_is_refused_with_its_name() {
    for key in [
        "Kind",
        "WORD",
        "For",
        "Variant",
        "freesynergy.net:kind",
        "other.net:kind",
        "kinds",
    ] {
        let head = format!("\"{key}\" = \"Entry\"\nword = \"delete\"\n");
        assert_eq!(refused_naming(&head, key), "short-unknown-key", "{key}");
    }
}

#[test]
fn a_key_with_a_space_is_refused_and_never_binds() {
    for key in ["kind ", " kind", "wor d"] {
        let head = format!("\"{key}\" = \"Entry\"\nword = \"delete\"\n");
        assert_eq!(refused_naming(&head, key), "short-unknown-key", "{key:?}");
    }
    // The same file without the look-alike is a flow with a word and no kind: the plan holds the word only.
    let plan = plan_with("word = \"delete\"\n").expect("read");
    assert_eq!(plan.binding.kind, None);
}

#[test]
fn the_key_table_is_closed_and_a_non_ascii_look_alike_is_refused() {
    let cyrillic = "k\u{456}nd";
    assert_eq!(
        refused_naming(&format!("\"{cyrillic}\" = \"Entry\"\n"), cyrillic),
        "short-unknown-key"
    );
    assert_eq!(
        refused_naming("note = \"anything\"\n", "note"),
        "short-unknown-key"
    );
    assert!(
        plan_with("word = \"delete\"\n").is_ok(),
        "a flow without any of these is fine"
    );
}

#[test]
fn a_binding_key_that_holds_no_text_is_refused_with_the_key() {
    for (line, key) in [
        ("kind = 7", "kind"),
        ("word = true", "word"),
        ("variant = 3", "variant"),
        ("for = 1.5", "for"),
    ] {
        assert_eq!(refused_naming(line, key), "short-not-text", "{line}");
    }
}

#[test]
fn an_untyped_value_under_a_binding_key_is_refused_with_the_key() {
    for (line, key) in [
        ("variant = [\"confirmed\"]\nword = \"delete\"", "variant"),
        ("for = { a = \"b\" }", "for"),
        ("kind = []", "kind"),
        ("word = [[1]]", "word"),
    ] {
        assert_eq!(refused_naming(line, key), "short-not-text", "{line}");
    }
}

#[test]
fn a_binding_key_written_twice_is_refused() {
    let problem = plan_with("word = \"delete\"\nword = \"restore\"\n").expect_err("refused");
    assert_eq!(problem.code(), "short-not-toml");
}

#[test]
fn an_absent_key_and_an_empty_key_never_give_the_same_bytes() {
    let absent = plan_with("word = \"delete\"\n").expect("read");
    let empty = plan_with("word = \"delete\"\nvariant = \"\"\n").expect("read");
    assert_eq!(absent.binding.variant, None);
    assert_eq!(empty.binding.variant.as_deref(), Some(""));
    assert_ne!(
        absent.canonical().expect("bytes"),
        empty.canonical().expect("bytes"),
        "tag 0 against tag 1 with a length of 0"
    );
    let for_empty = plan_with("for = \"\"\n").expect("read");
    let for_absent = plan_with("").expect("read");
    assert_ne!(
        for_empty.canonical().expect("bytes"),
        for_absent.canonical().expect("bytes")
    );
}

#[test]
fn the_same_text_under_another_binding_key_gives_other_bytes() {
    let under = |key: &str| {
        plan_with(&format!("{key} = \"x\"\n"))
            .expect("read")
            .canonical()
            .expect("bytes")
    };
    let all = [under("for"), under("kind"), under("word"), under("variant")];
    for (at, one) in all.iter().enumerate() {
        for other in &all[at + 1..] {
            assert_ne!(one, other);
        }
    }
}
