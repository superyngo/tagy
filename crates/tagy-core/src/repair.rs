//! **Repair**: the errors of a text that is not well-formed, and the changes
//! that would make it so. Nothing is changed before the user accepts.

use crate::snapshot::{RepairPane, RepairRow, TextError};
use crate::syntax::xml::{self, Fault};
use std::ops::Range;

/// The errors of a text, first to last.
#[derive(Debug)]
pub(crate) struct Errors {
    /// Each with its byte offset.
    pub list: Vec<(usize, TextError)>,
    /// `None` when an error has no sure fix.
    pub repair: Option<Repair>,
}

/// A proposal: the text with every fix made, checked by the strict parser.
#[derive(Debug)]
pub(crate) struct Repair {
    pub text: String,
    /// The text it is for, which the rows show too.
    old: String,
    faults: Vec<Fault>,
    /// Where each fix ends in `text`.
    ends: Vec<usize>,
    /// The errors by the number of their fault.
    errors: Vec<TextError>,
    hunks: Vec<Hunk>,
    total_rows: usize,
}

/// Changes close to each other, shown as one: their errors, then the lines
/// before, then the lines after.
#[derive(Debug)]
struct Hunk {
    faults: Range<usize>,
    old: Range<usize>,
    new: Range<usize>,
    /// The numbers of the first line, before and after.
    old_line: usize,
    new_line: usize,
    /// Which row its first error is.
    row: usize,
}

/// How much of a long line is shown around a change, in bytes.
const AROUND: usize = 40;
/// Changes on one long line get a hunk of their own from here on.
const LONG: usize = 120;

/// Finds the errors of `text`, which does not parse.
pub(crate) fn find(text: &str) -> Errors {
    let (faults, last) = xml::faults(text);
    let mut places: Vec<usize> = faults.iter().map(|fault| fault.error.pos).collect();
    places.extend(last.as_ref().map(|error| error.pos));
    let places = lines_and_columns(text, &places);
    let messages = (faults.iter().map(|fault| &fault.error)).chain(&last);
    let errors: Vec<TextError> = (messages.zip(places))
        .map(|(error, (line, column))| TextError {
            line,
            column,
            message: error.message.clone(),
        })
        .collect();
    let offsets = (faults.iter().map(|fault| fault.error.pos)).chain(last.iter().map(|e| e.pos));
    let mut list: Vec<_> = offsets.zip(errors.iter().cloned()).collect();
    list.sort_by_key(|(offset, _)| *offset);
    let repair = match last {
        None => Repair::new(text, faults, errors),
        Some(_) => None,
    };
    Errors { list, repair }
}

impl Repair {
    fn new(old: &str, faults: Vec<Fault>, errors: Vec<TextError>) -> Option<Self> {
        let mut text = String::with_capacity(old.len() + 16 * faults.len());
        let mut done = 0;
        let mut ends = Vec::with_capacity(faults.len());
        for Fault { fix, .. } in &faults {
            text.push_str(old.get(done..fix.0.start)?);
            text.push_str(&fix.1);
            ends.push(text.len());
            done = fix.0.end;
        }
        text.push_str(&old[done..]);
        if faults.is_empty() || xml::parse(&text).error.is_some() {
            return None;
        }
        let hunks = hunks(old, &text, &faults, &ends);
        let mut repair = Self {
            text,
            old: old.to_string(),
            faults,
            ends,
            errors,
            hunks,
            total_rows: 0,
        };
        let mut row = 0;
        for index in 0..repair.hunks.len() {
            repair.hunks[index].row = row;
            row += repair.rows_of(&repair.hunks[index]).count();
        }
        repair.total_rows = row;
        Some(repair)
    }

    /// Where `offset` in the old text is in the new one.
    pub fn moved(&self, offset: usize) -> usize {
        let before = self
            .faults
            .partition_point(|fault| fault.fix.0.end <= offset);
        let growth: isize = (self.faults[..before].iter())
            .map(|Fault { fix, .. }| fix.1.len() as isize - fix.0.len() as isize)
            .sum();
        // Inside something that goes.
        let next = self.faults.get(before);
        let offset = next.map_or(offset, |fault| offset.min(fault.fix.0.start));
        offset.saturating_add_signed(growth)
    }

    pub fn pane(&self, range: Range<usize>, loading: bool) -> RepairPane {
        let first = self.hunks.partition_point(|hunk| hunk.row <= range.start);
        let first = first.saturating_sub(1);
        let before = self.hunks.get(first).map_or(0, |hunk| hunk.row);
        RepairPane {
            rows: (self.hunks[first..].iter())
                .flat_map(|hunk| self.rows_of(hunk))
                .skip(range.start - before.min(range.start))
                .take(range.len())
                .collect(),
            total_rows: self.total_rows,
            errors: self.errors.len(),
            loading,
        }
    }

    fn rows_of<'a>(&'a self, hunk: &'a Hunk) -> impl Iterator<Item = RepairRow> + 'a {
        let errors = self.errors[hunk.faults.clone()].iter();
        let lines = |text: &'a str, part: &Range<usize>, places: Vec<Range<usize>>| {
            let mut start = part.start;
            let part = part.clone();
            text[part.clone()].split('\n').map(move |line| {
                let here = start..start + line.len();
                start = here.end + 1;
                let line = line.strip_suffix('\r').unwrap_or(line);
                let cut = |at, is_edge: bool| if at && !is_edge { "…" } else { "" };
                let before = cut(here.start == part.start, is_line_start(text, part.start));
                let after = cut(here.end == part.end, is_line_end(text, part.end));
                let changed = (places.iter())
                    .map(|place| {
                        let place = place.start.max(here.start)..place.end.min(here.end);
                        let shift = |at: usize| (at + before.len()).saturating_sub(here.start);
                        shift(place.start)..shift(place.end)
                    })
                    .filter(|place| !place.is_empty())
                    .collect();
                (format!("{before}{line}{after}"), changed)
            })
        };
        let of_old = (hunk.faults.clone()).map(|i| self.faults[i].fix.0.clone());
        let of_new =
            (hunk.faults.clone()).map(|i| self.ends[i] - self.faults[i].fix.1.len()..self.ends[i]);
        let old = lines(&self.old, &hunk.old, of_old.collect());
        let new = lines(&self.text, &hunk.new, of_new.collect());
        let row = |old: bool, line: usize, (text, changed)| match old {
            true => RepairRow::Old {
                line,
                text,
                changed,
            },
            false => RepairRow::New {
                line,
                text,
                changed,
            },
        };
        errors
            .map(|error| RepairRow::Error(error.clone()))
            .chain(
                (hunk.old_line..)
                    .zip(old)
                    .map(move |(n, l)| row(true, n, l)),
            )
            .chain(
                (hunk.new_line..)
                    .zip(new)
                    .map(move |(n, l)| row(false, n, l)),
            )
    }
}

fn hunks(old: &str, new: &str, faults: &[Fault], ends: &[usize]) -> Vec<Hunk> {
    let mut hunks: Vec<Hunk> = Vec::new();
    for (
        index,
        Fault {
            fix: (range, text), ..
        },
    ) in faults.iter().enumerate()
    {
        let window = window(old, range);
        if let Some(last) = hunks.last_mut().filter(|last| window.start < last.old.end) {
            if last.old.len() < LONG {
                last.old.end = window.end.max(last.old.end);
                last.new.end = ends[index] + (last.old.end - range.end);
                last.faults.end = index + 1;
                continue;
            }
            // Long enough: it ends where this change starts.
            let (before, _) = &faults[index - 1].fix;
            last.old.end = last.old.end.min(range.start);
            last.new.end = ends[index - 1] + (last.old.end - before.end);
        }
        let start = window
            .start
            .max(hunks.last().map_or(0, |last| last.old.end));
        hunks.push(Hunk {
            faults: index..index + 1,
            old: start..window.end,
            new: ends[index] - text.len() - (range.start - start)
                ..ends[index] + (window.end - range.end),
            old_line: 0,
            new_line: 0,
            row: 0,
        });
    }
    let line_numbers = |text: &str, starts: Vec<usize>| {
        let lines = lines_and_columns(text, &starts).into_iter();
        lines.map(|(line, _)| line).collect::<Vec<_>>()
    };
    let old_lines = line_numbers(old, hunks.iter().map(|hunk| hunk.old.start).collect());
    let new_lines = line_numbers(new, hunks.iter().map(|hunk| hunk.new.start).collect());
    for ((hunk, old_line), new_line) in hunks.iter_mut().zip(old_lines).zip(new_lines) {
        (hunk.old_line, hunk.new_line) = (old_line, new_line);
    }
    hunks
}

/// The lines `range` is on, without the last line break. Of a long line only
/// what is around it.
fn window(text: &str, range: &Range<usize>) -> Range<usize> {
    let mut start = range.start.saturating_sub(AROUND);
    while !text.is_char_boundary(start) {
        start += 1;
    }
    let mut end = (range.end + AROUND).min(text.len());
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    let start = text[start..range.start]
        .rfind('\n')
        .map_or(start, |i| start + i + 1);
    let end = text[range.end..end]
        .find('\n')
        .map_or(end, |i| range.end + i);
    start..end
}

fn is_line_start(text: &str, offset: usize) -> bool {
    offset == 0 || text[..offset].ends_with('\n')
}

fn is_line_end(text: &str, offset: usize) -> bool {
    offset == text.len() || text[offset..].starts_with('\n')
}

/// Line and column, from 1, of each offset. A column is a character.
fn lines_and_columns(text: &str, offsets: &[usize]) -> Vec<(usize, usize)> {
    let mut order: Vec<usize> = (0..offsets.len()).collect();
    order.sort_by_key(|&index| offsets[index]);
    let mut places = vec![(0, 0); offsets.len()];
    let (mut line, mut column, mut done) = (1, 1, 0);
    for index in order {
        let passed = &text[done..offsets[index]];
        if let Some(last) = passed.rfind('\n') {
            line += passed.matches('\n').count();
            column = 1 + passed[last + 1..].chars().count();
        } else {
            column += passed.chars().count();
        }
        done = offsets[index];
        places[index] = (line, column);
    }
    places
}
