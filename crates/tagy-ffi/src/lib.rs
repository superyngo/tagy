//! The **Session** for JavaScript. No rules: only the shapes differ.
//!
//! JavaScript counts text in UTF-16 units, the core in bytes. A place in the
//! **Raw pane** is given as a line, from 0, and a column in UTF-16 units; a
//! place in one piece of text is in UTF-16 units too.
//!
//! What the core refuses is returned as a `Refusal`. Anything thrown is a
//! failure, except by `open`. `web/src/types.ts` has the shapes.

use serde::Serialize;
use serde_wasm_bindgen::{from_value, Serializer};
use std::ops::Range;
use tagy_core::{
    Intent, Language, LoadError, NodeId, RawPane, Reason, Refusal, RepairPane, RepairRow,
    SearchState, Selection, Snapshot, ViewRow,
};
use wasm_bindgen::prelude::*;

type Answer = Result<JsValue, JsValue>;

#[wasm_bindgen]
pub struct Session(tagy_core::Session);

#[wasm_bindgen]
impl Session {
    /// Throws the name of a `LoadError`.
    pub fn open(bytes: &[u8], file_name: &str) -> Result<Session, String> {
        let opened = tagy_core::Session::open(bytes, file_name);
        opened.map(Session).map_err(|error| {
            match error {
                LoadError::UnrecognizedExtension => "UnrecognizedExtension",
                LoadError::NotUtf8 => "NotUtf8",
            }
            .into()
        })
    }

    /// A `Refusal`, or `null` when it is done.
    pub fn dispatch(&mut self, intent: JsValue) -> Answer {
        refused(self.0.dispatch(from_value(intent)?))
    }

    /// `Intent::EditBuffer`, by line and column.
    #[wasm_bindgen(js_name = editBuffer)]
    pub fn edit_buffer(
        &mut self,
        from_line: usize,
        from_column: usize,
        to_line: usize,
        to_column: usize,
        text: String,
    ) -> Answer {
        let from = self.offset(from_line, from_column);
        let to = self.offset(to_line, to_column);
        refused(
            from.and_then(|from| Ok(from..to?))
                .and_then(|range| self.0.dispatch(Intent::EditBuffer(range, text))),
        )
    }

    /// `Intent::MoveCaret`, by line and column.
    #[wasm_bindgen(js_name = moveCaret)]
    pub fn move_caret(&mut self, line: usize, column: usize) -> Answer {
        let offset = self.offset(line, column);
        refused(offset.and_then(|offset| self.0.dispatch(Intent::MoveCaret(offset))))
    }

    pub fn snapshot(&self, from: usize, to: usize) -> Answer {
        send(&self.wire(self.0.snapshot(from..to)))
    }

    /// The whole text of the **Raw pane**; `undefined` while it is not shown.
    #[wasm_bindgen(js_name = rawText)]
    pub fn raw_text(&self) -> Option<String> {
        let len = self.0.snapshot(0..0).raw?.len;
        self.0.raw_text(0..len).map(str::to_string)
    }

    /// The **Node**'s text, or a `Refusal`.
    pub fn copy(&self, id: JsValue) -> Answer {
        match self.0.copy(from_value(id)?) {
            Ok(text) => Ok(text.into()),
            Err(refusal) => send(&WireRefusal::from(refusal)),
        }
    }

    /// A `Refusal`, or `null` when `name` can be a new **Attribute**.
    #[wasm_bindgen(js_name = checkNewAttribute)]
    pub fn check_new_attribute(&self, id: JsValue, name: &str) -> Answer {
        let id: NodeId = from_value(id)?;
        refused(self.0.check_new_attribute(id, name))
    }

    #[wasm_bindgen(js_name = usesCrlf)]
    pub fn uses_crlf(&self) -> bool {
        self.0.uses_crlf()
    }

    /// What to write to the file.
    pub fn bytes(&self) -> Vec<u8> {
        self.0.bytes()
    }

    #[wasm_bindgen(js_name = markSaved)]
    pub fn mark_saved(&mut self) {
        self.0.mark_saved();
    }
}

/// The language the reasons are told in.
const LANGUAGE: Language = Language::English;

/// `Refusal`, with its reason as a sentence.
#[derive(Serialize)]
struct WireRefusal {
    message: String,
}

impl From<Refusal> for WireRefusal {
    fn from(refusal: Refusal) -> Self {
        Self {
            message: refusal.reason.text(LANGUAGE),
        }
    }
}

/// `Snapshot`, with the places in it for JavaScript.
#[derive(Serialize)]
struct WireSnapshot {
    rows: Vec<ViewRow>,
    total_rows: usize,
    selection: Option<Selection>,
    can_undo: bool,
    can_redo: bool,
    unsaved: bool,
    search: Option<SearchState>,
    comments_hidden: bool,
    raw: Option<WireRawPane>,
    repair: Option<WireRepairPane>,
}

#[derive(Serialize)]
struct WireRepairPane {
    rows: Vec<WireRepairRow>,
    total_rows: usize,
    errors: usize,
    loading: bool,
}

#[derive(Serialize)]
enum WireRepairRow {
    Error {
        line: usize,
        column: usize,
        message: String,
    },
    Old {
        line: usize,
        text: String,
        changed: Vec<Range<usize>>,
    },
    New {
        line: usize,
        text: String,
        changed: Vec<Range<usize>>,
    },
}

#[derive(Serialize)]
struct WireRawPane {
    lines: Vec<WireRawLine>,
    total_lines: usize,
    caret: Place,
    changed: bool,
    whitespace_shown: bool,
    has_tree: bool,
}

#[derive(Serialize)]
struct WireRawLine {
    text: String,
    selected: bool,
    error: Option<String>,
}

#[derive(Serialize)]
struct Place {
    line: usize,
    column: usize,
}

impl Session {
    // Each field is named, so that a new one in the core does not compile
    // here until it is thought about.
    fn wire(&self, snapshot: Snapshot) -> WireSnapshot {
        let Snapshot {
            mut rows,
            total_rows,
            selection,
            can_undo,
            can_redo,
            unsaved,
            search,
            comments_hidden,
            raw,
            repair,
        } = snapshot;
        for row in &mut rows {
            to_utf16(&row.text, &mut row.matches);
        }
        WireSnapshot {
            rows,
            total_rows,
            selection,
            can_undo,
            can_redo,
            unsaved,
            search,
            comments_hidden,
            raw: raw.map(|raw| self.wire_raw(raw)),
            repair: repair.map(wire_repair),
        }
    }

    fn wire_raw(&self, raw: RawPane) -> WireRawPane {
        let RawPane {
            lines,
            total_lines,
            caret,
            caret_line,
            len: _,
            changed,
            whitespace_shown,
            has_tree,
        } = raw;
        let column = self.0.raw_line(caret_line).map_or(0, |line| {
            let before = line.text.get(..caret - line.start);
            utf16_len(before.unwrap_or(&line.text))
        });
        WireRawPane {
            lines: lines
                .into_iter()
                .map(|line| WireRawLine {
                    text: line.text,
                    selected: line.selected,
                    error: line.error.map(|reason| reason.text(LANGUAGE)),
                })
                .collect(),
            total_lines,
            caret: Place {
                line: caret_line,
                column,
            },
            changed,
            whitespace_shown,
            has_tree,
        }
    }

    /// Where a place in the **Raw pane** is in bytes.
    fn offset(&self, line: usize, column: usize) -> Result<usize, Refusal> {
        (self.0.raw_line(line))
            .and_then(|line| Some(line.start + byte_at(&line.text, column)?))
            .ok_or(Refusal {
                reason: Reason::NoSuchPlace,
            })
    }
}

fn wire_repair(repair: RepairPane) -> WireRepairPane {
    let RepairPane {
        rows,
        total_rows,
        errors,
        loading,
    } = repair;
    let row = |row| match row {
        RepairRow::Error(error) => WireRepairRow::Error {
            line: error.line,
            column: error.column,
            message: error.reason.text(LANGUAGE),
        },
        RepairRow::Old {
            line,
            text,
            mut changed,
        } => {
            to_utf16(&text, &mut changed);
            WireRepairRow::Old {
                line,
                text,
                changed,
            }
        }
        RepairRow::New {
            line,
            text,
            mut changed,
        } => {
            to_utf16(&text, &mut changed);
            WireRepairRow::New {
                line,
                text,
                changed,
            }
        }
    };
    WireRepairPane {
        rows: rows.into_iter().map(row).collect(),
        total_rows,
        errors,
        loading,
    }
}

/// `None` past the end, or inside a character of two units.
fn byte_at(text: &str, column: usize) -> Option<usize> {
    let mut units = 0;
    for (byte, character) in text.char_indices() {
        if units >= column {
            return (units == column).then_some(byte);
        }
        units += character.len_utf16();
    }
    (units == column).then_some(text.len())
}

fn utf16_len(text: &str) -> usize {
    text.chars().map(char::len_utf16).sum()
}

fn to_utf16(text: &str, places: &mut [Range<usize>]) {
    for place in places {
        *place = utf16_len(&text[..place.start])..utf16_len(&text[..place.end]);
    }
}

fn refused(result: Result<(), Refusal>) -> Answer {
    send(&result.err().map(WireRefusal::from))
}

/// As JSON would be: `null` for what is not there.
fn send(value: &impl Serialize) -> Answer {
    Ok(value.serialize(&Serializer::json_compatible())?)
}
