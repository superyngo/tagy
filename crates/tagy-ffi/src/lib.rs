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
    Colored, Intent, Language, LoadError, NodeId, Problem, Problems, RawPane, Reason, Refusal,
    RepairPane, RepairRow, SearchState, Selection, Severity, Snapshot, ViewRow,
};
use wasm_bindgen::prelude::*;

type Answer = Result<JsValue, JsValue>;

/// The ends of the file names that open as XML.
#[wasm_bindgen(js_name = xmlFiles)]
pub fn xml_files() -> Vec<String> {
    tagy_core::XML_FILES.map(String::from).into()
}

/// Those that open as HTML.
#[wasm_bindgen(js_name = htmlFiles)]
pub fn html_files() -> Vec<String> {
    tagy_core::HTML_FILES.map(String::from).into()
}

/// Those that open as Markdown.
#[wasm_bindgen(js_name = markdownFiles)]
pub fn markdown_files() -> Vec<String> {
    tagy_core::MARKDOWN_FILES.map(String::from).into()
}

#[wasm_bindgen]
pub struct Session {
    core: tagy_core::Session,
    /// The language the reasons are told in.
    language: Language,
}

#[wasm_bindgen]
impl Session {
    /// Throws the name of a `LoadError`. `language`: see `set_language`.
    pub fn open(bytes: &[u8], file_name: &str, language: &str) -> Result<Session, String> {
        let opened = tagy_core::Session::open(bytes, file_name);
        let language = Language::of(language).unwrap_or_default();
        opened
            .map(|core| Session { core, language })
            .map_err(|error| {
                match error {
                    LoadError::UnrecognizedExtension => "UnrecognizedExtension",
                    LoadError::NotUtf8 => "NotUtf8",
                }
                .into()
            })
    }

    /// The language of the reasons from now on, as `en` or `zh-TW`.
    #[wasm_bindgen(js_name = setLanguage)]
    pub fn set_language(&mut self, language: &str) {
        self.language = Language::of(language).unwrap_or_default();
    }

    /// A `Refusal`, or `null` when it is done.
    pub fn dispatch(&mut self, intent: JsValue) -> Answer {
        let result = self.core.dispatch(from_value(intent)?);
        self.refused(result)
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
        let result = from
            .and_then(|from| Ok(from..to?))
            .and_then(|range| self.core.dispatch(Intent::EditBuffer(range, text)));
        self.refused(result)
    }

    /// `Intent::MoveCaret`, by line and column.
    #[wasm_bindgen(js_name = moveCaret)]
    pub fn move_caret(&mut self, line: usize, column: usize) -> Answer {
        let offset = self.offset(line, column);
        let result = offset.and_then(|offset| self.core.dispatch(Intent::MoveCaret(offset)));
        self.refused(result)
    }

    pub fn snapshot(&self, from: usize, to: usize) -> Answer {
        send(&self.wire(self.core.snapshot(from..to)))
    }

    /// Entries of the **Problems list**, as the last check found them.
    pub fn problems(&self, from: usize, to: usize) -> Answer {
        let problems = self.core.problems(from..to).into_iter();
        let wire = |Problem {
                        node,
                        severity,
                        message,
                        has_fix,
                    }| WireProblem {
            node,
            severity,
            message: message.text(self.language),
            has_fix,
        };
        send(&problems.map(wire).collect::<Vec<_>>())
    }

    /// The whole text of the **Raw pane**; `undefined` while it is not shown.
    #[wasm_bindgen(js_name = rawText)]
    pub fn raw_text(&self) -> Option<String> {
        let len = self.core.snapshot(0..0).raw?.len;
        self.core.raw_text(0..len).map(str::to_string)
    }

    /// The rows that go when `moved` is dragged, or a `Refusal`.
    pub fn dragged(&self, moved: JsValue) -> Answer {
        match self.core.dragged(from_value(moved)?) {
            Ok(rows) => send(&rows),
            Err(refusal) => self.refused(Err(refusal)),
        }
    }

    /// The `DropPlace` for `moved` dragged over `zone` of the row `row`,
    /// `null` where nothing would happen, or a `Refusal`.
    #[wasm_bindgen(js_name = dropAt)]
    pub fn drop_at(&self, moved: JsValue, row: usize, zone: JsValue, depth: usize) -> Answer {
        let (moved, zone) = (from_value(moved)?, from_value(zone)?);
        match self.core.drop_at(moved, row, zone, depth) {
            Ok(place) => send(&place),
            Err(refusal) => self.refused(Err(refusal)),
        }
    }

    /// The **Node**'s text, or a `Refusal`.
    pub fn copy(&self, id: JsValue) -> Answer {
        self.text(self.core.copy(from_value(id)?))
    }

    /// The same, and takes the **Node** out.
    pub fn cut(&mut self, id: JsValue) -> Answer {
        let text = self.core.cut(from_value(id)?);
        self.text(text)
    }

    /// A `Refusal`, or `null` when `name` can be a new **Attribute**.
    #[wasm_bindgen(js_name = checkNewAttribute)]
    pub fn check_new_attribute(&self, id: JsValue, name: &str) -> Answer {
        let id: NodeId = from_value(id)?;
        self.refused(self.core.check_new_attribute(id, name))
    }

    /// Whether what is inserted at the only Element at the top is meant for
    /// its inside.
    #[wasm_bindgen(js_name = hasRoot)]
    pub fn has_root(&self) -> bool {
        self.core.has_root()
    }

    /// Whether an **Attribute** can have no other name.
    #[wasm_bindgen(js_name = hasFixedNames)]
    pub fn has_fixed_names(&self) -> bool {
        self.core.has_fixed_names()
    }

    /// What to propose as the tag of a **Wrap** that the user did not ask for.
    #[wasm_bindgen(js_name = wrapTag)]
    pub fn wrap_tag(&self) -> String {
        self.core.wrap_tag().into()
    }

    #[wasm_bindgen(js_name = usesCrlf)]
    pub fn uses_crlf(&self) -> bool {
        self.core.uses_crlf()
    }

    /// What to write to the file.
    pub fn bytes(&self) -> Vec<u8> {
        self.core.bytes()
    }

    #[wasm_bindgen(js_name = markSaved)]
    pub fn mark_saved(&mut self) {
        self.core.mark_saved();
    }
}

/// `Refusal`, with its reason as a sentence.
#[derive(Serialize)]
struct WireRefusal {
    message: String,
}

#[derive(Serialize)]
struct WireProblem {
    node: NodeId,
    severity: Severity,
    message: String,
    has_fix: bool,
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
    problems: Problems,
    resource_request: Option<String>,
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
    colors: Vec<Colored>,
    selected: bool,
    error: Option<String>,
}

#[derive(Serialize)]
struct Place {
    line: usize,
    column: usize,
}

impl Session {
    fn refused(&self, result: Result<(), Refusal>) -> Answer {
        send(&result.err().map(|refusal| self.wire_refusal(refusal)))
    }

    fn text(&self, result: Result<String, Refusal>) -> Answer {
        match result {
            Ok(text) => Ok(text.into()),
            Err(refusal) => send(&self.wire_refusal(refusal)),
        }
    }

    fn wire_refusal(&self, refusal: Refusal) -> WireRefusal {
        WireRefusal {
            message: refusal.reason.text(self.language),
        }
    }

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
            problems,
            resource_request,
            raw,
            repair,
        } = snapshot;
        for row in &mut rows {
            to_utf16(&row.text, &mut row.matches);
            colors_to_utf16(&row.text, &mut row.colors);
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
            problems,
            resource_request,
            raw: raw.map(|raw| self.wire_raw(raw)),
            repair: repair.map(|repair| wire_repair(repair, self.language)),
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
        let column = self.core.raw_line(caret_line).map_or(0, |line| {
            let before = line.text.get(..caret - line.start);
            utf16_len(before.unwrap_or(&line.text))
        });
        WireRawPane {
            lines: lines
                .into_iter()
                .map(|mut line| {
                    colors_to_utf16(&line.text, &mut line.colors);
                    WireRawLine {
                        text: line.text,
                        colors: line.colors,
                        selected: line.selected,
                        error: line.error.map(|reason| reason.text(self.language)),
                    }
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
        (self.core.raw_line(line))
            .and_then(|line| Some(line.start + byte_at(&line.text, column)?))
            .ok_or(Refusal {
                reason: Reason::NoSuchPlace,
            })
    }
}

fn wire_repair(repair: RepairPane, language: Language) -> WireRepairPane {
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
            message: error.reason.text(language),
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

/// They are in order, so each letter is counted once.
fn colors_to_utf16(text: &str, colors: &mut [Colored]) {
    let (mut byte, mut units) = (0, 0);
    let mut count = |to: usize| {
        units += utf16_len(&text[byte..to]);
        byte = to;
        units
    };
    for color in colors {
        (color.start, color.end) = (count(color.start), count(color.end));
    }
}

/// As JSON would be: `null` for what is not there.
fn send(value: &impl Serialize) -> Answer {
    Ok(value.serialize(&Serializer::json_compatible())?)
}
