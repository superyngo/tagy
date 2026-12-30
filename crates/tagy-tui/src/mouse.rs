//! What the mouse does. It acts on the places of the last drawn frame, which
//! `ui::draw` has put in [`App::hits`].

use std::time::{Duration, Instant};

use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::crossterm::event::{MouseButton, MouseEvent, MouseEventKind};
use ratatui::layout::{Position, Rect};
use tagy_core::{Intent, NodeId};

use super::{App, Focus};
use crate::field::{Field, Target};
use crate::raw;
use crate::ui::{self, Part};

/// Rows or columns a wheel moves.
const STEP: usize = 3;

/// Two presses on one thing within this time are a double click.
const DOUBLE: Duration = Duration::from_millis(400);

/// What is drawn at a place. Each names what it stands for, not where it is
/// in a list, which may change before the press is handled.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hit {
    /// The tree with its title, for the wheel.
    Tree,
    TreeTitle,
    Row(NodeId),
    /// `▸▾` of a row.
    Mark(NodeId),
    Crumb(NodeId),
    /// The number of Problems in the title row.
    Count,
    /// The Detail panel with its title.
    Detail,
    /// A line of the panel; `true` where its value is.
    Part(NodeId, Part, bool),
    /// Where the open field's text is.
    Field,
    Divider,
    Raw,
    Problems,
    Problem(usize),
    Repair,
    KeysWindow,
    /// A label of the bottom row that names a key.
    Key(KeyCode, KeyModifiers),
}

/// What lasts from a press to the release.
#[derive(Debug, Clone, Copy)]
pub enum Drag {
    /// With the width asked for before the drag.
    Divider { original: Option<u16> },
    /// Selects text in the Raw pane.
    Text,
}

impl App {
    pub fn on_mouse(&mut self, mouse: MouseEvent, now: Instant) {
        // Unseen in a window that is too small.
        if self.areas.is_none() {
            return;
        }
        let at = Position::new(mouse.column, mouse.row);
        match mouse.kind {
            MouseEventKind::Drag(MouseButton::Left) => return self.drag(at),
            MouseEventKind::Moved => return,
            _ => {}
        }
        self.apply_drag();
        match mouse.kind {
            MouseEventKind::Down(button) => {
                // A release that never came.
                self.end_drag();
                self.notice = None;
                if button == MouseButton::Left {
                    self.press(at, mouse.modifiers, now);
                }
            }
            MouseEventKind::Up(MouseButton::Left) => self.end_drag(),
            MouseEventKind::ScrollUp => self.wheel(at, false, false),
            MouseEventKind::ScrollDown => self.wheel(at, true, false),
            MouseEventKind::ScrollLeft => self.wheel(at, false, true),
            MouseEventKind::ScrollRight => self.wheel(at, true, true),
            _ => {}
        }
    }

    pub fn dragging(&self) -> bool {
        self.drag.is_some()
    }

    fn hit(&self, at: Position) -> Option<(Rect, Hit)> {
        let under = |(area, _): &&(Rect, Hit)| area.contains(at);
        self.hits.iter().rev().find(under).copied()
    }

    fn press(&mut self, at: Position, modifiers: KeyModifiers, now: Instant) {
        let last = self.last_click.take();
        let Some((area, hit)) = self.hit(at) else {
            // Nothing there, but it is elsewhere than the field.
            self.settle();
            return;
        };
        if let Hit::Key(code, modifiers) = hit {
            self.on_key(KeyEvent::new(code, modifiers));
            return;
        }
        // Modal: only its answers.
        if self.question.is_some() || self.keys_top.is_some() || self.repair().is_some() {
            return;
        }
        if hit == Hit::Field {
            if let Some(field) = &mut self.field {
                field.click(at.x - area.x, at.y - area.y);
            }
            return;
        }
        // The title row of an open search bar is part of it.
        let searching = |field: &Field| field.target == Target::Search;
        if hit == Hit::TreeTitle && self.field.as_ref().is_some_and(searching) {
            return;
        }
        if !self.settle() {
            return;
        }
        let double = |what| last.is_some_and(|(it, then)| it == what && now - then < DOUBLE);
        match hit {
            Hit::Row(id) => {
                self.focus = Focus::Tree;
                self.scrolled = false;
                if modifiers.contains(KeyModifiers::SHIFT) {
                    self.edit(Intent::SelectTo(id));
                } else if double(hit) {
                    if self.selection().is_some_and(|s| s.id == id) && self.fold().is_some() {
                        self.toggle();
                    }
                } else {
                    self.last_click = Some((hit, now));
                    self.select(id);
                }
            }
            Hit::Mark(id) => {
                // The view stays where it is.
                self.scrolled = true;
                let _ = self.session.dispatch(Intent::ToggleCollapse(id));
                self.refresh();
            }
            Hit::TreeTitle if self.search().is_some() => {
                self.scrolled = false;
                self.open_search();
            }
            Hit::Crumb(id) => {
                self.focus = Focus::Tree;
                self.scrolled = false;
                self.edit(Intent::SelectNode(id));
            }
            Hit::Count if self.raw_pane().is_none() => {
                self.scrolled = false;
                if self.show_problems {
                    self.show_problems = false;
                    self.focus = Focus::Tree;
                    self.refresh();
                } else {
                    self.open_problems();
                }
            }
            Hit::Detail if self.several().is_none() => self.focus_detail(),
            Hit::Part(id, part, value) if self.several().is_none() => {
                if self.selection().is_some_and(|s| s.id != id) {
                    // Saving the field has selected another Node.
                    self.select(id);
                    // The save may have taken it away.
                    if self.selection().is_some_and(|s| s.id != id) {
                        return;
                    }
                }
                self.focus_detail();
                let found = self.detail.parts.iter().position(|p| p.0 == part);
                if let Some(index) = found {
                    self.choose_part(index);
                    match part {
                        _ if value => self.open_part(index),
                        Part::Attribute(attribute) if !self.session.has_fixed_names() => {
                            self.open_name(id, attribute);
                        }
                        _ => {}
                    }
                }
            }
            Hit::Divider => {
                if double(hit) {
                    self.set_width(None);
                } else {
                    self.last_click = Some((hit, now));
                    self.drag = Some(Drag::Divider {
                        original: self.detail_width,
                    });
                }
            }
            Hit::Raw if at.y > area.y => {
                let line = self.raw.top + usize::from(at.y - area.y - 1);
                let extend = modifiers.contains(KeyModifiers::SHIFT);
                self.place_caret(area, line, at.x, extend);
                self.drag = Some(Drag::Text);
            }
            Hit::Problem(index) => {
                self.focus = Focus::Problems;
                self.scrolled = false;
                self.select_problem(index);
            }
            _ => {}
        }
    }

    /// The tree stays where the wheel has left it: the selection is the same.
    fn focus_detail(&mut self) {
        self.focus = Focus::Detail;
        self.refresh();
    }

    /// Before a press elsewhere: what is typed is saved, or the field is
    /// closed. `false` when it is refused; then the field stays.
    fn settle(&mut self) -> bool {
        if self.question.is_some() {
            return true;
        }
        while let Some(field) = &mut self.field {
            field.error = None;
            let (target, changed) = (field.target.clone(), field.changed());
            if target == Target::Search {
                match field.text().is_empty() {
                    true => self.end_search(),
                    false => self.close_field(),
                }
                continue;
            }
            let new = matches!(&target, Target::Value(name) if !self.has_attribute(name));
            if !new && !changed {
                self.close_field();
                continue;
            }
            self.submit();
            if self
                .field
                .as_ref()
                .is_some_and(|field| field.error.is_some())
            {
                return false;
            }
        }
        true
    }

    /// Puts the caret of the Raw pane at column `x` of `line`, and leaves the
    /// view where it is.
    fn place_caret(&mut self, area: Rect, line: usize, x: u16, extend: bool) {
        let Some(pane) = self.raw_pane() else {
            return;
        };
        let (caret, total) = (pane.caret, pane.total_lines);
        let Some(text) = self.session.raw_line(line.min(total.saturating_sub(1))) else {
            return;
        };
        let width = self.areas.as_ref().map_or(0, |areas| areas.raw_width());
        // Not past the last column that shows.
        let column =
            usize::from(x.saturating_sub(area.x + ui::MARGIN)).min(width.saturating_sub(1));
        let to = text.start + raw::offset_of(&text.text, self.raw.left + column);
        self.raw.click(caret, extend);
        self.scrolled = true;
        self.edit(Intent::MoveCaret(to));
    }

    fn drag(&mut self, at: Position) {
        match self.drag {
            // Only the last one of a batch counts: see `apply_drag`.
            Some(Drag::Divider { .. }) => self.drag_to = Some(at.x),
            Some(Drag::Text) => {
                let Some(area) = self.areas.as_ref().and_then(|areas| areas.tree) else {
                    return;
                };
                let (page, total) = match self.raw_pane() {
                    Some(pane) => (self.page(), pane.total_lines),
                    None => return,
                };
                let line = if at.y <= area.y {
                    self.raw.top = self.raw.top.saturating_sub(1);
                    self.raw.top
                } else if at.y >= area.bottom() {
                    let line = self.raw.top + page;
                    if line < total {
                        self.raw.top += 1;
                    }
                    line
                } else {
                    self.raw.top + usize::from(at.y - area.y - 1)
                };
                self.place_caret(area, line, at.x, true);
            }
            None => {}
        }
    }

    /// Moves the divider to where the drag is now.
    pub fn apply_drag(&mut self) {
        let Some(x) = self.drag_to.take() else {
            return;
        };
        let shown = self.areas.as_ref().and_then(|areas| areas.detail);
        let Some(shown) = shown else {
            return;
        };
        let wanted = self.size.width.saturating_sub(x.saturating_add(1));
        let width = ui::detail_width(self.size.width, Some(wanted));
        if width != shown.width {
            self.last_click = None;
            self.detail_width = Some(width);
            self.refresh();
        }
    }

    /// Ends a drag where it is.
    pub fn end_drag(&mut self) {
        self.apply_drag();
        match self.drag.take() {
            Some(Drag::Divider { original }) if original != self.detail_width => self.keep_panel(),
            Some(Drag::Text)
                if (self.raw_pane())
                    .is_some_and(|pane| self.raw.selected(pane.caret).is_none()) =>
            {
                self.raw.end_selection();
            }
            _ => {}
        }
    }

    /// `Esc` during a drag of the divider puts the width back.
    pub fn cancel_drag(&mut self) {
        if let Some(Drag::Divider { original }) = self.drag {
            (self.drag, self.drag_to) = (None, None);
            self.detail_width = original;
            self.refresh();
        }
    }

    /// Moves the view under the pointer: never the selection, the caret or the
    /// focus.
    fn wheel(&mut self, at: Position, down: bool, sideways: bool) {
        if self.question.is_some() {
            return;
        }
        let step = |top: usize, last: usize| match down {
            true => (top + STEP).min(last.max(top)),
            false => top.saturating_sub(STEP),
        };
        let under: Vec<Hit> = (self.hits.iter().rev())
            .filter(|(area, _)| area.contains(at))
            .map(|&(_, hit)| hit)
            .collect();
        for hit in under {
            match hit {
                Hit::KeysWindow if !sideways => {
                    if let Some(top) = self.keys_top {
                        self.keys_top = Some(step(top, self.keys_end()));
                    }
                }
                Hit::Repair if !sideways => {
                    if let Some(pane) = self.repair() {
                        let last = pane.total_rows.saturating_sub(self.repair_page());
                        self.repair_top = step(self.repair_top, last);
                        self.take_snapshot();
                    }
                }
                Hit::Tree | Hit::TreeTitle if !sideways => {
                    let last = self.snapshot.total_rows.saturating_sub(self.page());
                    self.top = step(self.top, last);
                    self.scrolled = true;
                    self.take_snapshot();
                }
                Hit::Field if !sideways => {
                    if let Some(field) = &mut self.field {
                        field.scroll(if down { STEP as i16 } else { -(STEP as i16) });
                    }
                }
                Hit::Detail if !sideways => {
                    self.detail_top = step(self.detail_top, self.detail_end());
                }
                Hit::Problems if !sideways => {
                    let page = self.areas.as_ref().map_or(0, |areas| areas.problems_page());
                    let last = self.found().total.saturating_sub(page);
                    self.problems_top = step(self.problems_top, last);
                    self.scrolled = true;
                    self.problems =
                        (self.session).problems(self.problems_top..self.problems_top + page);
                }
                Hit::Raw => self.wheel_text(down, sideways),
                _ => continue,
            }
            return;
        }
    }

    fn wheel_text(&mut self, down: bool, sideways: bool) {
        let Some(pane) = &self.snapshot.raw else {
            return;
        };
        self.scrolled = true;
        if sideways {
            let width = self.areas.as_ref().map_or(0, |areas| areas.raw_width());
            // Only while a line goes on beyond the last column that shows.
            let end = (self.raw.left + width).saturating_sub(1);
            let more =
                (pane.lines.iter()).any(|line| raw::offset_of(&line.text, end) < line.text.len());
            match down {
                true if more => self.raw.left += STEP,
                true => {}
                false => self.raw.left = self.raw.left.saturating_sub(STEP),
            }
        } else {
            let last = pane.total_lines.saturating_sub(self.page());
            self.raw.top = match down {
                true => (self.raw.top + STEP).min(last.max(self.raw.top)),
                false => self.raw.top.saturating_sub(STEP),
            };
            self.take_snapshot();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::tests::{app, app_of, chinese, press, type_text};
    use crate::app::Question;
    use ratatui::backend::TestBackend;
    use ratatui::buffer::Buffer;
    use ratatui::layout::Size;
    use ratatui::Terminal;
    use KeyCode::*;
    use MouseEventKind::Down as Press;
    use MouseEventKind::{ScrollDown, ScrollLeft, ScrollRight, ScrollUp, Up as Release};

    const LEFT: MouseButton = MouseButton::Left;
    const NESTED: &str = "<r><a x='1'><b/></a><c>text</c><!--end--></r>";

    fn draw(app: &mut App) -> Buffer {
        let size = app.size;
        let mut terminal = Terminal::new(TestBackend::new(size.width, size.height)).unwrap();
        terminal.draw(|frame| ui::draw(frame, app)).unwrap();
        terminal.backend().buffer().clone()
    }

    fn row_text(app: &mut App, y: u16) -> String {
        let buffer = draw(app);
        (0..app.size.width)
            .map(|x| buffer[(x, y)].symbol())
            .collect()
    }

    /// The first place drawn for what `wanted` accepts.
    fn place(app: &mut App, wanted: impl Fn(Hit) -> bool) -> Rect {
        draw(app);
        let found = app.hits.iter().find(|(_, hit)| wanted(*hit));
        found.expect("it is drawn").0
    }

    fn send(app: &mut App, kind: MouseEventKind, (column, row): (u16, u16), now: Instant) {
        let modifiers = KeyModifiers::NONE;
        let event = MouseEvent {
            kind,
            column,
            row,
            modifiers,
        };
        app.on_mouse(event, now);
        app.apply_drag();
        draw(app);
    }

    /// Each click is long after the one before, so that no two are a double.
    fn click_at(app: &mut App, at: (u16, u16)) {
        static CLICKS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
        let count = CLICKS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let now = Instant::now() + Duration::from_secs(count);
        send(app, Press(LEFT), at, now);
        send(app, Release(LEFT), at, now);
    }

    fn click(app: &mut App, wanted: impl Fn(Hit) -> bool) {
        let area = place(app, wanted);
        click_at(app, (area.right() - 1, area.y));
    }

    fn wheel(app: &mut App, kind: MouseEventKind, wanted: impl Fn(Hit) -> bool) {
        let area = place(app, wanted);
        send(app, kind, (area.x, area.y), Instant::now());
    }

    fn row_id(app: &App, number: usize) -> NodeId {
        app.visible_rows().find(|(n, _)| *n == number).unwrap().1.id
    }

    fn click_row(app: &mut App, number: usize) {
        let id = row_id(app, number);
        click(app, |hit| hit == Hit::Row(id));
    }

    /// The label of the bottom row that stands for this key.
    fn key(app: &mut App, code: KeyCode) {
        click(app, |hit| matches!(hit, Hit::Key(c, _) if c == code));
    }

    fn label(app: &App) -> &str {
        &app.selection().unwrap().breadcrumb.last().unwrap().label
    }

    fn many() -> App {
        let xml = format!("<r>{}</r>", "<a><b/></a>".repeat(40));
        app(&xml, 80, 14)
    }

    #[test]
    fn a_click_on_a_row_selects_it_and_focuses_the_tree() {
        let mut app = app(NESTED, 80, 14);
        press(&mut app, &[Tab]);
        click_row(&mut app, 3);
        assert_eq!((label(&app), app.focus), ("c", Focus::Tree));
    }

    #[test]
    fn the_mark_opens_and_closes_and_leaves_the_selection() {
        let mut app = app(NESTED, 80, 14);
        click_row(&mut app, 3);
        let a = row_id(&app, 1);
        for expected in [3, 4] {
            click(&mut app, |hit| hit == Hit::Mark(a));
            assert_eq!((app.snapshot.total_rows, label(&app)), (expected, "c"));
        }
        // All three columns of it.
        let mark = place(&mut app, |hit| hit == Hit::Mark(a));
        click_at(&mut app, (mark.x + 2, mark.y));
        assert_eq!(app.snapshot.total_rows, 3);
    }

    #[test]
    fn two_quick_clicks_open_or_close_a_row() {
        let mut app = app(NESTED, 80, 14);
        let a = row_id(&app, 1);
        let area = place(&mut app, |hit| hit == Hit::Row(a));
        let start = Instant::now();
        let at = (area.right() - 1, area.y);
        send(&mut app, Press(LEFT), at, start);
        send(
            &mut app,
            Press(LEFT),
            at,
            start + Duration::from_millis(500),
        );
        assert_eq!(app.snapshot.total_rows, 4, "too slow");
        send(
            &mut app,
            Press(LEFT),
            at,
            start + Duration::from_millis(600),
        );
        assert_eq!(app.snapshot.total_rows, 3);
        // A third click starts anew.
        send(
            &mut app,
            Press(LEFT),
            at,
            start + Duration::from_millis(700),
        );
        assert_eq!(app.snapshot.total_rows, 3);
    }

    #[test]
    fn a_shift_click_selects_up_to_the_row() {
        let mut app = app(NESTED, 80, 14);
        click_row(&mut app, 1);
        let to = row_id(&app, 3);
        let area = place(&mut app, |hit| hit == Hit::Row(to));
        let event = MouseEvent {
            kind: Press(LEFT),
            column: area.x + 8,
            row: area.y,
            modifiers: KeyModifiers::SHIFT,
        };
        app.on_mouse(event, Instant::now());
        assert_eq!(app.several().map(|several| several.count), Some(2));
    }

    #[test]
    fn the_wheel_moves_the_tree_and_a_key_brings_it_back() {
        let mut app = many();
        wheel(&mut app, ScrollUp, |hit| hit == Hit::Tree);
        assert_eq!(app.top, 0);
        wheel(&mut app, ScrollDown, |hit| hit == Hit::Tree);
        wheel(&mut app, ScrollDown, |hit| hit == Hit::TreeTitle);
        assert_eq!((app.top, app.selection().unwrap().row), (6, Some(0)));
        app.check();
        app.resize(Size::new(80, 15));
        assert_eq!(app.top, 6, "a check and a resize leave the view");
        press(&mut app, &[Down]);
        // Back to the selected row first, then down.
        assert_eq!((app.top, app.selection().unwrap().row), (0, Some(1)));
        for _ in 0..50 {
            wheel(&mut app, ScrollDown, |hit| hit == Hit::Tree);
        }
        assert_eq!(app.top, app.snapshot.total_rows - app.page());
        // What a key does is done to the row that was out of view.
        press(&mut app, &[Char(' ')]);
        assert_eq!((app.snapshot.total_rows, app.top), (80, 1));
    }

    #[test]
    fn the_search_bar_takes_clicks() {
        let mut app = app(NESTED, 80, 14);
        press(&mut app, &[Char('/')]);
        type_text(&mut app, "text");
        let bar = place(&mut app, |hit| hit == Hit::Field);
        click_at(&mut app, (bar.x + 2, bar.y));
        type_text(&mut app, "_");
        assert_eq!(
            app.field.as_ref().map(Field::text),
            Some("te_xt".into()),
            "the cursor is where the click was"
        );
        press(&mut app, &[Backspace]);
        click_row(&mut app, 1);
        assert!(app.field.is_none());
        assert_eq!(app.search().map(|s| s.text.as_str()), Some("text"));
        click(&mut app, |hit| hit == Hit::TreeTitle);
        assert_eq!(app.field.as_ref().map(Field::text), Some("text".into()));
    }

    #[test]
    fn the_number_of_problems_opens_and_closes_the_list() {
        let mut app = app("<r><a id='x'/><b id='x'/><c id='x'/></r>", 80, 14);
        app.check();
        click(&mut app, |hit| hit == Hit::Count);
        assert_eq!(app.focus, Focus::Problems);
        click(&mut app, |hit| hit == Hit::Problem(1));
        assert_eq!(
            (app.problem, label(&app), app.focus),
            (1, "b", Focus::Problems)
        );
        click(&mut app, |hit| hit == Hit::Count);
        assert_eq!((app.show_problems, app.focus), (false, Focus::Tree));
    }

    #[test]
    fn the_wheel_moves_the_problems_list_and_keeps_the_choice() {
        let xml = format!("<r>{}</r>", "<a id='x'/>".repeat(30));
        let mut app = app(&xml, 80, 24);
        app.check();
        press(&mut app, &[Char('p')]);
        wheel(&mut app, ScrollDown, |hit| hit == Hit::Problems);
        assert_eq!((app.problem, app.problems_top), (0, 3));
        assert!(row_text(&mut app, 22).contains('▲'));
        app.check();
        assert_eq!(app.problems_top, 3);
        press(&mut app, &[Down]);
        assert_eq!((app.problem, app.problems_top), (1, 0));
    }

    #[test]
    fn a_click_on_the_breadcrumb_selects_an_ancestor() {
        let mut app = chinese("<目錄><書籍><標題>x</標題></書籍></目錄>", 80, 14);
        press(&mut app, &[Char('9'), End, Tab]);
        let book = app.selection().unwrap().breadcrumb[1].id;
        let area = place(&mut app, |hit| hit == Hit::Crumb(book));
        assert_eq!(area.width, 4, "two wide letters");
        click_at(&mut app, (area.x + 3, area.y));
        assert_eq!((label(&app), app.focus), ("書籍", Focus::Tree));
    }

    #[test]
    fn a_folded_breadcrumb_has_places_for_what_shows() {
        let mut app = app(
            "<root><middle><inner><leaf/></inner></middle></root>",
            20,
            14,
        );
        press(&mut app, &[Char('9'), End]);
        draw(&mut app);
        let crumbs = (app.hits.iter()).filter(|(_, hit)| matches!(hit, Hit::Crumb(_)));
        for (area, hit) in crumbs.copied().collect::<Vec<_>>() {
            let text = row_text(&mut app, area.y);
            let shown: String = (text.chars().skip(area.x.into()))
                .take(area.width.into())
                .collect();
            let Hit::Crumb(id) = hit else { unreachable!() };
            let crumbs = &app.selection().unwrap().breadcrumb;
            let label = &crumbs.iter().find(|crumb| crumb.id == id).unwrap().label;
            assert_eq!(&shown, label, "{text}");
        }
    }

    fn part(part: Part, value: bool) -> impl Fn(Hit) -> bool {
        move |hit| matches!(hit, Hit::Part(_, p, v) if p == part && v == value)
    }

    #[test]
    fn a_name_and_a_value_in_the_detail_panel_are_edited() {
        let mut app = app(NESTED, 80, 14);
        click_row(&mut app, 1);
        click(&mut app, part(Part::Attribute(0), false));
        assert_eq!(app.focus, Focus::Detail);
        let name = |app: &App| app.field.as_ref().map(|field| field.target.clone());
        assert_eq!(name(&app), Some(Target::Name("x".into())));
        // Then the keys are for that Attribute.
        press(&mut app, &[Esc]);
        assert_eq!(app.focus, Focus::Detail);
        assert_eq!(app.chosen_part(), Some(Part::Attribute(0)));
        // A press elsewhere saves the name; the word "tag" is no name.
        click(&mut app, part(Part::Attribute(0), false));
        press(&mut app, &[Char('y')]);
        click(&mut app, part(Part::Content, false));
        assert!(app.field.is_none());
        assert!(app.session.serialize().contains("<a xy='1'>"));
        press(&mut app, &[Char('z')]);
        click(&mut app, part(Part::Attribute(0), true));
        assert_eq!(app.field.as_ref().map(Field::text), Some("1".into()));
        press(&mut app, &[Esc]);
        click(&mut app, part(Part::Add, true));
        let target = app.field.as_ref().map(|field| field.target.clone());
        assert_eq!(target, Some(Target::NewName));
        press(&mut app, &[Esc]);
        click_row(&mut app, 3);
        press(&mut app, &[Right, Down]);
        click(&mut app, part(Part::Content, true));
        assert_eq!(app.field.as_ref().map(Field::text), Some("text".into()));
        press(&mut app, &[Esc]);
        click_row(&mut app, 3);
        click(&mut app, |hit| hit == Hit::Detail);
        assert_eq!((app.focus, app.field.is_none()), (Focus::Detail, true));
    }

    #[test]
    fn a_name_of_markdown_is_only_chosen_by_a_click() {
        let mut app = app_of("a.md", "# One\n", 80, 14);
        click(&mut app, part(Part::Attribute(0), false));
        assert_eq!(app.chosen_part(), Some(Part::Attribute(0)));
        assert!(app.field.is_none());
        click(&mut app, part(Part::Attribute(0), true));
        assert_eq!(app.field.as_ref().map(Field::text), Some("1".into()));
    }

    #[test]
    fn a_trailing_comment_is_edited_by_a_click() {
        let mut app = app("<r><a x='1'/> <!--why--></r>", 80, 14);
        click_row(&mut app, 1);
        click(&mut app, part(Part::Comment, true));
        assert_eq!(app.field.as_ref().map(Field::text), Some("why".into()));
    }

    #[test]
    fn the_wheel_moves_the_detail_panel_without_the_focus() {
        let attributes: String = (0..30).map(|n| format!(" a{n}='v'")).collect();
        let mut app = app(&format!("<r{attributes}/>"), 80, 14);
        wheel(&mut app, ScrollDown, |hit| hit == Hit::Detail);
        assert_eq!((app.detail_top, app.focus), (3, Focus::Tree));
        wheel(&mut app, ScrollUp, |hit| hit == Hit::Detail);
        wheel(&mut app, ScrollUp, |hit| hit == Hit::Detail);
        assert_eq!(app.detail_top, 0);
    }

    #[test]
    fn a_click_in_the_field_places_the_cursor_and_the_wheel_scrolls_it() {
        let long: String = (0..40).map(|n| format!("line {n}\n")).collect();
        let mut app = app(&format!("<r>{long}</r>"), 80, 14);
        press(&mut app, &[Right]);
        click_row(&mut app, 1);
        press(&mut app, &[Enter]);
        let field = place(&mut app, |hit| hit == Hit::Field);
        for _ in 0..20 {
            wheel(&mut app, ScrollUp, |hit| hit == Hit::Field);
        }
        click_at(&mut app, (field.x + 4, field.y));
        type_text(&mut app, "_");
        let text = app.field.as_ref().map(Field::text).unwrap();
        assert!(text.starts_with("line_ 0\n"), "{text:?}");
    }

    #[test]
    fn a_click_elsewhere_saves_what_is_typed() {
        // Changed: saved, then the click is done.
        let mut app = app(NESTED, 80, 14);
        click_row(&mut app, 1);
        press(&mut app, &[Enter]);
        type_text(&mut app, "z");
        click_row(&mut app, 3);
        assert!(app.field.is_none() && app.unsaved());
        assert_eq!(label(&app), "c");

        // Unchanged: closed.
        press(&mut app, &[Char('z'), Enter]);
        click_row(&mut app, 1);
        assert!(app.field.is_none() && !app.unsaved());

        // Refused: the field stays and nothing else happens.
        press(&mut app, &[Enter]);
        type_text(&mut app, " <");
        click_row(&mut app, 3);
        assert!(app.field.as_ref().is_some_and(|f| f.error.is_some()));
        assert_eq!(label(&app), "a");
        press(&mut app, &[Esc]);

        // The name of a new Attribute: its value is empty.
        click(&mut app, part(Part::Attribute(0), false));
        press(&mut app, &[Esc, Char('a')]);
        type_text(&mut app, "n");
        click_row(&mut app, 3);
        assert!(app.field.is_none(), "{:?}", app.notice);
        assert_eq!(app.session.serialize(), NESTED.replace("'1'", "'1' n=\"\""));
        assert_eq!(label(&app), "c");
    }

    #[test]
    fn a_click_elsewhere_inserts_and_wraps() {
        let mut app = app("<r><a/><b/></r>", 80, 14);
        click_row(&mut app, 1);
        press(&mut app, &[Char('a')]);
        type_text(&mut app, "<n/>");
        click_row(&mut app, 0);
        assert_eq!(app.session.serialize(), "<r><a/><n/><b/></r>");
        press(&mut app, &[Down, Char('t')]);
        type_text(&mut app, "w");
        click_row(&mut app, 0);
        assert_eq!(app.session.serialize(), "<r><w><a/></w><n/><b/></r>");
        // Nothing typed: closed.
        press(&mut app, &[Down, Char('a')]);
        click_row(&mut app, 0);
        press(&mut app, &[Down, Char('t')]);
        click_row(&mut app, 0);
        assert!(app.field.is_none() && app.notice.is_none());
        assert_eq!(label(&app), "r");
    }

    #[test]
    fn a_value_is_saved_when_another_is_clicked() {
        let mut app = app("<r a='1' b='2'/>", 80, 14);
        click(&mut app, part(Part::Attribute(0), true));
        type_text(&mut app, "0");
        click(&mut app, part(Part::Attribute(1), true));
        assert_eq!(app.session.serialize(), "<r a='10' b='2'/>");
        assert_eq!(app.field.as_ref().map(Field::text), Some("2".into()));
    }

    fn caret(app: &App) -> usize {
        app.raw_pane().unwrap().caret
    }

    /// The cell of the Raw pane at this line and column of the window.
    fn cell(app: &mut App, line: u16, column: u16) -> (u16, u16) {
        let area = place(app, |hit| hit == Hit::Raw);
        (area.x + ui::MARGIN + column, area.y + 1 + line)
    }

    #[test]
    fn a_click_and_a_drag_in_the_raw_pane() {
        let mut app = app("<r>\n\t<a>一二z</a>\n</r>", 80, 14);
        press(&mut app, &[Char('x')]);
        let tab = cell(&mut app, 1, 2);
        click_at(&mut app, tab);
        assert_eq!(caret(&app), 4, "inside the tab");
        let wide = cell(&mut app, 1, 8);
        click_at(&mut app, wide);
        assert_eq!(caret(&app), "<r>\n\t<a>".len(), "the second half of 一");
        let now = Instant::now();
        let from = cell(&mut app, 1, 7);
        send(&mut app, Press(LEFT), from, now);
        let to = cell(&mut app, 1, 11);
        send(&mut app, MouseEventKind::Drag(LEFT), to, now);
        send(&mut app, Release(LEFT), to, now);
        let selected = app.raw.selected(caret(&app)).unwrap();
        assert_eq!(app.session.raw_text(selected), Some("一二"));
        // A press without a drag leaves nothing selected.
        click_at(&mut app, to);
        assert!(!app.raw.is_selecting());
    }

    #[test]
    fn the_wheel_moves_the_text_and_the_caret_stays() {
        let line = "x".repeat(100);
        let mut app = app(
            &format!("<r>\n{}</r>", format!("{line}\n").repeat(40)),
            80,
            14,
        );
        press(&mut app, &[Char('x')]);
        wheel(&mut app, ScrollDown, |hit| hit == Hit::Raw);
        wheel(&mut app, ScrollRight, |hit| hit == Hit::Raw);
        assert_eq!((app.raw.top, app.raw.left, caret(&app)), (3, 3, 0));
        for width in [80, 40, 20] {
            app.resize(Size::new(width, 14));
            // No cursor for a caret out of view, and no underflow.
            draw(&mut app);
            assert!(row_text(&mut app, 2).contains("1:1"));
        }
        for _ in 0..40 {
            wheel(&mut app, ScrollDown, |hit| hit == Hit::Raw);
            wheel(&mut app, ScrollRight, |hit| hit == Hit::Raw);
        }
        assert_eq!(
            app.raw.top + app.page(),
            app.raw_pane().unwrap().total_lines
        );
        assert!(app.raw.left < 100, "{}", app.raw.left);
        wheel(&mut app, ScrollLeft, |hit| hit == Hit::Raw);
        press(&mut app, &[Right]);
        assert_eq!((app.raw.top, app.raw.left, caret(&app)), (0, 0, 1));
    }

    #[test]
    fn a_drag_past_the_pane_scrolls_a_line_at_a_time() {
        let mut app = app(&format!("<r>\n{}</r>", "abc\n".repeat(40)), 80, 14);
        press(&mut app, &[Char('x')]);
        let now = Instant::now();
        let from = cell(&mut app, 2, 1);
        send(&mut app, Press(LEFT), from, now);
        let area = place(&mut app, |hit| hit == Hit::Raw);
        for _ in 0..3 {
            send(
                &mut app,
                MouseEventKind::Drag(LEFT),
                (from.0, area.bottom()),
                now,
            );
        }
        assert_eq!(app.raw.top, 3);
        for _ in 0..5 {
            send(&mut app, MouseEventKind::Drag(LEFT), (from.0, area.y), now);
        }
        assert_eq!(app.raw.top, 0);
        send(&mut app, Release(LEFT), (from.0, area.y), now);
        assert!(app.raw.selected(caret(&app)).is_some());
    }

    #[test]
    fn the_wheel_moves_a_repair_and_its_answers_take_a_click() {
        let mut app = app("<r>\n<a x=1/>\n<b y=2/>\n<c z=3/>\n</r>", 80, 8);
        draw(&mut app);
        wheel(&mut app, ScrollDown, |hit| hit == Hit::Repair);
        assert!(app.repair_top > 0);
        // The hints name it: accept.
        key(&mut app, Char('a'));
        assert!(app.repair().is_none());
    }

    #[test]
    fn a_label_of_the_bottom_row_is_its_key() {
        for mut app in [app(NESTED, 160, 14), chinese(NESTED, 160, 14)] {
            click_row(&mut app, 1);
            key(&mut app, Char('d'));
            assert!(app.unsaved());
            key(&mut app, Char('z'));
            assert!(!app.unsaved());
            // `↑↓ move` is no key.
            draw(&mut app);
            let before = app.selection().unwrap().row;
            click_at(&mut app, (2, 13));
            assert_eq!(app.selection().unwrap().row, before);
            key(&mut app, Char('?'));
            assert_eq!(app.keys_top, Some(0));
            click_at(&mut app, (10, 5));
            assert_eq!(app.keys_top, Some(0), "modal");
            wheel(&mut app, ScrollDown, |hit| hit == Hit::KeysWindow);
            assert_eq!(app.keys_top, Some(3));
            key(&mut app, Esc);
            assert_eq!(app.keys_top, None);
        }
    }

    #[test]
    fn a_question_takes_clicks_on_its_answers_only() {
        for width in [80, 40, 26] {
            let mut app = app(NESTED, width, 14);
            press(&mut app, &[Down, Char('d'), Char('q')]);
            draw(&mut app);
            click_at(&mut app, (8, 4));
            wheel(&mut app, ScrollDown, |hit| matches!(hit, Hit::Key(..)));
            click_at(&mut app, (1, 0));
            assert_eq!(app.question, Some(Question::Quit), "{width}");
            key(&mut app, Esc);
            assert_eq!(app.question, None);
            press(&mut app, &[Char('q')]);
            key(&mut app, Char('d'));
            assert!(app.quit);
        }
    }

    #[test]
    fn the_keys_that_a_label_names() {
        use crate::ui::tests_key_of as key_of;
        let control = KeyModifiers::CONTROL;
        let none = KeyModifiers::NONE;
        assert_eq!(key_of("ctrl+s apply and save"), Some((Char('s'), control)));
        assert_eq!(key_of("alt+w copy"), Some((Char('w'), KeyModifiers::ALT)));
        assert_eq!(key_of("⌫ parent"), Some((Backspace, none)));
        assert_eq!(key_of("space toggle"), Some((Char(' '), none)));
        assert_eq!(key_of("n rename"), Some((Char('n'), none)));
        for label in ["↑↓ move", "←→ fold", "n N next", "shift+↑↓ select", "✖ x"] {
            assert_eq!(key_of(label), None, "{label}");
        }
    }

    fn panel(app: &App) -> u16 {
        app.areas.as_ref().unwrap().detail.unwrap().width
    }

    #[test]
    fn the_divider_is_dragged_and_put_back() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("ui");
        let mut app = app(NESTED, 100, 14);
        app.keep_in(path.clone());
        app.refresh();
        let drag = |app: &mut App, to: u16| {
            let at = place(app, |hit| hit == Hit::Divider);
            send(app, Press(LEFT), (at.x, at.y), Instant::now());
            assert!(draw(app)[(at.x, at.y)].symbol() == "┃");
            send(app, MouseEventKind::Drag(LEFT), (to, 0), Instant::now());
        };
        assert_eq!(panel(&app), 33);
        drag(&mut app, 49);
        assert_eq!(panel(&app), 50);
        assert!(!path.exists(), "not before the release");
        send(&mut app, Release(LEFT), (0, 0), Instant::now());
        assert_eq!(
            std::fs::read_to_string(&path).unwrap(),
            "detail_width=50\ndetail_hidden=false\n"
        );
        // As far as it goes, both ways.
        for (to, width) in [(0, 69), (99, 20)] {
            drag(&mut app, to);
            assert_eq!(panel(&app), width);
            press(&mut app, &[Esc]);
            assert_eq!((panel(&app), app.dragging()), (50, false));
        }
        // Another key ends it where it is.
        drag(&mut app, 59);
        press(&mut app, &[Down]);
        assert_eq!((panel(&app), app.dragging()), (40, false));
        drag(&mut app, 49);
        app.resize(Size::new(101, 14));
        assert_eq!((panel(&app), app.dragging()), (50, false));
    }

    #[test]
    fn a_double_click_on_the_divider_gives_the_default_width() {
        let mut app = app(NESTED, 100, 14);
        press(&mut app, &[Char('[')]);
        let at = place(&mut app, |hit| hit == Hit::Divider);
        let now = Instant::now();
        send(&mut app, Press(LEFT), (at.x, at.y), now);
        send(&mut app, Release(LEFT), (at.x, at.y), now);
        send(&mut app, Press(LEFT), (at.x, at.y), now);
        assert_eq!((panel(&app), app.dragging()), (33, false));
    }

    #[test]
    fn other_buttons_do_nothing_but_clear_the_notice() {
        let mut app = app(NESTED, 80, 14);
        app.notice = Some("x".into());
        for button in [MouseButton::Right, MouseButton::Middle] {
            let id = row_id(&app, 1);
            let at = place(&mut app, |hit| hit == Hit::Row(id));
            send(&mut app, Press(button), (at.x + 6, at.y), Instant::now());
        }
        assert_eq!((label(&app), app.notice.as_deref()), ("r", None));
    }

    #[test]
    fn m_turns_the_mouse_off_and_on() {
        let mut app = app(NESTED, 80, 14);
        press(&mut app, &[Char('M')]);
        assert!(!app.mouse);
        assert_eq!(
            app.notice.as_deref(),
            Some("mouse off: the terminal selects text")
        );
        press(&mut app, &[Char('M')]);
        assert!(app.mouse);
    }

    #[test]
    fn a_click_anywhere_in_any_window_does_not_panic() {
        let xml = "<r><a x='1'><b/></a><c id='1'>text</c><d id='1'/></r>";
        let starts: [&[KeyCode]; 6] = [
            &[],
            &[Down, Enter],
            &[Char('/'), Char('a')],
            &[Char('x')],
            &[Char('p')],
            &[Char('?')],
        ];
        for (width, height) in [(0, 0), (19, 5), (20, 6), (21, 9), (60, 8), (64, 9)] {
            for keys in starts {
                for y in 0..height {
                    for x in 0..width {
                        let mut app = app(xml, width, height);
                        app.check();
                        press(&mut app, keys);
                        draw(&mut app);
                        click_at(&mut app, (x, y));
                        send(&mut app, ScrollDown, (x, y), Instant::now());
                        send(&mut app, ScrollRight, (x, y), Instant::now());
                    }
                }
            }
        }
    }

    /// Event to drawn frame on a 10 MB file, the spec's 50 ms target. Needs
    /// `--release`.
    #[test]
    #[ignore = "speed check: run with --release -- --ignored --nocapture"]
    fn the_mouse_on_a_10_mb_file_draws_within_50_ms() {
        let mut xml = String::from("<r>\n");
        while xml.len() < 10_000_000 {
            xml.push_str("  <book id=\"b1\" lang=\"en\">\n    <title>Example</title>\n    <price currency=\"USD\">9.99</price>\n  </book>\n");
        }
        xml.push_str("</r>\n");
        let mut app = app(&xml, 80, 24);
        app.check();
        let mut terminal = Terminal::new(TestBackend::new(80, 24)).unwrap();
        terminal.draw(|frame| ui::draw(frame, &mut app)).unwrap();
        let mut later = Instant::now();
        let mut time = |terminal: &mut Terminal<TestBackend>,
                        app: &mut App,
                        name: &str,
                        kind,
                        wanted: &dyn Fn(Hit) -> bool,
                        to| {
            let mut times: Vec<_> = (0..11)
                .map(|n: u16| {
                    let found = app.hits.iter().find(|(_, hit)| wanted(*hit));
                    let area = found.expect(name).0;
                    later += Duration::from_secs(1);
                    let at = match to {
                        Some(column) => (column + n, area.y),
                        None => (area.right() - 1, area.y),
                    };
                    let event = MouseEvent {
                        kind,
                        column: at.0,
                        row: at.1,
                        modifiers: KeyModifiers::NONE,
                    };
                    let start = Instant::now();
                    app.on_mouse(event, later);
                    app.apply_drag();
                    terminal.draw(|frame| ui::draw(frame, app)).unwrap();
                    start.elapsed()
                })
                .collect();
            times.sort();
            println!("{name}: median {:?}, worst {:?}", times[5], times[10]);
            assert!(times[5].as_millis() < 50, "{name}");
        };
        let row = |hit| matches!(hit, Hit::Row(_));
        let mark = |hit| matches!(hit, Hit::Mark(_));
        let tree = |hit| hit == Hit::Tree;
        time(
            &mut terminal,
            &mut app,
            "click a row",
            Press(LEFT),
            &row,
            None,
        );
        time(
            &mut terminal,
            &mut app,
            "close and open the root",
            Press(LEFT),
            &mark,
            None,
        );
        press(&mut app, &[Char('9')]);
        time(
            &mut terminal,
            &mut app,
            "wheel the tree",
            ScrollDown,
            &tree,
            None,
        );
        press(&mut app, &[End]);
        time(
            &mut terminal,
            &mut app,
            "wheel the tree at the end",
            ScrollUp,
            &tree,
            None,
        );
        let detail = |hit| hit == Hit::Detail;
        time(
            &mut terminal,
            &mut app,
            "wheel the Detail panel",
            ScrollDown,
            &detail,
            None,
        );
        let divider = |hit| hit == Hit::Divider;
        terminal.draw(|frame| ui::draw(frame, &mut app)).unwrap();
        time(
            &mut terminal,
            &mut app,
            "press the divider",
            Press(LEFT),
            &divider,
            None,
        );
        let drag = MouseEventKind::Drag(LEFT);
        time(
            &mut terminal,
            &mut app,
            "drag the divider",
            drag,
            &divider,
            Some(40),
        );
        press(&mut app, &[Home, Char('x')]);
        terminal.draw(|frame| ui::draw(frame, &mut app)).unwrap();
        let text = |hit| hit == Hit::Raw;
        time(
            &mut terminal,
            &mut app,
            "wheel the Raw pane",
            ScrollDown,
            &text,
            None,
        );
        time(
            &mut terminal,
            &mut app,
            "wheel the Raw pane sideways",
            ScrollRight,
            &text,
            None,
        );
        for (name, kind) in [("click in the Raw pane", Press(LEFT)), ("drag there", drag)] {
            let mut times: Vec<_> = (0..11)
                .map(|n| {
                    later += Duration::from_secs(1);
                    let event = MouseEvent {
                        kind,
                        column: 8 + n,
                        row: 6 + n % 5,
                        modifiers: KeyModifiers::NONE,
                    };
                    let start = Instant::now();
                    app.on_mouse(event, later);
                    terminal.draw(|frame| ui::draw(frame, &mut app)).unwrap();
                    start.elapsed()
                })
                .collect();
            times.sort();
            println!("{name}: median {:?}, worst {:?}", times[5], times[10]);
            assert!(times[5].as_millis() < 50, "{name}");
        }
    }
}
