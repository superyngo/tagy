//! `tagy`: the terminal host of `tagy-core`.

mod app;
mod field;
mod file;
mod raw;
mod ui;

use std::io::{self, BufRead, IsTerminal, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Duration;

use clap::Parser;
use ratatui::crossterm::clipboard::CopyToClipboard;
use ratatui::crossterm::event::{self, DisableBracketedPaste, EnableBracketedPaste, Event};
use ratatui::crossterm::execute;
use ratatui::DefaultTerminal;

use app::App;
use file::File;

/// Files above this size are opened only after a question.
const LARGE_FILE: u64 = 50_000_000;

/// Browse and edit an XML file as a tree.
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
    let mut file = File::new(path);
    let session = file.load().map_err(|message| format!("{shown}{message}"))?;
    if !io::stdout().is_terminal() {
        // Nobody can be asked about a Repair.
        if let Some(error) = session.errors().first() {
            let (line, column, message) = (error.line, error.column, &error.message);
            return Err(format!("{shown}:{line}:{column}: {message}"));
        }
        return Err("tagy needs a terminal: its output is redirected".into());
    }

    let no_color = std::env::var_os("NO_COLOR").is_some_and(|value| !value.is_empty());
    let mut app = App::new(session, file, !no_color);
    let result = ratatui::try_init().and_then(|mut terminal| {
        // `try_init` restores the terminal on a panic, but knows no paste mode.
        let restore = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            let _ = execute!(io::stdout(), DisableBracketedPaste);
            restore(info);
        }));
        // Without it a pasted line break would act as Enter.
        execute!(io::stdout(), EnableBracketedPaste)?;
        run(&mut terminal, &mut app)
    });
    let _ = execute!(io::stdout(), DisableBracketedPaste);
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

fn run(terminal: &mut DefaultTerminal, app: &mut App) -> io::Result<()> {
    while !app.quit {
        terminal.draw(|frame| ui::draw(frame, app))?;
        // Every waiting key before the next draw, so a held key does not lag.
        // A resize needs no handling: `draw` reads the size.
        loop {
            match event::read()? {
                Event::Key(key) => app.on_key(key),
                Event::Paste(text) => app.on_paste(&text),
                _ => {}
            }
            if let Some(text) = app.to_clipboard.take() {
                // A terminal without this command ignores it.
                execute!(io::stdout(), CopyToClipboard::to_clipboard_from(text))?;
            }
            if app.quit || !event::poll(Duration::ZERO)? {
                break;
            }
        }
    }
    Ok(())
}
