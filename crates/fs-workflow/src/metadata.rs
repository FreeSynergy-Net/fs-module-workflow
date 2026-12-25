//! The typed metadata of a workflow document (`document.metadata`): what the importer read ONCE, so nobody parses the stored YAML
//! again to find a key.
//!
//! Pattern: Value Object (parse, don't validate) – a key is checked at the edge, a value is one of three scalar kinds. An entry whose
//! value is not a scalar (a list, a mapping, null) is NOT typed here: it stays in the foreign `document` part (nothing is lost) and
//! is counted in [`Metadata::untyped`], so a reader that needs a key can tell "absent" from "present but not readable" and fail closed.

/// The longest key of a metadata entry, in bytes.
pub const METADATA_KEY_MAX: usize = 128;

/// A checked metadata key (`freesynergy.net:profile`): not empty, at most [`METADATA_KEY_MAX`] bytes, no space, no control character.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct MetadataKey(String);

impl MetadataKey {
    /// The key `text`; `None` when it is empty, too long, or holds a space or control character.
    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        let good = !text.is_empty()
            && text.len() <= METADATA_KEY_MAX
            && text.chars().all(|c| !c.is_control() && !c.is_whitespace());
        good.then(|| Self(text.to_owned()))
    }

    /// The key as text.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// A scalar value of a metadata entry.
///
/// A new kind here is never added alone: `fs-workflow-run` writes every kind into the canonical bytes of a plan (`plan_canonical.rs`,
/// `value_bytes`), and a kind it does not know makes the plan refuse its digest. The head that adds a kind extends that function and
/// raises its format name (`/2`) in the same go; the test `every_kind_is_named_here` below stops compiling until it is told.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum MetadataValue {
    /// A text.
    Text(String),
    /// A whole number.
    Whole(i64),
    /// Yes or no.
    Flag(bool),
}

/// The most key names of untyped entries a [`Metadata`] keeps. Past it the names are dropped and [`Metadata::names_dropped`] says so, so a
/// reader that needs to know whether an untyped entry hides a key of its namespace fails closed.
pub const UNTYPED_NAMES_MAX: usize = 64;

/// The typed entries of `document.metadata`, in file order, how many entries could not be typed, and the NAMES of those entries.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Metadata {
    entries: Vec<(MetadataKey, MetadataValue)>,
    untyped: usize,
    /// The key text of untyped entries, as the file wrote it (at most [`UNTYPED_NAMES_MAX`]).
    untyped_names: Vec<String>,
    /// More untyped entries were met than names fit: some names are not here.
    names_dropped: bool,
}

impl Metadata {
    /// No metadata.
    #[must_use]
    pub fn none() -> Self {
        Self::default()
    }

    /// With one more typed entry (a second entry of the same key replaces nothing: the first stays and the second is counted untyped).
    #[must_use]
    pub fn with(mut self, key: MetadataKey, value: MetadataValue) -> Self {
        if self.entries.iter().any(|(k, _)| *k == key) {
            self.untyped += 1;
        } else {
            self.entries.push((key, value));
        }
        self
    }

    /// With one entry counted as not typed (its value is not a scalar, or its key is no checked key).
    #[must_use]
    pub fn with_untyped(mut self) -> Self {
        self.untyped += 1;
        self
    }

    /// With one entry counted as not typed AND its key kept by name (the key as the file wrote it, which may be no checked key). Past
    /// [`UNTYPED_NAMES_MAX`] names the name is not kept and [`Metadata::names_dropped`] is set.
    #[must_use]
    pub fn with_untyped_named(mut self, name: &str) -> Self {
        self.untyped += 1;
        if self.untyped_names.len() < UNTYPED_NAMES_MAX {
            self.untyped_names.push(name.to_owned());
        } else {
            self.names_dropped = true;
        }
        self
    }

    /// Notes that names of untyped entries were lost (a reader of a stored record that lost them).
    #[must_use]
    pub fn with_names_dropped(mut self) -> Self {
        self.names_dropped = true;
        self
    }

    /// The names of the untyped entries that are kept.
    #[must_use]
    pub fn untyped_names(&self) -> &[String] {
        &self.untyped_names
    }

    /// Whether some names of untyped entries were not kept.
    #[must_use]
    pub fn names_dropped(&self) -> bool {
        self.names_dropped
    }

    /// The value of `key`, if it is typed here.
    #[must_use]
    pub fn get(&self, key: &str) -> Option<&MetadataValue> {
        self.entries
            .iter()
            .find(|(k, _)| k.as_str() == key)
            .map(|(_, v)| v)
    }

    /// The text of `key`: `Some` only when it is typed AND a text.
    #[must_use]
    pub fn text(&self, key: &str) -> Option<&str> {
        match self.get(key)? {
            MetadataValue::Text(t) => Some(t),
            _ => None,
        }
    }

    /// The typed entries, in file order.
    #[must_use]
    pub fn entries(&self) -> &[(MetadataKey, MetadataValue)] {
        &self.entries
    }

    /// How many entries could not be typed (they are still in the foreign `document` part).
    #[must_use]
    pub fn untyped(&self) -> usize {
        self.untyped
    }
}

#[cfg(test)]
mod kind_list {
    use super::MetadataValue;

    /// Names every kind of `MetadataValue` with no wildcard: adding a kind stops this from compiling, which is the reminder to extend
    /// the canonical bytes of a plan (`fs-workflow-run`, `value_bytes`) and raise their format name in the same head.
    #[test]
    fn every_kind_is_named_here() {
        for value in [
            MetadataValue::Text(String::new()),
            MetadataValue::Whole(0),
            MetadataValue::Flag(false),
        ] {
            match value {
                MetadataValue::Text(_) | MetadataValue::Whole(_) | MetadataValue::Flag(_) => {}
            }
        }
    }
}
