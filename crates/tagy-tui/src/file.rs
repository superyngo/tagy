//! Reading the file and writing it back. The core takes text; the byte-order
//! mark, line endings of new lines, and other programs' changes are here.

use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use tagy_core::{LoadError, Session};

const BOM: char = '\u{feff}';

pub struct File {
    pub path: PathBuf,
    pub name: String,
    bom: bool,
    /// The first line ends in CRLF, so new lines do too.
    pub crlf: bool,
    /// What the disk said when the file was last read or written.
    stamp: Option<Stamp>,
}

type Stamp = (SystemTime, u64);

pub enum SaveError {
    /// Another program wrote the file since it was read.
    Changed,
    Failed(String),
}

impl File {
    pub fn new(path: &Path) -> Self {
        Self {
            path: path.to_path_buf(),
            name: path
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned(),
            bom: false,
            crlf: false,
            stamp: stamp(path),
        }
    }

    /// The error text continues right after the path: `:2:6: …` or `: …`.
    pub fn load(&mut self) -> Result<Session, String> {
        self.stamp = stamp(&self.path);
        let bytes = std::fs::read(&self.path).map_err(|error| format!(": {error}"))?;
        let text = String::from_utf8(bytes).map_err(|_| ": not a UTF-8 file".to_string())?;
        let body = text.strip_prefix(BOM);
        self.bom = body.is_some();
        let text = body.unwrap_or(&text);
        self.crlf = text
            .find('\n')
            .is_some_and(|newline| text[..newline].ends_with('\r'));
        Session::load(text, &self.name).map_err(|error| match error {
            LoadError::UnrecognizedExtension => ": only .xml files open for now".into(),
            LoadError::NotWellFormed { pos, message } => {
                let (line, column) = line_column(text, pos);
                format!(":{line}:{column}: {message}")
            }
        })
    }

    /// Writes beside the target, then renames over it: a crash leaves the old
    /// file or the new one, never half of either.
    pub fn save(&mut self, text: &str, overwrite: bool) -> Result<(), SaveError> {
        let now = stamp(&self.path);
        if !overwrite && now.is_some() && now != self.stamp {
            return Err(SaveError::Changed);
        }
        self.write(text).map_err(SaveError::Failed)?;
        self.stamp = stamp(&self.path);
        Ok(())
    }

    fn write(&self, text: &str) -> Result<(), String> {
        // The rename would replace a symbolic link itself.
        let target = link_target(&self.path);
        // It would also get around a file that must not be written.
        match std::fs::File::options().write(true).open(&target) {
            Err(error) if error.kind() == ErrorKind::PermissionDenied => {
                return Err("the file is read-only".into());
            }
            Err(error) if error.kind() != ErrorKind::NotFound => return Err(error.to_string()),
            _ => {}
        }
        let folder = target
            .parent()
            .filter(|folder| !folder.as_os_str().is_empty())
            .unwrap_or(Path::new("."));
        let mut temporary = tempfile::Builder::new()
            .prefix(".tagy-")
            .suffix(".tmp")
            .tempfile_in(folder)
            .map_err(|error| format!("cannot write in its folder: {}", error.kind()))?;
        let write = |temporary: &mut tempfile::NamedTempFile| {
            if self.bom {
                write!(temporary, "{BOM}")?;
            }
            temporary.write_all(text.as_bytes())?;
            // A temporary file is private; a new file gets that too.
            if let Ok(meta) = std::fs::metadata(&target) {
                temporary.as_file().set_permissions(meta.permissions())?;
            }
            temporary.as_file().sync_all()
        };
        write(&mut temporary).map_err(|error| error.to_string())?;
        temporary
            .persist(&target)
            .map_err(|error| error.error.to_string())?;
        Ok(())
    }
}

fn stamp(path: &Path) -> Option<Stamp> {
    let meta = std::fs::metadata(path).ok()?;
    Some((meta.modified().ok()?, meta.len()))
}

/// Where a chain of symbolic links ends. The limit only guards against a loop.
fn link_target(path: &Path) -> PathBuf {
    let mut path = path.to_path_buf();
    for _ in 0..40 {
        let Ok(next) = std::fs::read_link(&path) else {
            break;
        };
        path = path.parent().unwrap_or(Path::new("")).join(next);
    }
    path
}

/// 1-based line and column, in characters, of a byte offset.
fn line_column(text: &str, pos: usize) -> (usize, usize) {
    let before = &text.as_bytes()[..pos.min(text.len())];
    let line = before.iter().filter(|&&byte| byte == b'\n').count() + 1;
    let column = before
        .iter()
        .rev()
        .take_while(|&&byte| byte != b'\n')
        .filter(|&&byte| byte & 0xC0 != 0x80)
        .count()
        + 1;
    (line, column)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn open(folder: &tempfile::TempDir, bytes: &[u8]) -> (File, Session) {
        let path = folder.path().join("a.xml");
        std::fs::write(&path, bytes).unwrap();
        reopen(&path)
    }

    fn reopen(path: &Path) -> (File, Session) {
        let mut file = File::new(path);
        let session = file.load().expect("loads");
        (file, session)
    }

    #[track_caller]
    fn failure(result: Result<(), SaveError>) -> String {
        match result {
            Err(SaveError::Failed(message)) => message,
            Err(SaveError::Changed) => panic!("changed on disk"),
            Ok(()) => panic!("saved"),
        }
    }

    #[test]
    fn saving_without_an_edit_gives_the_same_bytes() {
        let folder = tempfile::tempdir().unwrap();
        for bytes in [
            &b"<a/>"[..],
            b"\xEF\xBB\xBF<?xml version=\"1.0\"?>\r\n<a>\r\n  <b/> </a>\r\n",
            b"<a>\n</a>\n\n",
        ] {
            let (mut file, session) = open(&folder, bytes);
            assert_eq!(file.crlf, bytes.contains(&b'\r'));
            assert!(!session.serialize().contains(BOM));
            assert!(file.save(&session.serialize(), false).is_ok());
            assert_eq!(std::fs::read(&file.path).unwrap(), bytes);
            assert!(
                file.save("<a/>", false).is_ok(),
                "its own save is no change"
            );
        }
        let left = std::fs::read_dir(folder.path()).unwrap().count();
        assert_eq!(left, 1, "no temporary file stays behind");
    }

    #[test]
    fn a_file_changed_on_disk_is_not_overwritten_unasked() {
        let folder = tempfile::tempdir().unwrap();
        let (mut file, _) = open(&folder, b"<a/>");
        std::fs::write(&file.path, "<other/>").unwrap();
        assert!(matches!(file.save("<b/>", false), Err(SaveError::Changed)));
        assert_eq!(std::fs::read(&file.path).unwrap(), b"<other/>");
        assert!(file.save("<b/>", true).is_ok());
        assert_eq!(std::fs::read(&file.path).unwrap(), b"<b/>");
        // A deleted file is written again.
        std::fs::remove_file(&file.path).unwrap();
        assert!(file.save("<c/>", false).is_ok());
        assert_eq!(std::fs::read(&file.path).unwrap(), b"<c/>");
    }

    #[cfg(unix)]
    #[test]
    fn permissions_stay_and_a_read_only_file_is_refused() {
        use std::os::unix::fs::PermissionsExt;
        let folder = tempfile::tempdir().unwrap();
        let (mut file, _) = open(&folder, b"<a/>");
        let set = |path: &Path, mode| {
            std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode)).unwrap();
        };
        set(&file.path, 0o640);
        assert!(file.save("<b/>", false).is_ok());
        let mode = std::fs::metadata(&file.path).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o640);

        set(&file.path, 0o440);
        assert_eq!(failure(file.save("<c/>", false)), "the file is read-only");
        set(&file.path, 0o640);
        set(folder.path(), 0o500);
        let message = failure(file.save("<c/>", false));
        set(folder.path(), 0o700);
        assert_eq!(message, "cannot write in its folder: permission denied");
        assert_eq!(std::fs::read(&file.path).unwrap(), b"<b/>");
    }

    #[cfg(unix)]
    #[test]
    fn a_symbolic_link_stays_one() {
        let folder = tempfile::tempdir().unwrap();
        let (real, _) = open(&folder, b"<a/>");
        let link = folder.path().join("link.xml");
        std::os::unix::fs::symlink("a.xml", &link).unwrap();
        let (mut file, _) = reopen(&link);
        assert!(file.save("<b/>", false).is_ok());
        assert!(link.symlink_metadata().unwrap().is_symlink());
        assert_eq!(std::fs::read(&real.path).unwrap(), b"<b/>");
    }

    #[test]
    fn line_and_column_count_characters() {
        assert_eq!(line_column("<a>\n  <b></a>", 9), (2, 6));
        assert_eq!(line_column("一二x", 6), (1, 3));
        assert_eq!(line_column("a", 99), (1, 2));
        assert_eq!(line_column("", 0), (1, 1));
    }
}
