//! Pattern: Codec (Data Mapper, value side) – the typed `document.metadata` of a workflow as the field `metadata` of the shipped layer:
//! one JSON text per typed entry (`{"k": key, "t": "text"|"whole"|"flag", "v": value}`) and ONE text `{"untyped": n}` that keeps the count
//! of entries that could not be typed (the profile reader of the runner refuses on it, so it must survive a round trip).

#![allow(clippy::result_large_err)] // `Refusal` is the one refusal type of the contract

use fs_kernel_interfaces::module::{Refusal, kinds};
use fs_workflow::{Metadata, MetadataKey, MetadataValue};
use serde_json::{Value, json};

/// The most untyped entries a stored record may claim: a floor, not a profile value (a damaged or hostile count must not stall a load).
const UNTYPED_MAX: u64 = 4096;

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
    texts.push(json!({"untyped": untyped}).to_string());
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
            for _ in 0..count {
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
}
