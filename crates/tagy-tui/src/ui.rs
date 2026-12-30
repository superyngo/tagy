//! Layout and drawing.

use std::ops::Range;

use ratatui::crossterm::event::{KeyCode, KeyModifiers};
use ratatui::layout::{Rect, Size};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;
use ratatui::Frame;
use tagy_core::{ColorKind, Detail, DetailBody, Fold, InsertPosition, RawLine, RawPane};
use tagy_core::{RepairPane, RepairRow, Severity, ViewRow, ViewRowKind};
use unicode_width::{UnicodeWidthChar, UnicodeWidthStr};

use crate::app::{App, Drag, Focus, Hit, Question, Then};
use crate::field::{Field, Target};
use crate::raw::{cell_at, cells, cells_from, column_of};
use crate::text::Texts;

/// From this width on, the tree and the Detail panel show side by side.
pub const TWO_REGIONS: u16 = 60;
const MIN_WIDTH: u16 = 20;
const MIN_HEIGHT: u16 = 6;
/// From this many rows on, the **Problems list** shows below the others;
/// with less it takes their place.
const TWO_ABOVE: u16 = 9;

/// Colors are the terminal's own, so light and dark themes both work.
pub struct Palette {
    pub color: bool,
}

impl Palette {
    fn accent(&self) -> Style {
        if self.color {
            Style::new().fg(Color::Cyan)
        } else {
            Style::new()
        }
    }

    /// The row or title with the focus.
    fn strong(&self) -> Style {
        self.accent().add_modifier(Modifier::REVERSED)
    }

    /// The selected row while the focus is elsewhere.
    fn weak(&self) -> Style {
        self.accent()
            .add_modifier(Modifier::BOLD | Modifier::UNDERLINED)
    }

    /// Letters the search found: in a row of its own style, the selected one,
    /// they are the other way round.
    fn found(&self, row: Option<Style>) -> Style {
        let marked = Modifier::BOLD | Modifier::UNDERLINED;
        let reversed = row.is_some_and(|row| !row.add_modifier.contains(Modifier::REVERSED));
        let style = self.accent().add_modifier(marked);
        if reversed {
            style.add_modifier(Modifier::REVERSED)
        } else {
            style
        }
    }

    /// A line of a **Repair**; its `-` or `+` says the same without color.
    fn change(&self, new: bool) -> Style {
        match (self.color, new) {
            (false, _) => Style::new(),
            (true, false) => Style::new().fg(Color::Red),
            (true, true) => Style::new().fg(Color::Green),
        }
    }

    /// The sign of a **Problem** says the same without color.
    fn severity(&self, severity: Severity) -> (char, Style) {
        let (sign, color) = match severity {
            Severity::Info => ('●', Color::Blue),
            Severity::Warning => ('▲', Color::Yellow),
            Severity::Error => ('✖', Color::Red),
        };
        match self.color {
            true => (sign, Style::new().fg(color)),
            false => (sign, Style::new()),
        }
    }

    fn dim(&self) -> Style {
        Style::new().add_modifier(Modifier::DIM)
    }

    /// A **Syntax color**.
    fn syntax(&self, kind: ColorKind) -> Style {
        match kind {
            _ if !self.color => Style::new(),
            ColorKind::Tag => Style::new().fg(Color::Blue),
            ColorKind::Name => Style::new(),
            ColorKind::Value => Style::new().fg(Color::Green),
            ColorKind::Mark | ColorKind::Declaration => self.dim(),
            ColorKind::Comment => self.dim().add_modifier(Modifier::ITALIC),
            ColorKind::Heading => Style::new().fg(Color::Blue).add_modifier(Modifier::BOLD),
        }
    }
}

/// Where each part goes. A region is a title row, then `page` content rows.
pub struct Areas {
    title: Rect,
    breadcrumb: Rect,
    pub tree: Option<Rect>,
    pub detail: Option<Rect>,
    problems: Option<Rect>,
    hints: Rect,
    /// Rows of content in the tree and the Detail panel.
    pub page: usize,
    /// The same without the **Problems list**.
    pub full: usize,
}

/// Columns before the text in the Raw pane: a blank, and the mark.
pub const MARGIN: u16 = 2;

impl Areas {
    /// Columns of text in the Raw pane.
    pub fn raw_width(&self) -> usize {
        usize::from(self.tree.map_or(0, |tree| tree.width - MARGIN))
    }

    /// Entries of the **Problems list** that show at once.
    pub fn problems_page(&self) -> usize {
        self.problems.map_or(0, |list| usize::from(list.height) - 1)
    }
}

/// Columns of the Detail panel beside the tree, in a window of `width` columns
/// (at least [`TWO_REGIONS`]). The tree keeps 30.
pub fn detail_width(width: u16, wanted: Option<u16>) -> u16 {
    match wanted {
        Some(wanted) => wanted.clamp(20, width - 31),
        None => (width / 3).clamp(24, 48),
    }
}

/// `None` when the window is too small. `wanted` is the width asked for the
/// Detail panel. `problems` is how many entries the
/// **Problems list** has, 0 when it is closed.
pub fn areas(
    size: Size,
    focus: Focus,
    show_detail: bool,
    wanted: Option<u16>,
    problems: usize,
) -> Option<Areas> {
    let Size { width, height } = size;
    if width < MIN_WIDTH || height < MIN_HEIGHT {
        return None;
    }
    let row = |y| Rect::new(0, y, width, 1);
    let rows = height - 3;
    let list = match focus {
        _ if problems == 0 => 0,
        // As many entries as there are, in at most a third of the rows.
        _ if rows >= TWO_ABOVE => (problems.min(usize::from(rows / 3) - 1) + 1) as u16,
        Focus::Problems => rows,
        _ => 0,
    };
    // All of them when the list has taken their place: nothing shows then.
    let above = if list == rows { rows } else { rows - list };
    let region = |x, width| Some(Rect::new(x, 2, width, above));
    let (tree, detail) = if list == rows {
        (None, None)
    } else if width < TWO_REGIONS {
        match focus {
            Focus::Detail => (None, region(0, width)),
            _ => (region(0, width), None),
        }
    } else if show_detail {
        let detail = detail_width(width, wanted);
        // One column between them for the divider.
        (
            region(0, width - detail - 1),
            region(width - detail, detail),
        )
    } else {
        (region(0, width), None)
    };
    Some(Areas {
        title: row(0),
        breadcrumb: row(1),
        tree,
        detail,
        problems: (list > 0).then(|| Rect::new(0, height - 1 - list, width, list)),
        hints: row(height - 1),
        page: usize::from(above - 1),
        full: usize::from(rows - 1),
    })
}

/// What is where, for the mouse.
type Hits = Vec<(Rect, Hit)>;

pub fn draw(frame: &mut Frame, app: &mut App) {
    app.resize(frame.area().as_size());
    let mut hits = Hits::new();
    render(frame, app, &mut hits);
    app.hits = hits;
}

fn render(frame: &mut Frame, app: &App, hits: &mut Hits) {
    let Some(areas) = &app.areas else {
        let text = match app.question {
            Some(question) => ask(question, "", usize::from(frame.area().width), app.texts),
            None => app.texts.too_small.to_string(),
        };
        frame.render_widget(text, frame.area());
        return;
    };

    let version = concat!("tagy ", env!("CARGO_PKG_VERSION"));
    if let Some(pane) = app.repair() {
        draw_repair(frame, app, pane, areas, version, hits);
        return;
    }
    let mut name = app.file.name.clone();
    // The number of Problems comes before the version.
    let worst = app.found().worst.map(|worst| app.palette.severity(worst));
    let count = match worst {
        None => String::new(),
        Some((sign, _)) => format!("{sign} {}", app.found().total),
    };
    let right = match count.as_str() {
        "" => version.to_string(),
        _ if areas.title.width < MIN_WIDTH * 2 => count.clone(),
        _ => format!("{count}   {version}"),
    };
    if app.unsaved() {
        // The name is cut before its mark is.
        let room = usize::from(areas.title.width).saturating_sub(right.width() + 5);
        name = format!("{} *", fit(&name, room));
    }
    frame.render_widget(ends(&name, &right, areas.title.width), areas.title);
    if let Some((_, style)) = worst {
        let x = areas.title.width - 1 - right.width() as u16;
        let place = Rect::new(x, 0, count.width() as u16, 1);
        frame.buffer_mut().set_style(place, style);
        hits.push((place, Hit::Count));
    }
    if let Some(selection) = app.selection() {
        let mut labels: Vec<&str> = selection
            .breadcrumb
            .iter()
            .map(|crumb| crumb.label.as_str())
            .collect();
        if let (Some(last), Some(leaf)) = (labels.last_mut(), leaf_name(app)) {
            *last = leaf;
        }
        let width = usize::from(areas.breadcrumb.width) - 2;
        let (text, places) = breadcrumb(&labels, width);
        frame.render_widget(format!(" {text}"), areas.breadcrumb);
        // Covered by the list of keys, which is modal.
        if app.keys_top.is_none() {
            for (label, columns) in places {
                let place = Rect {
                    x: 1 + columns.start as u16,
                    width: columns.len() as u16,
                    ..areas.breadcrumb
                };
                hits.push((place, Hit::Crumb(selection.breadcrumb[label].id)));
            }
        }
    }
    if let Some(top) = app.keys_top {
        draw_keys(frame, app, top, hits);
        return;
    }
    if let Some(area) = areas.tree {
        match app.raw_pane() {
            Some(pane) => draw_raw(frame, app, pane, area, hits),
            None => draw_tree(frame, app, area, hits),
        }
    }
    if let Some(area) = areas.detail {
        hits.push((area, Hit::Detail));
        match &app.field {
            Some(field) if field.target != Target::Search => {
                draw_field(frame, app, field, area, hits)
            }
            _ => draw_detail(frame, app, area, hits),
        }
        if area.x > 0 {
            let divider = Rect::new(area.x - 1, area.y, 1, area.height);
            let bar = match app.drag {
                Some(Drag::Divider { .. }) => Line::styled("┃", app.palette.accent()),
                _ => Line::styled("│", app.palette.dim()),
            };
            let bars = vec![bar; usize::from(area.height)];
            frame.render_widget(Paragraph::new(bars), divider);
            hits.push((divider, Hit::Divider));
        }
    }

    if let Some(area) = areas.problems {
        draw_problems(frame, app, area, hits);
    }

    let browsing = app.field.is_none() && app.question.is_none() && app.notice.is_none();
    let position = if browsing && app.focus == Focus::Detail && app.detail_end() > 0 {
        format!(
            "{}-{}/{}",
            app.detail_top + 1,
            app.detail_top + areas.page,
            app.detail.lines.len()
        )
    } else {
        String::new()
    };
    let room = usize::from(areas.hints.width).saturating_sub(position.width() + 3);
    let (text, keys) = bottom(app, room, |app, width| (hints(app, width), 0));
    frame.render_widget(ends(&text, &position, areas.hints.width), areas.hints);
    key_hits(&text, keys, room, areas.hints, hits);
}

/// A question comes before a notice, and that before the keys. Also tells from
/// which byte on the text names keys; `hints` does that for its own.
fn bottom(
    app: &App,
    width: usize,
    hints: impl Fn(&App, usize) -> (String, usize),
) -> (String, usize) {
    match (app.question, &app.notice) {
        (Some(question), _) => {
            let text = ask(question, &app.file.name, width, app.texts);
            let keys = match question {
                Question::Quit => app.texts.quit_keys,
                Question::Overwrite { .. } => app.texts.overwrite_keys,
                Question::Apply => app.texts.apply_keys,
            };
            // The short form is all keys.
            let from = text.find(keys).unwrap_or(0);
            (text, from)
        }
        (None, Some(notice)) => (notice.clone(), notice.len()),
        (None, None) => hints(app, width),
    }
}

/// The key a label of the bottom row starts with, when it names one.
fn key_of(label: &str) -> Option<(KeyCode, KeyModifiers)> {
    let mut words = label.split(' ');
    let first = words.next()?;
    let one = |text: &str| {
        let mut chars = text.chars();
        let c = chars.next()?;
        (chars.next().is_none() && c.is_ascii_graphic()).then_some(c)
    };
    let plain = |code| Some((code, KeyModifiers::NONE));
    if let Some(c) = first.strip_prefix("ctrl+").and_then(one) {
        return Some((KeyCode::Char(c), KeyModifiers::CONTROL));
    }
    if let Some(c) = first.strip_prefix("alt+").and_then(one) {
        return Some((KeyCode::Char(c), KeyModifiers::ALT));
    }
    match first {
        "enter" => plain(KeyCode::Enter),
        "esc" => plain(KeyCode::Esc),
        "tab" => plain(KeyCode::Tab),
        "space" => plain(KeyCode::Char(' ')),
        "⌫" => plain(KeyCode::Backspace),
        "f1" => plain(KeyCode::F(1)),
        // Two keys.
        "n" if words.next() == Some("N") => None,
        _ => plain(KeyCode::Char(one(first)?)),
    }
}

#[cfg(test)]
pub fn tests_key_of(label: &str) -> Option<(KeyCode, KeyModifiers)> {
    key_of(label)
}

/// The labels of `text`, which [`ends`] has drawn in `area` with `room`
/// columns for it; two blanks are between them.
fn key_hits(text: &str, from: usize, room: usize, area: Rect, hits: &mut Hits) {
    // A cut label ends in `…`.
    let shown = text.width().min(room);
    let mut column = text[..from].width();
    for label in text[from..].split("  ") {
        let width = label.width().min(shown.saturating_sub(column));
        if let Some((code, modifiers)) = key_of(label).filter(|_| width > 0) {
            let place = Rect {
                x: area.x + 1 + column as u16,
                width: width as u16,
                ..area
            };
            hits.push((place, Hit::Key(code, modifiers)));
        }
        column += label.width() + 2;
    }
}

/// Each error, then the lines it is on, before and after its change.
fn draw_repair(
    frame: &mut Frame,
    app: &App,
    pane: &RepairPane,
    areas: &Areas,
    version: &str,
    hits: &mut Hits,
) {
    let reason = app.texts.not_well_formed;
    let width = areas.title.width;
    let room = usize::from(width).saturating_sub(version.width() + 3 + reason.width());
    let name = format!("{}{reason}", fit(&app.file.name, room));
    frame.render_widget(ends(&name, version, width), areas.title);
    let title = match pane.errors {
        1 => format!(" {}", app.texts.one_error),
        errors => (app.texts.errors)(errors),
    };
    let title = filled(&title, usize::from(width));
    let mut lines = vec![Line::styled(title, app.palette.strong())];
    lines.extend(repair_lines(&pane.rows, usize::from(width), app));
    let region = Rect::new(0, 1, width, app.repair_page() as u16 + 1);
    frame.render_widget(Paragraph::new(lines), region);
    hits.push((region, Hit::Repair));

    let end = app.repair_top + pane.rows.len();
    let position = match pane.total_rows > pane.rows.len() {
        true => format!("{}-{end}/{}", app.repair_top + 1, pane.total_rows),
        false => String::new(),
    };
    let room = usize::from(width).saturating_sub(position.width() + 3);
    let (text, keys) = bottom(app, room, |app, width| (repair_hints(app, pane, width), 0));
    frame.render_widget(ends(&text, &position, width), areas.hints);
    key_hits(&text, keys, room, areas.hints, hits);
}

fn repair_lines(rows: &[RepairRow], width: usize, app: &App) -> Vec<Line<'static>> {
    let place = |row: &RepairRow| match row {
        RepairRow::Error(error) => format!("✖ {}:{}", error.line, error.column),
        RepairRow::Old { line, .. } => format!("  - {line}"),
        RepairRow::New { line, .. } => format!("  + {line}"),
    };
    let places = rows.iter().map(|row| place(row).width()).max().unwrap_or(0) + 3;
    let room = width.saturating_sub(places + 2);
    let mut lines = Vec::with_capacity(rows.len());
    // A line without a change of its own starts where the other one does.
    let is_error = |row: &RepairRow| matches!(row, RepairRow::Error(_));
    for change in rows.chunk_by(|a, b| is_error(a) || !is_error(b)) {
        let lefts: Vec<Option<usize>> = (change.iter())
            .map(|row| match row {
                RepairRow::Old { text, changed, .. } | RepairRow::New { text, changed, .. } => {
                    Some(first_shown(text, changed.first()?, room))
                }
                RepairRow::Error(_) => None,
            })
            .collect();
        let shared = lefts.iter().flatten().max().copied().unwrap_or(0);
        for (row, left) in change.iter().zip(lefts) {
            let start = format!(" {}", filled(&place(row), places));
            let mut spans = vec![Span::raw(start)];
            let (text, changed, new) = match row {
                RepairRow::Error(error) => {
                    spans.push(Span::styled(
                        fit(&error.reason.text(app.texts.language), room),
                        Modifier::BOLD,
                    ));
                    lines.push(Line::from(spans));
                    continue;
                }
                RepairRow::Old { text, changed, .. } => (text, changed, false),
                RepairRow::New { text, changed, .. } => (text, changed, true),
            };
            let left = left.unwrap_or(shared);
            spans.extend(changed_text(text, changed, left, room));
            lines.push(Line::from(spans).style(app.palette.change(new)));
        }
    }
    lines
}

/// The first column to show, so that the start of a change is in the window.
fn first_shown(text: &str, change: &Range<usize>, width: usize) -> usize {
    let start = column_of(text, change.start);
    match column_of(text, change.end) < width {
        true => 0,
        false => start.saturating_sub(width / 3),
    }
}

/// `text` from column `left` on, cut with `…`, its changes the other way round.
fn changed_text(
    text: &str,
    changed: &[Range<usize>],
    left: usize,
    width: usize,
) -> Vec<Span<'static>> {
    let total = column_of(text, text.len());
    // Nothing left to see there: a shorter line than the other one.
    let left = if total <= left { 0 } else { left };
    // One column for the mark of what is cut.
    let mut used = usize::from(left > 0);
    let from = left + used;
    let mut spans = vec![Span::raw(if left > 0 { "…" } else { "" })];
    for (at, column, shown) in cells(text) {
        if column < from {
            continue;
        }
        let rest = usize::from(column + shown.width() < total);
        if used + shown.width() + rest > width {
            spans.push(Span::raw("…"));
            break;
        }
        used += shown.width();
        let is_changed = changed.iter().any(|place| place.contains(&at));
        let style = match is_changed {
            true => Style::new().add_modifier(Modifier::REVERSED),
            false => Style::new(),
        };
        spans.push(Span::styled(shown.to_string(), style));
    }
    spans
}

/// Says what accepting does. Both answers stay readable longest.
fn repair_hints(app: &App, pane: &RepairPane, width: usize) -> String {
    let t = app.texts;
    let accept = match app.then {
        Some(Then::Save { .. }) => t.accept_save,
        Some(Then::ShowTree) => t.accept_apply,
        None => t.accept_load,
    };
    let scrolls = pane.total_rows > pane.rows.len();
    let hints = |accept, decline| {
        let mut hints = vec![(0, accept), (0, decline)];
        if scrolls {
            hints.push((2, t.scroll));
        }
        hints.push((1, t.quit));
        hints
    };
    let long = fitting(hints(accept, t.decline_edit), width);
    match long.width() <= width && long.contains(t.quit) {
        true => long,
        false => fitting(hints(t.accept, t.decline), width),
    }
}

/// The list of all keys, or of those in the Raw pane, wrapped to `width`
/// columns.
pub fn key_lines(raw: bool, width: u16, texts: &'static Texts) -> Vec<Line<'static>> {
    let width = usize::from(width).saturating_sub(2);
    let keys: &[(&str, &str)] = if raw {
        &texts.raw_pane_keys
    } else {
        &texts.tree_keys
    };
    let names = keys.iter().map(|(key, _)| key.width()).max().unwrap_or(0) + 2;
    let mut lines = Vec::new();
    for &(key, meaning) in keys {
        if width < usize::from(TWO_REGIONS) {
            lines.push(Line::styled(key, Modifier::BOLD));
            let rows = wrap(meaning, width.saturating_sub(2));
            lines.extend(rows.into_iter().map(|row| Line::from(format!("  {row}"))));
        } else {
            let mut key = filled(key, names);
            for row in wrap(meaning, width - names) {
                lines.push(Line::from(vec![
                    Span::styled(key, Modifier::BOLD),
                    Span::raw(row),
                ]));
                key = " ".repeat(names);
            }
        }
    }
    lines
}

fn draw_keys(frame: &mut Frame, app: &App, top: usize, hits: &mut Hits) {
    let Some(areas) = &app.areas else {
        return;
    };
    let width = areas.title.width;
    let lines = key_lines(app.raw_pane().is_some(), width, app.texts);
    // The window may have grown since the last key.
    let top = top.min(lines.len().saturating_sub(areas.full));
    let end = lines.len().min(top + areas.full);
    let title = filled(&format!(" {}", app.texts.keys_title), usize::from(width));
    let mut shown = vec![Line::styled(title, app.palette.strong())];
    shown.extend(lines[top..end].iter().map(indented));
    let region = Rect::new(0, 2, width, areas.full as u16 + 1);
    frame.render_widget(Paragraph::new(shown), region);
    hits.push((region, Hit::KeysWindow));
    let close = app.texts.close;
    let (hints, position) = if lines.len() > areas.full {
        let position = format!("{}-{end}/{}", top + 1, lines.len());
        (format!("{close}  {}", app.texts.scroll), position)
    } else {
        (close.to_string(), String::new())
    };
    frame.render_widget(ends(&hints, &position, width), areas.hints);
    let room = usize::from(width).saturating_sub(position.width() + 3);
    key_hits(&hints, 0, room, areas.hints, hits);
}

/// The longest form that fits. The keys matter more than the sentence.
fn ask(question: Question, file: &str, width: usize, t: &Texts) -> String {
    let (reason, keys) = match question {
        Question::Quit => (t.quit_why, t.quit_keys),
        Question::Overwrite { .. } => (t.overwrite_why, t.overwrite_keys),
        Question::Apply => (t.apply_why, t.apply_keys),
    };
    let file = match question {
        Question::Apply => "",
        _ => file,
    };
    let long = format!("{file} {reason}  {keys}");
    if !file.is_empty() && long.width() <= width {
        return long;
    }
    let short = format!("{reason}  {keys}");
    match question {
        _ if short.width() <= width => short,
        Question::Quit if keys.width() > width => t.quit_short.into(),
        _ => keys.into(),
    }
}

/// Line `line` of the Detail panel is drawn on row `y`.
fn part_hits(app: &App, area: Rect, y: u16, line: usize, hits: &mut Hits) {
    let Some(id) = app.selection().map(|selection| selection.id) else {
        return;
    };
    let mut parts = app.detail.parts.iter();
    let Some(&(part, _)) = parts.find(|(_, lines)| lines.contains(&line)) else {
        return;
    };
    let row = Rect {
        y,
        height: 1,
        ..area
    };
    hits.push((row, Hit::Part(id, part, true)));
    // On an Element, the name of a line is left of its value.
    if app.is_element() && matches!(part, Part::Content | Part::Attribute(_)) {
        let width = (app.detail.names as u16 + 3).min(row.width);
        hits.push((Rect { width, ..row }, Hit::Part(id, part, false)));
    }
}

fn draw_detail(frame: &mut Frame, app: &App, area: Rect, hits: &mut Hits) {
    let end = app.detail.lines.len().min(app.detail_top + app.page());
    // One line to choose from needs no mark.
    let chosen = match app.focus {
        Focus::Detail if app.detail.parts.len() > 1 => Some(app.detail.parts[app.part].1.start),
        _ => None,
    };
    let mut lines = vec![region_title(app, Focus::Detail, area.width)];
    for (index, line) in app.detail.lines[..end]
        .iter()
        .enumerate()
        .skip(app.detail_top)
    {
        part_hits(app, area, area.y + lines.len() as u16, index, hits);
        lines.push(if Some(index) == chosen {
            let text = filled(&format!(" {line}"), usize::from(area.width));
            Line::styled(text, app.palette.strong())
        } else {
            indented(line)
        });
    }
    frame.render_widget(Paragraph::new(lines), area);
}

fn indented(line: &Line<'static>) -> Line<'static> {
    let mut line = line.clone();
    line.spans.insert(0, " ".into());
    line
}

/// The Detail panel with the field in place of the line it changes, and the
/// reason for a refusal under it.
fn draw_field(frame: &mut Frame, app: &App, field: &Field, area: Rect, hits: &mut Hits) {
    let page = app.page();
    let find = |wanted: &dyn Fn(Part) -> bool| {
        let parts = app.detail.parts.iter();
        parts.clone().find(|(part, _)| wanted(*part)).map(|p| &p.1)
    };
    let attribute = |name: &str| {
        let index = app.attributes().iter().position(|(n, _)| n == name);
        let part = index.map_or(Part::Add, Part::Attribute);
        find(&|p| p == part)
    };
    let t = app.texts;
    let (label, replaced) = match &field.target {
        Target::Tag => (t.tag, find(&|p| p == Part::Content)),
        Target::Name(name) => ("", attribute(name)),
        Target::Value(name) => (name.as_str(), attribute(name)),
        Target::NewName => ("", find(&|p| p == Part::Add)),
        Target::Insert(_) | Target::Search => ("", None),
        Target::Wrap => (t.tag, None),
        Target::Comment if app.selection().is_some_and(|s| s.id != field.id) => {
            ("", find(&|p| p == Part::Comment))
        }
        Target::Text | Target::Comment | Target::Declaration => ("", find(&|p| p == Part::Content)),
    };
    // An insert or a wrap is not about a line of the panel: it takes it all.
    let whole = matches!(field.target, Target::Insert(_) | Target::Wrap);
    let replaced = match replaced {
        _ if whole => 0..app.detail.lines.len(),
        Some(lines) => lines.clone(),
        None => 0..0,
    };

    let width = usize::from(area.width) - 2;
    let label_width = match label {
        "" => 0,
        _ => app.detail.names.max(label.width()).min(width / 2) + 2,
    };
    // The name of an Attribute is edited in its place: its value stays beside it.
    let value = match &field.target {
        Target::Name(name) => {
            let mut all = app.attributes().iter();
            Some(all.find(|(n, _)| n == name).map_or("", |(_, value)| value))
        }
        Target::NewName => Some(""),
        _ => None,
    };
    // The last column stays free for a cursor after a full row.
    let field_width = match value {
        Some(_) => width / 2,
        None => width - label_width,
    } as u16;
    let errors = match &field.error {
        Some(message) => wrap(&format!("! {message}"), width),
        None => Vec::new(),
    };
    let errors = &errors[..errors.len().min(page - 1)];
    let height = usize::from(field.rows(field_width)).min(page - errors.len());
    // Lines above scroll away when the field needs their room.
    let above = replaced.start.min(page - errors.len() - height);

    let title = match field.target {
        Target::Insert(InsertPosition::After) => Some(t.insert_after),
        Target::Insert(InsertPosition::Inside) => Some(t.insert_inside),
        Target::Insert(InsertPosition::Before) => Some(t.insert_before),
        Target::Wrap => Some(t.wrap),
        _ => None,
    };
    let title = match title {
        Some(title) => {
            let text = fit(&format!(" {title} {}", selected_name(app)), width + 2);
            Line::styled(filled(&text, width + 2), app.palette.strong())
        }
        None => region_title(app, Focus::Detail, area.width),
    };
    let mut lines = vec![title];
    let shown = &app.detail.lines;
    lines.extend(
        shown[replaced.start - above..replaced.start]
            .iter()
            .map(indented),
    );
    let row = lines.len() as u16;
    let beside = match value {
        Some(value) => {
            let before = usize::from(field_width) + 2;
            format!("{:before$}{}", "", fit(value, width - before))
        }
        None => fit(label, label_width.saturating_sub(2)),
    };
    lines.push(Line::styled(format!(" {beside}"), app.palette.dim()));
    lines.resize(lines.len() + height - 1, Line::default());
    let error_style = Style::new().add_modifier(Modifier::BOLD);
    lines.extend(
        errors
            .iter()
            .map(|e| Line::styled(format!(" {e}"), error_style)),
    );
    lines.extend(shown[replaced.end..].iter().map(indented));
    lines.truncate(page + 1);
    frame.render_widget(Paragraph::new(lines), area);
    let place = Rect::new(
        area.x + 1 + label_width as u16,
        area.y + row,
        field_width,
        height as u16,
    );
    // The other lines that show can be pressed: that saves this one first.
    let before = replaced.start - above..replaced.start;
    for (index, line) in before.enumerate() {
        part_hits(app, area, area.y + 1 + index as u16, line, hits);
    }
    let below = area.y + row + (height + errors.len()) as u16;
    for (y, line) in (below..area.bottom()).zip(replaced.end..shown.len()) {
        part_hits(app, area, y, line, hits);
    }
    hits.push((place, Hit::Field));
    let cursor = field.render(place, frame.buffer_mut());
    frame.set_cursor_position(cursor);
}

/// `<tag>` for an Element, else its Breadcrumb label; how many, for several.
fn selected_name(app: &App) -> String {
    if let Some(several) = app.several() {
        return (app.texts.selected)(several.count);
    }
    let crumbs = app.selection().map(|selection| &selection.breadcrumb);
    let label = crumbs.and_then(|c| c.last()).map_or("", |c| &c.label);
    if app.is_element() {
        format!("<{label}>")
    } else {
        leaf_name(app).unwrap_or(label).to_string()
    }
}

/// What the selected Node is called when it is no Element.
fn leaf_name(app: &App) -> Option<&'static str> {
    match app.selection()?.detail.body {
        DetailBody::Element { .. } => None,
        DetailBody::Text { .. } => Some(app.texts.text),
        DetailBody::Comment { .. } => Some(app.texts.comment),
        DetailBody::Declaration { .. } => Some(app.texts.declaration),
    }
}

fn draw_tree(frame: &mut Frame, app: &App, area: Rect, hits: &mut Hits) {
    hits.push((area, Hit::Tree));
    hits.push((Rect { height: 1, ..area }, Hit::TreeTitle));
    let row = app.selection().and_then(|selection| selection.row);
    let selected = match app.several() {
        Some(several) => several.rows.clone(),
        None => row.map_or(0..0, |row| row..row + 1),
    };
    let width = usize::from(area.width);
    let mut lines = vec![region_title(app, Focus::Tree, area.width)];
    for (number, row) in app.visible_rows() {
        let style = selected.contains(&number).then(|| match app.shown_focus() {
            Focus::Tree => app.palette.strong(),
            _ => app.palette.weak(),
        });
        let place = Rect {
            y: area.y + lines.len() as u16,
            height: 1,
            ..area
        };
        hits.push((place, Hit::Row(row.id)));
        if row.fold.is_some() {
            // The mark and a blank on each side.
            let mark = Rect {
                x: area.x + indent(row, width) as u16,
                width: 3,
                ..place
            };
            hits.push((mark, Hit::Mark(row.id)));
        }
        lines.push(tree_row(row, width, &app.palette, style));
    }
    frame.render_widget(Paragraph::new(lines), area);
    match &app.field {
        Some(field) if field.target == Target::Search => draw_search(frame, app, field, area, hits),
        _ => {}
    }
}

/// The **Problems list**, in the order of the document.
fn draw_problems(frame: &mut Frame, app: &App, area: Rect, hits: &mut Hits) {
    hits.push((area, Hit::Problems));
    let width = usize::from(area.width);
    let focused = app.shown_focus() == Focus::Problems;
    let place = format!("{}/{}", app.problem + 1, app.found().total);
    let title = ends(app.texts.problems_list, &place, area.width);
    let title_style = match focused {
        true => app.palette.strong(),
        false => app.palette.dim(),
    };
    let mut lines = vec![Line::styled(title, title_style)];
    let selected = app.selection().map(|selection| selection.id);
    for (index, problem) in app.problems.iter().enumerate() {
        let place = Rect {
            y: area.y + 1 + index as u16,
            height: 1,
            ..area
        };
        hits.push((place, Hit::Problem(app.problems_top + index)));
        let (sign, style) = app.palette.severity(problem.severity);
        let message = problem.message.text(app.texts.language);
        let message = fit(&message, width.saturating_sub(4));
        let chosen = app.problems_top + index == app.problem && selected == Some(problem.node);
        lines.push(if chosen {
            let text = filled(&format!(" {sign} {message}"), width);
            let style = match focused {
                true => app.palette.strong(),
                false => app.palette.weak(),
            };
            Line::styled(text, style)
        } else {
            Line::from(vec![
                Span::styled(format!(" {sign} "), style),
                Span::raw(message),
            ])
        });
    }
    frame.render_widget(Paragraph::new(lines), area);
}

/// The text, one line on a row, scrolled sideways as a whole.
fn draw_raw(frame: &mut Frame, app: &App, pane: &RawPane, area: Rect, hits: &mut Hits) {
    hits.push((area, Hit::Raw));
    let palette = &app.palette;
    // The wheel may have taken the caret's line out of view.
    let caret_line = app.caret_line();
    let before = caret_line
        .as_ref()
        .map_or("", |line| &line.text[..pane.caret - line.start]);
    let place = format!("{}:{}", pane.caret_line + 1, before.chars().count() + 1);
    let mut title = app.texts.raw_pane.to_string();
    if pane.changed {
        title = format!("{title}   {}", app.texts.changed);
    }
    let title = ends(&title, &place, area.width);
    let mut lines = vec![Line::styled(title, palette.strong())];
    let selected = app.raw.selected(pane.caret).unwrap_or(0..0);
    let width = usize::from(area.width - MARGIN);
    lines.extend(pane.lines.iter().map(|line| {
        let mark = match line {
            _ if line.error.is_some() => Span::styled(" ✖", Modifier::BOLD),
            _ if line.selected => Span::styled(" ▎", palette.accent()),
            _ => Span::raw("  "),
        };
        let mut spans = raw_line(
            line,
            app.raw.left,
            width,
            &selected,
            pane.whitespace_shown,
            palette,
        );
        spans.insert(0, mark);
        Line::from(spans)
    }));
    frame.render_widget(Paragraph::new(lines), area);
    if app.question.is_none() {
        let column = column_of(before, before.len()).checked_sub(app.raw.left);
        let row = pane.caret_line.checked_sub(app.raw.top);
        if let (Some(column), Some(row)) = (column, row) {
            if column < width && row < app.page() {
                frame.set_cursor_position((
                    area.x + MARGIN + column as u16,
                    area.y + 1 + row as u16,
                ));
            }
        }
    }
}

/// The columns from `left` on, at most `width`.
fn raw_line(
    line: &RawLine,
    left: usize,
    width: usize,
    selected: &Range<usize>,
    whitespace: bool,
    palette: &Palette,
) -> Vec<Span<'static>> {
    let text = &line.text;
    let (first, from) = cell_at(text, left);
    let content = text.trim_end_matches([' ', '\t']).len();
    let mut spans: Vec<Span> = Vec::new();
    let mut used = 0;
    let mut colors = line.colors.iter().peekable();
    for (at, column, shown) in cells_from(&text[first..], from) {
        let at = first + at;
        // A wide character or a tab can begin before the first column.
        let hidden = left.saturating_sub(column);
        let columns = shown.width() - hidden;
        if used + columns > width {
            break;
        }
        used += columns;
        let trailing = whitespace && at >= content;
        let shown = match shown {
            _ if trailing && hidden == 0 && text[at..].starts_with('\t') => {
                format!("→{}", &shown[1..])
            }
            _ if trailing && hidden == 0 => "·".to_string(),
            _ if hidden > 0 => " ".repeat(columns),
            _ => shown.to_string(),
        };
        while colors.next_if(|color| color.end <= at).is_some() {}
        let color = colors.peek().filter(|color| color.start <= at);
        let mut style = color.map_or(Style::new(), |color| palette.syntax(color.kind));
        if trailing {
            style = style.add_modifier(Modifier::DIM);
        }
        if selected.contains(&(line.start + at)) {
            style = Style::new().add_modifier(Modifier::REVERSED);
        }
        match spans.last_mut() {
            Some(last) if last.style == style => last.content.to_mut().push_str(&shown),
            _ => spans.push(Span::styled(shown, style)),
        }
    }
    // The line break is selected too.
    let end = line.start + text.len();
    if used < width && selected.contains(&end) {
        spans.push(Span::styled(" ", Modifier::REVERSED));
    }
    spans
}

/// The search bar, in the title row of the tree.
fn draw_search(frame: &mut Frame, app: &App, field: &Field, area: Rect, hits: &mut Hits) {
    const SLASH: &str = " /";
    const LEAST: usize = 8;
    let width = usize::from(area.width);
    let status = field.error.clone().unwrap_or_else(|| search_status(app));
    let status = fit(&status, width - SLASH.len() - LEAST - 2);
    let row = Rect { height: 1, ..area };
    let line = Line::styled(ends(&SLASH[1..], &status, area.width), app.palette.accent());
    frame.render_widget(line, row);
    let place = Rect {
        x: area.x + SLASH.len() as u16,
        width: (width - SLASH.len() - status.width() - 2) as u16,
        ..row
    };
    hits.push((place, Hit::Field));
    let cursor = field.render(place, frame.buffer_mut());
    frame.set_cursor_position(cursor);
}

/// Which **Match** is selected, how many there are, and the **Filter**.
fn search_status(app: &App) -> String {
    let Some(search) = app.search() else {
        return String::new();
    };
    let count = match (search.total, search.current) {
        _ if search.text.is_empty() => String::new(),
        (0, _) => app.texts.no_match.into(),
        (total, None) => format!("-/{total}"),
        (total, Some(current)) => format!("{}/{total}", current + 1),
    };
    match search.filter {
        true => format!("{count}  {}", app.texts.filter),
        false => count,
    }
}

fn region_title(app: &App, region: Focus, width: u16) -> Line<'static> {
    let tree = app.texts.document_tree;
    let title = match (region, app.search()) {
        (Focus::Tree, Some(search)) => {
            ends(&format!("/{}", search.text), &search_status(app), width)
        }
        (Focus::Tree, None) if app.comments_hidden() => {
            format!(
                " {}",
                fit(
                    &format!("{tree}   {}", app.texts.comments_hidden),
                    usize::from(width) - 1
                )
            )
        }
        (Focus::Tree, None) => format!(" {tree}"),
        (_, _) => format!(" {}", app.texts.detail_panel),
    };
    let style = if app.shown_focus() == region {
        app.palette.strong()
    } else {
        app.palette.dim()
    };
    Line::styled(filled(&title, usize::from(width)), style)
}

/// Deep rows stop moving right, so their text stays readable.
fn indent(row: &ViewRow, width: usize) -> usize {
    (row.depth as usize * 2).min(width / 2)
}

/// `selected` is the one style for the whole row, up to its right edge. The
/// found letters stand out from it.
fn tree_row(
    row: &ViewRow,
    width: usize,
    palette: &Palette,
    selected: Option<Style>,
) -> Line<'static> {
    let marker = match row.fold {
        Some(Fold::Expanded) => '▾',
        Some(Fold::Collapsed) => '▸',
        None => ' ',
    };
    let indent = indent(row, width);
    let mut spans = vec![Span::raw(format!(" {:indent$}{marker} ", ""))];
    if let Some(severity) = row.problem {
        let (sign, style) = palette.severity(severity);
        spans.push(Span::styled(format!("{sign} "), style));
    }
    let blank = match row.kind {
        ViewRowKind::Text { .. } => signs(&row.text),
        _ => None,
    };
    let mut before = 0;
    let (text, style) = match row.kind {
        ViewRowKind::Element => {
            before = "<".len();
            (format!("<{}>", row.text), Style::new())
        }
        ViewRowKind::Text { cdata } => {
            if cdata {
                spans.push(Span::styled("CDATA ", palette.dim()));
            }
            match &blank {
                Some(signs) => (signs.clone(), palette.dim()),
                None => (row.text.clone(), Style::new()),
            }
        }
        ViewRowKind::Comment => {
            before = "<!--".len();
            (
                format!("<!--{}-->", row.text),
                palette.dim().add_modifier(Modifier::ITALIC),
            )
        }
        ViewRowKind::Declaration(_) => (row.text.clone(), palette.dim()),
    };
    let used: usize = spans.iter().map(Span::width).sum();
    let shown = |at: usize| match &blank {
        Some(_) => signs(&row.text[..at]).map_or(at, |signs| signs.len()),
        None => at,
    };
    let places: Vec<Range<usize>> = row
        .matches
        .iter()
        .map(|place| shown(place.start) + before..shown(place.end) + before)
        .collect();
    let left = width.saturating_sub(used);
    let colors = match selected {
        None => row_colors(row, &text, left, palette),
        Some(_) => Vec::new(),
    };
    let (text, places) = fit_places(&text, left, &places);
    let mut from = 0;
    let found = palette.found(selected);
    let mut found_spans = Vec::new();
    for place in places {
        colored(&mut spans, &text, from..place.start, style, &colors);
        found_spans.push(spans.len());
        spans.push(Span::styled(text[place.clone()].to_string(), found));
        from = place.end;
    }
    colored(&mut spans, &text, from..text.len(), style, &colors);
    let used: usize = spans.iter().map(Span::width).sum();
    // At least a letter and the sign that it is cut.
    if !row.preview.is_empty() && used + 3 <= width {
        let preview = fit(&row.preview, width - used - 1);
        spans.push(Span::styled(format!(" {preview}"), palette.dim()));
    }
    if let Some(selected) = selected {
        let used: usize = spans.iter().map(Span::width).sum();
        spans.push(Span::raw(" ".repeat(width.saturating_sub(used))));
        for (index, span) in spans.iter_mut().enumerate() {
            if !found_spans.contains(&index) {
                span.style = selected;
            }
        }
    }
    Line::from(spans)
}

/// The **Syntax colors** of an Element's row, in order, in `text` as it is
/// drawn: with `<` and `>`, and cut.
fn row_colors(
    row: &ViewRow,
    text: &str,
    width: usize,
    palette: &Palette,
) -> Vec<(Range<usize>, Style)> {
    if row.kind != ViewRowKind::Element || !palette.color {
        return Vec::new();
    }
    let kinds = [
        ColorKind::Tag,
        ColorKind::Name,
        ColorKind::Value,
        ColorKind::Mark,
    ];
    // One kind at a time: places side by side become one.
    let mut colors: Vec<_> = (kinds.into_iter())
        .flat_map(|kind| {
            let is_mark = kind == ColorKind::Mark;
            let of_kind = row.colors.iter().filter(|color| color.kind == kind);
            let places: Vec<_> = (is_mark.then_some(0..1).into_iter())
                .chain(of_kind.map(|color| color.start + 1..color.end + 1))
                .chain(is_mark.then_some(text.len() - 1..text.len()))
                .collect();
            let (_, places) = fit_places(text, width, &places);
            places
                .into_iter()
                .map(move |place| (place, palette.syntax(kind)))
        })
        .collect();
    colors.sort_by_key(|(place, _)| place.start);
    colors
}

/// Adds `part` of `text`; what has no color of its own is in `style`.
fn colored(
    spans: &mut Vec<Span<'static>>,
    text: &str,
    part: Range<usize>,
    style: Style,
    colors: &[(Range<usize>, Style)],
) {
    let mut add = |part: Range<usize>, style| {
        if !part.is_empty() {
            spans.push(Span::styled(text[part].to_string(), style));
        }
    };
    let mut at = part.start;
    for (place, color) in colors {
        let (start, end) = (place.start.max(at), place.end.min(part.end));
        if start < end {
            add(at..start, style);
            add(start..end, *color);
            at = end;
        }
    }
    add(at..part.end, style);
}

/// A text of only white space, as signs: it would look like an empty row.
fn signs(text: &str) -> Option<String> {
    let sign = |c| match c {
        ' ' => Some("·"),
        '\t' => Some("→"),
        '\n' => Some("↵"),
        '\r' => Some(""),
        _ => None,
    };
    text.chars().map(sign).collect()
}

/// What a line of the Detail panel is about.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Part {
    /// An Element's tag, or a Leaf node's whole content.
    Content,
    Attribute(usize),
    /// The line that adds an Attribute.
    Add,
    /// The Trailing comment.
    Comment,
}

/// The Detail panel's content, wrapped to its width.
#[derive(Default)]
pub struct DetailView {
    pub lines: Vec<Line<'static>>,
    /// Which lines each part takes.
    pub parts: Vec<(Part, Range<usize>)>,
    /// Columns of the names, on an Element.
    names: usize,
}

impl DetailView {
    fn push(&mut self, part: Part, lines: impl IntoIterator<Item = Line<'static>>) {
        let start = self.lines.len();
        self.lines.extend(lines);
        self.parts.push((part, start..self.lines.len()));
    }
}

/// In place of the details of one Node.
pub fn several_view(text: String, palette: &Palette) -> DetailView {
    DetailView {
        lines: vec![Line::styled(text, palette.dim())],
        ..DetailView::default()
    }
}

/// `editable` adds the line for a new Attribute.
pub fn detail_view(detail: &Detail, width: u16, editable: bool, app: &App) -> DetailView {
    let width = usize::from(width);
    let (texts, palette) = (app.texts, &app.palette);
    let mut view = DetailView::default();
    match &detail.body {
        DetailBody::Element { tag, attributes } => {
            let rows = || {
                std::iter::once((Part::Content, texts.tag, tag.as_str())).chain(
                    attributes
                        .iter()
                        .enumerate()
                        .map(|(i, (n, v))| (Part::Attribute(i), n.as_str(), v.as_str())),
                )
            };
            let names = rows()
                .map(|(_, name, _)| name.width())
                .max()
                .unwrap_or(0)
                .min(width / 2);
            view.names = names;
            for (part, name, value) in rows() {
                let mut name = filled(&fit(name, names), names);
                let values = wrap(value, width - names - 2);
                view.push(
                    part,
                    values.into_iter().map(|value| {
                        let blank = " ".repeat(names);
                        let name = std::mem::replace(&mut name, blank);
                        Line::from(vec![
                            Span::styled(format!("{name}  "), palette.dim()),
                            Span::raw(value),
                        ])
                    }),
                );
            }
            if editable {
                view.push(
                    Part::Add,
                    [Line::styled(texts.add_attribute, palette.dim())],
                );
            }
        }
        DetailBody::Text { content, .. }
        | DetailBody::Comment { content }
        | DetailBody::Declaration { body: content, .. } => {
            view.push(
                Part::Content,
                wrap(content, width).into_iter().map(Line::from),
            );
        }
    }
    if let Some(comment) = &detail.trailing_comment {
        view.lines.push(Line::default());
        let text = format!("<!--{}-->", comment.content);
        view.push(
            Part::Comment,
            wrap(&text, width)
                .into_iter()
                .map(|line| Line::styled(line, palette.dim())),
        );
    }
    view
}

/// `left` and `right` at the two ends of a row, one column in from each edge;
/// `left` is cut when they do not both fit.
fn ends(left: &str, right: &str, width: u16) -> String {
    let room = usize::from(width).saturating_sub(right.width() + 3);
    format!(" {} {right} ", filled(&fit(left, room), room))
}

/// Labels joined by `›`. When too wide, the middle folds to `…`, then the
/// root goes, then the last label is cut. Also tells which label is in which
/// columns.
fn breadcrumb(labels: &[&str], width: usize) -> (String, Vec<(usize, Range<usize>)>) {
    let count = labels.len();
    let label = |index: usize| (Some(index), labels[index].to_string());
    let fold = || (None, "…".to_string());
    let join = |pieces: Vec<(Option<usize>, String)>| {
        let mut text = String::new();
        let mut places = Vec::new();
        for (index, piece) in pieces {
            if !text.is_empty() {
                text.push_str(" › ");
            }
            let start = text.width();
            text.push_str(&piece);
            places.extend(index.map(|index| (index, start..text.width())));
        }
        (text, places)
    };
    let all = join((0..count).map(label).collect());
    if all.0.width() <= width {
        return all;
    }
    for kept in (1..count.saturating_sub(1)).rev() {
        let tail = (count - kept..count).map(label);
        let folded = join([label(0), fold()].into_iter().chain(tail).collect());
        if folded.0.width() <= width {
            return folded;
        }
    }
    let Some(last) = count.checked_sub(1) else {
        return Default::default();
    };
    if count > 1 {
        let cut = fit(labels[last], width.saturating_sub(4));
        join(vec![fold(), (Some(last), cut)])
    } else {
        join(vec![(Some(last), fit(labels[last], width))])
    }
}

/// Only keys that do something now. The highest number drops first when they
/// do not all fit.
fn hints(app: &App, width: usize) -> String {
    let t = app.texts;
    let mut hints: Vec<(u8, &str)> = Vec::new();
    if let Some(pane) = app.raw_pane() {
        return raw_hints(app, pane, width);
    }
    let (tab_filter, f_filter) = match app.search() {
        Some(search) if search.filter => (t.tab_filter_off, t.filter_off),
        _ => (t.tab_filter_on, t.filter_on),
    };
    if let Some(field) = &app.field {
        if field.target == Target::Search {
            hints = vec![(0, t.go_to_match), (2, tab_filter), (1, t.clear)];
            return fitting(hints, width);
        }
        hints.push((
            0,
            match field.target {
                Target::NewName => t.next,
                _ if field.attribute_next => t.next,
                _ => t.enter_save,
            },
        ));
        if !field.one_line() {
            hints.push((2, t.new_line));
        }
        if let Target::Insert(_) = field.target {
            hints.push((1, t.place));
        }
        hints.push((1, t.cancel));
        return fitting(hints, width);
    }
    match app.focus {
        Focus::Tree if app.several().is_some() => {
            hints.push((0, t.select));
            hints.push((3, t.cut_node));
            hints.push((4, t.copy_node));
            hints.push((5, t.wrap_node));
            hints.push((2, t.delete));
        }
        Focus::Tree => {
            if app.search().is_some() {
                hints.push((2, t.matches));
                hints.push((2, f_filter));
                hints.push((1, t.clear));
            }
            let folds = app.fold().is_some();
            let parent = app.parent().is_some();
            hints.push((2, t.move_));
            if folds || parent {
                hints.push((5, t.fold));
            }
            if folds {
                hints.push((11, t.toggle));
            }
            if parent {
                hints.push((12, t.parent));
            }
            hints.push((3, t.edit));
            hints.push((6, t.insert));
            hints.push((7, t.delete));
            hints.push((4, t.to_detail));
            if app.search().is_none() {
                hints.push((8, t.search));
            }
            if app.found().total > 0 {
                hints.push((3, t.problems));
            }
        }
        Focus::Problems => {
            hints.push((2, t.choose));
            if app.can_fix() {
                hints.push((1, t.fix));
            }
            hints.push((1, t.enter_tree));
            hints.push((0, t.close));
        }
        Focus::Detail => {
            if app.detail.parts.len() > 1 {
                hints.push((2, t.choose));
            } else if app.detail_end() > 0 {
                hints.push((2, t.scroll));
            }
            let part = app.chosen_part();
            hints.push((
                3,
                match part {
                    Some(Part::Add) => t.enter_add,
                    _ => t.edit,
                },
            ));
            if let Some(Part::Attribute(_)) = part {
                hints.push((8, t.rename));
            }
            if app.is_element() && part != Some(Part::Add) || app.is_text() {
                hints.push((7, t.add));
            }
            if let Some(Part::Attribute(_) | Part::Comment) = part {
                hints.push((6, t.delete));
            }
            hints.push((4, t.to_tree));
        }
    }
    if app
        .areas
        .as_ref()
        .is_some_and(|areas| areas.hints.width >= TWO_REGIONS)
    {
        let label = if app.show_detail {
            t.hide_detail
        } else {
            t.show_detail
        };
        hints.push((10, label));
    }
    if app.can_undo() {
        hints.push((9, t.undo));
    }
    if app.unsaved() {
        hints.push((1, t.save));
    }
    if app.focus == Focus::Tree {
        hints.push((10, t.show_text));
    }
    hints.push((1, t.keys));
    hints.push((0, t.quit));
    fitting(hints, width)
}

/// The reason for an error on the caret's line comes before the keys.
fn raw_hints(app: &App, pane: &RawPane, width: usize) -> String {
    let t = app.texts;
    let mut hints: Vec<(u8, &str)> = vec![match (pane.changed, pane.has_tree) {
        _ if app.raw.is_selecting() => (0, t.end_selection),
        (true, _) => (0, t.apply_or_drop),
        (false, true) => (0, t.to_tree),
        (false, false) => (0, t.check),
    }];
    if app.raw.is_selecting() {
        hints.push((1, t.cut));
        hints.push((1, t.copy));
    } else if pane.changed {
        hints.push((1, t.raw_apply));
    } else if pane.has_tree && app.unsaved() {
        hints.push((1, t.raw_save));
    }
    if app.can_undo() {
        hints.push((2, t.raw_undo));
    }
    hints.push((3, t.raw_keys));
    hints.push((2, t.raw_quit));
    let error = (pane.caret_line.checked_sub(app.raw.top))
        .and_then(|row| pane.lines.get(row)?.error.as_ref());
    match error {
        None => fitting(hints, width),
        Some(error) => {
            let error = fit(&format!("✖ {}", error.text(t.language)), width);
            let room = width.saturating_sub(error.width() + 2);
            let keys = fitting(hints, room);
            match keys.width() <= room {
                true => format!("{error}  {keys}"),
                false => error,
            }
        }
    }
}

fn fitting(mut hints: Vec<(u8, &str)>, width: usize) -> String {
    loop {
        let labels: Vec<&str> = hints.iter().map(|&(_, label)| label).collect();
        let text = labels.join("  ");
        if text.width() <= width || hints.len() == 1 {
            return text;
        }
        let least = hints.iter().map(|&(order, _)| order).max();
        hints.retain(|&(order, _)| Some(order) != least);
    }
}

/// `text` on one row of at most `width` columns, ending in `…` when cut.
/// Whitespace holding a line break or a tab becomes one space, or nothing at
/// either end.
fn fit(text: &str, width: usize) -> String {
    fit_places(text, width, &[]).0
}

/// [`fit`], and where the `places` in `text`, given in order, are in it.
fn fit_places(text: &str, width: usize, places: &[Range<usize>]) -> (String, Vec<Range<usize>>) {
    let mut found: Vec<Range<usize>> = Vec::new();
    let mut next = places.iter().peekable();
    let mut out = String::new();
    let mut used = 0;
    let mut rest = text;
    while let Some(first) = rest.chars().next() {
        let start = text.len() - rest.len();
        let piece;
        let mut buffer = [0; 4];
        if first.is_whitespace() {
            let end = rest
                .find(|c: char| !c.is_whitespace())
                .unwrap_or(rest.len());
            let run = &rest[..end];
            rest = &rest[end..];
            piece = if !run.contains(['\n', '\r', '\t']) {
                run
            } else if out.is_empty() || rest.is_empty() {
                ""
            } else {
                " "
            };
        } else {
            rest = &rest[first.len_utf8()..];
            piece = first.encode_utf8(&mut buffer);
        }
        used += piece.width();
        let at = out.len();
        out.push_str(piece);
        while next.next_if(|place| place.end <= start).is_some() {}
        if next
            .peek()
            .is_some_and(|place| place.start < text.len() - rest.len())
        {
            match found.last_mut() {
                Some(last) if last.end == at => last.end = out.len(),
                _ => found.push(at..out.len()),
            }
        }
        if used > width {
            while used + 1 > width {
                match out.pop() {
                    Some(c) => used -= c.width().unwrap_or(0),
                    None => return (out, Vec::new()),
                }
            }
            for place in &mut found {
                place.end = place.end.min(out.len());
            }
            found.retain(|place| place.start < place.end);
            out.push('…');
            return (out, found);
        }
    }
    (out, found)
}

/// `text` with spaces up to `width` columns.
fn filled(text: &str, width: usize) -> String {
    let missing = width.saturating_sub(text.width());
    format!("{text}{:missing$}", "")
}

/// Breaks `text` into rows of at most `width` columns: at its own line
/// breaks, then at spaces, then inside a word that is too long. Always at
/// least one row.
fn wrap(text: &str, width: usize) -> Vec<String> {
    let width = width.max(2); // a wide character must fit
    let text = text
        .replace("\r\n", "\n")
        .replace('\r', "\n")
        .replace('\t', "    ");
    let mut rows = Vec::new();
    for line in text.split('\n') {
        let mut row = String::new();
        let mut used = 0;
        // Byte index in `row` just after its last space, once a word follows.
        let mut space = None;
        for c in line.chars() {
            let columns = c.width().unwrap_or(0);
            if used + columns > width {
                let next = match space.take() {
                    _ if c == ' ' => String::new(),
                    Some(at) => row.split_off(at),
                    None => String::new(),
                };
                rows.push(std::mem::replace(&mut row, next));
                used = row.width();
                if c == ' ' {
                    continue;
                }
            }
            row.push(c);
            used += columns;
            if c == ' ' && !row.trim_start().is_empty() {
                space = Some(row.len());
            }
        }
        rows.push(row);
    }
    rows
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::tests::{app, app_of, chinese, press, type_text};
    use ratatui::backend::TestBackend;
    use ratatui::buffer::Buffer;
    use ratatui::crossterm::event::KeyCode::{
        self, Backspace, Char, Down, End, Enter, Esc, Home, Left, PageUp, Right, Tab, Up,
    };
    use ratatui::crossterm::event::{KeyEvent, KeyModifiers};
    use ratatui::Terminal;

    fn buffer(app: &mut App, width: u16, height: u16) -> Buffer {
        let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
        terminal.draw(|frame| draw(frame, app)).unwrap();
        terminal.backend().buffer().clone()
    }

    /// The screen's rows as text, without trailing blanks.
    fn screen(app: &mut App, width: u16, height: u16) -> Vec<String> {
        let buffer = buffer(app, width, height);
        (0..height)
            .map(|y| {
                let mut row = String::new();
                let mut x = 0;
                while x < width {
                    let symbol = buffer[(x, y)].symbol();
                    row.push_str(symbol);
                    x += symbol.width().max(1) as u16;
                }
                row.trim_end().to_string()
            })
            .collect()
    }

    fn after(xml: &str, keys: &[KeyCode], width: u16, height: u16) -> Vec<String> {
        let mut app = app(xml, width, height);
        press(&mut app, keys);
        screen(&mut app, width, height)
    }

    const BOOKS: &str = concat!(
        "<?xml version=\"1.0\"?>\n<!-- a basic document -->\n<catalog>\n",
        "  <book id=\"b1\" lang=\"en\">\n",
        "    <title>Example</title>\n    <empty/>\n",
        "    <notes><![CDATA[raw <markup> inside]]></notes>\n",
        "  </book><!-- first print -->\n</catalog>\n"
    );

    #[test]
    fn two_regions_show_every_row_kind() {
        let rows = after(BOOKS, &[End, Right, Up, Up, Up], 80, 14);
        let version = concat!("tagy ", env!("CARGO_PKG_VERSION"));
        assert!(rows[0].starts_with(" a.xml ") && rows[0].ends_with(version));
        let expected = [
            " catalog › book",
            " DOCUMENT TREE                                       │ DETAIL PANEL",
            "   <?xml version=\"1.0\"?>                             │ tag   book",
            "   <!-- a basic document -->                         │ id    b1",
            " ▾ <catalog>                                         │ lang  en",
            "   ▾ <book id=\"b1\" lang=\"en\">                        │",
            "     ▸ <title>                                       │ <!-- first print -->",
            "       <empty>                                       │",
            "     ▾ <notes>                                       │",
            "         CDATA raw <markup> inside                   │",
        ];
        for (row, expected) in rows[1..].iter().zip(expected) {
            assert_eq!(row.trim_end(), expected.trim_end(), "{rows:#?}");
        }
        assert_eq!(
            rows[13],
            " ↑↓ move  ←→ fold  enter edit  a insert  d delete  tab detail  ? keys  q quit"
        );
    }

    #[test]
    fn the_screen_in_chinese() {
        let mut app = chinese(BOOKS, 80, 14);
        press(&mut app, &[End, Right, Up, Up, Up]);
        let rows = screen(&mut app, 80, 14);
        assert!(rows[2].starts_with(" 文件樹 ") && rows[2].ends_with("│ 詳細資料"));
        assert!(rows[3].ends_with("│ 標籤  book"), "{rows:#?}");
        assert!(rows[4].ends_with("│ id    b1"), "{rows:#?}");
        assert_eq!(
            rows[13],
            " ↑↓ 移動  ←→ 收合  enter 編輯  a 插入  d 刪除  tab 詳細資料  ? 按鍵  q 離開"
        );
        press(&mut app, &[Home, Down]);
        assert_eq!(screen(&mut app, 80, 14)[1], " 註解");
        press(&mut app, &[Char('v')]);
        let rows = screen(&mut app, 80, 14);
        assert_eq!(rows[13], " 還沒有複製任何東西：按 c 複製節點");
        // Why the core refuses is in the same language.
        press(&mut app, &[Char('z')]);
        assert_eq!(screen(&mut app, 80, 14)[13], " 沒有可以復原的動作");
    }

    /// Every screen, wide and narrow: nothing is cut inside a character, and
    /// the last row keeps the way out.
    #[test]
    fn chinese_fits_a_narrow_window() {
        let ways: [(&[KeyCode], &str); 9] = [
            (&[], "q 離開"),
            (&[Tab], "q 離開"),
            (&[Char('?')], "esc 關閉"),
            (&[Char('x')], "ctrl+c 離開"),
            (&[Char('/'), Char('b')], "esc 清除"),
            (&[Char('a')], "esc 取消"),
            (&[Char('t')], "esc 取消"),
            (&[End, Char('d'), Char('q')], "esc"),
            (&[End, Char('d')], "w 存檔"),
        ];
        for width in [80, 40] {
            for (keys, way_out) in ways {
                let mut app = chinese(BOOKS, width, 14);
                press(&mut app, keys);
                let rows = screen(&mut app, width, 14);
                assert!(rows[13].contains(way_out), "{width} {keys:?} {rows:#?}");
                assert!(rows.iter().all(|row| row.width() <= usize::from(width)));
            }
        }
    }

    #[test]
    fn a_trailing_comment_shows_in_the_detail_panel() {
        let rows = after("<r><a/><!-- why --></r>", &[Down], 80, 24);
        assert!(rows[3].ends_with("│ tag  a"), "{rows:#?}");
        assert!(rows[5].ends_with("│ <!-- why -->"), "{rows:#?}");
    }

    /// The Detail panel's half of a screen 80 columns wide.
    fn panel(app: &mut App, height: u16) -> Vec<String> {
        let rows = screen(app, 80, height);
        let half = |row: &String| row.split_once('│').map(|(_, right)| right.to_string());
        rows.iter().filter_map(half).collect()
    }

    #[test]
    fn a_value_is_edited_in_its_place() {
        let mut app = app(BOOKS, 80, 14);
        press(&mut app, &[End, Up, Up, Up, Tab, Down, Enter]);
        type_text(&mut app, "é一");
        let rows = panel(&mut app, 14);
        let expected = [
            " DETAIL PANEL",
            " tag   book",
            " id    b1é一",
            " lang  en",
            " + Attribute",
            "",
            " <!-- first print -->",
        ];
        assert_eq!(rows[..7], expected);
        let rows = screen(&mut app, 80, 14);
        assert_eq!(rows[13], " enter save  ctrl+j new line  esc cancel");
        // The terminal's cursor is right after the typed text.
        let mut terminal = Terminal::new(TestBackend::new(80, 14)).unwrap();
        terminal.draw(|frame| draw(frame, &mut app)).unwrap();
        terminal.backend_mut().assert_cursor_position((66, 4));
        press(&mut app, &[Enter]);
        assert_eq!(panel(&mut app, 14)[2], " id    b1é一");
        assert!(screen(&mut app, 80, 14)[0].starts_with(" a.xml * "));
    }

    #[test]
    fn a_name_is_edited_in_its_place() {
        let mut app = app(BOOKS, 80, 14);
        press(&mut app, &[End, Up, Up, Up, Tab, Down, Char('n')]);
        type_text(&mut app, "é一");
        let rows = panel(&mut app, 14);
        assert_eq!(
            rows[1..4],
            [" tag   book", " idé一         b1", " lang  en"]
        );
        type_text(&mut app, " x");
        press(&mut app, &[Enter]);
        assert!(panel(&mut app, 14)[3].starts_with(" ! "));
        press(&mut app, &[Backspace, Backspace]);
        // A long name takes more rows; the value stays beside the first.
        type_text(&mut app, "-long-name");
        let rows = panel(&mut app, 14);
        assert!(rows[2].ends_with("  b1") && !rows[3].is_empty(), "{rows:?}");
        assert_eq!(rows[4], " lang  en");
        press(&mut app, &[Enter]);
        assert!(app.field.is_none() && app.unsaved());
        press(&mut app, &[Char('z'), Char('a')]);
        type_text(&mut app, "year");
        assert_eq!(panel(&mut app, 14)[4], " year");
        press(&mut app, &[Enter]);
        assert_eq!(panel(&mut app, 14)[4], " year");
    }

    #[test]
    fn a_long_value_is_cut_beside_its_name() {
        let value = "http://example.org/一二三.xsd";
        for width in [60, 80] {
            let mut app = app(&format!("<r location='{value}'/>"), width, 14);
            press(&mut app, &[Tab, Down, Char('n')]);
            let rows = screen(&mut app, width, 14);
            let row = rows.iter().find(|row| row.contains(" location ")).unwrap();
            assert!(row.contains("  http") && row.ends_with('…'), "{row}");
        }
    }

    #[test]
    fn a_refusal_shows_under_the_field() {
        let mut app = app(BOOKS, 80, 14);
        press(&mut app, &[End, Up, Up, Up, Tab, Down, Enter]);
        type_text(&mut app, "<");
        press(&mut app, &[Enter]);
        let rows = panel(&mut app, 14);
        assert_eq!(
            rows[2..5],
            [" id    b1<", " ! write < as &lt;", " lang  en"]
        );
        assert!(!app.unsaved());
        press(&mut app, &[Backspace]);
        assert_eq!(
            panel(&mut app, 14)[3],
            " lang  en",
            "gone with the next key"
        );
    }

    #[test]
    fn a_long_field_scrolls_with_its_cursor() {
        let text: Vec<String> = (1..=30).map(|n| format!("line {n}")).collect();
        let mut app = app(&format!("<r><a>{}</a></r>", text.join("\n")), 80, 10);
        press(&mut app, &[Down, Right, Down, Enter]);
        let rows = panel(&mut app, 10);
        assert_eq!(
            (rows[1].as_str(), rows[6].as_str()),
            (" line 25", " line 30")
        );
        press(&mut app, &[Up; 10]);
        assert_eq!(panel(&mut app, 10)[1], " line 20");
        // Far down a long list, the lines above make room.
        let attributes: String = (0..30).map(|n| format!(" a{n}=\"{n}\"")).collect();
        let mut app = self::app(&format!("<r{attributes}/>"), 80, 10);
        press(&mut app, &[Tab, End, Enter]);
        let rows = panel(&mut app, 10);
        assert_eq!((rows[5].as_str(), rows[6].as_str()), (" a29  29", ""));
    }

    #[test]
    fn a_narrow_window_shows_the_field_wherever_it_was_opened() {
        let mut app = app(BOOKS, 40, 10);
        press(&mut app, &[End, Up, Up, Up, Enter]);
        let rows = screen(&mut app, 40, 10);
        assert_eq!(
            (rows[2].as_str(), rows[3].as_str()),
            (" DETAIL PANEL", " tag   book")
        );
        press(&mut app, &[Esc]);
        assert_eq!(screen(&mut app, 40, 10)[2], " DOCUMENT TREE");
    }

    #[test]
    fn an_insert_takes_the_panel_and_names_its_place() {
        let mut app = app(BOOKS, 80, 14);
        press(&mut app, &[End, Up, Up, Up, Char('a')]);
        type_text(&mut app, "<title>New");
        press(&mut app, &[Enter]);
        let rows = panel(&mut app, 14);
        let expected = [
            " INSERT AFTER <book>",
            " <title>New",
            " ! expected </title>,",
            " found the end of the",
            " text",
        ];
        assert_eq!(rows[..5], expected);
        assert_eq!(
            screen(&mut app, 80, 14)[13],
            " enter save  ctrl+j new line  tab place  esc cancel"
        );
        press(&mut app, &[Tab]);
        assert_eq!(panel(&mut app, 14)[0], " INSERT INSIDE <book>");
        press(&mut app, &[Esc, Char('t')]);
        let rows = panel(&mut app, 14);
        assert_eq!(rows[..3], [" WRAP <book>", " tag", ""]);
    }

    #[test]
    fn the_list_of_keys_fits_any_window() {
        let rows = after(BOOKS, &[Char('?')], 80, 44);
        assert_eq!(rows[2], " KEYS");
        assert!(rows[3].starts_with(" ↑ ↓  k j "), "{rows:#?}");
        assert!(rows[40].contains("undo"), "{rows:#?}");
        assert_eq!(rows[43], " esc close");
        let rows = after(BOOKS, &[Char('x'), KeyCode::F(1)], 80, 24);
        assert!(rows[4].starts_with(" ctrl+s "), "{rows:#?}");
        assert!(rows[17].starts_with(" ctrl+c "), "{rows:#?}");
        let rows = after(BOOKS, &[Char('?'), End], 30, 10);
        assert_eq!(rows[7..9], [" ctrl+z", "   while typing: undo"]);
        assert!(rows[9].starts_with(" esc close  ↑↓ sc"), "{rows:#?}");
    }

    const TWICE: &str = "<r><a><b id='x'/></a><c/><d id='x'/><e/></r>";

    fn checked(xml: &str, width: u16, height: u16) -> App {
        let mut app = app(xml, width, height);
        app.check();
        app
    }

    #[test]
    fn problems_are_marked_and_counted() {
        let mut app = app(TWICE, 80, 14);
        assert!(app.check_due());
        assert!(!screen(&mut app, 80, 14).concat().contains('▲'));
        app.check();
        assert!(!app.check_due());
        let rows = screen(&mut app, 80, 14);
        let version = concat!("▲ 2   tagy ", env!("CARGO_PKG_VERSION"));
        assert!(rows[0].ends_with(version), "{rows:#?}");
        assert!(rows[5].starts_with("       ▲ <b id=\"x\">"), "{rows:#?}");
        assert!(rows[7].starts_with("     ▲ <d id=\"x\">"), "{rows:#?}");
        assert!(rows[13].contains("p problems"), "{rows:#?}");
        assert!(!rows.concat().contains("PROBLEMS"), "not by itself");
        let drawn = buffer(&mut app, 80, 14);
        let at = |x, y| (drawn[(x, y)].symbol().to_string(), drawn[(x, y)].fg);
        assert_eq!(at(7, 5), ("▲".into(), Color::Yellow));
        let count = 80 - version.width() as u16 - 1;
        assert_eq!(at(count, 0), ("▲".into(), Color::Yellow));
        assert_eq!(at(count + 6, 0), ("t".into(), Color::Reset));
        // A closed row has the mark of what is inside it.
        press(&mut app, &[Down, Left]);
        assert!(screen(&mut app, 80, 14)[4].starts_with("   ▸ ▲ <a>"));
    }

    #[test]
    fn errors_have_their_own_sign() {
        let folder = tempfile::tempdir().expect("made");
        let path = folder.path().join("a.xml");
        let xml = "<!DOCTYPE r SYSTEM 'a.dtd'><r><b/><c/></r>";
        std::fs::write(&path, xml).expect("written");
        let opened = || {
            let texts = crate::text::texts(tagy_core::Language::English);
            let mut file = crate::file::File::new(&path);
            let session = file.load(texts).expect("opens");
            let mut app = App::new(session, file, texts, true);
            app.resize(ratatui::layout::Size::new(80, 14));
            app.check();
            app
        };
        let mut app = opened();
        let rows = screen(&mut app, 80, 14);
        assert!(rows[0].contains(" ▲ 1   tagy"), "{rows:#?}");
        press(&mut app, &[Char('p')]);
        let rows = screen(&mut app, 80, 14).concat();
        assert!(
            rows.contains(" ▲ not validated: the DTD was not found: "),
            "{rows}"
        );

        let dtd = "<!ENTITY % b SYSTEM 'b.dtd'> %b; <!ELEMENT r (b)>";
        std::fs::write(folder.path().join("a.dtd"), dtd).expect("written");
        std::fs::write(folder.path().join("b.dtd"), "<!ELEMENT b EMPTY>").expect("written");
        let mut app = opened();
        press(&mut app, &[Char('p')]);
        let rows = screen(&mut app, 80, 14);
        assert!(rows[0].contains(" ✖ 1   tagy"), "{rows:#?}");
        assert!(
            rows[12].starts_with(" ✖ <c> is not declared in the DTD"),
            "{rows:#?}"
        );
        let drawn = buffer(&mut app, 80, 14);
        let at = |x: u16, y| (drawn[(x, y)].symbol().to_string(), drawn[(x, y)].fg);
        let signs: Vec<_> = (0..80)
            .map(|x| at(x, 0))
            .filter(|(s, _)| s == "✖")
            .collect();
        assert_eq!(signs, [("✖".into(), Color::Red)]);
    }

    #[test]
    fn the_problems_list_goes_through_the_tree() {
        let mut app = checked(TWICE, 80, 14);
        press(&mut app, &[Char('0'), Char('p')]);
        let rows = screen(&mut app, 80, 14);
        assert!(rows[10].starts_with(" PROBLEMS ") && rows[10].ends_with(" 1/2"));
        assert_eq!(rows[11], " ▲ the ID 'x' is not unique (1 of 2)");
        assert_eq!(rows[12], " ▲ the ID 'x' is not unique (2 of 2)");
        assert_eq!(
            rows[13],
            " ↑↓ choose  enter tree  esc close  i hide detail  ? keys  q quit"
        );
        // It is in a closed Element, which opens.
        assert_eq!(rows[1], " r › a › b");
        press(&mut app, &[Down, Down]);
        let rows = screen(&mut app, 80, 14);
        assert_eq!(rows[1], " r › d");
        assert!(rows[10].ends_with(" 2/2"));
        // The keys of the Detail panel are not those of the list.
        press(&mut app, &[Char('e'), Char('a')]);
        assert!(app.field.is_none());
        press(&mut app, &[Enter]);
        assert_eq!(app.focus, Focus::Tree);
        press(&mut app, &[Home, Down, Down]);
        let rows = screen(&mut app, 80, 14);
        assert!(rows[10].ends_with(" 1/2"), "the list goes along: {rows:#?}");
        press(&mut app, &[Char('p'), Esc]);
        assert_eq!(app.focus, Focus::Tree);
        assert!(!screen(&mut app, 80, 14).concat().contains("PROBLEMS"));
    }

    #[test]
    fn a_problem_with_a_fix_can_be_fixed() {
        let page = "<div><P>a</p><tt>b</tt><P>c</p></div>";
        let mut app = app_of("a.html", page, 80, 14);
        app.check();
        press(&mut app, &[Char('p')]);
        let rows = screen(&mut app, 80, 14);
        let message = " ● <P> and </p> differ in upper and lower case";
        assert_eq!(rows[11], message);
        assert!(
            rows[13].starts_with(" ↑↓ choose  m fix  enter tree"),
            "{rows:#?}"
        );
        assert_eq!(buffer(&mut app, 80, 14)[(1, 12)].fg, Color::Blue);
        press(&mut app, &[Char('m')]);
        // The next one has none.
        let rows = screen(&mut app, 80, 14);
        assert_eq!(rows[11], " ● <tt> is no longer part of HTML");
        assert!(!rows[13].contains("m fix"), "{rows:#?}");
        press(&mut app, &[Char('m')]);
        let rows = screen(&mut app, 80, 14);
        assert_eq!(rows[13], " there is no fix for this Problem");
        press(&mut app, &[Down, Char('m')]);
        assert!(!screen(&mut app, 80, 14).concat().contains("<P>"));
        assert_eq!((app.found().total, app.problem), (1, 0));
        press(&mut app, &[Char('z')]);
        let rows = screen(&mut app, 80, 14).concat();
        assert_eq!(rows.matches("<P>").count(), 1, "one step each");
    }

    #[test]
    fn a_closed_row_of_markdown_shows_its_text() {
        let page = "# One\n\nTwo *three* four five six seven eight nine\n\n### 四\n";
        let mut app = app_of("a.md", page, 80, 14);
        app.check();
        press(&mut app, &[Down]);
        let rows = screen(&mut app, 80, 14);
        let tree: Vec<&str> = (rows[3..6].iter())
            .map(|row| row.split('│').next().unwrap().trim_end())
            .collect();
        assert_eq!(
            tree,
            [
                " ▸ <heading level=\"1\"> One",
                " ▸ <paragraph> Two three four five six seven eight n…",
                " ▸ ● <heading level=\"3\"> 四",
            ]
        );
        let buffer = buffer(&mut app, 80, 14);
        let is_dim = |x, y| buffer[(x, y)].modifier.contains(Modifier::DIM);
        assert!(!is_dim(4, 3) && is_dim(23, 3) && !is_dim(23, 4));

        press(&mut app, &[Char('p'), Char('m')]);
        let rows = screen(&mut app, 80, 14).concat();
        assert!(rows.contains(" ▸ <heading level=\"2\"> 四"), "{rows}");
        press(&mut app, &[Home, Right]);
        let rows = screen(&mut app, 80, 14);
        assert!(
            rows[3].starts_with(" ▾ <heading level=\"1\">  "),
            "{rows:#?}"
        );
        assert!(rows[4].starts_with("     One  "), "{rows:#?}");
    }

    #[test]
    fn the_problems_list_ends_with_the_last_problem() {
        let mut app = checked(TWICE, 80, 14);
        press(&mut app, &[Char('p'), Tab, Char('d')]);
        assert!(app.check_due());
        assert!(screen(&mut app, 80, 14).concat().contains("PROBLEMS"));
        app.check();
        let rows = screen(&mut app, 80, 14).concat();
        assert!(!rows.contains("PROBLEMS") && !rows.contains('▲'));
        press(&mut app, &[Char('p')]);
        assert_eq!(screen(&mut app, 80, 14)[13], " no Problems");
        assert_eq!(app.focus, Focus::Tree);
        // `p` does not wait for the check.
        press(&mut app, &[Char('z')]);
        assert!(app.check_due());
        press(&mut app, &[Char('p')]);
        assert_eq!(app.focus, Focus::Problems);
    }

    #[test]
    fn a_node_taken_away_from_the_list_is_no_entry() {
        let xml = "<r><a id='x'/><b id='x'/><c id='x'/></r>";
        let mut app = checked(xml, 80, 14);
        press(
            &mut app,
            &[Char('p'), Down, Tab, Char('d'), Char('p'), Down],
        );
        assert_eq!((app.found().total, app.problem), (2, 1));
        assert!(app.notice.is_none(), "{:?}", app.notice);
        assert_eq!(screen(&mut app, 80, 14)[1], " r › c");
    }

    #[test]
    fn a_check_leaves_what_is_typed_alone() {
        let mut app = app(TWICE, 80, 14);
        press(&mut app, &[Down, Enter]);
        type_text(&mut app, "bc");
        app.check();
        assert_eq!(app.field.as_ref().map(Field::text), Some("abc".into()));
        press(&mut app, &[Enter]);
        assert!(app.check_due());
        press(&mut app, &[Char('x'), Char('y')]);
        app.check();
        assert!(app.raw_pane().is_some_and(|pane| pane.changed));
    }

    #[test]
    fn the_problems_list_in_small_windows() {
        let many: String = (0..30).map(|_| "<a id='x'/>").collect();
        let xml = format!("<r>{many}</r>");
        // A third of the rows at most.
        let mut app = checked(&xml, 80, 24);
        press(&mut app, &[Char('p'), End]);
        let rows = screen(&mut app, 80, 24);
        assert!(rows[16].ends_with(" 30/30"), "{rows:#?}");
        assert!(rows[22].contains("(30 of 30)") && rows[15].contains("<a id"));
        for (width, height) in [(80, 10), (40, 10), (20, 6)] {
            let mut app = checked(&xml, width, height);
            press(&mut app, &[Char('p'), Down]);
            let rows = screen(&mut app, width, height);
            assert!(rows[0].ends_with("▲ 30") || width >= 40, "{rows:#?}");
            assert!(rows[2].starts_with(" PROBLEMS "), "{rows:#?}");
            assert!(rows[3].starts_with(" ▲ the ID"), "{rows:#?}");
            assert!(rows.last().is_some_and(|row| row.contains("esc close")));
            press(&mut app, &[Enter]);
            let rows = screen(&mut app, width, height);
            assert!(rows[2].starts_with(" DOCUMENT TREE"), "{rows:#?}");
        }
        // The keys have the whole window.
        let mut app = checked(&xml, 80, 24);
        press(&mut app, &[Char('p'), Char('?')]);
        assert!(screen(&mut app, 80, 24)[22].starts_with(" "));
        assert_eq!(app.areas.as_ref().map(|areas| areas.full), Some(20));
        // The Raw pane takes its place, and gives it back.
        press(&mut app, &[Esc, Char('x')]);
        assert!(!screen(&mut app, 80, 24).concat().contains("PROBLEMS"));
        press(&mut app, &[Esc]);
        assert!(screen(&mut app, 80, 24)[16].starts_with(" PROBLEMS"));
        app.texts = crate::text::texts(tagy_core::Language::TraditionalChinese);
        let rows = screen(&mut app, 80, 24);
        assert!(rows[16].starts_with(" 問題 "), "{rows:#?}");
        assert!(rows[17].starts_with(" ▲ ID「x」重複了（第"), "{rows:#?}");
    }

    const PRICES: &str = "<catalog>\n  <book id=\"b1\">\n    <title>Example</title>\n    \
         <price currency=\"USD\">19.99</price>  \n  </book>\n</catalog>\n";

    fn control(app: &mut App, c: char) {
        let key = KeyEvent::new(Char(c), KeyModifiers::CONTROL);
        app.on_key(key);
    }

    /// The screen as it was drawn in the plan.
    #[test]
    fn the_raw_pane_shows_the_text_and_marks_the_node() {
        let mut app = app(PRICES, 80, 14);
        press(&mut app, &[End, Char('x')]);
        assert_eq!(
            screen(&mut app, 80, 14)[2],
            format!(" RAW PANE{:40}4:5 │ DETAIL PANEL", "")
        );
        for _ in 0..24 {
            press(&mut app, &[Right]);
        }
        let rows = screen(&mut app, 80, 14);
        let expected = [
            " catalog › book › price › text",
            " RAW PANE                                       4:29 │ DETAIL PANEL",
            "  <catalog>                                          │ 19.99",
            "    <book id=\"b1\">                                   │",
            "      <title>Example</title>                         │",
            " ▎    <price currency=\"USD\">19.99</price>            │",
            "    </book>                                          │",
            "  </catalog>                                         │",
        ];
        for (row, expected) in rows[1..].iter().zip(expected) {
            assert_eq!(row.trim_end(), expected.trim_end(), "{rows:#?}");
        }
        assert_eq!(rows[13], " esc tree  f1 keys  ctrl+c quit");
        let mut terminal = Terminal::new(TestBackend::new(80, 14)).unwrap();
        terminal.draw(|frame| draw(frame, &mut app)).unwrap();
        terminal.backend_mut().assert_cursor_position((30, 6));

        type_text(&mut app, "é一");
        let rows = screen(&mut app, 80, 14);
        assert!(rows[0].starts_with(" a.xml * "));
        assert!(rows[2].starts_with(" RAW PANE   changed  "), "{rows:#?}");
        assert!(rows[2].contains(" 4:31 │"), "{rows:#?}");
        assert!(
            rows[6].starts_with("      <price currency=\"USD\">19é一.99<"),
            "{rows:#?}"
        );
        let keys = " esc apply or drop changes  ctrl+s apply and save  ctrl+z undo";
        assert!(rows[13].starts_with(keys), "{rows:#?}");
        press(&mut app, &[Esc]);
        assert_eq!(
            screen(&mut app, 80, 14)[13],
            " apply your changes?  a apply  d drop  esc keep typing"
        );
    }

    #[test]
    fn trailing_whitespace_and_line_breaks_can_be_seen() {
        let mut app = app("<r>\n  <a/> \t \n</r>", 40, 10);
        press(&mut app, &[Char('x')]);
        assert_eq!(screen(&mut app, 40, 10)[4], " ▎  <a/>");
        control(&mut app, 'l');
        // The tab ends at the next tab stop.
        assert_eq!(screen(&mut app, 40, 10)[4], " ▎  <a/>·→·");
        let end = KeyEvent::new(End, KeyModifiers::CONTROL | KeyModifiers::SHIFT);
        app.on_key(end);
        let drawn = buffer(&mut app, 40, 10);
        let reversed = |x, y| drawn[(x, y)].modifier.contains(Modifier::REVERSED);
        assert!(
            reversed(2, 3) && reversed(5, 3) && !reversed(6, 3),
            "to the line break"
        );
        assert!(reversed(2, 4) && !reversed(1, 4), "not the margin");
    }

    #[test]
    fn a_long_line_scrolls_sideways_with_the_caret() {
        let long = format!("<r>\n<a>{}一{}z</a>\n</r>", "x".repeat(33), "y".repeat(33));
        let mut app = app(&long, 40, 10);
        press(&mut app, &[Char('x'), Down, End]);
        let rows = screen(&mut app, 40, 10);
        assert!(rows[4].ends_with("yyyyz</a>"), "{rows:#?}");
        assert_eq!(rows[3], "", "every line moves");
        press(&mut app, &[Home]);
        assert!(screen(&mut app, 40, 10)[4].starts_with(" ▎<a>xxx"));
        // Half of a wide character at either edge is a blank.
        press(&mut app, &[Down, Up]);
        for _ in 0..40 {
            press(&mut app, &[Right]);
            let drawn = screen(&mut app, 40, 10);
            assert!(drawn.iter().all(|row| row.width() <= 40), "{drawn:#?}");
        }
    }

    #[test]
    fn a_narrow_window_shows_only_the_text() {
        let mut app = app(PRICES, 40, 10);
        press(&mut app, &[Char('x')]);
        let rows = screen(&mut app, 40, 10);
        assert_eq!(rows[2], format!(" RAW PANE{:27}1:1", ""));
        assert_eq!(rows[3], " ▎<catalog>");
        assert_eq!(rows[9], " esc tree  f1 keys  ctrl+c quit");
        for (width, height) in [(20, 6), (19, 6), (5, 2)] {
            screen(&mut app, width, height);
            type_text(&mut app, "x");
        }
    }

    const NOTES: &str = "<notes>\n<p>Hello <b>world</p>\n<p class=intro>Draft</p>\n</notes>\n";

    #[test]
    fn a_repair_shows_each_error_with_its_change() {
        let mut app = app(NOTES, 80, 11);
        let shown = screen(&mut app, 80, 11);
        assert_eq!(
            shown,
            [
                " a.xml is not well-formed                                            tagy 0.0.0",
                " 2 ERRORS AND THE PROPOSED CHANGES",
                " ✖ 2:10   <b> has no end tag",
                "   - 2    <p>Hello <b>world</p>",
                "   + 2    <p>Hello <b>world</b></p>",
                " ✖ 3:10   attribute value must be quoted",
                "   - 3    <p class=intro>Draft</p>",
                "   + 3    <p class=\"intro\">Draft</p>",
                "",
                "",
                " a accept: load it, not saved yet  d decline: edit the text  q quit",
            ]
        );
        let cells = buffer(&mut app, 80, 11);
        let reversed = |x: u16| cells[(x, 4)].modifier.contains(Modifier::REVERSED);
        let new: Vec<u16> = (0..80).filter(|&x| reversed(x)).collect();
        assert_eq!(new, [27, 28, 29, 30], "the new </b>");
        assert_eq!(
            (cells[(10, 3)].fg, cells[(10, 4)].fg),
            (Color::Red, Color::Green)
        );

        app.palette.color = false;
        let cells = buffer(&mut app, 80, 11);
        assert!((cells.content().iter()).all(|cell| cell.fg == Color::Reset));
        assert!(cells[(27, 4)].modifier.contains(Modifier::REVERSED));

        let shown = screen(&mut app, 80, 7);
        assert_eq!(shown[5], " ✖ 3:10   attribute value must be quoted");
        assert!(shown[6].ends_with("1-4/6"), "{shown:?}");
        press(&mut app, &[End]);
        assert!(screen(&mut app, 80, 7)[5].contains("class=\"intro\""));
        let narrow = screen(&mut app, 30, 7);
        assert!(narrow[6].starts_with(" a accept  d decline"), "{narrow:?}");
        for (width, height) in [(0, 0), (19, 5), (20, 6), (21, 40)] {
            buffer(&mut app, width, height);
        }
    }

    #[test]
    fn a_change_far_to_the_right_is_scrolled_into_view() {
        let text = format!("<a>{}<b>一</a>", "é".repeat(38));
        for width in [30, 40, 60] {
            let shown = screen(&mut app(&text, width, 8), width, 8);
            assert!(shown[4].contains("</b>"), "{width}: {shown:?}");
            assert!(shown[3].contains("<b>"), "the same part: {shown:?}");
            assert!(shown.iter().all(|row| row.width() <= usize::from(width)));
        }
    }

    #[test]
    fn questions_keep_their_keys_at_any_width() {
        let mut app = app("<r/>", 80, 24);
        press(&mut app, &[Enter, Char('s'), Enter, Char('q')]);
        let mut bottom = |width| screen(&mut app, width, 24)[23].clone();
        assert_eq!(
            bottom(80),
            " a.xml has unsaved changes.  s save and quit  d discard  esc stay"
        );
        assert_eq!(bottom(50), " s save and quit  d discard  esc stay");
        assert_eq!(bottom(30), " s save  d discard  esc");
        assert_eq!(
            screen(&mut app, 30, 4)[0],
            "s save  d discard  esc",
            "also when the window is too small"
        );
    }

    #[test]
    fn a_search_shows_its_bar_its_count_and_the_found_letters() {
        let mut app = app(BOOKS, 80, 14);
        press(&mut app, &[Char('/')]);
        assert_eq!(
            screen(&mut app, 80, 14)[2]
                .split('│')
                .next()
                .unwrap()
                .trim(),
            "/"
        );
        type_text(&mut app, "book");
        let tree = |app: &mut App, row: usize| {
            let row = screen(app, 80, 14).remove(row);
            row.split('│').next().unwrap().trim_end().to_string()
        };
        let bar = tree(&mut app, 2);
        assert!(bar.starts_with(" /book ") && bar.ends_with(" -/1"), "{bar}");
        let mut terminal = Terminal::new(TestBackend::new(80, 14)).unwrap();
        terminal.draw(|frame| draw(frame, &mut app)).unwrap();
        terminal.backend_mut().assert_cursor_position((6, 2));
        assert_eq!(
            screen(&mut app, 80, 14)[13],
            " enter go to match  tab filter on  esc clear"
        );
        press(&mut app, &[Tab]);
        assert!(tree(&mut app, 2).ends_with(" 1/1  filter"));
        assert_eq!(tree(&mut app, 3), " ▾ <catalog>");
        assert_eq!(tree(&mut app, 4), "   ▸ <book id=\"b1\" lang=\"en\">");
        assert_eq!(tree(&mut app, 5), "");
        press(&mut app, &[Enter]);
        assert!(tree(&mut app, 2).ends_with(" 1/1  filter"));
        let keys = &screen(&mut app, 80, 14)[13];
        assert!(keys.contains("n N next, previous  f filter off  esc clear"));

        press(&mut app, &[Char('/')]);
        type_text(&mut app, "x");
        assert!(tree(&mut app, 2).ends_with(" no match  filter"));
        press(&mut app, &[Esc, Char('C')]);
        assert_eq!(tree(&mut app, 2), " DOCUMENT TREE   comments hidden");
    }

    #[test]
    fn found_letters_stand_out_without_color_in_every_row() {
        let mut app = app("<r><ab/><cab/></r>", 80, 10);
        app.palette.color = false;
        press(&mut app, &[Char('/'), Char('A'), Char('b'), Enter]);
        // "   <ab>" is selected on row 4, "   <cab>" is on row 5.
        for (keys, selected) in [(&[][..], Modifier::REVERSED), (&[Tab], Modifier::BOLD)] {
            press(&mut app, keys);
            let shown = buffer(&mut app, 80, 10);
            let style = |x: u16, y: u16| shown[(x, y)].modifier;
            assert_eq!(shown[(6, 4)].symbol(), "a");
            assert!(style(5, 4).contains(selected));
            assert_ne!(style(5, 4), style(6, 4), "selected");
            assert_eq!(style(5, 4), style(8, 4));
            assert_eq!(style(6, 5), Modifier::empty(), "c");
            assert_eq!(style(7, 5), Modifier::BOLD | Modifier::UNDERLINED);
            assert_eq!(style(8, 5), style(7, 5));
            assert_eq!(style(9, 5), Modifier::empty());
        }
    }

    /// A letter for each cell of a row up to `width`: `b`lue, `g`reen,
    /// `d`im, `c`yan, `r`eversed, or `.`; capitals are bold or italic.
    fn looks(app: &mut App, width: u16, row: u16) -> String {
        let shown = buffer(app, width, 12);
        let look = |x| {
            let cell = &shown[(x, row)];
            let look = match cell.fg {
                _ if cell.modifier.contains(Modifier::REVERSED) => 'r',
                Color::Blue => 'b',
                Color::Green => 'g',
                Color::Cyan => 'c',
                _ if cell.modifier.contains(Modifier::DIM) => 'd',
                _ => '.',
            };
            match cell.modifier.intersects(Modifier::BOLD | Modifier::ITALIC) {
                true => look.to_ascii_uppercase(),
                false => look,
            }
        };
        (0..width).map(look).collect()
    }

    #[test]
    fn an_element_row_has_syntax_colors() {
        let mut app = app("<r><!--c--><ab 名=\"xyz\">t</ab></r>", 40, 12);
        let row = |app: &mut App, y| looks(app, 40, y);
        // ` ▾ <ab 名="xyz">` on row 5, `<r>` is selected.
        assert_eq!(
            screen(&mut app, 40, 12)[5].trim_end(),
            "   ▸ <ab 名=\"xyz\">"
        );
        assert_eq!(row(&mut app, 3).trim_end_matches('r'), "");
        assert!(row(&mut app, 4).starts_with(".....DDDDDDDD."));
        assert!(row(&mut app, 5).starts_with(".....dbb...dgggggd."));
        press(&mut app, &[Char('/'), Char('y'), Char('z')]);
        assert!(row(&mut app, 5).starts_with(".....dbb...dggCCgd."));
        press(&mut app, &[Esc]);
        app.palette.color = false;
        assert!(row(&mut app, 5).starts_with("..................."));
    }

    #[test]
    fn a_cut_row_keeps_its_syntax_colors() {
        let text = format!("<r><ab c=\"{}\"/></r>", "一".repeat(50));
        let mut app = app(&text, 40, 12);
        let row = screen(&mut app, 40, 12)[4].trim_end().to_string();
        assert!(row.ends_with('…'), "{row}");
        let looks = looks(&mut app, 40, 4);
        assert!(looks.starts_with(".....dbb..dgg.g.g.g"), "{looks}");
    }

    #[test]
    fn a_line_of_the_text_has_syntax_colors() {
        let mut app = app("<r>\n<a b='1'>t</a>  \n<!-- c\n--></r>", 40, 12);
        press(&mut app, &[Char('x')]);
        let row = |app: &mut App, y| looks(app, 40, y)[2..].trim_end_matches('.').to_string();
        assert_eq!(row(&mut app, 4), "db..dgggd.ddbd");
        assert_eq!(row(&mut app, 5), "DDDDDD");
        assert_eq!(row(&mut app, 6), "DDDddbd");
        app.on_key(KeyEvent::new(Down, KeyModifiers::SHIFT));
        app.on_key(KeyEvent::new(Right, KeyModifiers::SHIFT));
        assert!(row(&mut app, 4).starts_with("rb..d"));
        app.palette.color = false;
        assert_eq!(row(&mut app, 5), "");
    }

    #[test]
    fn several_selected_nodes_are_marked_with_what_is_in_them() {
        let mut app = app("<r><a/><b><c/></b><d/></r>", 80, 10);
        press(&mut app, &[Down]);
        app.on_key(KeyEvent::new(Down, KeyModifiers::SHIFT));
        let rows = screen(&mut app, 80, 10);
        assert!(rows[3].ends_with("│ 2 selected"), "{rows:#?}");
        let keys = " shift+↑↓ select  X cut  c copy  t wrap  d delete";
        assert!(rows[9].starts_with(keys), "{rows:#?}");
        let buffer = buffer(&mut app, 80, 10);
        let marked = |y| buffer[(1, y)].modifier.contains(Modifier::REVERSED);
        assert_eq!(
            [3, 4, 5, 6, 7].map(marked),
            [false, true, true, true, false]
        );
    }

    #[test]
    fn a_text_of_only_white_space_shows_signs() {
        let xml = "<r xml:space=\"preserve\">\r\n\t <a/> <b/><![CDATA[  ]]></r>";
        let rows = after(xml, &[], 40, 10);
        assert_eq!(rows[4].trim_end(), "     ↵→·");
        assert_eq!(rows[6].trim_end(), "     ·");
        assert_eq!(rows[8].trim_end(), "     CDATA ··");
        let found = after(xml, &[Char('/'), Char(' ')], 40, 10);
        assert!(found[2].ends_with("1/4"), "{found:#?}");
    }

    #[test]
    fn found_places_follow_the_text_when_it_is_cut() {
        let places = |text: &str, width, wanted: &[Range<usize>]| {
            let (out, places) = fit_places(text, width, wanted);
            let found = places.iter().map(|p| out[p.clone()].to_string());
            (out.clone(), found.collect::<Vec<_>>())
        };
        let check = |text: &str, width, wanted: &str, out: &str, found: &[&str]| {
            let wanted: Vec<_> = text
                .match_indices(wanted)
                .map(|(at, found)| at..at + found.len())
                .collect();
            let found = found.iter().map(|f| f.to_string()).collect();
            assert_eq!(places(text, width, &wanted), (out.to_string(), found));
        };
        check("abcab", 9, "ab", "abcab", &["ab", "ab"]);
        check("abcabc", 5, "abc", "abca…", &["abca"]);
        check("abcdef", 3, "ef", "ab…", &[]);
        check("\n  a\n\tb", 9, "a\n\tb", "a b", &["a b"]);
        check("一二三", 5, "二三", "一二…", &["二"]);
    }

    #[test]
    fn a_narrow_window_searches_in_the_tree() {
        let rows = after(BOOKS, &[Tab, Char('/'), Char('t')], 40, 10);
        assert!(
            rows[2].starts_with(" /t ") && rows[2].ends_with("-/6"),
            "{rows:#?}"
        );
        assert_eq!(rows[9], " enter go to match  esc clear");
    }

    #[test]
    fn a_long_text_wraps_and_shows_its_position() {
        let text = "one two three four five six seven eight nine ten ".repeat(5);
        let xml = format!("<r><a>{text}</a></r>");
        let rows = after(&xml, &[Down, Right, Down, Tab, Down], 80, 10);
        assert_eq!(rows[1], " r › a › text");
        assert!(rows[3].ends_with("│ six seven eight nine ten"), "{rows:#?}");
        assert!(rows[5].contains('…'), "{rows:#?}");
        assert!(rows[9]
            .starts_with(" ↑↓ scroll  enter edit  a add  esc tree  i hide detail  ? keys  q quit"));
        assert!(rows[9].ends_with(" 2-7/10"), "{rows:#?}");
    }

    #[test]
    fn a_narrow_window_shows_one_region() {
        let rows = after(BOOKS, &[End, Up, Up, Up], 40, 10);
        assert_eq!(rows[2], " DOCUMENT TREE");
        assert!(!rows.concat().contains("DETAIL PANEL"));
        assert_eq!(rows[9], " ↑↓ move  enter edit  ? keys  q quit");
        let rows = after(BOOKS, &[End, Up, Up, Up, Tab], 40, 10);
        assert_eq!(rows[2], " DETAIL PANEL");
        assert_eq!(rows[3], " tag   book");
        assert_eq!(rows[9], " ↑↓ choose  enter edit  ? keys  q quit");
    }

    #[test]
    fn a_hidden_detail_panel_leaves_the_tree_the_whole_width() {
        let rows = after(BOOKS, &[Char('i')], 80, 10);
        assert!(!rows.concat().contains('│'));
        assert_eq!(
            rows[9],
            " ↑↓ move  enter edit  a insert  d delete  tab detail  / search  ? keys  q quit"
        );
    }

    #[test]
    fn focus_is_strong_and_the_other_region_keeps_a_weak_row() {
        let mut app = app(BOOKS, 80, 10);
        let row = |buffer: &Buffer, x| buffer[(x, 3)].style();
        let shown = buffer(&mut app, 80, 10);
        for x in [0, 52] {
            assert!(row(&shown, x).add_modifier.contains(Modifier::REVERSED));
        }
        assert!(!row(&shown, 54).add_modifier.contains(Modifier::REVERSED));
        press(&mut app, &[Tab]);
        let shown = buffer(&mut app, 80, 10);
        assert!(!row(&shown, 0).add_modifier.contains(Modifier::REVERSED));
        assert!(row(&shown, 0).add_modifier.contains(Modifier::BOLD));
        assert!(shown[(60, 2)].modifier.contains(Modifier::REVERSED));
    }

    #[test]
    fn no_color_uses_reverse_video_alone() {
        let mut app = app(BOOKS, 80, 10);
        app.palette.color = false;
        let shown = buffer(&mut app, 80, 10);
        assert!(shown[(0, 3)].modifier.contains(Modifier::REVERSED));
        assert!(shown
            .content()
            .iter()
            .all(|cell| cell.fg == Color::Reset && cell.bg == Color::Reset));
    }

    #[test]
    fn tiny_windows_do_not_panic() {
        for (width, height) in [(0, 0), (1, 1), (19, 5), (20, 6), (59, 6), (60, 6)] {
            let mut app = app(BOOKS, 80, 24);
            press(&mut app, &[End, Tab, Down]);
            buffer(&mut app, width, height);
            press(&mut app, &[Down, Left, PageUp, Char('i'), Tab]);
            buffer(&mut app, width, height);
            press(&mut app, &[Enter, Char('<'), Enter]);
            buffer(&mut app, width, height);
            press(&mut app, &[Esc, Tab, End, Enter, Char(' '), Enter]);
            buffer(&mut app, width, height);
            press(&mut app, &[Esc, Esc, Char('a'), Char('<'), Enter]);
            buffer(&mut app, width, height);
            press(&mut app, &[Esc, Char('/'), Char('e'), Tab]);
            buffer(&mut app, width, height);
            press(&mut app, &[Char('é'), Char('一'), Char('一'), Enter]);
            buffer(&mut app, width, height);
            press(&mut app, &[Esc, Char('?'), End]);
            buffer(&mut app, width, height);
        }
        assert_eq!(after(BOOKS, &[], 19, 5)[0], "too small");
    }

    #[test]
    fn deep_rows_keep_half_the_width_for_text() {
        let xml = format!("{}<x/>{}", "<d>".repeat(60), "</d>".repeat(60));
        let rows = after(&xml, &[End], 40, 10);
        assert!(rows[8].ends_with("  <x>"), "{rows:#?}");
    }

    #[test]
    fn fit_cuts_by_display_width() {
        assert_eq!(fit("abc", 3), "abc");
        assert_eq!(fit("abcd", 3), "ab…");
        assert_eq!(fit("一二三", 6), "一二三");
        assert_eq!(fit("一二三", 5), "一二…");
        assert_eq!(fit("一二三", 4), "一…");
        assert_eq!(fit("ab", 0), "");
        assert_eq!(fit("\r\n  a  b\r\n\tc\n", 9), "a  b c");
        assert_eq!(fit(" a ", 9), " a ");
    }

    #[test]
    fn wrap_breaks_at_lines_then_spaces_then_words() {
        assert_eq!(wrap("", 5), [""]);
        assert_eq!(wrap("a\r\nb\rc\n", 5), ["a", "b", "c", ""]);
        assert_eq!(wrap("ab cd ef", 5), ["ab cd", "ef"]);
        assert_eq!(wrap("ab cdef", 5), ["ab ", "cdef"]);
        assert_eq!(wrap("abcdefgh", 3), ["abc", "def", "gh"]);
        assert_eq!(wrap("一二三", 5), ["一二", "三"]);
        assert_eq!(wrap("    abcd", 5), ["    a", "bcd"]);
    }

    #[test]
    fn breadcrumb_folds_its_middle() {
        let labels = ["catalog", "book", "notes", "text"];
        assert_eq!(breadcrumb(&labels, 40).0, "catalog › book › notes › text");
        assert_eq!(breadcrumb(&labels, 28).0, "catalog › … › notes › text");
        assert_eq!(breadcrumb(&labels, 20).0, "catalog › … › text");
        assert_eq!(breadcrumb(&labels, 12).0, "… › text");
        assert_eq!(breadcrumb(&labels, 7).0, "… › te…");
        assert_eq!(breadcrumb(&["catalog"], 4).0, "cat…");
    }

    /// Key to drawn frame on a 10 MB file, the spec's 50 ms target. Needs
    /// `--release`.
    #[test]
    #[ignore = "speed check: run with --release -- --ignored --nocapture"]
    fn a_key_on_a_10_mb_file_draws_within_50_ms() {
        let mut xml = String::from("<r>\n");
        while xml.len() < 10_000_000 {
            xml.push_str("  <book id=\"b1\" lang=\"en\">\n    <title>Example</title>\n    <price currency=\"USD\">9.99</price>\n  </book>\n");
        }
        xml.push_str("</r>\n");
        let mut app = app(&xml, 80, 24);
        let mut terminal = Terminal::new(TestBackend::new(80, 24)).unwrap();
        // Each key is timed from the same place: `before` runs first, untimed.
        for (name, before, code) in [
            ("Down at the top", Home, Down),
            ("End", Home, End),
            ("Up at the end", End, Up),
            ("PageUp at the end", End, PageUp),
            ("to a far parent", End, Left),
            ("fold the root", Home, Char(' ')),
        ] {
            let mut times: Vec<_> = (0..11)
                .map(|_| {
                    press(&mut app, &[before]);
                    let start = std::time::Instant::now();
                    press(&mut app, &[code]);
                    terminal.draw(|frame| draw(frame, &mut app)).unwrap();
                    start.elapsed()
                })
                .collect();
            times.sort();
            println!("{name}: median {:?}, worst {:?}", times[5], times[10]);
            assert!(times[5].as_millis() < 50, "{name}");
        }
        // Looking for something: everywhere, nowhere, and with the filter.
        let looks: [(&str, &[KeyCode], &[KeyCode]); 10] = [
            ("type a letter", &[Home, Char('/')], &[Char('e')]),
            (
                "type a second letter",
                &[Home, Char('/'), Char('x')],
                &[Char('a')],
            ),
            ("type, filtered", &[End, Char('f'), Char('e')], &[Char('x')]),
            (
                "type, filtered, none",
                &[Home, Char('f'), Char('z')],
                &[Char('z')],
            ),
            (
                "next match",
                &[Home, Char('/'), Char('9'), Enter],
                &[Char('n')],
            ),
            (
                "last match",
                &[Home, Char('/'), Char('9'), Enter],
                &[Char('N')],
            ),
            (
                "filter on",
                &[End, Char('/'), Char('9'), Enter],
                &[Char('f')],
            ),
            (
                "filter off",
                &[End, Char('f'), Char('9'), Enter],
                &[Char('f')],
            ),
            (
                "end the search",
                &[End, Char('f'), Char('9'), Enter],
                &[Esc],
            ),
            (
                "hide comments",
                &[Home, Char('/'), Char('9'), Enter],
                &[Char('C')],
            ),
        ];
        for (name, before, keys) in looks {
            let mut times: Vec<_> = (0..11)
                .map(|_| {
                    press(&mut app, before);
                    let start = std::time::Instant::now();
                    press(&mut app, keys);
                    terminal.draw(|frame| draw(frame, &mut app)).unwrap();
                    let time = start.elapsed();
                    press(&mut app, &[Esc]);
                    time
                })
                .collect();
            times.sort();
            println!("{name}: median {:?}, worst {:?}", times[5], times[10]);
            assert!(times[5].as_millis() < 50, "{name}");
        }
        // Edits in view, on the first and the last child of the root: plain,
        // during a search that finds one Node in four, and with the filter.
        let (first, last) = (&[Home, Right, Down][..], &[End, Up][..]);
        let search = &[Esc, Char('/'), Char('i'), Char('d'), Enter][..];
        for (place, view, to_place) in [
            ("first", &[][..], first),
            ("last", &[], last),
            ("first, searching", search, first),
            ("last, searching", &[], last),
            ("first, filtered", &[Char('f')], first),
            ("last, filtered", &[], &[End]),
        ] {
            press(&mut app, view);
            press(&mut app, to_place);
            let edits = [
                ("edit a tag", &[Enter][..], &[Char('x'), Enter][..]),
                ("delete a Node", &[], &[Char('d')]),
                ("undo", &[], &[Char('z')]),
                ("redo", &[], &[Char('y')]),
            ];
            let mut times = [const { Vec::new() }; 4];
            for _ in 0..11 {
                for (times, (name, before, keys)) in times.iter_mut().zip(edits) {
                    press(&mut app, before);
                    let start = std::time::Instant::now();
                    press(&mut app, keys);
                    terminal.draw(|frame| draw(frame, &mut app)).unwrap();
                    times.push(start.elapsed());
                    assert_eq!(app.notice, None, "{name}");
                }
            }
            for (times, (name, ..)) in times.iter_mut().zip(edits) {
                times.sort();
                println!(
                    "{name}, {place}: median {:?}, worst {:?}",
                    times[5], times[10]
                );
                assert!(times[5].as_millis() < 50, "{name}, {place}");
            }
        }
        // The whole tree at once, and what follows with every row shown.
        press(&mut app, &[Char('f'), Esc]);
        for (name, before, keys) in [
            ("open all", &[Char('0'), Home][..], &[Char('9')][..]),
            ("close all", &[Char('9'), End, Up], &[Char('0')]),
            ("open a level", &[Char('0'), Home], &[Char('1')]),
            ("close a level", &[Char('9'), End, Up], &[Char('2')]),
            ("End, all open", &[Char('9'), Home], &[End]),
            ("Up, all open", &[End], &[Up]),
            ("delete, all open", &[End, Up], &[Char('d')]),
            ("undo, all open", &[Char('d')], &[Char('z')]),
            ("wrap", &[Home, Right, Down], &[Char('t'), Char('w'), Enter]),
            ("unwrap", &[Char('t'), Char('w'), Enter], &[Char('T')]),
        ] {
            let mut times: Vec<_> = (0..11)
                .map(|_| {
                    press(&mut app, before);
                    let start = std::time::Instant::now();
                    press(&mut app, keys);
                    terminal.draw(|frame| draw(frame, &mut app)).unwrap();
                    start.elapsed()
                })
                .collect();
            times.sort();
            println!("{name}: median {:?}, worst {:?}", times[5], times[10]);
            assert!(times[5].as_millis() < 50, "{name}");
        }
    }

    #[test]
    #[ignore = "speed check: run with --release -- --ignored --nocapture"]
    fn problems_of_a_10_mb_file_draw_within_50_ms() {
        let book = |i: usize| {
            format!("  <book id=\"b{i}\">\n    <title>Example</title>\n    <price currency=\"USD\">9.99</price>\n  </book>\n")
        };
        let short = |i: usize| format!("  <b id=\"n{i}\"><t>x</t></b>\n");
        let kinds: [(&str, &dyn Fn(usize) -> String); 2] = [("books", &book), ("short", &short)];
        for (file, element) in kinds {
            let mut xml = String::from("<r>\n");
            for i in 0.. {
                if xml.len() > 10_000_000 {
                    break;
                }
                xml += &element(i / 2);
            }
            xml += "</r>\n";
            let mut app = checked(&xml, 80, 24);
            let mut terminal = Terminal::new(TestBackend::new(80, 24)).unwrap();
            println!("{file}: {} Problems", app.found().total);
            press(&mut app, &[Char('/')]);
            type_text(&mut app, "id=");
            press(&mut app, &[Enter, Char('p')]);
            for (name, before, code) in [
                ("the check", &[Home][..], None),
                ("down in the list", &[Home], Some(Down)),
                ("the last one", &[Home], Some(End)),
                ("the first one", &[End], Some(Home)),
                ("a last match, to compare", &[Tab, Home], Some(Char('N'))),
            ] {
                let mut times: Vec<_> = (0..11)
                    .map(|_| {
                        press(&mut app, before);
                        let start = std::time::Instant::now();
                        match code {
                            Some(code) => press(&mut app, &[code]),
                            None => app.check(),
                        }
                        terminal.draw(|frame| draw(frame, &mut app)).unwrap();
                        start.elapsed()
                    })
                    .collect();
                times.sort();
                println!("{name}: median {:?}, worst {:?}", times[5], times[10]);
                // Twice as many rows in the other file.
                assert!(file == "short" || times[5].as_millis() < 50, "{name}");
                app.focus = Focus::Problems;
            }
        }
    }

    #[test]
    #[ignore = "speed check: run with --release -- --ignored --nocapture"]
    fn a_key_in_the_raw_pane_of_a_10_mb_file_draws_within_50_ms() {
        let book =
            "  <book id=\"b1\">\n    <title>Example</title>\n    <price>9.99</price>\n  </book>\n";
        let lines = format!("<r>\n{}</r>\n", book.repeat(10_000_000 / book.len()));
        let one_line = lines.replace('\n', "");
        let wide = one_line.replace("Example", "一");
        for (file, xml) in [
            ("lines", lines),
            ("one line", one_line),
            ("one line, wide", wide),
        ] {
            let start = std::time::Instant::now();
            let mut app = app(&xml, 80, 24);
            println!("{file}: open {:?}", start.elapsed());
            let mut terminal = Terminal::new(TestBackend::new(80, 24)).unwrap();
            for place in [Home, End] {
                let mut times = std::collections::BTreeMap::<&str, Vec<_>>::new();
                for _ in 0..11 {
                    press(&mut app, &[Char('x')]);
                    app.on_key(KeyEvent::new(place, KeyModifiers::CONTROL));
                    // Into the root: after its first tag, or before its last.
                    let (inward, away, back) = match place {
                        Home => (&[Right; 3][..], Down, Up),
                        _ if file == "lines" => (&[Left; 5][..], Up, Down),
                        _ => (&[Left; 4][..], Up, Down),
                    };
                    press(&mut app, inward);
                    terminal.draw(|frame| draw(frame, &mut app)).unwrap();
                    let mut key = |app: &mut App, name, code, modifiers| {
                        let start = std::time::Instant::now();
                        app.on_key(KeyEvent::new(code, modifiers));
                        terminal.draw(|frame| draw(frame, app)).unwrap();
                        times.entry(name).or_default().push(start.elapsed());
                    };
                    let (none, control) = (KeyModifiers::NONE, KeyModifiers::CONTROL);
                    key(&mut app, "move", away, none);
                    key(&mut app, "move", back, none);
                    key(&mut app, "type", Char('x'), none);
                    key(&mut app, "type", Backspace, none);
                    // A new Node between two tags.
                    app.on_paste("<n/>");
                    key(&mut app, "undo typing", Char('z'), control);
                    key(&mut app, "redo typing", Char('r'), control);
                    key(&mut app, "ask", Esc, none);
                    key(&mut app, "apply, show the tree", Char('a'), none);
                    assert_eq!((app.raw_pane().is_none(), &app.notice), (true, &None));
                    key(&mut app, "undo the apply", Char('z'), none);
                    assert!(!app.unsaved());
                }
                for (name, times) in &mut times {
                    times.sort();
                    let (median, worst) = (times[times.len() / 2], times[times.len() - 1]);
                    println!("{file}, {place:?}, {name}: median {median:?}, worst {worst:?}");
                    assert!(median.as_millis() < 50, "{file}, {name}");
                }
            }
        }
    }
}
