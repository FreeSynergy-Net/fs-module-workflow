//! Pattern: Value Object – the alias table `workflow-aliases.tsv`: old name, tab, new name; `#` lines are comments.

use fs_kernel_types::WorkflowName;

/// The rows of the table that read, and the lines that do not.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AliasTable {
    /// `(old, new)` in file order.
    pub rows: Vec<(WorkflowName, WorkflowName)>,
    /// Lines that are no row (line number, text): reported, never dropped silently.
    pub unreadable: Vec<(usize, String)>,
}

impl AliasTable {
    /// Reads the table text.
    #[must_use]
    pub fn parse(text: &str) -> Self {
        use fs_kernel_types::CheckedName;
        let mut table = Self::default();
        for (n, line) in text.lines().enumerate() {
            if line.trim().is_empty() || line.starts_with('#') {
                continue;
            }
            let row = line.split_once('\t').and_then(|(old, new)| {
                Some((
                    WorkflowName::parse(old.trim()).ok()?,
                    WorkflowName::parse(new.trim()).ok()?,
                ))
            });
            match row {
                Some(row) => table.rows.push(row),
                None => table.unreadable.push((n + 1, line.to_owned())),
            }
        }
        table
    }

    /// The old names of `name`.
    pub fn old_names<'a>(
        &'a self,
        name: &'a WorkflowName,
    ) -> impl Iterator<Item = &'a WorkflowName> {
        self.rows
            .iter()
            .filter(move |(_, new)| new == name)
            .map(|(old, _)| old)
    }
}
