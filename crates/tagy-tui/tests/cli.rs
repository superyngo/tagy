//! What the built `tagy` prints when it does not reach the screen.

use std::path::PathBuf;
use std::process::{Command, Output, Stdio};

fn tagy(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_tagy"))
        .args(args)
        // Never the real home folder.
        .env(
            "XDG_STATE_HOME",
            concat!(env!("CARGO_TARGET_TMPDIR"), "/state"),
        )
        .stdin(Stdio::null())
        .output()
        .expect("runs")
}

fn file(name: &str, bytes: &[u8]) -> String {
    let path = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    std::fs::write(&path, bytes).unwrap();
    path.to_str().unwrap().to_string()
}

#[track_caller]
fn fails(path: &str, message: &str) {
    fails_in("en", path, message);
}

#[track_caller]
fn fails_in(language: &str, path: &str, message: &str) {
    let output = tagy(&["--lang", language, path]);
    assert_eq!(String::from_utf8_lossy(&output.stderr).trim_end(), message);
    assert_eq!(output.status.code(), Some(1));
    assert!(output.stdout.is_empty());
}

#[test]
fn no_argument_prints_the_full_help() {
    let output = tagy(&[]);
    let text = String::from_utf8_lossy(&output.stderr);
    assert!(text.contains("Usage: tagy [OPTIONS] <FILE>") && text.contains("--version"));
    assert_eq!(output.status.code(), Some(2));
}

#[test]
fn help_and_version_succeed() {
    assert!(tagy(&["--help"]).status.success());
    let output = tagy(&["--version"]);
    assert_eq!(
        String::from_utf8_lossy(&output.stdout).trim_end(),
        concat!("tagy ", env!("CARGO_PKG_VERSION"))
    );
}

#[test]
fn a_missing_file_gives_the_system_error() {
    let output = tagy(&["no-such-file.xml"]);
    let text = String::from_utf8_lossy(&output.stderr);
    assert!(text.starts_with("no-such-file.xml: "), "{text}");
    assert_eq!(output.status.code(), Some(1));
}

#[test]
fn another_extension_is_refused() {
    let path = file("note.txt", b"<a/>");
    fails(
        &path,
        &format!(
            "{path}: only XML, HTML and Markdown files open, such as .xml, .svg, .html and .md"
        ),
    );
}

#[test]
fn another_xml_file_opens() {
    let path = file("drawing.svg", b"<svg><g></svg>");
    fails(&path, &format!("{path}:1:6: <g> has no end tag"));
}

#[test]
fn any_html_file_opens() {
    for (name, bytes) in [("a.html", &b"<p>a<b></p"[..]), ("b.HTM", b"")] {
        let path = file(name, bytes);
        fails(&path, "tagy needs a terminal: its output is redirected");
    }
}

#[test]
fn the_reasons_in_chinese() {
    let path = file("zh.txt", b"<a/>");
    fails_in(
        "zh-TW",
        &path,
        &format!("{path}: 只能開啟 XML、HTML 和 Markdown 檔，例如 .xml、.svg、.html 和 .md"),
    );
    let path = file("zh.xml", b"<a>\n  <b></a>");
    fails_in("zh-TW", &path, &format!("{path}:2:3: <b> 沒有結束標籤"));
}

#[test]
fn another_language_is_refused_with_those_there_are() {
    let output = tagy(&["--lang", "fr", "a.xml"]);
    let text = String::from_utf8_lossy(&output.stderr);
    assert!(text.contains("en, zh-TW"), "{text}");
    assert_eq!(output.status.code(), Some(2));
}

#[test]
fn a_file_that_is_not_utf8_is_refused() {
    let path = file("latin1.xml", b"<a>\xE9</a>");
    fails(&path, &format!("{path}: not a UTF-8 file"));
}

#[test]
fn a_file_that_does_not_parse_gives_line_and_column() {
    let path = file("bad.xml", b"<a>\n  <b></a>");
    fails(&path, &format!("{path}:2:3: <b> has no end tag"));
}

#[test]
fn a_good_file_needs_a_terminal() {
    let path = file("good.xml", b"<a/>");
    fails(&path, "tagy needs a terminal: its output is redirected");
}

#[test]
fn a_large_file_is_opened_only_after_yes() {
    let path = file("large.xml", b"");
    // Sparse: no 51 MB on disk.
    std::fs::File::options()
        .write(true)
        .open(&path)
        .and_then(|file| file.set_len(51_000_000))
        .unwrap();
    let question =
        format!("{path} is 51 MB. Opening it may be slow. Open anyway? [y/N] {path}: not opened");
    fails(&path, &question);
}
