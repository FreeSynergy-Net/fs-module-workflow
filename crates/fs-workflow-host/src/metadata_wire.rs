//! Pattern: Codec (Data Mapper, value side) – the typed `document.metadata` of a workflow as the field `metadata` of the shipped layer:
//! one JSON text per typed entry (`{"k": key, "t": "text"|"whole"|"flag", "v": value}`) and ONE text `{"untyped": n}` that keeps the count
//! of entries that could not be typed (the profile reader of the runner refuses on it, so it must survive a round trip).

#![allow(clippy::result_large_err)] // `Refusal` is the one refusal type of the contract

use fs_kernel_interfaces::module::{Refusal, kinds};
use fs_workflow::{Metadata, MetadataKey, MetadataValue, UNTYPED_NAMES_MAX};
use serde_json::{Value, json};

/// The most untyped entries a stored record may claim: a floor, not a profile value (a damaged or hostile count must not stall a load).
const UNTYPED_MAX: u64 = 4096;
/// The longest name of an untyped entry a stored record may claim, in bytes.
const NAME_MAX: usize = 256;

fn unreadable() -> Refusal {
    Refusal::saying(&kinds::BAD_ARGUMENTS, "stored-record")
}

/// The wire texts of `metadata`, entries first, the untyped count last.
///
/// # Errors
/// `bad-arguments` (`stored-record`): the untyped count would be above the bound the reader accepts (never write what the reader refuses).
pub fn metadata_to_wire(metadata: &Metadata) -> Result<Vec<String>, Refusal> {
    // never write what the reader refuses: a value of a kind this codec does not know counts as untyped (it stays in the foreign part)
    let mut unwritten = 0_usize;
    let mut texts: Vec<String> = Vec::new();
    for (key, value) in metadata.entries() {
        let (kind, value) = match value {
            MetadataValue::Text(text) => ("text", json!(text)),
            MetadataValue::Whole(whole) => ("whole", json!(whole)),
            MetadataValue::Flag(flag) => ("flag", json!(flag)),
            _ => {
                unwritten += 1;
                continue;
            }
        };
        texts.push(json!({"k": key.as_str(), "t": kind, "v": value}).to_string());
    }
    let untyped = u64::try_from(metadata.untyped() + unwritten).unwrap_or(u64::MAX);
    if untyped > UNTYPED_MAX {
        return Err(unreadable());
    }
    let named: Vec<&str> = metadata
        .untyped_names()
        .iter()
        .map(String::as_str)
        .collect();
    texts.push(
        json!({"untyped": untyped, "named": named, "dropped": metadata.names_dropped()})
            .to_string(),
    );
    Ok(texts)
}

/// The metadata back from its wire texts; a text that is no known shape refuses (never guessed).
///
/// # Errors
/// `bad-arguments` (`stored-record`).
pub fn metadata_from_wire(texts: &[String]) -> Result<Metadata, Refusal> {
    let mut metadata = Metadata::none();
    let mut counted = false;
    for text in texts {
        let Ok(Value::Object(map)) = serde_json::from_str::<Value>(text) else {
            return Err(unreadable());
        };
        if let Some(count) = map.get("untyped") {
            // ONE untyped text only: N texts would add up to N x the bound (A4)
            if std::mem::replace(&mut counted, true) {
                return Err(unreadable());
            }
            let count = count
                .as_u64()
                .filter(|n| *n <= UNTYPED_MAX)
                .ok_or_else(unreadable)?;
            // the names of the untyped entries (an old record has none: then every entry counts without a name, and the names are not
            // known, which a reader that needs them treats as "dropped")
            let named: Vec<&str> = match map.get("named") {
                None => Vec::new(),
                Some(Value::Array(list)) if list.len() <= UNTYPED_NAMES_MAX => list
                    .iter()
                    .map(|name| name.as_str().filter(|n| n.len() <= NAME_MAX))
                    .collect::<Option<Vec<_>>>()
                    .ok_or_else(unreadable)?,
                _ => return Err(unreadable()),
            };
            let dropped = match map.get("dropped") {
                None => count > 0 && named.is_empty(),
                Some(Value::Bool(flag)) => *flag,
                _ => return Err(unreadable()),
            };
            if u64::try_from(named.len()).unwrap_or(u64::MAX) > count {
                return Err(unreadable());
            }
            for name in &named {
                metadata = metadata.with_untyped_named(name);
            }
            for _ in 0..(count - u64::try_from(named.len()).unwrap_or(0)) {
                metadata = metadata.with_untyped();
            }
            if dropped {
                metadata = metadata.with_names_dropped();
            }
            continue;
        }
        let key = map
            .get("k")
            .and_then(Value::as_str)
            .and_then(MetadataKey::parse)
            .ok_or_else(unreadable)?;
        let value = match (map.get("t").and_then(Value::as_str), map.get("v")) {
            (Some("text"), Some(Value::String(text))) => MetadataValue::Text(text.clone()),
            (Some("whole"), Some(whole)) => {
                MetadataValue::Whole(whole.as_i64().ok_or_else(unreadable)?)
            }
            (Some("flag"), Some(Value::Bool(flag))) => MetadataValue::Flag(*flag),
            _ => return Err(unreadable()),
        };
        metadata = metadata.with(key, value);
    }
    Ok(metadata)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(text: &str) -> MetadataKey {
        MetadataKey::parse(text).expect("a key")
    }

    /// Row `codec.metadata-round-trip`: text, whole, flag and the untyped count come back equal.
    #[test]
    fn typed_entries_and_the_untyped_count_round_trip() {
        let metadata = Metadata::none()
            .with(key("a:text"), MetadataValue::Text("x".into()))
            .with(key("a:whole"), MetadataValue::Whole(-3))
            .with(key("a:flag"), MetadataValue::Flag(true))
            .with_untyped()
            .with_untyped();
        let back =
            metadata_from_wire(&metadata_to_wire(&metadata).expect("writes")).expect("reads");
        assert_eq!(back, metadata);
        assert_eq!(back.untyped(), 2);
    }

    /// Row `codec.metadata-refuses-unknown-shapes`: a text of no known shape, a wrong type tag or a bad key refuses.
    #[test]
    fn an_unknown_shape_is_refused() {
        for bad in [
            "not json",
            r#"{"k":"a:b","t":"whole","v":"3"}"#,
            r#"{"k":"has space","t":"flag","v":true}"#,
            r#"{"k":"a:b","t":"other","v":1}"#,
            r#"{"untyped":"two"}"#,
        ] {
            assert!(metadata_from_wire(&[bad.to_owned()]).is_err(), "{bad}");
        }
    }

    /// Row `codec.metadata-bounded` (A2 W2): a huge stored untyped count is refused, not looped over.
    #[test]
    fn a_huge_untyped_count_is_refused() {
        assert!(metadata_from_wire(&[json!({"untyped": u64::MAX}).to_string()]).is_err());
        assert!(metadata_from_wire(&[json!({"untyped": UNTYPED_MAX + 1}).to_string()]).is_err());
        assert!(metadata_from_wire(&[json!({"untyped": UNTYPED_MAX}).to_string()]).is_ok());
    }

    /// Row `codec.metadata-never-writes-unreadable` (A2 W1): every text the writer produces reads back (a value of an unknown kind
    /// is counted untyped, never written as a text the reader refuses).
    #[test]
    fn everything_written_reads_back() {
        let texts =
            metadata_to_wire(&Metadata::none().with(key("a:b"), MetadataValue::Flag(false)))
                .expect("writes");
        assert!(metadata_from_wire(&texts).is_ok());
        assert!(texts.iter().all(|t| !t.contains("unknown")));
    }

    /// Row `codec.metadata-one-count` (A4): a second `untyped` text is refused (N texts would add up to N x the bound).
    #[test]
    fn a_second_untyped_text_is_refused() {
        let one = json!({"untyped": 1}).to_string();
        assert!(metadata_from_wire(&[one.clone(), one]).is_err());
    }

    /// Row `codec.metadata-writer-bound` (A2): the writer refuses a count the reader would refuse.
    #[test]
    fn the_writer_refuses_a_count_over_the_bound() {
        let mut metadata = Metadata::none();
        for _ in 0..=UNTYPED_MAX {
            metadata = metadata.with_untyped();
        }
        assert!(metadata_to_wire(&metadata).is_err());
    }

    /// WV-3 head B slice 4: the names of untyped entries survive a round trip, so the binding-key check still sees them after a store.
    #[test]
    fn the_names_of_untyped_entries_round_trip() {
        let metadata = Metadata::none()
            .with(
                key("freesynergy.net:word"),
                MetadataValue::Text("delete".into()),
            )
            .with_untyped_named("freesynergy.net:variant")
            .with_untyped_named("x.org:odd key");
        let back =
            metadata_from_wire(&metadata_to_wire(&metadata).expect("writes")).expect("reads");
        assert_eq!(back, metadata);
        assert_eq!(
            back.untyped_names(),
            ["freesynergy.net:variant", "x.org:odd key"]
        );
        assert!(!back.names_dropped());
    }

    /// A record stored before the names were kept has an untyped count and no names: the reader says the names are dropped, never that
    /// there is nothing to see.
    #[test]
    fn an_old_record_with_untyped_entries_but_no_names_counts_as_dropped() {
        let old = json!({"untyped": 2}).to_string();
        let back = metadata_from_wire(&[old]).expect("reads");
        assert_eq!(back.untyped(), 2);
        assert!(back.names_dropped());
        let none = metadata_from_wire(&[json!({"untyped": 0}).to_string()]).expect("reads");
        assert!(!none.names_dropped());
    }

    /// A damaged `named` list (more names than the count, a name that is no text, too many) is refused, never guessed.
    #[test]
    fn a_damaged_names_list_is_refused() {
        for text in [
            json!({"untyped": 1, "named": ["a", "b"]}),
            json!({"untyped": 1, "named": [7]}),
            json!({"untyped": 1, "named": "a"}),
            json!({"untyped": 1, "named": ["a"], "dropped": "yes"}),
        ] {
            assert!(metadata_from_wire(&[text.to_string()]).is_err(), "{text}");
        }
    }
}
