//! The box the user types in: what it edits, its keys, its line endings.

use ratatui::buffer::Buffer;
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::layout::{Position, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::widgets::Widget;
use ratatui_textarea::{CursorMove, TextArea, WrapMode};
use tagy_core::{InsertPosition, Intent, NodeId};

use crate::text::Texts;

/// What the typed text becomes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Target {
    Tag,
    Text,
    Comment,
    Declaration,
    /// The value of the Attribute with this name.
    Value(String),
    /// A new name for the Attribute with this one.
    Name(String),
    /// The name of an Attribute that does not exist yet; its value is next.
    NewName,
    /// Markup to put here, relative to the Node.
    Insert(InsertPosition),
    /// The tag to wrap the Node in.
    Wrap,
    /// What to search the tree for.
    Search,
}

pub struct Field {
    pub target: Target,
    /// The Node to change.
    pub id: NodeId,
    area: TextArea<'static>,
    start: Vec<String>,
    crlf: bool,
    /// A **Wrap** whose new Element gets an Attribute next.
    pub attribute_next: bool,
    /// Why the last `Enter` was refused.
    pub error: Option<String>,
}

pub enum Outcome {
    Open,
    Cancel,
    Submit,
}

impl Field {
    /// New lines end like those already in `content`, or else as `crlf` says.
    pub fn new(target: Target, id: NodeId, content: &str, crlf: bool) -> Self {
        let crlf = content.contains("\r\n") || crlf && !content.contains('\n');
        let start: Vec<String> = content
            .replace("\r\n", "\n")
            .split('\n')
            .map(str::to_string)
            .collect();
        let mut area = TextArea::new(start.clone());
        area.set_wrap_mode(WrapMode::WordOrGlyph);
        area.set_cursor_line_style(Style::new());
        // The terminal's own cursor shows the place: input methods follow it.
        area.set_cursor_style(Style::new());
        area.set_max_histories(1000);
        area.move_cursor(CursorMove::Bottom);
        area.move_cursor(CursorMove::End);
        Self {
            target,
            id,
            area,
            start,
            crlf,
            attribute_next: false,
            error: None,
        }
    }

    pub fn one_line(&self) -> bool {
        matches!(
            self.target,
            Target::Tag | Target::Name(_) | Target::NewName | Target::Wrap | Target::Search
        )
    }

    pub fn changed(&self) -> bool {
        self.area.lines() != self.start
    }

    pub fn text(&self) -> String {
        self.area
            .lines()
            .join(if self.crlf { "\r\n" } else { "\n" })
    }

    pub fn intent(&self) -> Intent {
        let (id, text) = (self.id, self.text());
        match &self.target {
            Target::Tag => Intent::RenameTag(id, text),
            Target::Text => Intent::EditText(id, text),
            Target::Comment => Intent::EditComment(id, text),
            Target::Declaration => Intent::EditDeclaration(id, text),
            Target::Value(name) => Intent::SetAttribute(id, name.clone(), text),
            Target::Insert(position) => Intent::InsertNode(id, *position, text),
            Target::Wrap => Intent::Wrap(id, text),
            Target::Search => Intent::Search(text),
            Target::Name(name) => Intent::RenameAttribute(id, name.clone(), text),
            // Its value comes first; `App` never sends this one.
            Target::NewName => Intent::SetAttribute(id, text, String::new()),
        }
    }

    pub fn on_key(&mut self, key: KeyEvent) -> Outcome {
        self.error = None;
        let control = key.modifiers.contains(KeyModifiers::CONTROL);
        match key.code {
            KeyCode::Esc => return Outcome::Cancel,
            KeyCode::Char('c') if control => return Outcome::Cancel,
            KeyCode::Enter if key.modifiers.is_empty() => return Outcome::Submit,
            KeyCode::Enter => self.new_line(),
            KeyCode::Char('j' | 'm') if control => self.new_line(),
            KeyCode::Char('u') if control => {
                self.area.delete_line_by_head();
            }
            KeyCode::Char('z') if control => {
                self.area.undo();
            }
            // Would insert spaces; a real tab can be pasted. `App` uses it for
            // the place of an insert.
            KeyCode::Tab => {}
            _ => {
                self.area.input(key);
            }
        }
        Outcome::Open
    }

    fn new_line(&mut self) {
        if !self.one_line() {
            self.area.insert_newline();
        }
    }

    /// Puts the cursor at this place of the drawn text.
    pub fn click(&mut self, column: u16, row: u16) {
        let (top, _) = self.area.scroll_offset();
        let at = self
            .area
            .screen_to_data(usize::from(top) + usize::from(row), usize::from(column));
        let short = |n: usize| u16::try_from(n).unwrap_or(u16::MAX);
        self.area
            .move_cursor(CursorMove::Jump(short(at.0), short(at.1)));
    }

    /// Scrolls the drawn text; the cursor stays in view.
    pub fn scroll(&mut self, rows: i16) {
        self.area.scroll((rows, 0));
    }

    pub fn paste(&mut self, text: &str, texts: &Texts) {
        // Terminals send a line break as a carriage return.
        let text = text.replace("\r\n", "\n").replace('\r', "\n");
        self.error = None;
        if self.one_line() && text.contains('\n') {
            let what = match self.target {
                Target::Search => texts.one_line,
                _ => texts.name_one_line,
            };
            self.error = Some(what.into());
        } else {
            self.area.insert_str(text);
        }
    }

    /// Rows the text takes at `width` columns.
    pub fn rows(&self, width: u16) -> u16 {
        // Asks the widget itself: a copy, drawn at that width, with the cursor
        // moved to the end.
        let mut area = self.area.clone();
        let place = Rect::new(0, 0, width, 1);
        area.render(place, &mut Buffer::empty(place));
        area.move_cursor(CursorMove::Bottom);
        area.move_cursor(CursorMove::End);
        u16::try_from(area.screen_cursor().row + 1).unwrap_or(u16::MAX)
    }

    /// Draws the text and tells where the cursor is.
    pub fn render(&self, area: Rect, buffer: &mut Buffer) -> Position {
        self.area.render(area, buffer);
        buffer.set_style(area, Style::new().add_modifier(Modifier::UNDERLINED));
        let cursor = self.area.screen_cursor();
        let (top, _) = self.area.scroll_offset();
        Position::new(
            area.x + (cursor.col as u16).min(area.width - 1),
            area.y + (cursor.row as u16).saturating_sub(top).min(area.height - 1),
        )
    }
}
