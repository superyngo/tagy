//! `tagy`: the terminal host of `tagy-core`.

mod app;
mod field;
mod file;
mod raw;
mod state;
mod style;
mod text;
mod ui;

use std::io::{self, BufRead, IsTerminal, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::{Duration, Instant};

use clap::Parser;
use ratatui::crossterm::clipboard::CopyToClipboard;
use ratatui::crossterm::event::{
    self, DisableBracketedPaste, EnableBracketedPaste, Event, MouseEventKind,
};
use ratatui::crossterm::execute;
use ratatui::DefaultTerminal;

use app::App;
use file::File;
use tagy_core::Language;
use text::{texts, Texts};

/// Files above this size are opened only after a question.
const LARGE_FILE: u64 = 50_000_000;

/// The document is checked when no key came for this long.
const REST: Duration = Duration::from_millis(300);

/// Browse and edit an XML file as a tree.
#[derive(Parser)]
#[command(name = "tagy", version, arg_required_else_help = true)]
struct Cli {
    /// The file to open
    file: PathBuf,
    /// Language of the screen; without it, that of the system
    #[arg(long, value_name = "LANGUAGE", value_parser = ["en", "zh-TW"])]
    lang: Option<String>,
    /// Leave the mouse to the terminal; `M` turns it on
    #[arg(long)]
    no_mouse: bool,
}

/// The one asked for, else the system's, else English.
fn language(asked: Option<&str>, system: impl Fn(&str) -> Option<String>) -> Language {
    let system = || {
        // The first one set decides, also when it names no language we have.
        ["LC_ALL", "LC_MESSAGES", "LANG"]
            .iter()
            .find_map(|name| system(name).filter(|value| !value.is_empty()))
    };
    let name = asked.map(str::to_string).or_else(system);
    name.and_then(|name| Language::of(&name))
        .unwrap_or_default()
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    let language = language(cli.lang.as_deref(), |name| std::env::var(name).ok());
    match start(&cli.file, texts(language), !cli.no_mouse) {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("{message}");
            ExitCode::FAILURE
        }
    }
}

fn start(path: &Path, texts: &'static Texts, mouse: bool) -> Result<(), String> {
    let shown = path.display();
    let size = std::fs::metadata(path)
        .map_err(|error| format!("{shown}: {error}"))?
        .len();
    if size > LARGE_FILE && !confirm_large(&shown.to_string(), size, texts) {
        return Err(format!("{shown}: {}", texts.not_opened));
    }
    let mut file = File::new(path);
    let session = file
        .load(texts)
        .map_err(|message| format!("{shown}{message}"))?;
    if !io::stdout().is_terminal() {
        // Nobody can be asked about a Repair.
        if let Some(error) = session.errors().first() {
            let (line, column, message) =
                (error.line, error.column, error.reason.text(texts.language));
            return Err(format!("{shown}:{line}:{column}: {message}"));
        }
        return Err(texts.needs_terminal.into());
    }

    let no_color = std::env::var_os("NO_COLOR").is_some_and(|value| !value.is_empty());
    let mut app = App::new(session, file, texts, !no_color);
    if let Some(path) = state::path(cfg!(windows), |name| std::env::var_os(name)) {
        app.keep_in(path);
    }
    app.mouse = mouse;
    let result = ratatui::try_init().and_then(|mut terminal| {
        // `try_init` restores the terminal on a panic, but knows no paste mode
        // and no mouse.
        let restore = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            set_mouse(false);
            let _ = execute!(io::stdout(), DisableBracketedPaste);
            restore(info);
        }));
        // Without it a pasted line break would act as Enter.
        execute!(io::stdout(), EnableBracketedPaste)?;
        run(&mut terminal, &mut app)
    });
    set_mouse(false);
    let _ = execute!(io::stdout(), DisableBracketedPaste);
    // Also after a failed `try_init`, which can stop halfway.
    ratatui::restore();
    result.map_err(|error| (texts.terminal_error)(&error.to_string()))
}

fn confirm_large(shown: &str, size: u64, texts: &Texts) -> bool {
    eprint!("{}", (texts.large)(shown, size / 1_000_000));
    let _ = io::stderr().flush();
    let mut answer = String::new();
    let _ = io::stdin().lock().read_line(&mut answer);
    matches!(answer.trim(), "y" | "Y" | "yes")
}

/// Asks for presses, releases, the wheel and drags, not for every move: those
/// would only hold back the check of the document. A failure leaves tagy
/// without a mouse.
#[cfg(not(windows))]
fn set_mouse(on: bool) {
    let codes: &[u8] = match on {
        true => b"\x1b[?1000h\x1b[?1002h\x1b[?1006h",
        false => b"\x1b[?1006l\x1b[?1002l\x1b[?1000l",
    };
    let mut out = io::stdout();
    let _ = out.write_all(codes).and_then(|()| out.flush());
}

/// Through the console's own functions; moves come too and are ignored.
#[cfg(windows)]
fn set_mouse(on: bool) {
    use ratatui::crossterm::event::{DisableMouseCapture, EnableMouseCapture};
    let _ = match on {
        true => execute!(io::stdout(), EnableMouseCapture),
        false => execute!(io::stdout(), DisableMouseCapture),
    };
}

fn run(terminal: &mut DefaultTerminal, app: &mut App) -> io::Result<()> {
    let mut captured = false;
    while !app.quit {
        if app.mouse != captured {
            captured = app.mouse;
            set_mouse(captured);
        }
        terminal.draw(|frame| ui::draw(frame, app))?;
        if app.check_due() && !app.dragging() && !event::poll(REST)? {
            app.check();
            continue;
        }
        // Every waiting key before the next draw, so a held key does not lag.
        // A resize needs no handling: `draw` reads the size.
        loop {
            let mut pressed = false;
            match event::read()? {
                Event::Key(key) => app.on_key(key),
                Event::Paste(text) => app.on_paste(&text),
                Event::Mouse(mouse) => {
                    pressed = matches!(mouse.kind, MouseEventKind::Down(_));
                    app.on_mouse(mouse, Instant::now());
                }
                _ => {}
            }
            if let Some(text) = app.to_clipboard.take() {
                // A terminal without this command ignores it.
                execute!(io::stdout(), CopyToClipboard::to_clipboard_from(text))?;
            }
            // What a press leads to is drawn before the next event meets it.
            if app.quit || pressed || !event::poll(Duration::ZERO)? {
                break;
            }
        }
        app.apply_drag();
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_language_asked_for_comes_before_the_systems() {
        use Language::{English, TraditionalChinese as Chinese};
        for (asked, all, messages, lang, expected) in [
            (None, "", "", "", English),
            (None, "", "", "zh_TW.UTF-8", Chinese),
            (None, "", "en_US.UTF-8", "zh_TW.UTF-8", English),
            (None, "C", "zh_TW", "zh_TW", English),
            (None, "zh_HK", "C", "C", Chinese),
            (Some("en"), "zh_TW", "", "", English),
            (Some("zh-TW"), "C", "", "", Chinese),
        ] {
            let system = |name: &str| {
                let value = match name {
                    "LC_ALL" => all,
                    "LC_MESSAGES" => messages,
                    _ => lang,
                };
                Some(value.to_string())
            };
            assert_eq!(language(asked, system), expected);
        }
    }
}
