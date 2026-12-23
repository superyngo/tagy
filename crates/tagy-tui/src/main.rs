//! `tagy`: the terminal host of `tagy-core`. Read-only so far.

mod app;
mod ui;

use std::io::{self, BufRead, IsTerminal, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Duration;

use clap::Parser;
use ratatui::crossterm::event::{self, Event};
use ratatui::DefaultTerminal;
use tagy_core::{LoadError, Session};

use app::App;

/// Files above this size are opened only after a question.
const LARGE_FILE: u64 = 50_000_000;

/// Browse an XML file as a tree.
#[derive(Parser)]
#[command(name = "tagy", version, arg_required_else_help = true)]
struct Cli {
    /// The file to open
    file: PathBuf,
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    match start(&cli.file) {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("{message}");
            ExitCode::FAILURE
        }
    }
}

fn start(path: &Path) -> Result<(), String> {
    let shown = path.display();
    let size = std::fs::metadata(path)
        .map_err(|error| format!("{shown}: {error}"))?
        .len();
    if size > LARGE_FILE && !confirm_large(&shown.to_string(), size) {
        return Err(format!("{shown}: not opened"));
    }
    let bytes = std::fs::read(path).map_err(|error| format!("{shown}: {error}"))?;
    let name = path
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned();
    let session = load(bytes, &name).map_err(|message| format!("{shown}{message}"))?;
    if !io::stdout().is_terminal() {
        return Err("tagy needs a terminal: its output is redirected".into());
    }

    let no_color = std::env::var_os("NO_COLOR").is_some_and(|value| !value.is_empty());
    let mut app = App::new(session, name, !no_color);
    let result = ratatui::try_init().and_then(|mut terminal| run(&mut terminal, &mut app));
    // Also after a failed `try_init`, which can stop halfway.
    ratatui::restore();
    result.map_err(|error| format!("terminal error: {error}"))
}

fn confirm_large(shown: &str, size: u64) -> bool {
    eprint!(
        "{shown} is {} MB. Opening it may be slow. Open anyway? [y/N] ",
        size / 1_000_000
    );
    let _ = io::stderr().flush();
    let mut answer = String::new();
    let _ = io::stdin().lock().read_line(&mut answer);
    matches!(answer.trim(), "y" | "Y" | "yes")
}

/// The error text continues right after the path: `:2:6: …` or `: …`.
fn load(bytes: Vec<u8>, name: &str) -> Result<Session, String> {
    let text = String::from_utf8(bytes).map_err(|_| ": not a UTF-8 file".to_string())?;
    // The core takes text, not files: a byte-order mark belongs to the file.
    let text = text.strip_prefix('\u{feff}').unwrap_or(&text);
    Session::load(text, name).map_err(|error| match error {
        LoadError::UnrecognizedExtension => ": only .xml files open for now".into(),
        LoadError::NotWellFormed { pos, message } => {
            let (line, column) = line_column(text, pos);
            format!(":{line}:{column}: {message}")
        }
    })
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

fn run(terminal: &mut DefaultTerminal, app: &mut App) -> io::Result<()> {
    while !app.quit {
        terminal.draw(|frame| ui::draw(frame, app))?;
        // Every waiting key before the next draw, so a held key does not lag.
        // A resize needs no handling: `draw` reads the size.
        loop {
            if let Event::Key(key) = event::read()? {
                app.on_key(key);
            }
            if app.quit || !event::poll(Duration::ZERO)? {
                break;
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_byte_order_mark_is_removed() {
        let session = load(b"\xEF\xBB\xBF<a/>".to_vec(), "a.xml").expect("loads");
        assert_eq!(session.serialize(), "<a/>");
    }

    #[test]
    fn line_and_column_count_characters() {
        assert_eq!(line_column("<a>\n  <b></a>", 9), (2, 6));
        assert_eq!(line_column("一二x", 6), (1, 3));
        assert_eq!(line_column("a", 99), (1, 2));
        assert_eq!(line_column("", 0), (1, 1));
    }
}
