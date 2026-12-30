//! The **Document buffer**: the text the **Raw pane** shows, and what was
//! typed into it since the last Apply. It holds a text of its own only once
//! something is typed; until then it is the document.

use crate::colors::{self, Colored, Open};
use crate::reason::Reason;
use crate::syntax::SourceFormat;
use std::cell::RefCell;
use std::ops::Range;

/// One undo step: at `at`, `old` was replaced by `new`.
#[derive(Debug)]
struct Typed {
    at: usize,
    old: String,
    new: String,
}

#[derive(Debug)]
pub(crate) struct Buffer {
    /// `None` while it is the same as the document.
    text: Option<String>,
    /// Where every line starts.
    lines: Vec<usize>,
    format: SourceFormat,
    /// What each line begins inside of, for its **Syntax colors**; only down
    /// to the last line that was asked for.
    open: RefCell<Vec<Open>>,
    caret: usize,
    steps: Vec<Typed>,
    /// How many of `steps` are in the text; the rest can be redone.
    applied: usize,
    /// Whether the next letter may join the last step.
    joins: bool,
    /// Where the text did not parse, and why. They move with the text around
    /// them until the next Apply.
    errors: Vec<(usize, Reason)>,
}

impl Buffer {
    pub fn new(document: &str, format: SourceFormat) -> Self {
        Self {
            text: None,
            lines: line_starts(document),
            format,
            open: RefCell::new(vec![colors::at_start(document, format)]),
            caret: 0,
            steps: Vec::new(),
            applied: 0,
            joins: false,
            errors: Vec::new(),
        }
    }

    /// Marks the errors, in source order, and puts the caret at the first.
    pub fn mark(&mut self, errors: Vec<(usize, Reason)>) {
        if let Some((first, _)) = errors.first() {
            self.caret = *first;
        }
        self.errors = errors;
    }

    /// The first error in `line`, which is a line's place.
    pub fn error_in(&self, line: &Range<usize>) -> Option<&Reason> {
        let first = self.errors.partition_point(|(at, _)| *at < line.start);
        let (at, reason) = self.errors.get(first)?;
        (*at <= line.end).then_some(reason)
    }

    /// Shows `document` again and forgets what was typed. The caret stays as
    /// close as it can.
    pub fn reset(&mut self, document: &str) {
        let caret = self.caret;
        // After an Apply it is the text that was typed.
        if self.text.as_deref() == Some(document) {
            self.text = None;
            self.steps.clear();
            self.applied = 0;
            self.joins = false;
            self.errors.clear();
        } else {
            *self = Self::new(document, self.format);
        }
        self.caret = boundary(document, caret);
    }

    /// Drops what was typed; the caret goes back to where that began.
    pub fn cancel(&mut self, document: &str) {
        let began = self.steps.first().map_or(self.caret, |step| step.at);
        self.reset(document);
        self.move_caret(document, began);
    }

    pub fn text<'a>(&'a self, document: &'a str) -> &'a str {
        self.text.as_deref().unwrap_or(document)
    }

    pub fn is_changed(&self) -> bool {
        self.text.is_some()
    }

    pub fn caret(&self) -> usize {
        self.caret
    }

    pub fn move_caret(&mut self, document: &str, offset: usize) {
        self.caret = boundary(self.text(document), offset);
        self.joins = false;
    }

    /// `false` when `range` is not a place in the text.
    pub fn edit(&mut self, document: &str, range: Range<usize>, new: &str) -> bool {
        let Some(old) = self.text(document).get(range.clone()) else {
            return false;
        };
        if old == new {
            self.move_caret(document, range.end);
            return true;
        }
        let old = old.to_string();
        self.steps.truncate(self.applied);
        let joined = self.joins
            && self
                .steps
                .last_mut()
                .is_some_and(|l| l.join(&range, &old, new));
        if !joined {
            self.steps.push(Typed {
                at: range.start,
                old,
                new: new.to_string(),
            });
        }
        self.applied = self.steps.len();
        self.replace(document, range, new);
        self.joins = true;
        true
    }

    pub fn can_undo(&self) -> bool {
        self.applied > 0
    }

    pub fn can_redo(&self) -> bool {
        self.applied < self.steps.len()
    }

    /// `false` when nothing typed is left to take back.
    pub fn undo(&mut self, document: &str) -> bool {
        let Some(last) = self.applied.checked_sub(1) else {
            return false;
        };
        let step = &mut self.steps[last];
        let range = step.at..step.at + step.new.len();
        let old = std::mem::take(&mut step.old);
        self.replace(document, range, &old);
        self.steps[last].old = old;
        self.applied = last;
        self.joins = false;
        true
    }

    /// `false` when there is nothing typed to make again.
    pub fn redo(&mut self, document: &str) -> bool {
        let Some(step) = self.steps.get_mut(self.applied) else {
            return false;
        };
        let range = step.at..step.at + step.old.len();
        let new = std::mem::take(&mut step.new);
        self.replace(document, range, &new);
        self.steps[self.applied].new = new;
        self.applied += 1;
        self.joins = false;
        true
    }

    fn replace(&mut self, document: &str, range: Range<usize>, new: &str) {
        let text = self.text.get_or_insert_with(|| document.to_string());
        text.replace_range(range.clone(), new);
        if text == document {
            self.text = None;
        }
        // A line starts after each line break: the replaced ones go.
        let first = self.lines.partition_point(|&start| start <= range.start);
        let last = self.lines.partition_point(|&start| start <= range.end);
        let growth = new.len() as isize - range.len() as isize;
        for start in &mut self.lines[last..] {
            *start = start.wrapping_add_signed(growth);
        }
        let breaks = new.match_indices('\n');
        self.lines
            .splice(first..last, breaks.map(|(i, _)| range.start + i + 1));
        for (at, _) in &mut self.errors {
            if *at >= range.end {
                *at = at.wrapping_add_signed(growth);
            } else if *at > range.start {
                *at = range.start;
            }
        }
        self.caret = range.start + new.len();
        debug_assert_eq!(self.lines, line_starts(self.text(document)));
        self.reopen(document, first..last, new.matches('\n').count());
    }

    /// Finds again what the lines begin inside of, after `replaced` became
    /// `added` new ones and the line before them changed.
    fn reopen(&mut self, document: &str, replaced: Range<usize>, added: usize) {
        let text = self.text.as_deref().unwrap_or(document);
        let kept = self.open.get_mut();
        if replaced.start < kept.len() {
            let end = replaced.end.min(kept.len());
            let new = std::iter::repeat_n(Open::default(), added);
            kept.splice(replaced.start..end, new);
        }
        let start = colors::at_start(text, self.format);
        // A line further down can begin or end the **Front matter**.
        let from = match std::mem::replace(&mut kept[0], start) == start {
            true => replaced.start - 1,
            false => 0,
        };
        for line in from..kept.len().saturating_sub(1) {
            let next = next_open(text, &self.lines, line, kept[line], self.format);
            let same = std::mem::replace(&mut kept[line + 1], next) == next;
            if same && line + 1 >= replaced.start + added {
                break;
            }
        }
        debug_assert!({
            let fresh = Self::new(text, self.format);
            fresh.open_at(text, kept.len() - 1);
            fresh.open.into_inner() == *kept
        });
    }

    /// What `line` begins inside of.
    fn open_at(&self, text: &str, line: usize) -> Open {
        let mut kept = self.open.borrow_mut();
        while kept.len() <= line {
            let last = kept.len() - 1;
            let next = next_open(text, &self.lines, last, kept[last], self.format);
            kept.push(next);
        }
        kept[line]
    }

    /// The **Syntax colors** of `line`, whose place is `place`.
    pub fn colors(&self, document: &str, line: usize, place: Range<usize>) -> Vec<Colored> {
        let text = self.text(document);
        let open = self.open_at(text, line);
        colors::of_line(&text[place], open, line == 0, self.format)
    }

    pub fn total_lines(&self) -> usize {
        self.lines.len()
    }

    /// The line `offset` is on.
    pub fn line_at(&self, offset: usize) -> usize {
        self.lines.partition_point(|&start| start <= offset) - 1
    }

    /// Where `line` is, without its line break. `None` after the last one.
    pub fn line(&self, document: &str, line: usize) -> Option<Range<usize>> {
        let text = self.text(document);
        let start = *self.lines.get(line)?;
        let end = self.lines.get(line + 1).copied().unwrap_or(text.len());
        Some(start..start + content(&text[start..end]).len())
    }
}

impl Typed {
    /// Makes one step of letters typed in a row, up to the start of the next
    /// word, and of characters deleted in a row. `false` when this edit is a
    /// step of its own.
    fn join(&mut self, range: &Range<usize>, old: &str, new: &str) -> bool {
        let one = |s: &str| s.chars().nth(1).is_none() && s != "\n" && s != "\r\n";
        if old.is_empty() && one(new) && range.start == self.at + self.new.len() {
            let ends_word = self.new.ends_with(char::is_whitespace);
            if self.new.is_empty() || ends_word && !new.starts_with(char::is_whitespace) {
                return false;
            }
            self.new.push_str(new);
            return true;
        }
        if new.is_empty() && self.new.is_empty() && one(old) {
            if range.end == self.at {
                self.old.insert_str(0, old);
                self.at = range.start;
                return true;
            }
            if range.start == self.at {
                self.old.push_str(old);
                return true;
            }
        }
        false
    }
}

/// What the line after `line` begins inside of; there has to be one.
fn next_open(text: &str, lines: &[usize], line: usize, open: Open, format: SourceFormat) -> Open {
    let line_text = content(&text[lines[line]..lines[line + 1]]);
    colors::after(line_text, open, line == 0, format)
}

/// `line` without its line break.
fn content(line: &str) -> &str {
    let content = line.strip_suffix('\n');
    content.map_or(line, |line| line.strip_suffix('\r').unwrap_or(line))
}

fn line_starts(text: &str) -> Vec<usize> {
    let breaks = text.bytes().enumerate().filter(|(_, b)| *b == b'\n');
    std::iter::once(0)
        .chain(breaks.map(|(i, _)| i + 1))
        .collect()
}

/// `offset`, or the closest place before it where a character starts.
fn boundary(text: &str, offset: usize) -> usize {
    let mut offset = offset.min(text.len());
    while !text.is_char_boundary(offset) {
        offset -= 1;
    }
    offset
}
