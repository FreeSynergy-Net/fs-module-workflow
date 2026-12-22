//! Pattern: Specification – the one rule "lower-case words joined by `-`" that several checked names share (define once).

use fs_kernel_types::TypeProblem;

/// Whether `text` is `[a-z0-9]` words joined by single `-`, starting with a letter, at most `max` bytes.
///
/// # Errors
/// `Empty`, `TooLong`, `Character`.
pub(crate) fn lower_words(text: &str, max: usize) -> Result<(), TypeProblem> {
    let Some(first) = text.bytes().next() else {
        return Err(TypeProblem::Empty);
    };
    if text.len() > max {
        return Err(TypeProblem::TooLong);
    }
    let plain = |b: u8| b.is_ascii_lowercase() || b.is_ascii_digit();
    let whole = first.is_ascii_lowercase()
        && text.bytes().all(|b| plain(b) || b == b'-')
        && !text.ends_with('-')
        && !text.contains("--");
    if whole {
        Ok(())
    } else {
        Err(TypeProblem::Character)
    }
}
