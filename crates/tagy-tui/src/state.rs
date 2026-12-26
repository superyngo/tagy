//! What is kept between runs: the width and visibility of the Detail panel.

use std::ffi::OsString;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

/// More than the file ever has.
const MOST: u64 = 4096;

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Kept {
    /// `None` is the default width.
    pub detail_width: Option<u16>,
    pub detail_hidden: bool,
}

/// `None` when the environment names no place for it: then nothing is kept.
pub fn path(windows: bool, env: impl Fn(&str) -> Option<OsString>) -> Option<PathBuf> {
    let dir = |name: &str| env(name).map(PathBuf::from).filter(|dir| dir.is_absolute());
    let folder = dir("XDG_STATE_HOME")
        .or_else(|| dir("LOCALAPPDATA").filter(|_| windows))
        .or_else(|| Some(dir("HOME")?.join(".local/state")))?;
    Some(folder.join("tagy").join("ui"))
}

/// A missing or damaged file gives the defaults; a line that is not understood
/// is skipped.
pub fn read(path: &Path) -> Kept {
    let mut text = String::new();
    // A pipe or a device in its place would never end, or never answer.
    let is_file = std::fs::metadata(path).is_ok_and(|meta| meta.is_file());
    let read = is_file
        && std::fs::File::open(path)
            .and_then(|file| file.take(MOST).read_to_string(&mut text))
            .is_ok();
    let mut kept = Kept::default();
    if !read {
        return kept;
    }
    for line in text.lines() {
        match line.split_once('=') {
            Some(("detail_width", value)) => {
                kept.detail_width = value.parse().ok().or(kept.detail_width);
            }
            Some(("detail_hidden", value)) => {
                kept.detail_hidden = value.parse().unwrap_or(kept.detail_hidden);
            }
            _ => {}
        }
    }
    kept
}

/// Another tagy sees the old file or the new one, never a half. What cannot be
/// written is not kept.
pub fn write(path: &Path, kept: Kept) {
    let _ = replace(path, kept);
}

fn replace(path: &Path, kept: Kept) -> std::io::Result<()> {
    let Some(folder) = path.parent() else {
        return Ok(());
    };
    std::fs::create_dir_all(folder)?;
    let mut file = tempfile::NamedTempFile::new_in(folder)?;
    if let Some(width) = kept.detail_width {
        writeln!(file, "detail_width={width}")?;
    }
    writeln!(file, "detail_hidden={}", kept.detail_hidden)?;
    file.persist(path)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_place_comes_from_the_environment() {
        // Absolute on every system the tests run on.
        let root = std::env::temp_dir();
        let dir = |name: &str| root.join(name);
        let of = |windows, set: &[&str]| {
            path(windows, |name| {
                set.contains(&name).then(|| dir(name).into_os_string())
            })
        };
        let all = ["XDG_STATE_HOME", "LOCALAPPDATA", "HOME"];
        let file = |folder: PathBuf| Some(folder.join("tagy").join("ui"));
        assert_eq!(of(false, &all), file(dir("XDG_STATE_HOME")));
        assert_eq!(of(false, &all[1..]), file(dir("HOME").join(".local/state")));
        assert_eq!(of(true, &all[1..]), file(dir("LOCALAPPDATA")));
        assert_eq!(of(true, &["HOME"]), file(dir("HOME").join(".local/state")));
        assert_eq!(of(false, &[]), None);
        assert_eq!(path(false, |_| Some("relative".into())), None);
        assert_eq!(path(false, |_| Some("".into())), None);
    }

    #[test]
    fn what_is_written_is_read_again() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("state/tagy/ui");
        assert_eq!(read(&path), Kept::default(), "missing");
        for kept in [
            Kept {
                detail_width: Some(40),
                detail_hidden: true,
            },
            Kept::default(),
        ] {
            write(&path, kept);
            assert_eq!(read(&path), kept);
        }
        let left = std::fs::read_dir(path.parent().unwrap()).unwrap().count();
        assert_eq!(left, 1, "no temporary file stays behind");
    }

    #[test]
    fn a_damaged_file_gives_what_can_be_understood() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("ui");
        let kept = |bytes: &[u8]| {
            std::fs::write(&path, bytes).unwrap();
            read(&path)
        };
        assert_eq!(kept(b"\xff\xfe"), Kept::default());
        assert_eq!(kept(b"nonsense\n=\nother=1\n"), Kept::default());
        let some = kept(b"detail_width=999999\ndetail_hidden=true\r\nx");
        assert_eq!((some.detail_width, some.detail_hidden), (None, true));
        assert_eq!(kept(b"detail_width=30\n").detail_width, Some(30));
        let huge = "detail_width=30\n".repeat(1_000_000);
        assert_eq!(kept(huge.as_bytes()).detail_width, Some(30));
        assert_eq!(read(folder.path()), Kept::default(), "a folder");
    }

    #[test]
    fn what_cannot_be_written_is_left() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("file");
        std::fs::write(&file, "x").unwrap();
        // Its folder cannot be made: a file is in the way.
        write(&file.join("tagy/ui"), Kept::default());
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "x");
    }
}
