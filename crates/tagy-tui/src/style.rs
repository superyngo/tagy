//! What `.editorconfig` says about a file.

use std::path::Path;

use ec4rs::property::{EndOfLine, IndentSize, IndentStyle};
use ec4rs::{ConfigFiles, Properties, PropertiesSource};
use tagy_core::FormatStyle;

/// The style for the file at `path`, from its folder up to `root = true`. A
/// line that cannot be read ends its own `.editorconfig`, not the others.
pub fn style_of(path: &Path) -> FormatStyle {
    let mut said = Properties::new();
    // Without `..`, which would lead through folders the file is not in.
    let folder = match path.parent() {
        Some(folder) if !folder.as_os_str().is_empty() => folder,
        _ => Path::new("."),
    };
    let (Ok(folder), Some(name)) = (folder.canonicalize(), path.file_name()) else {
        return FormatStyle::default();
    };
    let path = folder.join(name);
    for mut file in ConfigFiles::open(&path, None::<&Path>)
        .into_iter()
        .flatten()
    {
        let _ = file.apply_to(&mut said, &path);
    }
    // `indent_size = tab` means `tab_width`.
    said.use_fallbacks();
    FormatStyle {
        tabs: match said.get::<IndentStyle>() {
            Ok(style) => Some(style == IndentStyle::Tabs),
            Err(_) => None,
        },
        size: match said.get::<IndentSize>() {
            Ok(IndentSize::Value(size)) => size.try_into().ok(),
            _ => None,
        },
        crlf: match said.get::<EndOfLine>() {
            Ok(EndOfLine::CrLf) => Some(true),
            Ok(EndOfLine::Lf) => Some(false),
            // `cr` alone ends no line here.
            _ => None,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOTHING: FormatStyle = FormatStyle {
        tabs: None,
        size: None,
        crlf: None,
    };

    #[test]
    fn the_sections_that_match_decide() {
        let spaces = |size| FormatStyle {
            tabs: Some(false),
            size: Some(size),
            crlf: None,
        };
        let tabs = FormatStyle {
            tabs: Some(true),
            ..NOTHING
        };
        for (config, expected) in [
            ("[*]\nindent_style = space\nindent_size = 4", spaces(4)),
            (
                "[*.{xml,svg}]\nindent_style=space\nindent_size=3",
                spaces(3),
            ),
            ("[!a]\nindent_style = tab", NOTHING),
            ("[*.html]\nindent_style = tab", NOTHING),
            ("[[!bc].xml]\nindent_style = tab", tabs),
            ("[[!ab].xml]\nindent_style = tab", NOTHING),
            ("[sub/*.xml]\nindent_style = tab", tabs),
            ("[/*.xml]\nindent_style = tab", NOTHING),
            // The last one wins, and `unset` takes back.
            (
                "[*]\nindent_style = tab\n[*.xml]\nindent_style = space\nindent_size = 2",
                spaces(2),
            ),
            (
                "[*]\nindent_style = tab\n[*.xml]\nindent_style = unset",
                NOTHING,
            ),
            (
                "[*]\nindent_style = space\nindent_size = tab\ntab_width = 8",
                spaces(8),
            ),
            (
                "[*]\nindent_style = many\nindent_size = -1\nend_of_line = cr",
                NOTHING,
            ),
            ("[*]\nindent_size = 1000", NOTHING),
            ("[*]\nindent_size =\nindent_style = tab", tabs),
            (
                "[*]\nend_of_line = CRLF",
                FormatStyle {
                    crlf: Some(true),
                    ..NOTHING
                },
            ),
            (
                "[*]\nend_of_line = lf",
                FormatStyle {
                    crlf: Some(false),
                    ..NOTHING
                },
            ),
        ] {
            let folder = tempfile::tempdir().unwrap();
            let sub = folder.path().join("sub");
            std::fs::create_dir(&sub).unwrap();
            let config = format!("root = true\n{config}\n");
            std::fs::write(folder.path().join(".editorconfig"), &config).unwrap();
            assert_eq!(style_of(&sub.join("a.xml")), expected, "{config}");
        }
    }

    #[test]
    fn nearer_files_win_up_to_the_root() {
        let folder = tempfile::tempdir().unwrap();
        let (top, middle) = (folder.path(), folder.path().join("m"));
        let inner = middle.join("i");
        std::fs::create_dir_all(&inner).unwrap();
        let write = |folder: &Path, text: &str| {
            std::fs::write(folder.join(".editorconfig"), text).unwrap();
        };
        write(
            top,
            "root = true\n[*]\nend_of_line = crlf\nindent_size = 8\n",
        );
        write(&middle, "[*]\nindent_size = 4\n");
        let style = style_of(&inner.join("a.xml"));
        assert_eq!((style.size, style.crlf), (Some(4), Some(true)));
        // The way through another folder does not count.
        let style = style_of(&inner.join("../../a.xml"));
        assert_eq!((style.size, style.crlf), (Some(8), Some(true)));

        write(&middle, "[*]\nindent_size = 4\nno line\n");
        let style = style_of(&inner.join("a.xml"));
        assert_eq!(style.crlf, Some(true), "the other file still counts");

        // Also after a byte order mark.
        write(&middle, "\u{FEFF}root = true\n[*]\nindent_size = 4\n");
        let style = style_of(&inner.join("a.xml"));
        assert_eq!((style.size, style.crlf), (Some(4), None));
    }
}
