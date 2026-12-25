//! Round-trip rows of the short form: TOML -> plan -> TOML -> plan is the same plan, and the writer's text is canonical (writing the
//! plan that was read from the writer's own text gives the same bytes). The YAML side of the equality (Serverless Workflow YAML ->
//! workflow -> plan) is the row of the conversion head, which runs both readers on the 17 shipped files before the YAML is deleted.

use fs_workflow_short::flow::{Flow, Origin};
use fs_workflow_short::short_toml::read_flow;
use fs_workflow_short::short_write::{Profile, write_flow};

const DELETE: &str = r#"[workflow]
name = "object-delete"
profile = "data"

[[step]]
id = "confirm"
call = "confirm:0.0.1@operator"

[step.with]
text = "workflow.confirm.delete"

[[step]]
id = "route"
otherwise = "end"

[[step.switch]]
when = { test = "answer", step = "confirm", equals = "yes" }
then = "delete"

[[step.switch]]
when = { test = "answer", step = "confirm", equals = "no" }
then = "end"

[[step]]
id = "delete"
call = "delete:0.0.1@fs"
"#;

const FIELD: &str = r#"[workflow]
name = "count-rounds"
profile = "process"

[[step]]
id = "check"
call = "gates:0.0.18@fs"
then = "again"

[[step]]
id = "again"
otherwise = "end"

[[step.switch]]
when = { test = "field", step = "check", field = "round", equals = 3 }
then = "check"
"#;

fn round(source: &str, profile: Profile) {
    let plan = read_flow(source, Origin::Other).expect("the source reads");
    let text = write_flow(&plan, profile, &[]).expect("the plan writes");
    let again = read_flow(&text, Origin::Other).expect("the written text reads");
    assert_eq!(plan, again, "the plan changed in the round trip:\n{text}");
    let text2 = write_flow(&again, profile, &[]).expect("writes again");
    assert_eq!(text, text2, "the text is not canonical");
}

#[test]
fn a_confirm_flow_with_arms_and_otherwise_round_trips() {
    round(DELETE, Profile::Data);
}

#[test]
fn a_field_test_and_a_then_round_trip() {
    round(FIELD, Profile::Process);
}

#[test]
fn the_canonical_text_is_the_text_of_the_rows() {
    let plan = read_flow(DELETE, Origin::Other).unwrap();
    assert_eq!(write_flow(&plan, Profile::Data, &[]).unwrap(), DELETE);
    let plan = read_flow(FIELD, Origin::Other).unwrap();
    assert_eq!(write_flow(&plan, Profile::Process, &[]).unwrap(), FIELD);
}

#[test]
fn comments_are_kept_as_lines_before_the_header() {
    let plan = read_flow(DELETE, Origin::Other).unwrap();
    let text = write_flow(
        &plan,
        Profile::Data,
        &["why: a rule lives here", "second line"],
    )
    .unwrap();
    assert!(text.starts_with("# why: a rule lives here\n# second line\n[workflow]"));
    assert_eq!(
        read_flow(&text, Origin::Other).unwrap(),
        plan,
        "comments change nothing in the plan"
    );
}

#[test]
fn a_reference_in_with_is_refused_with_a_sentence_until_the_reader_has_a_key_for_it() {
    use fs_kernel_types::CheckedName as _;
    use fs_workflow::Arg;
    use fs_workflow::InputRef;
    use fs_workflow::{CallRef, StepId};
    use fs_workflow_run::{Plan, TaskStep};
    let id = StepId::parse("one").unwrap();
    let call = CallRef::parse("a.b:0.0.1@operator").unwrap();
    let with = vec![Arg::input(
        "repo",
        InputRef::parse("${ .input.repo }").unwrap(),
    )];
    let name = fs_kernel_types::WorkflowName::parse("pipe-local").unwrap();
    let plan = Plan::new(name, vec![TaskStep::call_with(id, call, with)]);
    let why = write_flow(&Flow::of(plan), Profile::Data, &[])
        .expect_err("refused")
        .to_string();
    assert!(why.contains("reference") && why.contains("repo"), "{why}");
}

#[test]
fn a_literal_with_quotes_backslashes_equals_and_a_line_break_round_trips_byte_exact() {
    use fs_kernel_types::CheckedName as _;
    use fs_workflow::Arg;
    use fs_workflow::{CallRef, StepId};
    use fs_workflow_run::{Plan, TaskStep};
    let text = "say \"hi\" \\ a = b\nnext\tline # not a comment";
    let step = TaskStep::call_with(
        StepId::parse("one").unwrap(),
        CallRef::parse("a.b:0.0.1@operator").unwrap(),
        vec![Arg::literal("note", text), Arg::literal("two words", "x")],
    );
    let plan = Plan::new(
        fs_kernel_types::WorkflowName::parse("pipe-local").unwrap(),
        vec![step],
    );
    let written = write_flow(&Flow::of(plan.clone()), Profile::Data, &[]).unwrap();
    let again = read_flow(&written, Origin::Other).unwrap().plan;
    assert_eq!(again, plan, "{written}");
    let kept = again.steps[0].with[0].literal_text().unwrap();
    assert_eq!(kept, text, "the literal is byte exact");
}

#[test]
fn a_comment_with_a_line_break_cannot_carry_toml_into_the_file() {
    let plan = read_flow(DELETE, Origin::Other).unwrap();
    let text = write_flow(
        &plan,
        Profile::Data,
        &[
            "first\n[[step]]\nid = \"evil\"\r\ncall = \"x:0.0.1@y\"",
            "bell\u{7}here",
        ],
    )
    .unwrap();
    assert!(
        text.starts_with("# first\n# [[step]]\n# id = \"evil\"\n# \n# call"),
        "{text}"
    );
    assert!(
        text.contains("# bellhere\n"),
        "control characters are dropped: {text}"
    );
    assert_eq!(
        read_flow(&text, Origin::Other).unwrap(),
        plan,
        "the comment changed nothing in the plan"
    );
}

/// WV-3 head B: the short form carries the binding (`for`, `kind`, `word`, `variant`) into the plan and back, so a flow read from it binds
/// and digests like the same flow read from YAML. A flow with no binding keys has an empty binding (and the old digest of that shape).
mod binding {
    use fs_kernel_interfaces::module::ProgramName;
    use fs_kernel_types::CheckedName as _;
    use fs_workflow_run::{Plan, WorkflowDigest};
    use fs_workflow_short::flow::{Origin, ProgramRefusal};
    use fs_workflow_short::short_toml::read_flow;
    use fs_workflow_short::short_write::{Profile, write_flow};

    const BOUND: &str = "[workflow]\nname = \"object-delete\"\nprofile = \"data\"\nfor = \"files\"\nkind = \"Object\"\nword = \"delete\"\nvariant = \"confirmed\"\n\n[[step]]\nid = \"one\"\ncall = \"delete:0.0.1@fs\"\n";

    /// The same flow without `for`: it reads under every origin.
    fn no_program() -> String {
        BOUND.replace("for = \"files\"\n", "")
    }

    fn plan(source: &str) -> Plan {
        read_flow(source, Origin::Other).expect("a flow").plan
    }

    /// A program, as the package host hands it in from the checked package.
    fn program(name: &str) -> ProgramName {
        ProgramName::parse(name).expect("a program")
    }

    #[test]
    fn the_four_keys_come_into_the_plan_and_go_back_out_on_the_package_host_s_install() {
        let own = [program("calendars"), program("files")];
        let flow = read_flow(BOUND, Origin::PackageHost(&own)).expect("a flow");
        let binding = &flow.plan.binding;
        assert_eq!(binding.program.as_deref(), Some("files"));
        assert_eq!(binding.kind.as_deref(), Some("Object"));
        assert_eq!(binding.word.as_deref(), Some("delete"));
        assert_eq!(binding.variant.as_deref(), Some("confirmed"));
        let written = write_flow(&flow, Profile::Data, &[]).expect("written");
        assert_eq!(
            written, BOUND,
            "the writer writes the keys in the fixed order"
        );
        let again = read_flow(&written, Origin::PackageHost(&own)).expect("a flow");
        assert_eq!(flow, again);
    }

    #[test]
    fn on_the_install_a_for_naming_another_package_s_program_is_refused_with_its_reason() {
        let refused = read_flow(BOUND, Origin::PackageHost(&[program("calendars")]))
            .expect_err("another package's program");
        assert_eq!(
            refused.program_refusal(),
            Some(&ProgramRefusal::NotTheInstallingPackages {
                named: "files".to_owned()
            })
        );
        assert!(refused.to_string().contains("files"), "{refused}");
    }

    #[test]
    fn a_package_with_no_program_refuses_every_for_and_reads_a_file_without_it() {
        let refused = read_flow(BOUND, Origin::PackageHost(&[])).expect_err("no program owned");
        assert!(matches!(
            refused.program_refusal(),
            Some(ProgramRefusal::NotTheInstallingPackages { .. })
        ));
        let flow = read_flow(&no_program(), Origin::PackageHost(&[])).expect("a flow");
        assert_eq!(flow.plan.binding.program, None);
    }

    #[test]
    fn a_for_that_is_no_text_is_refused_with_its_reason() {
        let source = BOUND.replace("for = \"files\"", "for = 3");
        let refused =
            read_flow(&source, Origin::PackageHost(&[program("files")])).expect_err("no text");
        assert_eq!(refused.program_refusal(), Some(&ProgramRefusal::NoText));
    }

    #[test]
    fn for_is_refused_under_every_other_origin_and_the_rest_still_reads() {
        let refused = read_flow(BOUND, Origin::Other).expect_err("refused");
        assert_eq!(
            refused.program_refusal(),
            Some(&ProgramRefusal::OutsideInstall)
        );
        let flow = read_flow(&no_program(), Origin::Other).expect("a flow");
        assert_eq!(flow.plan.binding.program, None);
        assert_eq!(flow.plan.binding.kind.as_deref(), Some("Object"));
    }

    #[test]
    fn a_changed_key_changes_the_digest_and_no_key_binds_nothing() {
        let digest = |source: &str| -> WorkflowDigest {
            WorkflowDigest::of(&plan(source)).expect("a digest")
        };
        let bound = no_program();
        assert_ne!(
            digest(&bound),
            digest(&bound.replace("delete\"\nvariant", "restore\"\nvariant"))
        );
        let bare = bound
            .replace("kind = \"Object\"\n", "")
            .replace("word = \"delete\"\n", "")
            .replace("variant = \"confirmed\"\n", "");
        assert_eq!(plan(&bare).binding, fs_workflow_run::PlanBinding::default());
        assert_ne!(digest(&bare), digest(&bound));
    }

    #[test]
    fn a_binding_key_that_is_no_text_is_refused() {
        let source = no_program().replace("kind = \"Object\"", "kind = 7");
        let why = read_flow(&source, Origin::Other)
            .expect_err("refused")
            .to_string();
        assert!(why.contains("kind"), "{why}");
    }
}
