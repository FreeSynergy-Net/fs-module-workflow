//! The description of the two types: what a generated frontend is told (ADR 0066).
//!
//! Pattern: Registry entry (trait first) - [`WorkflowType`] and [`StepType`] implement `DescribesType` from `fs-types`, so
//! `TypeRegistry::register::<T>()` puts them in the catalog the module serves. Labels are the words of `catalog/commands.json`
//! (`workflow.*`, `step.*`). Deviation: unit structs instead of `fs_workflow::Workflow`/`Step` themselves (orphan rule); the
//! fields are the ones the forms serve (`stepCount` is a count the list shows, not a field of the stored workflow).

use fs_kernel_types::{BasicType, DescribesType, FieldDescription, TypeDescription};

use crate::names::PROGRAM;

/// The name of the type of a workflow in the catalog.
pub const WORKFLOW: &str = "Workflow";
/// The name of the type of a step in the catalog.
pub const STEP: &str = "Step";

fn field(name: &str, basic: BasicType, label: &str) -> FieldDescription {
    FieldDescription::new(name, basic).label(label)
}

/// The workflow as a data type.
pub struct WorkflowType;

impl DescribesType for WorkflowType {
    fn describe() -> TypeDescription {
        TypeDescription::new(
            WORKFLOW,
            PROGRAM,
            "Serverless Workflow 1.0 document",
            "workflow",
        )
        .field(field("name", BasicType::Key, "workflow.name"))
        .field(field("title", BasicType::Text, "workflow.title"))
        .field(field(
            "summary",
            BasicType::MultilineText,
            "workflow.summary",
        ))
        .field(field("aliases", BasicType::Key, "workflow.aliases").multiple())
        .field(field("family", BasicType::Key, "workflow.family"))
        .field(
            field("status", BasicType::Choice, "workflow.status")
                .choices(&["runnable", "description-only"]),
        )
        .field(field("stepCount", BasicType::Integer, "workflow.steps"))
        .field(field(
            "foreignCount",
            BasicType::Integer,
            "workflow.foreign-count",
        ))
    }
}

/// The step as a data type.
pub struct StepType;

impl DescribesType for StepType {
    fn describe() -> TypeDescription {
        TypeDescription::new(STEP, PROGRAM, "Serverless Workflow 1.0 task", "step")
            .field(field("step", BasicType::Text, "step.id"))
            .field(field("position", BasicType::Integer, "step.position"))
            .field(field("kindWord", BasicType::Key, "step.kind-word"))
            .field(
                field("column", BasicType::Choice, "step.column")
                    .choices(&["person", "ai", "machine", "other"]),
            )
            .field(field("actorType", BasicType::Key, "step.actor-type"))
            .field(
                field("taskKind", BasicType::Choice, "step.task-kind")
                    .choices(&["objective", "subjective"]),
            )
            .field(field("gate", BasicType::Key, "step.gate"))
            .field(field("botSeat", BasicType::Key, "step.bot-seat"))
            .field(field(
                "description",
                BasicType::MultilineText,
                "step.summary",
            ))
            .field(field("call", BasicType::Text, "step.call"))
    }
}
