//! Manual smoke test, not a host: loads an XML file given on argv, prints its
//! row count and every View row, then confirms `serialize()` matches the
//! input byte-for-byte.
//!
//! Usage: `cargo run -p tagy-core --example smoke -- path/to/file.xml`

use std::env;
use std::fs;
use std::process::ExitCode;
use tagy_core::{Fold, Session};

fn main() -> ExitCode {
    let Some(path) = env::args().nth(1) else {
        eprintln!("usage: smoke <path/to/file.xml>");
        return ExitCode::FAILURE;
    };
    let text = match fs::read_to_string(&path) {
        Ok(t) => t,
        Err(e) => {
            eprintln!("read {path}: {e}");
            return ExitCode::FAILURE;
        }
    };
    let session = match Session::load(&text, &path) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("load {path}: {e:?}");
            return ExitCode::FAILURE;
        }
    };

    let snapshot = session.snapshot(0..usize::MAX);
    println!("{} row(s):", snapshot.total_rows);
    for row in &snapshot.rows {
        let fold = match row.fold {
            Some(Fold::Expanded) => '▾',
            Some(Fold::Collapsed) => '▸',
            None => ' ',
        };
        println!(
            "{}{fold} {:?} {}",
            "  ".repeat(row.depth as usize),
            row.kind,
            row.text
        );
    }

    let serialized = session.serialize();
    if serialized == text {
        println!("serialize: byte-identical to input");
        ExitCode::SUCCESS
    } else {
        eprintln!("serialize: MISMATCH with input");
        ExitCode::FAILURE
    }
}
