//! Pattern: Registry - the ONE table of the words of the short form. The reader reads against it, the writer writes with it, and the docs
//! print it.

/// The words of the short form, grouped by the place they stand in.
#[derive(Debug)]
pub struct ShortKeys {
    /// The tables of the file.
    pub tables: [&'static str; 2],
    /// `[workflow]`: `version` is checked only; `for`, `kind`, `word`, `variant` are the BINDING that the plan carries.
    pub workflow: [&'static str; 7],
    /// A step of the profile `data` (a shipped workflow file): it never says who does a step or behind which gate.
    pub data_step: [&'static str; 6],
    /// A step of the profile `process`: `actor` and `gate` are descriptions, never a permit.
    pub process_step: [&'static str; 8],
    /// An arm of a `switch`.
    pub arm: [&'static str; 2],
    /// The typed `when` of an arm.
    pub when: [&'static str; 4],
    /// The words of the profile.
    pub profiles: [&'static str; 2],
}

/// The table.
pub const SHORT_KEYS: ShortKeys = ShortKeys {
    tables: ["workflow", "step"],
    workflow: [
        "name", "profile", "version", "for", "kind", "word", "variant",
    ],
    data_step: ["id", "call", "with", "switch", "otherwise", "then"],
    process_step: [
        "id",
        "call",
        "with",
        "switch",
        "otherwise",
        "then",
        "actor",
        "gate",
    ],
    arm: ["when", "then"],
    when: ["test", "step", "field", "equals"],
    profiles: ["data", "process"],
};
