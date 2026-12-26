//! Typing in the **Raw pane**: where a key moves the caret, and what it
//! changes. The text itself is in the `Session`; this asks for the lines it
//! needs. Lines are not wrapped, so a line is a row.

use std::ops::Range;

use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use tagy_core::{RawLine, RawPane, Session};
use unicode_segmentation::UnicodeSegmentation;
use unicode_width::UnicodeWidthStr;

const TAB: usize = 4;

/// The part of the **Raw pane** the Session does not know.
#[derive(Default)]
pub struct Raw {
    /// The first visible line.
    pub top: usize,
    /// The first visible column.
    pub left: usize,
    /// The other end of the selected text.
    anchor: Option<usize>,
    /// It was started with `Ctrl+Space`: moving on keeps it.
    marking: bool,
    /// The column the caret wants to be in while it goes up and down.
    column: Option<usize>,
}

/// What a key asks for.
#[derive(Debug, PartialEq, Eq)]
pub enum Action {
    Nothing,
    Move(usize),
    /// Puts this in the place of a range.
    Edit(Range<usize>, String),
    /// Takes the range out and keeps its text.
    Cut(Range<usize>),
    Copy(Range<usize>),
    /// Puts in what was cut or copied.
    Paste,
}

/// The lines around the caret.
struct Text<'a> {
    session: &'a Session,
    pane: &'a RawPane,
}

impl Raw {
    /// The selected text; `None` when it is empty.
    pub fn selected(&self, caret: usize) -> Option<Range<usize>> {
        let anchor = self.anchor?;
        (anchor != caret).then(|| anchor.min(caret)..anchor.max(caret))
    }

    pub fn is_selecting(&self) -> bool {
        self.anchor.is_some()
    }

    /// A press or a drag is about to move the caret; `extend` selects from
    /// where it is, or from where a selection began.
    pub fn click(&mut self, caret: usize, extend: bool) {
        match extend {
            true => _ = self.anchor.get_or_insert(caret),
            false => self.end_selection(),
        }
        self.column = None;
    }

    pub fn end_selection(&mut self) {
        (self.anchor, self.marking) = (None, false);
    }

    /// `eol` is the line ending of a new line, `page` the visible rows.
    pub fn on_key(
        &mut self,
        key: KeyEvent,
        (session, pane): (&Session, &RawPane),
        page: usize,
        eol: &str,
    ) -> Action {
        let text = Text { session, pane };
        let caret = pane.caret;
        let control = key.modifiers.contains(KeyModifiers::CONTROL);
        let alt = key.modifiers.contains(KeyModifiers::ALT);
        let column = self.column.take();
        if let KeyCode::Up | KeyCode::Down | KeyCode::PageUp | KeyCode::PageDown = key.code {
            let line = pane.caret_line;
            // One line of overlap between pages.
            let page = page.saturating_sub(1).max(1);
            let to = match key.code {
                KeyCode::Up => line.checked_sub(1),
                KeyCode::Down => Some(line + 1).filter(|&line| line < pane.total_lines),
                KeyCode::PageUp => Some(line.saturating_sub(page)),
                _ => Some((line + page).min(pane.total_lines - 1)),
            };
            let here = text.line(line);
            let column = column.unwrap_or_else(|| column_of(&here.text, caret - here.start));
            self.extend(key, caret);
            self.column = Some(column);
            let Some(to) = to else {
                return Action::Nothing;
            };
            let to = text.line(to);
            return Action::Move(to.start + offset_of(&to.text, column));
        }
        let target = match key.code {
            KeyCode::Left if control || alt => Some(text.word_before(caret)),
            KeyCode::Right if control || alt => Some(text.word_after(caret)),
            KeyCode::Char('b') if alt => Some(text.word_before(caret)),
            KeyCode::Char('f') if alt => Some(text.word_after(caret)),
            KeyCode::Left => Some(text.before(caret)),
            KeyCode::Right => Some(text.after(caret)),
            KeyCode::Home if control => Some(0),
            KeyCode::End if control => Some(pane.len),
            KeyCode::Home => Some(text.line_start()),
            KeyCode::End => Some(text.line_end()),
            KeyCode::Char('a') if control => Some(text.line_start()),
            KeyCode::Char('e') if control => Some(text.line_end()),
            _ => None,
        };
        if let Some(target) = target {
            self.extend(key, caret);
            return Action::Move(target);
        }
        let selected = self.selected(caret);
        let put = |new: &str| Action::Edit(selected.clone().unwrap_or(caret..caret), new.into());
        // Deletes the selected text, or else up to `to`.
        let delete = |to: usize| {
            let range = selected.clone().unwrap_or(caret.min(to)..caret.max(to));
            match range.is_empty() {
                true => Action::Nothing,
                false => Action::Edit(range, String::new()),
            }
        };
        let action = match key.code {
            KeyCode::Char(' ') | KeyCode::Null if control || key.code == KeyCode::Null => {
                (self.anchor, self.marking) = (Some(caret), true);
                return Action::Nothing;
            }
            KeyCode::Char('w') if alt => selected.clone().map_or(Action::Nothing, Action::Copy),
            KeyCode::Char('x') if control => selected.clone().map_or(Action::Nothing, Action::Cut),
            KeyCode::Char('y') if control => Action::Paste,
            KeyCode::Char('j' | 'm') if control => put(eol),
            KeyCode::Enter => put(eol),
            KeyCode::Tab => put("\t"),
            KeyCode::Char('w') if control => delete(text.word_before(caret)),
            KeyCode::Backspace if control || alt => delete(text.word_before(caret)),
            KeyCode::Char('d') if alt => delete(text.word_after(caret)),
            KeyCode::Char('u') if control => delete(text.line_start()),
            KeyCode::Char('k') if control && caret == text.line_end() => delete(text.after(caret)),
            KeyCode::Char('k') if control => delete(text.line_end()),
            KeyCode::Char('h') if control => delete(text.before(caret)),
            KeyCode::Backspace => delete(text.before(caret)),
            KeyCode::Delete => delete(text.after(caret)),
            // Both together are how some keyboards type a character.
            KeyCode::Char(c) if control == alt => put(c.encode_utf8(&mut [0; 4])),
            _ => return Action::Nothing,
        };
        if action != Action::Nothing {
            self.end_selection();
        }
        action
    }

    /// `Shift` starts to select, any other movement ends that, unless
    /// `Ctrl+Space` has started it.
    fn extend(&mut self, key: KeyEvent, caret: usize) {
        if key.modifiers.contains(KeyModifiers::SHIFT) {
            self.anchor.get_or_insert(caret);
        } else if !self.marking {
            self.anchor = None;
        }
    }
}

impl Text<'_> {
    fn line(&self, line: usize) -> RawLine {
        let line = self.session.raw_line(line);
        line.expect("only lines there are")
    }

    /// The line of the caret.
    fn here(&self) -> RawLine {
        self.line(self.pane.caret_line)
    }

    fn line_start(&self) -> usize {
        self.here().start
    }

    fn line_end(&self) -> usize {
        let line = self.here();
        line.start + line.text.len()
    }

    /// One character back; from the start of a line, the end of the one
    /// before.
    fn before(&self, caret: usize) -> usize {
        let line = self.here();
        if caret == line.start {
            let before = self.pane.caret_line.checked_sub(1).map(|n| self.line(n));
            return before.map_or(0, |line| line.start + line.text.len());
        }
        let last = line.text[..caret - line.start].graphemes(true).next_back();
        caret - last.map_or(0, str::len)
    }

    fn after(&self, caret: usize) -> usize {
        let line = self.here();
        match line.text[caret - line.start..].graphemes(true).next() {
            Some(next) => caret + next.len(),
            None => match self.session.raw_line(self.pane.caret_line + 1) {
                Some(line) => line.start,
                None => caret,
            },
        }
    }

    /// The start of the word before the caret, or of the line, or the end of
    /// the line before.
    fn word_before(&self, caret: usize) -> usize {
        let line = self.here();
        let text = &line.text[..caret - line.start];
        if text.is_empty() {
            return self.before(caret);
        }
        let blank = text.trim_end();
        let word = blank.trim_end_matches(is_word);
        // A sign, like `<`, goes alone.
        let to = match blank.chars().next_back() {
            Some(sign) if word.len() == blank.len() => blank.len() - sign.len_utf8(),
            _ => word.len(),
        };
        line.start + to
    }

    fn word_after(&self, caret: usize) -> usize {
        let line = self.here();
        let text = &line.text[caret - line.start..];
        if text.is_empty() {
            return self.after(caret);
        }
        let word = text.trim_start();
        let rest = word.trim_start_matches(is_word);
        let left = match word.chars().next() {
            Some(sign) if rest.len() == word.len() => word.len() - sign.len_utf8(),
            _ => rest.len(),
        };
        line.start + line.text.len() - left
    }
}

fn is_word(c: char) -> bool {
    c.is_alphanumeric() || c == '_' || c == '-'
}

/// The characters of a line as they are drawn: where each is in the text, its
/// first column, and what to draw. A tab goes to the next tab stop; what a
/// terminal cannot show is `�`.
pub fn cells(text: &str) -> impl Iterator<Item = (usize, usize, &str)> {
    cells_from(text, 0)
}

/// [`cells`] of a line's part that starts at `column`.
pub fn cells_from(text: &str, mut column: usize) -> impl Iterator<Item = (usize, usize, &str)> {
    text.grapheme_indices(true).map(move |(at, grapheme)| {
        let start = column;
        let shown = match grapheme {
            "\t" => &"    "[..TAB - column % TAB],
            _ if grapheme.width() == 0 || grapheme.contains(char::is_control) => "�",
            _ => grapheme,
        };
        column += shown.width();
        (at, start, shown)
    })
}

/// Whether every byte is one column, as in most lines: then nothing has to be
/// counted, however long the line is.
fn is_plain(text: &str) -> bool {
    text.bytes().all(|byte| (b' '..=b'~').contains(&byte))
}

/// The columns of a character that is a grapheme of its own next to another
/// such one, so that a long line need not be cut into graphemes.
fn simple(c: char) -> Option<usize> {
    match c {
        ' '..='~' => Some(1),
        '\u{3000}'..='\u{3029}' | '\u{3041}'..='\u{3096}' | '\u{30a0}'..='\u{30ff}' => Some(2),
        '\u{3400}'..='\u{4dbf}' | '\u{4e00}'..='\u{9fff}' | '\u{ff01}'..='\u{ff60}' => Some(2),
        _ => None,
    }
}

/// The last place before `to` or `column` from which the line can be drawn on
/// its own: between two simple characters. Its offset and column.
fn near(text: &str, to: usize, column: usize) -> (usize, usize) {
    let (mut at, mut here) = (0, 0);
    loop {
        // The simple characters from `at` on, but for one something may join.
        let mut chars = text[at..].chars().peekable();
        while let Some(c) = chars.next() {
            let Some(width) = simple(c) else { break };
            if chars.peek().is_some_and(|&next| simple(next).is_none()) {
                break;
            }
            if at + c.len_utf8() > to || here + width > column {
                return (at, here);
            }
            (at, here) = (at + c.len_utf8(), here + width);
        }
        // Up to the next place between two simple ones.
        let mut last = false;
        let end = text[at..].char_indices().find_map(|(i, c)| {
            let now = simple(c).is_some();
            let end = (now && last).then_some(at + i);
            last = now;
            end
        });
        let end = end.unwrap_or(text.len());
        if end == at {
            return (at, here);
        }
        let after = cells_from(&text[at..end], here).last();
        let after = after.map_or(here, |(_, start, shown)| start + shown.width());
        if end > to || after > column || end == text.len() {
            return (at, here);
        }
        (at, here) = (end, after);
    }
}

/// The column of the character at `offset`.
pub fn column_of(text: &str, offset: usize) -> usize {
    let before = &text[..offset];
    if is_plain(before) {
        return offset;
    }
    let (at, column) = near(before, usize::MAX, usize::MAX);
    let last = cells_from(&before[at..], column).last();
    last.map_or(column, |(_, column, shown)| column + shown.width())
}

/// The character that covers `column`, or the end of the line.
pub fn offset_of(text: &str, column: usize) -> usize {
    cell_at(text, column).0
}

/// [`offset_of`], and the column where that character starts.
pub fn cell_at(text: &str, column: usize) -> (usize, usize) {
    if is_plain(text) {
        let at = column.min(text.len());
        return (at, at);
    }
    let (from, start) = near(text, usize::MAX, column);
    let mut end = start;
    for (at, start, shown) in cells_from(&text[from..], start) {
        end = start + shown.width();
        if end > column {
            return (from + at, start);
        }
    }
    (text.len(), end)
}

/// The first column to show so that `column` is among `width`. It goes in
/// steps, not with each letter.
pub fn keep_column(left: usize, column: usize, width: usize) -> usize {
    if column < width {
        0
    } else if (left..left + width).contains(&column) {
        left
    } else {
        column + 1 + width / 4 - width
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn columns_and_offsets_agree_with_what_is_drawn() {
        // Wide, combined, a tab, and characters no terminal shows.
        let text = "a一e\u{301}\tb\u{1}👩‍👧z";
        let shown: Vec<_> = cells(text)
            .map(|(_, column, shown)| (column, shown))
            .collect();
        assert_eq!(
            shown,
            [
                (0, "a"),
                (1, "一"),
                (3, "e\u{301}"),
                (4, "    "),
                (8, "b"),
                (9, "�"),
                (10, "👩‍👧"),
                (12, "z")
            ]
        );
        for (at, column, shown) in cells(text) {
            assert_eq!(column_of(text, at), column);
            for column in column..column + shown.width() {
                assert_eq!(offset_of(text, column), at);
            }
        }
        assert_eq!(
            (offset_of(text, 13), offset_of(text, 99)),
            (text.len(), text.len())
        );
        assert_eq!(
            (
                offset_of("abc", 1),
                offset_of("abc", 9),
                column_of("abc", 2)
            ),
            (1, 3, 2)
        );
    }

    #[test]
    fn the_first_column_moves_only_at_the_edge() {
        assert_eq!(keep_column(0, 19, 20), 0);
        assert_eq!(keep_column(0, 20, 20), 6);
        assert_eq!(keep_column(6, 25, 20), 6);
        assert_eq!(keep_column(6, 26, 20), 12);
        assert_eq!(keep_column(40, 39, 20), 25);
        assert_eq!(keep_column(40, 5, 20), 0);
    }

    /// The short cut of a long line finds what drawing all of it finds.
    #[test]
    fn a_column_is_the_same_as_when_the_whole_line_is_drawn() {
        for c in (0..0x11_0000).filter_map(char::from_u32) {
            if let Some(width) = simple(c) {
                let text = format!("a{c}{c}a");
                let found = (c.to_string().width(), text.graphemes(true).count());
                assert_eq!(found, (width, 4), "{c:?}");
            }
        }
        // Some that stand alone, then some that join or change their width.
        let parts = [
            "a",
            "b",
            " ",
            "\t",
            "一",
            "。",
            "é",
            "\u{301}",
            "\u{200d}",
            "😀",
            "\u{1f1e6}",
            "\u{600}",
            "\u{903}",
            "\r",
            "\n",
            "\u{1100}",
            "\u{1161}",
            "क",
            "\u{94d}",
            "\u{fe0f}",
            "\u{ff9e}",
            "\u{302a}",
        ];
        let mut seed = 1u64;
        let mut random = |below: usize| {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            (seed % below as u64) as usize
        };
        fn drawn(text: &str) -> usize {
            cells(text)
                .last()
                .map_or(0, |(_, at, shown)| at + shown.width())
        }
        for _ in 0..20_000 {
            let text: String = (0..random(14))
                .map(|_| {
                    let among = if random(2) == 0 { 5 } else { parts.len() };
                    parts[random(among)]
                })
                .collect();
            for (at, _) in text.char_indices().chain([(text.len(), ' ')]) {
                assert_eq!(column_of(&text, at), drawn(&text[..at]), "{text:?} {at}");
            }
            for column in 0..drawn(&text) + 3 {
                let found = cells(&text).find(|(_, at, shown)| at + shown.width() > column);
                let whole = found.map_or((text.len(), drawn(&text)), |(at, start, _)| (at, start));
                assert_eq!(cell_at(&text, column), whole, "{text:?} {column}");
            }
        }
    }
}
