//! Pattern: Value Object helper – the fingerprint of an input, for the loop guard of the trail.

use std::fmt::Write as _;

use fs_kernel_types::CheckedName as _;
use fs_workflow_client::{FieldValue, RunInput};
use sha2::{Digest, Sha256};

/// The fingerprint of an input for the loop guard of the trail: SHA-256 over a canonical, length-prefixed encoding (kind byte, name,
/// value), hex. Equal input = equal bytes; no two inputs share an encoding.
pub(crate) fn fingerprint(input: &RunInput) -> String {
    fn field(hash: &mut Sha256, kind: u8, name: &str, value: &[u8]) {
        hash.update([kind]);
        for part in [name.as_bytes(), value] {
            hash.update((part.len() as u64).to_be_bytes());
            hash.update(part);
        }
    }
    let mut hash = Sha256::new();
    for (name, value) in input.fields() {
        let (kind, bytes) = match value {
            FieldValue::Text(t) => (b't', t.as_bytes().to_vec()),
            FieldValue::Whole(n) => (b'w', n.to_be_bytes().to_vec()),
            FieldValue::Flag(b) => (b'f', vec![u8::from(*b)]),
            _ => (b'?', Vec::new()),
        };
        field(&mut hash, kind, name.as_str(), &bytes);
    }
    for (name, id) in input.refs() {
        field(&mut hash, b'r', name.as_str(), &id.0);
    }
    hash.finalize().iter().fold(String::new(), |mut text, b| {
        let _ = write!(text, "{b:02x}");
        text
    })
}
