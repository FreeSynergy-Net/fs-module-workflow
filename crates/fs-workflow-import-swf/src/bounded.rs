//! Pattern: Guard – the bounded reading of ONE flow file: a regular file only, at most [`FILE_LIMIT_BYTES`], never a link, pipe or device.

use std::io::Read as _;
use std::path::Path;

/// The most bytes of ONE flow file the folder reader takes (a security floor: the real flows are below 100 KB). A larger file is
/// refused into `report.failed`; the bound is also what keeps the reader's alias expansion small (it scales with the input).
pub const FILE_LIMIT_BYTES: u64 = 4 * 1024 * 1024;

/// The text of `path`: a REGULAR file only (a link, a FIFO or a device is refused, never opened) and at most
/// [`FILE_LIMIT_BYTES`].
///
/// # Errors
/// The sentence why the file is not read: not a regular file, too large, not UTF-8, or the error of the open or the read.
pub fn bounded_text(path: &Path) -> Result<String, String> {
    let kind = std::fs::symlink_metadata(path).map_err(|e| e.to_string())?;
    if !kind.is_file() {
        return Err("not a regular file (a link, pipe or device is not read)".to_owned());
    }
    let file = open_plain(path)?;
    if !file.metadata().map_err(|e| e.to_string())?.is_file() {
        return Err("not a regular file (a link, pipe or device is not read)".to_owned());
    }
    let mut raw = Vec::new();
    file.take(FILE_LIMIT_BYTES + 1)
        .read_to_end(&mut raw)
        .map_err(|e| e.to_string())?;
    if u64::try_from(raw.len()).unwrap_or(u64::MAX) > FILE_LIMIT_BYTES {
        return Err(format!("too large (more than {FILE_LIMIT_BYTES} bytes)"));
    }
    String::from_utf8(raw).map_err(|e| e.to_string())
}

/// Opens `path` for reading. On Unix with `O_NOFOLLOW | O_NONBLOCK`: a link swapped in after the metadata check is refused and a
/// FIFO swapped in cannot block the open itself; the handle check that follows then refuses it.
#[cfg(unix)]
fn open_plain(path: &Path) -> Result<std::fs::File, String> {
    use std::os::unix::fs::OpenOptionsExt as _;
    std::fs::OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
        .open(path)
        .map_err(|e| e.to_string())
}

/// Opens `path` for reading (the link check before it is `symlink_metadata`).
#[cfg(not(unix))]
fn open_plain(path: &Path) -> Result<std::fs::File, String> {
    std::fs::File::open(path).map_err(|e| e.to_string())
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    /// Red proof (T2): a FIFO where a file was does NOT block the open (without `O_NONBLOCK` a FIFO with no writer blocks it
    /// forever); the open returns and the handle check refuses it. A timeout makes a regression fail instead of hang.
    #[test]
    fn a_pipe_does_not_block_the_open() {
        let dir = tempfile::tempdir().unwrap();
        let pipe = dir.path().join("pipe.yaml");
        let made = std::process::Command::new("mkfifo")
            .arg(&pipe)
            .status()
            .is_ok_and(|s| s.success());
        if !made {
            return;
        }
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let opened = open_plain(&pipe).and_then(|f| f.metadata().map_err(|e| e.to_string()));
            let _ = tx.send(opened.map(|m| m.is_file()));
        });
        let got = rx
            .recv_timeout(std::time::Duration::from_secs(5))
            .expect("the open of a pipe must return promptly");
        assert_eq!(got, Ok(false), "the pipe is opened but is no regular file");
    }
}
