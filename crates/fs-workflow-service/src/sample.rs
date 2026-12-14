//! The sample of `--sample`: three small flows of the package (one per shape), read by the same walker as the real files.
//!
//! Pattern: Factory Method over the walker of the format package: the sample files are DATA of this crate (`data/sample/`),
//! never used by the real service, and nothing is written to disk.

use std::io;

use fs_workflow_import_swf::Walker;

use crate::library::Library;

const FILES: [(&str, &str); 3] = [
    (
        "address-change.yaml",
        include_str!("../data/sample/address-change.yaml"),
    ),
    (
        "ff-and-tag.yaml",
        include_str!("../data/sample/ff-and-tag.yaml"),
    ),
    (
        "program-new.yaml",
        include_str!("../data/sample/program-new.yaml"),
    ),
];

/// The library over the sample flows.
///
/// # Errors
/// A sample flow cannot be read (a test of this crate holds that none fails).
pub fn sample_library() -> io::Result<Library> {
    let mut library = Library::default();
    for (name, text) in FILES {
        let walked = Walker
            .walk(text, name)
            .map_err(|e| io::Error::other(e.to_string()))?;
        library.add(walked.workflow, walked.report);
    }
    Ok(library)
}

#[cfg(test)]
mod tests {
    use super::sample_library;

    /// The sample reads: three flows, none refused, in the order of the list above.
    #[test]
    fn the_sample_has_three_flows() {
        let library = sample_library().unwrap();
        assert_eq!(library.workflows().len(), 3);
        assert_eq!(library.report().steps, 11 + 59 + 62);
    }
}
