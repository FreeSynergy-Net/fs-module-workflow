//! Kit rows of the short form reader (floors 2, 7 and the shape rules of CUT-workflow-short-form.md).

use fs_workflow_notation::{Limits, read_short};

fn read_flow(
    source: &str,
) -> Result<
    (fs_workflow_plan::Plan, fs_workflow_notation::Profile),
    fs_workflow_notation::FlowProblem,
> {
    read_short(source, &Limits::default())
}

const HEAD: &str = "[workflow]\nname = \"object-delete\"\nprofile = \"data\"\n";

fn refused(source: &str, word: &str) {
    let why = read_flow(source).expect_err("must be refused").to_string();
    assert!(why.contains(word), "`{why}` does not name `{word}`");
}

#[test]
fn a_data_flow_reads_into_a_plan() {
    let source = format!("{HEAD}[[step]]\nid = \"one\"\ncall = \"object.delete:0.0.1@operator\"\n");
    assert!(read_flow(&source).is_ok());
}

#[test]
fn an_unknown_key_is_refused_with_its_name() {
    let source = format!(
        "{HEAD}[[step]]\nid = \"one\"\ncall = \"object.delete:0.0.1@operator\"\nactr = \"person\"\n"
    );
    refused(&source, "actr");
}

#[test]
fn a_data_file_carries_no_actor_and_no_gate() {
    for key in [
        "actor = \"person\"",
        "gate = \"confirm\"",
        "kind = \"objective\"",
        "actor-type = \"Person\"",
    ] {
        let source = format!(
            "{HEAD}[[step]]\nid = \"one\"\ncall = \"object.delete:0.0.1@operator\"\n{key}\n"
        );
        refused(&source, key.split(' ').next().unwrap());
    }
}

#[test]
fn a_process_file_may_describe_actor_and_gate() {
    let source = "[workflow]\nname = \"pipe-local\"\nprofile = \"process\"\n[[step]]\nid = \"one\"\ncall = \"object.delete:0.0.1@operator\"\nactor = \"machine\"\n";
    assert!(read_flow(source).is_ok());
}

#[test]
fn an_unknown_profile_is_refused() {
    refused(
        "[workflow]\nname = \"x-y\"\nprofile = \"free\"\n[[step]]\nid = \"one\"\ncall = \"a.b:0.0.1@operator\"\n",
        "free",
    );
}

#[test]
fn two_action_keys_and_none_are_refused() {
    let both =
        format!("{HEAD}[[step]]\nid = \"one\"\ncall = \"a.b:0.0.1@operator\"\nswitch = []\n");
    refused(&both, "exactly one action key");
    let none = format!("{HEAD}[[step]]\nid = \"one\"\n");
    refused(&none, "exactly one action key");
}

#[test]
fn a_duplicate_id_and_an_unknown_then_are_refused() {
    let twice = format!(
        "{HEAD}[[step]]\nid = \"one\"\ncall = \"a.b:0.0.1@operator\"\n[[step]]\nid = \"one\"\ncall = \"a.b:0.0.1@operator\"\n"
    );
    refused(&twice, "twice");
    let lost = format!(
        "{HEAD}[[step]]\nid = \"one\"\ncall = \"a.b:0.0.1@operator\"\nthen = \"nowhere\"\n"
    );
    refused(&lost, "nowhere");
}

#[test]
fn an_arm_without_when_is_refused() {
    let source = format!("{HEAD}[[step]]\nid = \"ask\"\nswitch = [{{ then = \"end\" }}]\n");
    refused(&source, "when");
}

#[test]
fn the_header_of_a_shipped_flow_names_version_for_and_word() {
    let source = "[workflow]\nname = \"object-delete\"\nprofile = \"data\"\nversion = \"0.0.1\"\nkind = \"Object\"\nword = \"delete\"\n[[step]]\nid = \"one\"\ncall = \"delete:0.0.1@fs\"\n";
    assert!(read_flow(source).is_ok());
}

#[test]
fn a_title_in_the_header_is_refused_it_is_derived_from_the_name() {
    let source = "[workflow]\nname = \"object-delete\"\nprofile = \"data\"\ntitle = \"x\"\n[[step]]\nid = \"one\"\ncall = \"delete:0.0.1@fs\"\n";
    let why = read_flow(source).expect_err("refused").to_string();
    assert!(why.contains("title"), "{why}");
}

#[test]
fn a_with_value_holding_a_reference_is_read_when_it_names_a_step_of_the_flow() {
    let ok = format!(
        "{HEAD}[[step]]\nid = \"fetch\"\ncall = \"a.b:0.0.1@fs\"\n[[step]]\nid = \"one\"\ncall = \"a.b:0.0.1@fs\"\nwith = {{ x = \"${{ .step.fetch.title }}\", y = \"${{ $context.fetch.title }}\" }}\n"
    );
    assert!(read_flow(&ok).is_ok());
    let lost = format!(
        "{HEAD}[[step]]\nid = \"one\"\ncall = \"a.b:0.0.1@fs\"\nwith = {{ x = \"${{ .step.nowhere.title }}\" }}\n"
    );
    refused(&lost, "nowhere");
    assert_eq!(read_flow(&lost).unwrap_err().code(), "short-unknown-step");
    let bad = format!(
        "{HEAD}[[step]]\nid = \"one\"\ncall = \"a.b:0.0.1@fs\"\nwith = {{ x = \"${{ .nothing }}\" }}\n"
    );
    assert_eq!(read_flow(&bad).unwrap_err().code(), "short-reference-form");
}

#[test]
fn a_reference_to_a_step_whose_id_is_no_kebab_name_is_refused_with_its_own_code() {
    let source = format!(
        "{HEAD}[[step]]\nid = \"Fetch_One\"\ncall = \"a.b:0.0.1@fs\"\n[[step]]\nid = \"one\"\ncall = \"a.b:0.0.1@fs\"\nwith = {{ x = \"${{ $context.Fetch_One.title }}\" }}\n"
    );
    assert_eq!(
        read_flow(&source).unwrap_err().code(),
        "reference-step-not-kebab"
    );
}

#[test]
fn otherwise_on_a_call_step_is_refused() {
    let source =
        format!("{HEAD}[[step]]\nid = \"one\"\ncall = \"a.b:0.0.1@fs\"\notherwise = \"end\"\n");
    refused(&source, "otherwise");
}

#[test]
fn the_header_keys_and_actor_gate_must_be_texts() {
    let version = "[workflow]\nname = \"x-y\"\nprofile = \"data\"\nversion = 5\n[[step]]\nid = \"one\"\ncall = \"a.b:0.0.1@fs\"\n";
    refused(version, "version");
    let actor = "[workflow]\nname = \"x-y\"\nprofile = \"process\"\n[[step]]\nid = \"one\"\ncall = \"a.b:0.0.1@fs\"\nactor = 3\n";
    refused(actor, "actor");
}

#[test]
fn a_file_over_the_limit_is_refused_before_it_is_parsed() {
    let big = "#".repeat(Limits::FLOOR.file_bytes + 1);
    refused(&big, "limit");
    assert_eq!(read_flow(&big).unwrap_err().code(), "short-file-too-large");
    // at the limit the size is no reason (the text is a comment: it fails later, for another reason)
    let at = "#".repeat(Limits::FLOOR.file_bytes);
    assert_ne!(read_flow(&at).unwrap_err().code(), "short-file-too-large");
}

#[test]
fn a_flow_with_more_steps_than_the_limit_is_refused_before_it_is_parsed() {
    let tight = Limits {
        steps: 2,
        ..Limits::default()
    };
    let steps = |n: usize| {
        let mut s = HEAD.to_owned();
        for i in 0..n {
            s.push_str(&format!(
                "[[step]]\nid = \"s{i}\"\ncall = \"a.b:0.0.1@fs\"\n"
            ));
        }
        s
    };
    assert!(read_short(&steps(2), &tight).is_ok());
    assert_eq!(
        read_short(&steps(3), &tight).unwrap_err().code(),
        "short-too-many-steps"
    );
    // a caller can only tighten: a larger value than the floor is the floor
    let wide = Limits {
        steps: 10_000,
        file_bytes: usize::MAX,
    };
    assert!(read_short(&steps(513), &wide).is_err());
}

#[test]
fn the_key_table_is_the_single_source_of_the_words() {
    use fs_workflow_notation::SHORT_KEYS;
    // every word of the table is read by the reader: a process step with every key of the table is accepted as far as the keys go
    for key in SHORT_KEYS.workflow {
        let source = format!(
            "[workflow]\nname = \"x-y\"\nprofile = \"data\"\n{key} = \"v\"\n[[step]]\nid = \"one\"\ncall = \"a.b:0.0.1@fs\"\n"
        );
        if let Err(why) = read_flow(&source) {
            assert_ne!(why.code(), "short-unknown-key", "{key}");
        }
    }
    assert_eq!(SHORT_KEYS.tables, ["workflow", "step"]);
}

#[test]
fn the_step_bound_holds_for_other_spellings_of_the_array_too() {
    let tight = Limits {
        steps: 1,
        ..Limits::default()
    };
    let spaced = format!(
        "{HEAD}[[ step ]]\nid = \"a\"\ncall = \"a.b:0.0.1@fs\"\n[[ step ]]\nid = \"b\"\ncall = \"a.b:0.0.1@fs\"\n"
    );
    assert_eq!(
        read_short(&spaced, &tight).unwrap_err().code(),
        "short-too-many-steps"
    );
    let inline = format!(
        "{HEAD}step = [{{ id = \"a\", call = \"a.b:0.0.1@fs\" }}, {{ id = \"b\", call = \"a.b:0.0.1@fs\" }}]\n"
    );
    assert_eq!(
        read_short(&inline, &tight).unwrap_err().code(),
        "short-too-many-steps"
    );
}

#[test]
fn a_deeply_nested_with_value_within_the_size_bound_is_refused_cleanly() {
    let deep = format!(
        "{HEAD}[[step]]\nid = \"one\"\ncall = \"a.b:0.0.1@fs\"\nwith = {{ x = {}{} }}\n",
        "[".repeat(100_000),
        "]".repeat(100_000)
    );
    let why = read_flow(&deep).unwrap_err();
    assert_eq!(why.code(), "short-not-toml");
}

#[test]
fn a_toml_refusal_names_the_line_and_never_quotes_the_input() {
    let source = format!("{HEAD}secret-looking = = oops\n");
    let why = read_flow(&source).unwrap_err();
    assert_eq!(why.code(), "short-not-toml");
    let text = why.to_string();
    assert!(text.contains("line 4"), "{text}");
    assert!(!text.contains("oops"), "{text}");
}
