//! Reading the file and writing it back. The core takes text; the byte-order
//! mark, line endings of new lines, and other programs' changes are here.

use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use tagy_core::{LoadError, ResourceError, Session};

use crate::style::style_of;
use crate::text::Texts;

pub struct File {
    pub path: PathBuf,
    pub name: String,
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
            stamp: stamp(path),
        }
    }

    /// Also a text that is not well-formed. The error text continues right
    /// after the path.
    pub fn load(&mut self, texts: &Texts) -> Result<Session, String> {
        self.stamp = stamp(&self.path);
        let bytes = std::fs::read(&self.path).map_err(|error| format!(": {error}"))?;
        let mut session =
            Session::open(&bytes, &self.path.to_string_lossy()).map_err(|error| match error {
                LoadError::UnrecognizedExtension => format!(": {}", texts.unknown_file),
                LoadError::NotUtf8 => format!(": {}", texts.not_utf8),
            })?;
        session.set_format_style(style_of(&self.path));
        Ok(session)
    }

    /// Writes beside the target, then renames over it: a crash leaves the old
    /// file or the new one, never half of either.
    pub fn save(&mut self, bytes: &[u8], overwrite: bool, texts: &Texts) -> Result<(), SaveError> {
        let now = stamp(&self.path);
        if !overwrite && now.is_some() && now != self.stamp {
            return Err(SaveError::Changed);
        }
        self.write(bytes, texts).map_err(SaveError::Failed)?;
        self.stamp = stamp(&self.path);
        Ok(())
    }

    fn write(&self, bytes: &[u8], texts: &Texts) -> Result<(), String> {
        // The rename would replace a symbolic link itself.
        let target = link_target(&self.path);
        // It would also get around a file that must not be written.
        match std::fs::File::options().write(true).open(&target) {
            Err(error) if error.kind() == ErrorKind::PermissionDenied => {
                return Err(texts.read_only.into());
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
            .map_err(|error| (texts.no_folder)(&error.kind().to_string()))?;
        let write = |temporary: &mut tempfile::NamedTempFile| {
            temporary.write_all(bytes)?;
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

/// More than any DTD has.
const MAX_RESOURCE: u64 = 16 << 20;

/// The file of a **Resource request**. A document names it, so it may be
/// anything: a device would never end.
pub fn resource(path: &str) -> Result<Vec<u8>, ResourceError> {
    let of = |error: std::io::Error| match error.kind() {
        ErrorKind::NotFound => ResourceError::NotFound,
        _ => ResourceError::Unreadable,
    };
    let meta = std::fs::metadata(path).map_err(of)?;
    if !meta.is_file() || meta.len() > MAX_RESOURCE {
        return Err(ResourceError::Unreadable);
    }
    std::fs::read(path).map_err(of)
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::text::texts;
    use tagy_core::Language;

    fn english() -> &'static Texts {
        texts(Language::English)
    }

    fn open(folder: &tempfile::TempDir, bytes: &[u8]) -> (File, Session) {
        let path = folder.path().join("a.xml");
        std::fs::write(&path, bytes).unwrap();
        reopen(&path)
    }

    fn reopen(path: &Path) -> (File, Session) {
        let mut file = File::new(path);
        let session = file.load(english()).expect("loads");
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
    fn a_resource_is_a_file_that_is_not_too_large() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("a.dtd");
        let text = path.to_str().unwrap();
        assert_eq!(resource(text), Err(ResourceError::NotFound));
        std::fs::write(&path, "x").unwrap();
        assert_eq!(resource(text), Ok(b"x".to_vec()));
        let file = std::fs::File::create(&path).unwrap();
        file.set_len(MAX_RESOURCE + 1).unwrap();
        assert_eq!(resource(text), Err(ResourceError::Unreadable));
        let folder = folder.path().to_str().unwrap();
        for other in [folder, "/dev/zero"] {
            assert_eq!(resource(other), Err(ResourceError::Unreadable));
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
            assert_eq!(session.uses_crlf(), bytes.contains(&b'\r'));
            assert!(file.save(&session.bytes(), false, english()).is_ok());
            assert_eq!(std::fs::read(&file.path).unwrap(), bytes);
            assert!(
                file.save(b"<a/>", false, english()).is_ok(),
                "its own save is no change"
            );
        }
        let left = std::fs::read_dir(folder.path()).unwrap().count();
        assert_eq!(left, 1, "no temporary file stays behind");
    }

    #[test]
    fn a_file_is_formatted_as_its_project_says() {
        let folder = tempfile::tempdir().unwrap();
        let config = "root = true\n[*.xml]\nindent_style = tab\nend_of_line = crlf\n";
        std::fs::write(folder.path().join(".editorconfig"), config).unwrap();
        let (_, mut session) = open(&folder, b"<a>\n  <b/>\n</a>\n");
        session.dispatch(tagy_core::Intent::FormatDocument).unwrap();
        assert_eq!(session.serialize(), "<a>\r\n\t<b/>\r\n</a>\r\n");
    }

    #[test]
    fn a_file_changed_on_disk_is_not_overwritten_unasked() {
        let folder = tempfile::tempdir().unwrap();
        let (mut file, _) = open(&folder, b"<a/>");
        std::fs::write(&file.path, "<other/>").unwrap();
        assert!(matches!(
            file.save(b"<b/>", false, english()),
            Err(SaveError::Changed)
        ));
        assert_eq!(std::fs::read(&file.path).unwrap(), b"<other/>");
        assert!(file.save(b"<b/>", true, english()).is_ok());
        assert_eq!(std::fs::read(&file.path).unwrap(), b"<b/>");
        // A deleted file is written again.
        std::fs::remove_file(&file.path).unwrap();
        assert!(file.save(b"<c/>", false, english()).is_ok());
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
        assert!(file.save(b"<b/>", false, english()).is_ok());
        let mode = std::fs::metadata(&file.path).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o640);

        set(&file.path, 0o440);
        assert_eq!(
            failure(file.save(b"<c/>", false, english())),
            "the file is read-only"
        );
        set(&file.path, 0o640);
        set(folder.path(), 0o500);
        let message = failure(file.save(b"<c/>", false, english()));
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
        assert!(file.save(b"<b/>", false, english()).is_ok());
        assert!(link.symlink_metadata().unwrap().is_symlink());
        assert_eq!(std::fs::read(&real.path).unwrap(), b"<b/>");
    }
}
