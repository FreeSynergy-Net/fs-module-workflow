//! Pattern: Value Object – the leading comment block of a file (every serde parser drops it; here it is kept whole).

/// The leading comment lines of `text` (up to the first line that is neither a comment nor blank), as they stand; `None`
/// when the file starts with data.
#[must_use]
pub fn leading_comments(text: &str) -> Option<String> {
    let mut lines = Vec::new();
    for line in text.lines() {
        let t = line.trim_start();
        if t.starts_with('#') {
            lines.push(line);
        } else if !t.is_empty() || !lines.is_empty() {
            break;
        }
    }
    if lines.is_empty() {
        None
    } else {
        Some(lines.join("\n"))
    }
}

/// How many comment lines stand after the leading block: they are not kept (a serde reader has no place for them) and the
/// file report says so.
#[must_use]
pub fn inner_comment_count(text: &str) -> usize {
    let lead = leading_comments(text).map_or(0, |b| b.lines().count());
    text.lines()
        .filter(|l| l.trim_start().starts_with('#'))
        .count()
        .saturating_sub(lead)
}

/// The first comment line without its marker: a one-line summary for the workflow.
#[must_use]
pub fn first_line(block: &str) -> Option<String> {
    let line = block.lines().next()?.trim_start_matches('#').trim();
    (!line.is_empty()).then(|| line.to_owned())
}
