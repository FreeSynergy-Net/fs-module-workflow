//! The one word of this service that the shell does not know: `--sources DIR`.
//!
//! Pattern: Adapter - takes the word out of the command line before the shell reads the rest (the shell refuses words it does
//! not know). The folder is an outer-edge value, turned into [`Sources`] here, once.

use std::ffi::OsString;
use std::path::PathBuf;

use crate::library::Sources;

/// The word that names the folder of the flow files.
pub const SOURCES_WORD: &str = "--sources";

/// The words without `--sources DIR` (or `--sources=DIR`) and the folder it named, if it was there.
///
/// # Errors
/// `--sources` without a folder, or given twice.
pub fn take_sources(words: Vec<OsString>) -> Result<(Option<Sources>, Vec<OsString>), String> {
    let mut found: Option<PathBuf> = None;
    let mut rest = Vec::new();
    let mut iter = words.into_iter();
    while let Some(word) = iter.next() {
        let text = word.to_string_lossy().into_owned();
        let dir = if text == SOURCES_WORD {
            Some(
                iter.next()
                    .ok_or(format!("{SOURCES_WORD} needs a folder"))?,
            )
        } else {
            text.strip_prefix(&format!("{SOURCES_WORD}="))
                .map(OsString::from)
        };
        match dir {
            Some(dir) if found.is_some() => {
                return Err(format!(
                    "{SOURCES_WORD} given twice ({})",
                    dir.to_string_lossy()
                ));
            }
            Some(dir) => found = Some(PathBuf::from(dir)),
            None => rest.push(word),
        }
    }
    Ok((found.map(Sources::new), rest))
}

#[cfg(test)]
mod tests {
    use std::ffi::OsString;

    use super::take_sources;

    fn words(list: &[&str]) -> Vec<OsString> {
        list.iter().map(OsString::from).collect()
    }

    #[test]
    fn the_word_is_taken_out_and_the_rest_stays() {
        let (dir, rest) = take_sources(words(&["serve", "--sources", "/x", "--sample"])).unwrap();
        assert_eq!(dir.unwrap().dir().to_str(), Some("/x"));
        assert_eq!(rest, words(&["serve", "--sample"]));
        let (dir, _) = take_sources(words(&["--sources=/y"])).unwrap();
        assert_eq!(dir.unwrap().dir().to_str(), Some("/y"));
    }

    #[test]
    fn a_missing_or_doubled_folder_is_refused() {
        assert!(take_sources(words(&["--sources"])).is_err());
        assert!(take_sources(words(&["--sources", "/a", "--sources=/b"])).is_err());
    }
}
