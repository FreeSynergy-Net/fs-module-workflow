//! Pattern: Codec (Data Mapper, value side) – the typed `document.metadata` of a workflow as the field `metadata` of the shipped layer:
//! one JSON text per typed entry (`{"k": key, "t": "text"|"whole"|"flag", "v": value}`) and ONE text `{"untyped": n}` that keeps the count
//! of entries that could not be typed (the profile reader of the runner refuses on it, so it must survive a round trip).

#![allow(clippy::result_large_err)] // `Refusal` is the one refusal type of the contract

use fs_interfaces::module::{Refusal, kinds};
use fs_workflow::{Metadata, MetadataKey, MetadataValue};
use serde_json::{Value, json};

fn unreadable() -> Refusal {
    Refusal::saying(&kinds::BAD_ARGUMENTS, "stored-record")
}

/// The wire texts of `metadata`, entries first, the untyped count last.
#[must_use]
pub fn metadata_to_wire(metadata: &Metadata) -> Vec<String> {
    let mut texts: Vec<String> = metadata
        .entries()
        .iter()
        .map(|(key, value)| {
            let (kind, value) = match value {
                MetadataValue::Text(text) => ("text", json!(text)),
                MetadataValue::Whole(whole) => ("whole", json!(whole)),
                MetadataValue::Flag(flag) => ("flag", json!(flag)),
                _ => ("unknown", Value::Null),
            };
            json!({"k": key.as_str(), "t": kind, "v": value}).to_string()
        })
        .collect();
    texts.push(json!({"untyped": metadata.untyped()}).to_string());
    texts
}

/// The metadata back from its wire texts; a text that is no known shape refuses (never guessed).
///
/// # Errors
/// `bad-arguments` (`stored-record`).
pub fn metadata_from_wire(texts: &[String]) -> Result<Metadata, Refusal> {
    let mut metadata = Metadata::none();
    for text in texts {
        let Ok(Value::Object(map)) = serde_json::from_str::<Value>(text) else {
            return Err(unreadable());
        };
        if let Some(count) = map.get("untyped") {
            for _ in 0..count.as_u64().ok_or_else(unreadable)? {
                metadata = metadata.with_untyped();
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
        let back = metadata_from_wire(&metadata_to_wire(&metadata)).expect("reads");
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
}
