//! Pattern: Value Object (sum of two sources of one text) – a title or summary is either the NAME of a shared text object or text imported as it stands.

use fs_types::ObjectName;

/// Pattern: Value Object – what is shown for a title or summary. `Named` points to a text object (define once, all languages
/// inside it); `Imported` is the plain text of a source file, kept until someone gives it a name. The reader of a form asks
/// the object, never the variant.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Shown<T> {
    /// The name of a text object.
    Named(ObjectName),
    /// The text as the source wrote it.
    Imported(T),
}
