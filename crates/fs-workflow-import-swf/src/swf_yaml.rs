//! Pattern: Adapter – the format `SwfYaml`: Serverless Workflow YAML bytes in, the things to make for the kind `workflows` out.

use std::io::{Read, Write};

use fs_kernel_interfaces::object::{
    Format, FormatProblem, Keyed, LeftOut, Node, ReadLimits, Reading, Written,
};
use fs_kernel_formats::{FormatSpec, KindKey};

use crate::made::reading_of;
use crate::spec::declaration;
use crate::{WalkProblem, Walked, Walker};

/// Pattern: Adapter – the one object behind `fs_kernel_interfaces::object::Format` for Serverless Workflow YAML. It reads only: it
/// has no store, no clock and no path; the host hands it the bytes.
#[derive(Clone, Debug)]
pub struct SwfYaml {
    spec: FormatSpec,
}

impl SwfYaml {
    /// The format with its declaration.
    #[must_use]
    pub fn new() -> Self {
        Self {
            spec: declaration(),
        }
    }

    /// The workflow of one file in OUR objects (steps, foreign parts), beside the generic [`Format::read`].
    ///
    /// # Errors
    /// [`WalkProblem`] when the file is refused as a whole.
    pub fn walk(&self, text: &str, file: &str) -> Result<Walked, WalkProblem> {
        Walker.walk(text, file)
    }
}

impl Default for SwfYaml {
    fn default() -> Self {
        Self::new()
    }
}

impl Keyed for SwfYaml {
    fn key(&self) -> &str {
        self.spec.media_type.as_str()
    }
}

impl Format for SwfYaml {
    fn spec(&self) -> &FormatSpec {
        &self.spec
    }

    fn read(
        &self,
        bytes: &mut dyn Read,
        into: &KindKey,
        limits: ReadLimits,
    ) -> Result<Reading, FormatProblem> {
        if !self.spec.shapes.contains(into) {
            return Err(FormatProblem::NotOffered);
        }
        let mut raw = Vec::new();
        bytes
            .take(limits.bytes.saturating_add(1))
            .read_to_end(&mut raw)
            .map_err(|e| FormatProblem::Io(e.to_string()))?;
        if u64::try_from(raw.len()).unwrap_or(u64::MAX) > limits.bytes {
            return Err(FormatProblem::TooLarge);
        }
        if raw.iter().all(u8::is_ascii_whitespace) {
            return Ok(Reading::default());
        }
        let text = String::from_utf8(raw).map_err(|_| FormatProblem::NotThisFormat)?;
        let walked = Walker.walk(&text, "").map_err(|e| match e {
            WalkProblem::NotWorkflow(_) => FormatProblem::NotThisFormat,
            other => FormatProblem::Broken(other.to_string()),
        })?;
        let mut reading = reading_of(&walked.workflow);
        reading.left_out.extend(
            walked
                .report
                .left_out
                .iter()
                .map(|line| LeftOut::new("", line)),
        );
        if reading.made.len() > limits.made {
            return Err(FormatProblem::TooLarge);
        }
        Ok(reading)
    }

    fn write(&self, _tree: &Node, _out: &mut dyn Write) -> Result<Written, FormatProblem> {
        Err(FormatProblem::NotOffered)
    }
}
