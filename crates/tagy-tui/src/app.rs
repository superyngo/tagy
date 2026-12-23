//! What the screen shows and how keys change it. Document state stays in the
//! `Session`; this holds only the view: scroll, focus, panel shown.

use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use ratatui::layout::Size;
use ratatui::text::Line;
use tagy_core::{Fold, Intent, NodeId, Selection, Session, Snapshot, ViewRow};

use crate::ui::{self, Areas, Palette};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Focus {
    Tree,
    Detail,
}

pub struct App {
    session: Session,
    pub file_name: String,
    pub palette: Palette,
    size: Size,
    /// `None` while the window is too small to draw in.
    pub areas: Option<Areas>,
    /// The visible rows and a page on each side, so that moving by a page
    /// finds the next row's ID without another Snapshot.
    snapshot: Snapshot,
    /// The number of `snapshot`'s first row.
    first: usize,
    /// The first visible row.
    top: usize,
    pub focus: Focus,
    pub show_detail: bool,
    /// Wrapped to the Detail panel's width.
    pub detail_lines: Vec<Line<'static>>,
    pub detail_top: usize,
    pub quit: bool,
}

impl App {
    pub fn new(mut session: Session, file_name: String, color: bool) -> Self {
        // A cursor from the start: select the first row.
        if let Some(row) = session.snapshot(0..1).rows.first() {
            let _ = session.dispatch(Intent::SelectNode(row.id));
        }
        Self {
            snapshot: session.snapshot(0..0),
            session,
            file_name,
            palette: Palette { color },
            size: Size::ZERO,
            areas: None,
            first: 0,
            top: 0,
            focus: Focus::Tree,
            show_detail: true,
            detail_lines: Vec::new(),
            detail_top: 0,
            quit: false,
        }
    }

    pub fn resize(&mut self, size: Size) {
        if size != self.size {
            self.size = size;
            self.refresh();
        }
    }

    pub fn selection(&self) -> Option<&Selection> {
        self.snapshot.selection.as_ref()
    }

    /// The selected row's fold state; `None` when it has nothing to open.
    pub fn fold(&self) -> Option<Fold> {
        self.held(self.selection()?.row?)?.fold
    }

    fn held(&self, row: usize) -> Option<&ViewRow> {
        self.snapshot.rows.get(row.checked_sub(self.first)?)
    }

    pub fn visible_rows(&self) -> impl Iterator<Item = &ViewRow> {
        (self.top..self.top + self.page()).filter_map(|row| self.held(row))
    }

    pub fn parent(&self) -> Option<NodeId> {
        let crumbs = &self.selection()?.breadcrumb;
        Some(crumbs[crumbs.len().checked_sub(2)?].id)
    }

    /// Rows of content in either region.
    pub fn page(&self) -> usize {
        self.areas.as_ref().map_or(0, |areas| areas.page)
    }

    pub fn on_key(&mut self, key: KeyEvent) {
        if key.kind == KeyEventKind::Release {
            return;
        }
        if key.modifiers.contains(KeyModifiers::CONTROL) {
            self.quit |= key.code == KeyCode::Char('c');
            return;
        }
        if key.code == KeyCode::Char('q') {
            self.quit = true;
            return;
        }
        if self.areas.is_none() {
            return;
        }
        if key.code == KeyCode::Char('i') && self.size.width >= ui::TWO_REGIONS {
            self.show_detail = !self.show_detail;
            self.focus = Focus::Tree;
            self.refresh();
            return;
        }
        match self.focus {
            Focus::Tree => self.on_tree_key(key.code),
            Focus::Detail => self.on_detail_key(key.code),
        }
    }

    fn on_tree_key(&mut self, code: KeyCode) {
        let row = self
            .selection()
            .and_then(|selection| selection.row)
            .unwrap_or(0);
        match code {
            KeyCode::Tab => {
                self.focus = Focus::Detail;
                self.show_detail = true;
                self.refresh();
            }
            KeyCode::Right | KeyCode::Char('l') => match self.fold() {
                Some(Fold::Collapsed) => self.toggle(),
                Some(Fold::Expanded) => self.select_row(row + 1),
                None => {}
            },
            KeyCode::Left | KeyCode::Char('h') => match self.fold() {
                Some(Fold::Expanded) => self.toggle(),
                _ => self.select_parent(),
            },
            KeyCode::Char(' ') if self.fold().is_some() => self.toggle(),
            KeyCode::Backspace => self.select_parent(),
            _ => {
                let last = self.snapshot.total_rows.saturating_sub(1);
                if let Some(target) = moved(code, row, last, self.page()) {
                    self.select_row(target);
                }
            }
        }
    }

    fn on_detail_key(&mut self, code: KeyCode) {
        if matches!(code, KeyCode::Tab | KeyCode::Esc) {
            self.focus = Focus::Tree;
            self.refresh();
        } else if let Some(top) = moved(code, self.detail_top, self.detail_end(), self.page()) {
            self.detail_top = top;
        }
    }

    /// The largest useful `detail_top`; 0 when everything fits.
    pub fn detail_end(&self) -> usize {
        self.detail_lines.len().saturating_sub(self.page())
    }

    fn toggle(&mut self) {
        if let Some(selection) = self.selection() {
            let id = selection.id;
            let _ = self.session.dispatch(Intent::ToggleCollapse(id));
            self.refresh();
        }
    }

    fn select_parent(&mut self) {
        if let Some(id) = self.parent() {
            self.select(id);
        }
    }

    fn select_row(&mut self, row: usize) {
        let held = self.held(row).map(|row| row.id);
        let id = held.or_else(|| Some(self.session.snapshot(row..row + 1).rows.first()?.id));
        if let Some(id) = id {
            // Scroll first, so that `refresh` needs only one Snapshot.
            self.top = keep_visible(self.top, row, self.page(), self.snapshot.total_rows);
            self.select(id);
        }
    }

    fn select(&mut self, id: NodeId) {
        // Every id here comes from a Snapshot of this Session: never refused.
        let _ = self.session.dispatch(Intent::SelectNode(id));
        self.refresh();
    }

    fn take_snapshot(&mut self) {
        let page = self.page();
        self.first = self.top.saturating_sub(page);
        self.snapshot = self.session.snapshot(self.first..self.top + 2 * page);
    }

    /// Takes a new Snapshot with the selected row in it, and wraps the Detail
    /// panel's lines again.
    fn refresh(&mut self) {
        self.areas = ui::areas(self.size, self.focus, self.show_detail);
        let before = self.selection().map(|selection| selection.id);
        let page = self.page();
        self.take_snapshot();
        if let Some(row) = self.selection().and_then(|selection| selection.row) {
            let top = keep_visible(self.top, row, page, self.snapshot.total_rows);
            if top != self.top {
                self.top = top;
                self.take_snapshot();
            }
        }

        let detail = self.areas.as_ref().and_then(|areas| areas.detail);
        self.detail_lines = match (self.selection(), detail) {
            (Some(selection), Some(area)) => {
                ui::detail_lines(&selection.detail, area.width - 1, &self.palette)
            }
            _ => Vec::new(),
        };
        self.detail_top = if self.selection().map(|selection| selection.id) == before {
            self.detail_top.min(self.detail_end())
        } else {
            0
        };
    }
}

/// Where a movement key goes from `at`, within `0..=last`.
fn moved(code: KeyCode, at: usize, last: usize, page: usize) -> Option<usize> {
    // One row of overlap between pages.
    let page = page.saturating_sub(1).max(1);
    let target = match code {
        KeyCode::Up | KeyCode::Char('k') => at.saturating_sub(1),
        KeyCode::Down | KeyCode::Char('j') => at + 1,
        KeyCode::PageUp => at.saturating_sub(page),
        KeyCode::PageDown => at + page,
        KeyCode::Home | KeyCode::Char('g') => 0,
        KeyCode::End | KeyCode::Char('G') => last,
        _ => return None,
    };
    Some(target.min(last))
}

/// The first visible row that shows `row` with the least scrolling and leaves
/// no blank rows below the last one.
fn keep_visible(top: usize, row: usize, page: usize, total: usize) -> usize {
    if page == 0 {
        return top;
    }
    top.clamp((row + 1).saturating_sub(page), row)
        .min(total.saturating_sub(page))
}

#[cfg(test)]
pub mod tests {
    use super::*;

    pub fn app(xml: &str, width: u16, height: u16) -> App {
        let session = Session::load(xml, "a.xml").expect("well-formed");
        let mut app = App::new(session, "a.xml".into(), true);
        app.resize(Size::new(width, height));
        app
    }

    pub fn press(app: &mut App, codes: &[KeyCode]) {
        for &code in codes {
            app.on_key(KeyEvent::new(code, KeyModifiers::NONE));
        }
    }

    use KeyCode::*;

    /// Root plus 9 empty Elements: 10 rows.
    const TEN: &str = "<r><a/><b/><c/><d/><e/><f/><g/><h/><i/></r>";
    const NESTED: &str = "<r><a><b/></a><c>text</c></r>";

    fn row(app: &App) -> usize {
        app.selection().unwrap().row.unwrap()
    }

    fn label(app: &App) -> &str {
        &app.selection().unwrap().breadcrumb.last().unwrap().label
    }

    #[test]
    fn opens_with_the_first_row_selected() {
        let app = app("<?xml version=\"1.0\"?><r/>", 80, 24);
        assert_eq!((row(&app), label(&app)), (0, "declaration"));
    }

    #[test]
    fn scrolling_starts_only_at_the_window_edge() {
        let mut app = app(TEN, 80, 8); // 4 rows of content
        press(&mut app, &[Down, Down, Down]);
        assert_eq!((row(&app), app.top), (3, 0), "inside the window");
        press(&mut app, &[Down]);
        assert_eq!((row(&app), app.top), (4, 1), "past the bottom");
        press(&mut app, &[End]);
        assert_eq!((row(&app), app.top), (9, 6));
        press(&mut app, &[Down]);
        assert_eq!((row(&app), app.top), (9, 6), "stops at the last row");
        press(&mut app, &[Up, Up, Up]);
        assert_eq!((row(&app), app.top), (6, 6), "back up without scrolling");
        press(&mut app, &[Up]);
        assert_eq!((row(&app), app.top), (5, 5), "past the top");
    }

    #[test]
    fn letters_and_pages_move_too() {
        let mut app = app(TEN, 80, 8);
        press(&mut app, &[Char('j'), Char('j'), Char('k')]);
        assert_eq!(row(&app), 1);
        press(&mut app, &[PageDown]);
        assert_eq!(row(&app), 4);
        press(&mut app, &[PageUp]);
        assert_eq!(row(&app), 1);
        press(&mut app, &[Char('G')]);
        assert_eq!(row(&app), 9);
        press(&mut app, &[Char('g')]);
        assert_eq!((row(&app), app.top), (0, 0));
        press(&mut app, &[Up, PageUp]);
        assert_eq!(row(&app), 0);
    }

    #[test]
    fn fewer_rows_than_the_window_never_scroll() {
        let mut app = app(TEN, 80, 24);
        press(&mut app, &[End, PageDown, Down]);
        assert_eq!((row(&app), app.top), (9, 0));
    }

    #[test]
    fn the_cursor_stays_visible_after_a_resize() {
        let mut app = app(TEN, 80, 24);
        press(&mut app, &[End]);
        app.resize(Size::new(80, 8));
        assert_eq!((row(&app), app.top), (9, 6));
        app.resize(Size::new(10, 3));
        app.resize(Size::new(80, 24));
        assert_eq!((row(&app), app.top), (9, 0), "no blank rows below");
        assert_eq!(app.visible_rows().count(), 10);
    }

    #[test]
    fn left_and_right_fold_then_walk_the_tree() {
        let mut app = app(NESTED, 80, 24);
        press(&mut app, &[Right]);
        assert_eq!(label(&app), "a", "open: first child");
        press(&mut app, &[Left]);
        assert_eq!((label(&app), app.fold()), ("a", Some(Fold::Collapsed)));
        press(&mut app, &[Right]);
        assert_eq!((label(&app), app.fold()), ("a", Some(Fold::Expanded)));
        press(&mut app, &[Right, Right]);
        assert_eq!(label(&app), "b", "an empty Element has nothing to open");
        press(&mut app, &[Left]);
        assert_eq!((label(&app), app.fold()), ("a", Some(Fold::Expanded)));
        press(&mut app, &[Left, Left]);
        assert_eq!((label(&app), app.fold()), ("r", Some(Fold::Expanded)));
        press(&mut app, &[Left, Left, Backspace]);
        assert_eq!(
            (label(&app), app.fold()),
            ("r", Some(Fold::Collapsed)),
            "a root row has no parent"
        );
    }

    #[test]
    fn space_toggles_and_backspace_climbs() {
        let mut app = app(NESTED, 80, 24);
        press(&mut app, &[End]);
        assert_eq!((label(&app), app.fold()), ("c", Some(Fold::Collapsed)));
        press(&mut app, &[Char(' '), Down]);
        assert_eq!(label(&app), "text");
        press(&mut app, &[Char(' ')]);
        assert_eq!(label(&app), "text", "a Leaf node does not fold");
        press(&mut app, &[Backspace]);
        assert_eq!((label(&app), app.fold()), ("c", Some(Fold::Expanded)));
        press(&mut app, &[Backspace]);
        assert_eq!((label(&app), app.fold()), ("r", Some(Fold::Expanded)));
    }

    #[test]
    fn climbing_to_a_parent_above_the_window_scrolls_to_it() {
        let mut app = app(TEN, 80, 8);
        press(&mut app, &[End, Backspace]);
        assert_eq!((row(&app), app.top), (0, 0));
    }

    #[test]
    fn the_detail_panel_scrolls_and_starts_over_on_a_new_selection() {
        let mut app = app("<r><!--1\n2\n3\n4\n5\n6--><a/></r>", 80, 8);
        press(&mut app, &[Down, Tab]);
        assert_eq!(app.focus, Focus::Detail);
        press(&mut app, &[Down]);
        assert_eq!((app.detail_top, row(&app)), (1, 1));
        press(&mut app, &[End, Down]);
        assert_eq!(app.detail_top, app.detail_end());
        assert_eq!(app.detail_top, 2);
        press(&mut app, &[Esc, Down]);
        assert_eq!((app.focus, app.detail_top), (Focus::Tree, 0));
    }

    #[test]
    fn the_detail_panel_hides_and_tab_brings_it_back() {
        let mut app = app(NESTED, 80, 24);
        press(&mut app, &[Tab, Char('i')]);
        assert_eq!((app.focus, app.show_detail), (Focus::Tree, false));
        press(&mut app, &[Tab]);
        assert_eq!((app.focus, app.show_detail), (Focus::Detail, true));
        press(&mut app, &[Tab]);
        assert_eq!(app.focus, Focus::Tree);
        app.resize(Size::new(50, 24));
        press(&mut app, &[Char('i')]);
        assert!(app.show_detail, "one region: nothing to hide");
    }

    #[test]
    fn q_and_ctrl_c_quit_at_any_size() {
        for size in [(80, 24), (5, 2)] {
            let mut a = app(NESTED, size.0, size.1);
            a.on_key(KeyEvent::new(Char('c'), KeyModifiers::NONE));
            assert!(!a.quit);
            a.on_key(KeyEvent::new(Char('c'), KeyModifiers::CONTROL));
            assert!(a.quit);
            let mut a = app(NESTED, size.0, size.1);
            press(&mut a, &[Down, Right, Tab, Char('q')]);
            assert!(a.quit);
        }
    }
}
