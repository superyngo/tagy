//! What the screen shows and how keys change it. Document state stays in the
//! `Session`; this holds only the view: scroll, focus, panel shown, and the
//! text being typed.

use std::path::PathBuf;
use std::time::Instant;

#[path = "mouse.rs"]
mod mouse;

pub use mouse::{Drag, Hit};

use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use ratatui::layout::{Rect, Size};
use tagy_core::{DetailBody, Fold, InsertPosition, Intent, MoveDirection, NodeId};
use tagy_core::{
    Problem, Problems, RawLine, RawPane, Reason, Refusal, RepairPane, SearchState, Selection,
    Session, Several, Snapshot, ViewRow,
};

use crate::field::{Field, Outcome, Target};
use crate::file::{resource, File, SaveError};
use crate::raw::{self, Action, Raw};
use crate::state::{self, Kept};
use crate::text::Texts;
use crate::ui::{self, Areas, DetailView, Palette, Part};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Focus {
    Tree,
    Detail,
    Problems,
}

/// Asked on the bottom row; other keys do nothing until it is answered.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Question {
    /// Leave with unsaved changes?
    Quit,
    /// Write over another program's change? Then leave, when `quit`.
    Overwrite { quit: bool },
    /// Leave the **Raw pane** with changes that are not applied?
    Apply,
}

/// What comes after an Apply, also when a **Repair** is accepted first.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Then {
    ShowTree,
    Save { quit: bool },
}

pub struct App {
    session: Session,
    pub file: File,
    pub texts: &'static Texts,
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
    /// The width asked for the Detail panel; `None` is the default.
    detail_width: Option<u16>,
    /// Where that and `show_detail` are kept between runs.
    store: Option<PathBuf>,
    /// Wrapped to the Detail panel's width.
    pub detail: DetailView,
    pub detail_top: usize,
    /// The chosen one of `detail.parts`.
    pub part: usize,
    /// The **Problems list** is open, though the **Raw pane** takes its place.
    show_problems: bool,
    /// The visible entries of the list.
    pub problems: Vec<Problem>,
    pub problems_top: usize,
    /// The chosen one among all.
    pub problem: usize,
    pub raw: Raw,
    /// The first visible row of the **Repair**.
    pub repair_top: usize,
    /// What comes once the **Repair** is accepted.
    pub then: Option<Then>,
    /// Open while the user types in the Detail panel or the search bar.
    pub field: Option<Field>,
    pub question: Option<Question>,
    /// Shown on the bottom row until the next key.
    pub notice: Option<String>,
    /// The first line shown of the list of all keys, while it is open.
    pub keys_top: Option<usize>,
    /// What is where in the last drawn frame; the last one wins.
    pub hits: Vec<(Rect, Hit)>,
    /// Whether the mouse is asked for; the event loop tells the terminal.
    pub mouse: bool,
    /// The wheel has moved a view from the selection, the caret or the chosen
    /// **Problem**: it stays there until a key or a click.
    scrolled: bool,
    pub drag: Option<Drag>,
    /// The column the divider is dragged to and has not moved to yet.
    drag_to: Option<u16>,
    last_click: Option<(Hit, Instant)>,
    /// What was copied or cut, for `v` and in the Raw pane.
    copied: Option<String>,
    /// What `c` or `X` took, until the event loop hands it to the terminal.
    pub to_clipboard: Option<String>,
    pub quit: bool,
}

impl App {
    pub fn new(mut session: Session, file: File, texts: &'static Texts, color: bool) -> Self {
        select_first(&mut session);
        Self {
            snapshot: session.snapshot(0..0),
            session,
            file,
            texts,
            palette: Palette { color },
            size: Size::ZERO,
            areas: None,
            first: 0,
            top: 0,
            focus: Focus::Tree,
            show_detail: true,
            detail_width: None,
            store: None,
            detail: DetailView::default(),
            detail_top: 0,
            part: 0,
            show_problems: false,
            problems: Vec::new(),
            problems_top: 0,
            problem: 0,
            raw: Raw::default(),
            repair_top: 0,
            then: None,
            field: None,
            question: None,
            notice: None,
            keys_top: None,
            hits: Vec::new(),
            mouse: true,
            scrolled: false,
            drag: None,
            drag_to: None,
            last_click: None,
            copied: None,
            to_clipboard: None,
            quit: false,
        }
    }

    /// Takes what an earlier run has kept in `path`, and keeps it there.
    pub fn keep_in(&mut self, path: PathBuf) {
        let kept = state::read(&path);
        self.detail_width = kept.detail_width;
        self.show_detail = !kept.detail_hidden;
        self.store = Some(path);
    }

    fn keep_panel(&self) {
        if let Some(path) = &self.store {
            let kept = Kept {
                detail_width: self.detail_width,
                detail_hidden: !self.show_detail,
            };
            state::write(path, kept);
        }
    }

    /// `wider` moves the divider by two columns; `None` is the default width.
    fn set_width(&mut self, wider: Option<bool>) {
        if self.size.width < ui::TWO_REGIONS {
            return;
        }
        if !self.show_detail {
            self.notice = Some(self.texts.shows_panel.into());
            return;
        }
        let Some(shown) = self.areas.as_ref().and_then(|areas| areas.detail) else {
            return;
        };
        self.detail_width = wider.map(|wider| {
            let step = match wider {
                true => shown.width + 2,
                false => shown.width - 2,
            };
            ui::detail_width(self.size.width, Some(step))
        });
        self.refresh();
        self.keep_panel();
    }

    pub fn resize(&mut self, size: Size) {
        if size != self.size {
            self.end_drag();
            self.size = size;
            self.refresh();
        }
    }

    pub fn selection(&self) -> Option<&Selection> {
        self.snapshot.selection.as_ref()
    }

    /// While more than one Node is selected.
    pub fn several(&self) -> Option<&Several> {
        self.selection()?.several.as_ref()
    }

    /// The selected row's fold state; `None` when it has nothing to open.
    pub fn fold(&self) -> Option<Fold> {
        self.held(self.selection()?.row?)?.fold
    }

    fn held(&self, row: usize) -> Option<&ViewRow> {
        self.snapshot.rows.get(row.checked_sub(self.first)?)
    }

    /// Each with its number.
    pub fn visible_rows(&self) -> impl Iterator<Item = (usize, &ViewRow)> {
        (self.top..self.top + self.page()).filter_map(|row| Some((row, self.held(row)?)))
    }

    pub fn parent(&self) -> Option<NodeId> {
        let crumbs = &self.selection()?.breadcrumb;
        Some(crumbs[crumbs.len().checked_sub(2)?].id)
    }

    /// Rows of content in either region.
    pub fn page(&self) -> usize {
        self.areas.as_ref().map_or(0, |areas| areas.page)
    }

    /// The field is in the Detail panel, wherever it was opened from; only
    /// the search bar is in the tree.
    pub fn shown_focus(&self) -> Focus {
        match &self.field {
            Some(field) if field.target == Target::Search => Focus::Tree,
            Some(_) => Focus::Detail,
            None => self.focus,
        }
    }

    fn tell(&self, reason: &Reason) -> String {
        reason.text(self.texts.language)
    }

    pub fn unsaved(&self) -> bool {
        self.snapshot.unsaved
    }

    /// What the last check found.
    pub fn found(&self) -> &Problems {
        &self.snapshot.problems
    }

    /// Whether the document changed since the last check.
    pub fn check_due(&self) -> bool {
        self.found().check_due
    }

    /// Checks the document; the event loop calls it once no key comes.
    pub fn check(&mut self) {
        // Refused only while a **Repair** waits, and then none is due.
        let _ = self.session.dispatch(Intent::Lint);
        self.refresh();
        while let Some(path) = self.snapshot.resource_request.take() {
            let answer = resource(&path);
            let _ = self.session.dispatch(Intent::ResourceLoaded(path, answer));
            self.refresh();
        }
    }

    /// Entries that the **Problems list** has a place for on the screen.
    fn listed(&self) -> usize {
        match self.show_problems && self.raw_pane().is_none() && self.repair().is_none() {
            true => self.found().total,
            false => 0,
        }
    }

    /// `None` while there is neither a search nor a **Filter**.
    pub fn search(&self) -> Option<&SearchState> {
        self.snapshot.search.as_ref()
    }

    pub fn comments_hidden(&self) -> bool {
        self.snapshot.comments_hidden
    }

    /// Whether the selected Node has a row: not when the **Filter** found
    /// nothing.
    fn sees_selection(&self) -> bool {
        self.selection().is_some_and(|s| s.row.is_some())
    }

    pub fn can_undo(&self) -> bool {
        self.snapshot.can_undo
    }

    /// `None` while the tree is shown.
    pub fn raw_pane(&self) -> Option<&RawPane> {
        self.snapshot.raw.as_ref()
    }

    /// While a **Repair** waits for an answer; nothing else is shown then.
    pub fn repair(&self) -> Option<&RepairPane> {
        self.snapshot.repair.as_ref()
    }

    /// Rows of the **Repair**: it has one title less than a region.
    pub fn repair_page(&self) -> usize {
        self.areas.as_ref().map_or(0, |areas| areas.page + 1)
    }

    pub fn on_key(&mut self, key: KeyEvent) {
        if key.kind == KeyEventKind::Release {
            return;
        }
        self.notice = None;
        if self.drag.is_some() {
            if key.code == KeyCode::Esc && matches!(self.drag, Some(Drag::Divider { .. })) {
                return self.cancel_drag();
            }
            self.end_drag();
        }
        self.follow();
        if self.question.is_some() {
            self.on_answer(key.code);
            return;
        }
        if self.field.is_some() {
            self.on_field_key(key);
            return;
        }
        if let Some(top) = self.keys_top {
            self.on_keys_key(key.code, top);
            return;
        }
        if key.modifiers.contains(KeyModifiers::CONTROL) {
            match key.code {
                KeyCode::Char('c') => return self.leave(),
                KeyCode::Char('s') => return self.save(false, false),
                _ if self.raw_pane().is_none() => return,
                _ => {}
            }
        }
        if self.repair().is_some() {
            self.on_repair_key(key.code);
            return;
        }
        if self.raw_pane().is_some() {
            self.on_raw_key(key);
            return;
        }
        if key.code == KeyCode::Char('q') {
            self.leave();
            return;
        }
        if self.areas.is_none() {
            return;
        }
        if self.focus == Focus::Problems && self.on_problem_key(key.code) {
            return;
        }
        match key.code {
            KeyCode::Char('p') => self.open_problems(),
            KeyCode::Char('i') if self.size.width >= ui::TWO_REGIONS => {
                self.show_detail = !self.show_detail;
                self.focus = Focus::Tree;
                self.refresh();
                self.keep_panel();
            }
            KeyCode::Char('[') => self.set_width(Some(true)),
            KeyCode::Char(']') => self.set_width(Some(false)),
            KeyCode::Char('\\') => self.set_width(None),
            KeyCode::Char('M') => {
                self.mouse = !self.mouse;
                let t = self.texts;
                self.notice = Some(if self.mouse { t.mouse_on } else { t.mouse_off }.into());
            }
            KeyCode::Char('?') | KeyCode::F(1) => self.keys_top = Some(0),
            KeyCode::Char('x') => {
                self.focus = Focus::Tree;
                self.edit(Intent::ShowRaw);
            }
            KeyCode::Char('w') => self.save(false, false),
            KeyCode::Char('z') => self.edit(Intent::Undo),
            KeyCode::Char('y') => self.edit(Intent::Redo),
            KeyCode::Char('F') => self.format(Intent::FormatDocument),
            KeyCode::Char('/') => self.open_search(),
            KeyCode::Char('e' | 'a') | KeyCode::Enter | KeyCode::Tab
                if self.several().is_some() =>
            {
                self.notice = Some(self.tell(&Reason::OneNodeOnly));
            }
            KeyCode::Char('e') | KeyCode::Enter if self.sees_selection() => {
                let part = match self.focus {
                    Focus::Detail => self.part,
                    _ => 0,
                };
                self.open_part(part);
            }
            KeyCode::Up | KeyCode::Down
                if self.focus == Focus::Tree
                    && self.sees_selection()
                    && key.modifiers.contains(KeyModifiers::SHIFT) =>
            {
                self.edit(Intent::ExtendSelection(match key.code {
                    KeyCode::Up => MoveDirection::Up,
                    _ => MoveDirection::Down,
                }));
            }
            code => match self.focus {
                Focus::Tree => self.on_tree_key(code),
                Focus::Detail => self.on_detail_key(code),
                Focus::Problems => {}
            },
        }
    }

    pub fn on_paste(&mut self, text: &str) {
        self.notice = None;
        self.follow();
        if let Some(field) = &mut self.field {
            field.paste(text, self.texts);
            self.search_typed();
        } else if self.question.is_none() && self.keys_top.is_none() {
            // Terminals send a line break as a carriage return.
            let text = text.replace("\r\n", "\n").replace('\r', "\n");
            self.put_text(&text.replace('\n', self.eol()));
        }
    }

    /// Brings the view back after the wheel, before a key acts on what was
    /// out of it.
    fn follow(&mut self) {
        if self.scrolled {
            self.scrolled = false;
            self.refresh();
        }
    }

    /// The line of the Raw pane's caret, also when it is out of view.
    pub fn caret_line(&self) -> Option<RawLine> {
        self.session.raw_line(self.raw_pane()?.caret_line)
    }

    fn keys_end(&self) -> usize {
        let page = self.areas.as_ref().map_or(0, |areas| areas.full);
        ui::key_lines(self.raw_pane().is_some(), self.size.width, self.texts)
            .len()
            .saturating_sub(page)
    }

    fn eol(&self) -> &'static str {
        match self.session.uses_crlf() {
            true => "\r\n",
            false => "\n",
        }
    }

    fn on_raw_key(&mut self, key: KeyEvent) {
        let control = key.modifiers.contains(KeyModifiers::CONTROL);
        // Unseen in a window that is too small, so nothing can be typed.
        if self.areas.is_none() {
            return;
        }
        match key.code {
            KeyCode::F(1) => self.keys_top = Some(0),
            KeyCode::Esc => self.leave_raw(),
            KeyCode::Char('z') if control => self.edit_text(Intent::Undo),
            KeyCode::Char('r') if control => self.edit_text(Intent::Redo),
            KeyCode::Char('l') if control => self.edit(Intent::ToggleWhitespace),
            _ => {
                let (page, eol) = (self.page(), self.eol());
                let Some(pane) = &self.snapshot.raw else {
                    return;
                };
                let caret = pane.caret;
                match self.raw.on_key(key, (&self.session, pane), page, eol) {
                    Action::Nothing => {}
                    Action::Move(to) => self.edit(Intent::MoveCaret(to)),
                    Action::Edit(range, text) => self.edit(Intent::EditBuffer(range, text)),
                    Action::Copy(range) => {
                        self.copy_text(range);
                        self.edit(Intent::MoveCaret(caret));
                        self.notice = Some(self.texts.copied.into());
                    }
                    Action::Cut(range) => {
                        self.copy_text(range.clone());
                        self.edit(Intent::EditBuffer(range, String::new()));
                    }
                    Action::Paste => match self.copied.clone() {
                        Some(text) => self.put_text(&text),
                        None => self.notice = Some(self.texts.nothing_copied.into()),
                    },
                }
            }
        }
    }

    /// In the **Raw pane**, in the place of the selected text.
    fn put_text(&mut self, text: &str) {
        if let Some(pane) = self.raw_pane() {
            let caret = pane.caret;
            let range = self.raw.selected(caret).unwrap_or(caret..caret);
            self.edit_text(Intent::EditBuffer(range, text.into()));
        }
    }

    /// Ends the selection: its place may be another one after `intent`.
    fn edit_text(&mut self, intent: Intent) {
        self.raw.end_selection();
        self.edit(intent);
    }

    fn copy_text(&mut self, range: std::ops::Range<usize>) {
        if let Some(text) = self.session.raw_text(range) {
            self.copied = Some(text.to_string());
            self.to_clipboard = self.copied.clone();
        }
    }

    fn leave_raw(&mut self) {
        if self.raw.is_selecting() {
            self.raw.end_selection();
        } else if self.raw_pane().is_some_and(|pane| pane.changed) {
            self.question = Some(Question::Apply);
        } else {
            self.show_tree();
        }
    }

    fn show_tree(&mut self) {
        match self.session.dispatch(Intent::ShowTree) {
            // So the next Snapshot is asked for by rows, not lines.
            Ok(()) => self.snapshot.raw = None,
            Err(Refusal { reason }) => self.notice = Some(self.tell(&reason)),
        }
        self.refresh();
    }

    /// Makes the text the document, and goes on.
    fn apply(&mut self, then: Then) {
        match self.session.dispatch(Intent::Apply) {
            Ok(()) => {
                self.raw.end_selection();
                self.repair_top = 0;
                self.refresh();
                match self.repair() {
                    Some(_) => self.then = Some(then),
                    None => self.go_on(then),
                }
            }
            Err(Refusal { reason }) => {
                self.refresh();
                self.notice = Some(self.tell(&reason));
            }
        }
    }

    fn on_repair_key(&mut self, code: KeyCode) {
        let Some(pane) = self.repair() else {
            return;
        };
        let page = self.repair_page();
        let last = pane.total_rows.saturating_sub(page);
        match code {
            KeyCode::Char('q') => self.leave(),
            // Unseen in a window that is too small, so it cannot be judged.
            _ if self.areas.is_none() => {}
            KeyCode::Char('a') => self.accept(),
            KeyCode::Char('d') | KeyCode::Esc => {
                self.then = None;
                self.edit(Intent::DeclineRepair);
            }
            _ => {
                if let Some(top) = moved(code, self.repair_top, last, page) {
                    self.repair_top = top;
                    self.refresh();
                }
            }
        }
    }

    /// Makes the repaired text the document, and goes on.
    fn accept(&mut self) {
        let then = self.then.take();
        if let Err(Refusal { reason }) = self.session.dispatch(Intent::AcceptRepair) {
            self.refresh();
            self.notice = Some(self.tell(&reason));
            return;
        }
        select_first(&mut self.session);
        self.refresh();
        if let Some(then) = then {
            self.go_on(then);
        }
    }

    fn go_on(&mut self, then: Then) {
        match then {
            Then::ShowTree => self.show_tree(),
            Then::Save { quit } => self.save(false, quit),
        }
    }

    fn on_keys_key(&mut self, code: KeyCode, top: usize) {
        let page = self.areas.as_ref().map_or(0, |areas| areas.full);
        let last = self.keys_end();
        self.keys_top = match code {
            KeyCode::Esc | KeyCode::Enter | KeyCode::Char('?' | 'q') => None,
            _ => Some(moved(code, top, last, page).unwrap_or(top)),
        };
    }

    fn leave(&mut self) {
        if self.unsaved() {
            self.question = Some(Question::Quit);
        } else {
            self.quit = true;
        }
    }

    fn on_answer(&mut self, code: KeyCode) {
        let question = self.question.take();
        match (question, code) {
            (_, KeyCode::Esc) => {}
            (Some(Question::Quit), KeyCode::Char('s')) => self.save(false, true),
            (Some(Question::Quit), KeyCode::Char('d')) => self.quit = true,
            (Some(Question::Overwrite { quit }), KeyCode::Char('o')) => self.save(true, quit),
            (Some(Question::Apply), KeyCode::Char('a')) => self.apply(Then::ShowTree),
            (Some(Question::Apply), KeyCode::Char('d')) => {
                self.edit_text(Intent::Cancel);
                self.show_tree();
            }
            _ => self.question = question,
        }
    }

    /// Saves the document; what is typed in the **Raw pane** is applied first.
    fn save(&mut self, overwrite: bool, quit: bool) {
        if self.repair().is_some() {
            // The document is still the old one, without what was typed.
            self.then = Some(Then::Save { quit });
            self.notice = Some(self.tell(&Reason::AcceptOrDeclineFirst));
            return;
        }
        if self.raw_pane().is_some_and(|p| p.changed || !p.has_tree) {
            self.apply(Then::Save { quit });
            return;
        }
        match self.file.save(&self.session.bytes(), overwrite, self.texts) {
            Ok(()) => {
                self.session.mark_saved();
                self.quit = quit;
                self.notice = Some(self.texts.saved.into());
                self.refresh();
            }
            Err(SaveError::Changed) => self.question = Some(Question::Overwrite { quit }),
            Err(SaveError::Failed(message)) => self.notice = Some((self.texts.not_saved)(&message)),
        }
    }

    /// Sends an edit that has no field; a refusal goes to the bottom row.
    fn edit(&mut self, intent: Intent) {
        if let Err(Refusal { reason }) = self.session.dispatch(intent) {
            self.notice = Some(self.tell(&reason));
        }
        self.refresh();
    }

    /// Says so when done, as the tree shows no white space.
    fn format(&mut self, intent: Intent) {
        self.edit(intent);
        if self.notice.is_none() {
            self.notice = Some(self.texts.formatted.into());
        }
    }

    /// Opens the field for a line of the Detail panel.
    fn open_part(&mut self, part: usize) {
        let Some(selection) = self.selection() else {
            return;
        };
        let (id, detail) = (selection.id, &selection.detail);
        // Hidden, the panel has no parts yet: its first one is known anyway.
        let part = self.detail.parts.get(part).map_or(Part::Content, |p| p.0);
        let (target, id, content) = match (part, &detail.body) {
            (Part::Comment, _) => match &detail.trailing_comment {
                Some(comment) => (Target::Comment, comment.id, comment.content.clone()),
                None => return,
            },
            (Part::Content, DetailBody::Element { tag, .. }) => (Target::Tag, id, tag.clone()),
            (Part::Attribute(index), DetailBody::Element { attributes, .. }) => {
                let (name, value) = attributes[index].clone();
                (Target::Value(name), id, value)
            }
            (_, DetailBody::Element { .. }) => (Target::NewName, id, String::new()),
            (_, DetailBody::Text { content, .. }) => (Target::Text, id, content.clone()),
            (_, DetailBody::Comment { content }) => (Target::Comment, id, content.clone()),
            (_, DetailBody::Declaration { body, .. }) => (Target::Declaration, id, body.clone()),
        };
        self.open_field(target, id, &content);
    }

    /// Opens the field for the name of an Attribute.
    fn open_name(&mut self, id: NodeId, attribute: usize) {
        let name = self.attributes()[attribute].0.clone();
        self.open_field(Target::Name(name.clone()), id, &name);
    }

    fn open_field(&mut self, target: Target, id: NodeId, content: &str) {
        self.field = Some(Field::new(target, id, content, self.session.uses_crlf()));
        self.refresh();
    }

    fn on_field_key(&mut self, key: KeyEvent) {
        let element = self.is_element() && self.several().is_none();
        let Some(field) = &mut self.field else {
            return;
        };
        // Unseen in a window that is too small, so only cancelling works.
        if self.areas.is_none() && !matches!(key.code, KeyCode::Esc) {
            return;
        }
        if let (KeyCode::Tab, Target::Insert(place)) = (key.code, &field.target) {
            use InsertPosition::{After, Before, Inside};
            let next = match place {
                After if element => Inside,
                After | Inside => Before,
                Before => After,
            };
            field.target = Target::Insert(next);
            field.error = None;
            return;
        }
        if field.target == Target::Search {
            self.on_search_key(key);
            return;
        }
        match field.on_key(key) {
            Outcome::Open => {}
            Outcome::Cancel => self.close_field(),
            Outcome::Submit => self.submit(),
        }
    }

    /// The bar over the tree, with the text of the search that is on.
    fn open_search(&mut self) {
        let Some(id) = self.selection().map(|selection| selection.id) else {
            return;
        };
        let text = self.search().map_or(String::new(), |s| s.text.clone());
        self.focus = Focus::Tree;
        self.open_field(Target::Search, id, &text);
    }

    fn on_search_key(&mut self, key: KeyEvent) {
        let Some(field) = &mut self.field else {
            return;
        };
        if key.code == KeyCode::Tab {
            self.edit(Intent::ToggleFilter);
            return;
        }
        match field.on_key(key) {
            Outcome::Open => self.search_typed(),
            Outcome::Cancel => self.end_search(),
            Outcome::Submit => match self.search() {
                Some(search) if !search.text.is_empty() => {
                    if search.total > 0 {
                        let on_one = search.current.is_some();
                        self.field = None;
                        if on_one {
                            self.refresh();
                        } else {
                            self.edit(Intent::NextMatch);
                        }
                    }
                }
                _ => self.end_search(),
            },
        }
    }

    /// Searches at once for what the bar holds.
    fn search_typed(&mut self) {
        if let Some(field) = &self.field {
            let searched = self.search().map_or("", |s| s.text.as_str());
            if field.target == Target::Search && field.text() != searched {
                self.edit(field.intent());
            }
        }
    }

    /// Ends the search and the **Filter**, and closes the bar.
    fn end_search(&mut self) {
        self.field = None;
        if self.search().is_some_and(|search| search.filter) {
            let _ = self.session.dispatch(Intent::ToggleFilter);
        }
        self.edit(Intent::Search(String::new()));
    }

    fn close_field(&mut self) {
        self.field = None;
        self.refresh();
    }

    fn submit(&mut self) {
        let Some(field) = &self.field else {
            return;
        };
        if field.target == Target::NewName {
            let (id, name) = (field.id, field.text());
            match self.session.check_new_attribute(id, &name) {
                Ok(()) => self.open_field(Target::Value(name), id, ""),
                Err(refusal) => self.refuse(&refusal.reason),
            }
            return;
        }
        let new_attribute =
            matches!(&field.target, Target::Value(name) if !self.has_attribute(name));
        let nothing_to_do = match field.target {
            // What `v` fills in is worth inserting as it is.
            Target::Insert(_) => field.text().trim().is_empty(),
            Target::Wrap => false,
            _ => !field.changed() && !new_attribute,
        };
        if nothing_to_do {
            self.close_field();
            return;
        }
        let attribute_next = field.attribute_next;
        match self.session.dispatch(field.intent()) {
            Ok(()) => {
                self.close_field();
                if let (true, Some(selection)) = (attribute_next, self.selection()) {
                    self.open_field(Target::NewName, selection.id, "");
                }
                if new_attribute {
                    // It went last, just before the line for the next one.
                    let add = |part: &(Part, _)| part.0 == Part::Add;
                    let next = self.detail.parts.iter().position(add);
                    self.choose_part(next.map_or(0, |next| next - 1));
                }
            }
            Err(Refusal { reason }) => self.refuse(&reason),
        }
    }

    fn refuse(&mut self, reason: &Reason) {
        let message = self.tell(reason);
        if let Some(field) = &mut self.field {
            field.error = Some(message);
        }
    }

    fn has_attribute(&self, name: &str) -> bool {
        self.attributes().iter().any(|(n, _)| n == name)
    }

    pub fn attributes(&self) -> &[(String, String)] {
        match self.selection().map(|selection| &selection.detail.body) {
            Some(DetailBody::Element { attributes, .. }) => attributes,
            _ => &[],
        }
    }

    fn on_tree_key(&mut self, code: KeyCode) {
        let row = self
            .selection()
            .and_then(|selection| selection.row)
            .unwrap_or(0);
        match code {
            KeyCode::Tab if self.sees_selection() => {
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
            KeyCode::Char('n' | 'N') if self.search().is_none() => {
                self.notice = Some(self.texts.not_searched.into());
            }
            KeyCode::Char('n') => self.edit(Intent::NextMatch),
            KeyCode::Char('N') => self.edit(Intent::PreviousMatch),
            KeyCode::Char('f') => {
                let first = self.search().is_none();
                self.edit(Intent::ToggleFilter);
                if first {
                    self.open_search();
                }
            }
            KeyCode::Char('C') => self.edit(Intent::ToggleComments),
            KeyCode::Char('9') => self.edit(Intent::ExpandAll),
            KeyCode::Char('0') => self.edit(Intent::CollapseAll),
            KeyCode::Char('1') => self.level(Intent::ExpandLevel),
            KeyCode::Char('2') => self.level(Intent::CollapseLevel),
            KeyCode::Esc if self.search().is_some() => self.end_search(),
            _ if self.on_node_key(code) => {}
            _ => {
                let last = self.snapshot.total_rows.saturating_sub(1);
                if let Some(target) = moved(code, row, last, self.page()) {
                    self.select_row(target);
                }
            }
        }
    }

    /// The keys that change the selected Node as a whole.
    fn on_node_key(&mut self, code: KeyCode) -> bool {
        let Some(selection) = self.selection().filter(|s| s.row.is_some()) else {
            return false;
        };
        let id = selection.id;
        let comment = selection.several.is_none()
            && matches!(selection.detail.body, DetailBody::Comment { .. });
        match code {
            KeyCode::Char('a') => self.open_insert(id, ""),
            KeyCode::Char('d') | KeyCode::Delete => self.edit(Intent::DeleteNode(id)),
            KeyCode::Char('K') => self.edit(Intent::Move(id, MoveDirection::Up)),
            KeyCode::Char('J') => self.edit(Intent::Move(id, MoveDirection::Down)),
            KeyCode::Char('t') => self.open_field(Target::Wrap, id, ""),
            KeyCode::Char('T') => self.edit(Intent::Unwrap(id)),
            KeyCode::Char('r') if comment => self.edit(Intent::Unremark(id)),
            KeyCode::Char('r') => self.edit(Intent::Remark(vec![id])),
            KeyCode::Char('=') => self.format(Intent::Format(id)),
            KeyCode::Char('c') => {
                let copied = self.session.copy(id);
                self.keep(copied, self.texts.copied);
            }
            KeyCode::Char('X') => {
                let cut = self.session.cut(id);
                self.refresh();
                self.keep(cut, self.texts.was_cut);
            }
            KeyCode::Char('v') => match self.copied.clone() {
                Some(text) => self.open_insert(id, &text),
                None => self.notice = Some(self.texts.nothing_copied_node.into()),
            },
            _ => return false,
        }
        true
    }

    /// What was copied or cut, for `v` and for the terminal.
    fn keep(&mut self, text: Result<String, Refusal>, notice: &str) {
        self.notice = Some(match text {
            Ok(text) => {
                self.to_clipboard = Some(text.clone());
                self.copied = Some(text);
                notice.into()
            }
            Err(Refusal { reason }) => self.tell(&reason),
        });
    }

    /// After the selected Node; inside the root Element, which can have no
    /// Element beside it.
    fn open_insert(&mut self, id: NodeId, text: &str) {
        let only_root = self.parent().is_none() && self.several().is_none();
        let place = if only_root && self.is_element() && self.session.has_root() {
            InsertPosition::Inside
        } else {
            InsertPosition::After
        };
        self.open_field(Target::Insert(place), id, text);
    }

    /// Shows the **Problems list** and goes to it.
    fn open_problems(&mut self) {
        if self.check_due() {
            self.check();
        }
        if self.found().total == 0 {
            self.notice = Some(self.texts.no_problems.into());
            return;
        }
        self.show_problems = true;
        self.focus = Focus::Problems;
        self.select_problem(self.problem);
    }

    /// Whether the key is one of the list. Those that edit a line of the
    /// Detail panel do nothing here.
    fn on_problem_key(&mut self, code: KeyCode) -> bool {
        match code {
            KeyCode::Enter | KeyCode::Tab => self.focus = Focus::Tree,
            KeyCode::Esc | KeyCode::Char('p') => {
                self.show_problems = false;
                self.focus = Focus::Tree;
            }
            KeyCode::Char('e' | 'a') => return true,
            KeyCode::Char('m') => {
                self.fix_problem();
                return true;
            }
            _ => {
                let last = self.found().total.saturating_sub(1);
                let page = self.areas.as_ref().map_or(0, Areas::problems_page);
                let Some(to) = moved(code, self.problem, last, page) else {
                    return false;
                };
                self.select_problem(to);
                return true;
            }
        }
        self.refresh();
        true
    }

    /// The **Lint fix** of the chosen entry. Then the next one is chosen.
    fn fix_problem(&mut self) {
        if self.check_due() {
            self.check();
        }
        self.edit(Intent::FixProblem(self.problem));
        if self.check_due() {
            self.check();
            self.select_problem(self.problem);
        }
    }

    /// Whether tagy can fix the chosen entry.
    pub fn can_fix(&self) -> bool {
        let chosen = self.problem.checked_sub(self.problems_top);
        chosen
            .and_then(|at| self.problems.get(at))
            .is_some_and(|problem| problem.has_fix)
    }

    /// Chooses an entry of the list, and the tree goes along.
    fn select_problem(&mut self, index: usize) {
        if self.check_due() {
            // An entry could be of a Node that is gone.
            self.check();
        }
        if let Some(last) = self.found().total.checked_sub(1) {
            self.problem = index.min(last);
            self.edit(Intent::SelectProblem(self.problem));
        }
    }

    fn on_detail_key(&mut self, code: KeyCode) {
        let Some(id) = self.selection().map(|selection| selection.id) else {
            return;
        };
        let part = self.chosen_part();
        match (code, part) {
            (KeyCode::Tab | KeyCode::Esc, _) => {
                self.focus = Focus::Tree;
                self.refresh();
            }
            (KeyCode::Char('n'), Some(Part::Attribute(index))) => self.open_name(id, index),
            (KeyCode::Char('a'), Some(_)) if self.is_element() => {
                self.open_field(Target::NewName, id, "");
            }
            (KeyCode::Char('a'), Some(_)) if self.is_text() => {
                let tag = self.session.wrap_tag();
                self.open_field(Target::Wrap, id, tag);
                if let Some(field) = &mut self.field {
                    field.attribute_next = true;
                }
            }
            (KeyCode::Char('d') | KeyCode::Delete, Some(Part::Attribute(index))) => {
                let name = self.attributes()[index].0.clone();
                self.edit(Intent::RemoveAttribute(id, name));
            }
            (KeyCode::Char('d') | KeyCode::Delete, Some(Part::Comment)) => {
                let comment = self
                    .selection()
                    .and_then(|s| s.detail.trailing_comment.as_ref());
                if let Some(id) = comment.map(|comment| comment.id) {
                    self.edit(Intent::DeleteNode(id));
                }
            }
            (KeyCode::PageUp | KeyCode::PageDown, _) => self.scroll_detail(code),
            _ if self.detail.parts.len() > 1 => {
                let last = self.detail.parts.len() - 1;
                if let Some(part) = moved(code, self.part, last, self.page()) {
                    self.choose_part(part);
                }
            }
            _ => self.scroll_detail(code),
        }
    }

    pub fn is_element(&self) -> bool {
        matches!(
            self.selection().map(|selection| &selection.detail.body),
            Some(DetailBody::Element { .. })
        )
    }

    /// A text has no Attributes: it gets a tag first.
    pub fn is_text(&self) -> bool {
        matches!(
            self.selection().map(|selection| &selection.detail.body),
            Some(DetailBody::Text { .. })
        )
    }

    pub fn chosen_part(&self) -> Option<Part> {
        Some(self.detail.parts.get(self.part)?.0)
    }

    fn scroll_detail(&mut self, code: KeyCode) {
        if let Some(top) = moved(code, self.detail_top, self.detail_end(), self.page()) {
            self.detail_top = top;
        }
    }

    /// Chooses a line and scrolls to it.
    fn choose_part(&mut self, part: usize) {
        self.part = part.min(self.detail.parts.len().saturating_sub(1));
        let Some((_, lines)) = self.detail.parts.get(self.part) else {
            return;
        };
        let (page, total) = (self.page(), self.detail.lines.len());
        // Its last line, then its first: a long one shows from the top.
        for line in [lines.end - 1, lines.start] {
            self.detail_top = keep_visible(self.detail_top, line, page, total);
        }
    }

    /// The largest useful `detail_top`; 0 when everything fits.
    pub fn detail_end(&self) -> usize {
        self.detail.lines.len().saturating_sub(self.page())
    }

    fn toggle(&mut self) {
        if let Some(selection) = self.selection() {
            let id = selection.id;
            let _ = self.session.dispatch(Intent::ToggleCollapse(id));
            self.refresh();
        }
    }

    fn level(&mut self, intent: fn(NodeId) -> Intent) {
        if let Some(selection) = self.selection().filter(|_| self.sees_selection()) {
            self.edit(intent(selection.id));
        }
    }

    fn select_parent(&mut self) {
        if let Some(id) = self.parent().filter(|_| self.sees_selection()) {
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
        // An id of a drawn row may be of a Node that is gone since: refused,
        // and nothing is selected anew.
        let _ = self.session.dispatch(Intent::SelectNode(id));
        self.refresh();
    }

    fn has_tree(&self) -> bool {
        self.raw_pane().is_none_or(|pane| pane.has_tree)
    }

    /// Scrolls the **Raw pane** to its caret.
    fn keep_caret_visible(&mut self) {
        if self.scrolled {
            return;
        }
        let Some(pane) = &self.snapshot.raw else {
            return;
        };
        let (line, caret, total) = (pane.caret_line, pane.caret, pane.total_lines);
        if let Some(text) = self.session.raw_line(line) {
            let column = raw::column_of(&text.text, caret - text.start);
            let width = self.areas.as_ref().map_or(0, |areas| areas.raw_width());
            self.raw.left = raw::keep_column(self.raw.left, column, width.max(1));
        }
        let top = keep_visible(self.raw.top, line, self.page(), total);
        if top != self.raw.top {
            self.raw.top = top;
            self.take_snapshot();
        }
    }

    /// The rows or lines to ask for, by what the last Snapshot showed.
    fn wanted(&self) -> std::ops::Range<usize> {
        let page = self.page();
        if self.repair().is_some() {
            self.repair_top..self.repair_top + self.repair_page()
        } else if self.raw_pane().is_some() {
            self.raw.top..self.raw.top + page
        } else {
            self.top.saturating_sub(page)..self.top + 2 * page
        }
    }

    fn take_snapshot(&mut self) {
        let range = self.wanted();
        self.first = range.start;
        self.snapshot = self.session.snapshot(range.clone());
        // Something else may be shown now.
        let range_now = self.wanted();
        if range_now != range {
            self.first = range_now.start;
            self.snapshot = self.session.snapshot(range_now);
        }
    }

    fn lay_out(&mut self) {
        let shown = self.shown_focus();
        let detail = self.show_detail || shown == Focus::Detail;
        self.areas = ui::areas(self.size, shown, detail, self.detail_width, self.listed());
    }

    /// The entries of the **Problems list**, with the one of the selected
    /// Node, if it has any, in the window.
    fn take_problems(&mut self) {
        let of = self.session.problems(self.problem..self.problem + 1);
        let selected = self.selection().map(|selection| selection.id);
        if of.first().map(|problem| problem.node) != selected {
            self.problem = self.found().current.unwrap_or(self.problem);
        }
        let total = self.found().total;
        self.problem = self.problem.min(total.saturating_sub(1));
        let page = self.areas.as_ref().map_or(0, Areas::problems_page);
        self.problems_top = match self.scrolled {
            true => self.problems_top.min(total.saturating_sub(page)),
            false => keep_visible(self.problems_top, self.problem, page, total),
        };
        self.problems = (self.session).problems(self.problems_top..self.problems_top + page);
    }

    /// Takes a new Snapshot with the selected row in it, and wraps the Detail
    /// panel's lines again.
    fn refresh(&mut self) {
        self.lay_out();
        let before = self.selection().map(|selection| selection.id);
        let page = self.page();
        self.take_snapshot();
        if self.found().total == 0 && self.show_problems {
            self.show_problems = false;
            if self.focus == Focus::Problems {
                self.focus = Focus::Tree;
            }
        }
        // The list may have come, gone or changed its size.
        self.lay_out();
        if self.page() != page {
            self.take_snapshot();
        }
        let (page, shown) = (self.page(), self.shown_focus());
        self.take_problems();
        if !self.has_tree() {
            // Known only now; the page is as long as before.
            self.areas = ui::areas(self.size, Focus::Tree, false, None, 0);
        }
        self.keep_caret_visible();
        if let Some(pane) = self.repair() {
            let last = pane.total_rows.saturating_sub(self.repair_page());
            if self.repair_top > last {
                self.repair_top = last;
                self.take_snapshot();
            }
        }
        let total = self.snapshot.total_rows;
        let top = match self.selection().and_then(|selection| selection.row) {
            Some(row) if !self.scrolled => keep_visible(self.top, row, page, total),
            // The place in the tree, for when it is shown again.
            None if self.raw_pane().is_some() || self.repair().is_some() => self.top,
            _ => self.top.min(total.saturating_sub(page)),
        };
        if top != self.top {
            self.top = top;
            let held = self.first..self.first + self.snapshot.rows.len();
            if top < held.start || held.end < total.min(top + page) {
                self.take_snapshot();
            }
        }

        let width = self.areas.as_ref().and_then(|areas| areas.detail);
        self.detail = match (self.selection(), width) {
            (
                Some(Selection {
                    several: Some(several),
                    ..
                }),
                Some(_),
            ) => ui::several_view((self.texts.selected)(several.count), &self.palette),
            (Some(selection), Some(area)) => ui::detail_view(
                &selection.detail,
                area.width - 1,
                shown == Focus::Detail,
                self,
            ),
            _ => DetailView::default(),
        };
        if self.selection().map(|selection| selection.id) == before {
            self.detail_top = self.detail_top.min(self.detail_end());
            self.part = self.part.min(self.detail.parts.len().saturating_sub(1));
        } else {
            self.detail_top = 0;
            self.part = 0;
        }
    }
}

/// A cursor from the start: selects the first row, unless a Node is selected.
fn select_first(session: &mut Session) {
    let snapshot = session.snapshot(0..1);
    if let (None, Some(row)) = (&snapshot.selection, snapshot.rows.first()) {
        let _ = session.dispatch(Intent::SelectNode(row.id));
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
    use crate::text::texts;
    use tagy_core::Language;

    pub fn app(xml: &str, width: u16, height: u16) -> App {
        app_of("a.xml", xml, width, height)
    }

    pub fn app_of(name: &str, text: &str, width: u16, height: u16) -> App {
        let session = Session::load(text, name).expect("well-formed");
        let mut app = App::new(
            session,
            File::new(name.as_ref()),
            texts(Language::English),
            true,
        );
        app.resize(Size::new(width, height));
        app
    }

    pub fn chinese(xml: &str, width: u16, height: u16) -> App {
        let mut app = app(xml, width, height);
        app.texts = texts(Language::TraditionalChinese);
        app.refresh();
        app
    }

    pub fn press(app: &mut App, codes: &[KeyCode]) {
        for &code in codes {
            app.on_key(KeyEvent::new(code, KeyModifiers::NONE));
        }
    }

    pub fn type_text(app: &mut App, text: &str) {
        for c in text.chars() {
            press(app, &[Char(c)]);
        }
    }

    fn control(app: &mut App, c: char) {
        app.on_key(KeyEvent::new(Char(c), KeyModifiers::CONTROL));
    }

    use KeyCode::*;

    fn panel(app: &App) -> Option<u16> {
        Some(app.areas.as_ref()?.detail?.width)
    }

    #[test]
    fn brackets_change_the_width_of_the_detail_panel_within_its_limits() {
        for (width, default, most) in [(60, 24, 29), (80, 26, 49), (200, 48, 169)] {
            let mut app = app(NESTED, width, 24);
            assert_eq!(panel(&app), Some(default));
            press(&mut app, &[Char('[')]);
            assert_eq!(panel(&app), Some(default + 2));
            press(&mut app, &[Char(']'), Char(']')]);
            assert_eq!(panel(&app), Some(default - 2));
            press(&mut app, &[Char('[')].repeat(100));
            assert_eq!(panel(&app), Some(most), "{width}");
            press(&mut app, &[Char(']')].repeat(100));
            assert_eq!(panel(&app), Some(20), "{width}");
            press(&mut app, &[Char('\\')]);
            assert_eq!(panel(&app), Some(default));
        }
    }

    #[test]
    fn a_small_window_does_not_change_the_asked_width() {
        let mut app = app(NESTED, 200, 24);
        press(&mut app, &[Char('[')].repeat(100));
        app.resize(Size::new(60, 24));
        assert_eq!(panel(&app), Some(29));
        app.resize(Size::new(200, 24));
        assert_eq!(panel(&app), Some(169));
        // Under 60 columns it is not beside the tree.
        app.resize(Size::new(40, 24));
        press(&mut app, &[Char(']'), Char('\\')]);
        app.resize(Size::new(200, 24));
        assert_eq!(panel(&app), Some(169));
        press(&mut app, &[Char('i'), Char('[')]);
        assert_eq!(app.notice.as_deref(), Some("i shows the Detail panel"));
    }

    #[test]
    fn the_width_and_visibility_are_kept_but_not_those_of_tab() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("ui");
        let start = |width| {
            let mut app = app(NESTED, width, 24);
            app.keep_in(path.clone());
            app.refresh();
            app
        };
        let mut first = start(80);
        assert!(!path.exists());
        press(&mut first, &[Char('['), Char('i')]);
        let mut second = start(80);
        assert_eq!((panel(&second), second.show_detail), (None, false));
        press(&mut second, &[Tab, Tab]);
        assert!(second.show_detail);
        assert!(!start(80).show_detail, "tab does not keep it");
        press(&mut second, &[Char('i'), Char('i')]);
        assert_eq!(panel(&start(80)), Some(28));
    }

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

    // --- Editing ----------------------------------------------------------

    /// Opens every row, selects the one showing `text`, runs `keys`, and
    /// gives the document.
    fn edited(xml: &str, text: &str, keys: &dyn Fn(&mut App)) -> String {
        let mut app = app_at(xml, text);
        keys(&mut app);
        app.session.serialize()
    }

    fn app_at(xml: &str, text: &str) -> App {
        let mut app = app(xml, 80, 24);
        let closed = |app: &App| {
            let mut rows = app.visible_rows();
            let row = rows.find(|row| row.1.fold == Some(Fold::Collapsed));
            row.map(|row| row.1.id)
        };
        while let Some(id) = closed(&app) {
            app.select(id);
            app.toggle();
        }
        let found = app.visible_rows().find(|row| row.1.text == text);
        let id = found.unwrap_or_else(|| panic!("no row {text:?}")).1.id;
        app.select(id);
        app
    }

    fn error(app: &App) -> Option<&str> {
        app.field.as_ref()?.error.as_deref()
    }

    #[test]
    fn enter_edits_every_kind_from_the_tree() {
        let xml = "<?p x?><r><a k=\"1\">t</a><!--c--><b/><!--d--></r>";
        let add = |app: &mut App| {
            press(app, &[Enter]);
            type_text(app, "2");
            press(app, &[Enter]);
            assert!(app.field.is_none(), "{:?}", error(app));
            press(app, &[Char('z'), Char('e'), Char('2'), Enter]);
            assert_eq!(app.focus, Focus::Tree);
        };
        for (row, from, to) in [
            ("<?p x?>", "<?p x?>", "<?p x2?>"),
            ("a k=\"1\"", "<a k=\"1\">t</a>", "<a2 k=\"1\">t</a2>"),
            ("t", ">t<", ">t2<"),
            ("b", "<b/>", "<b2/>"),
        ] {
            assert_eq!(edited(xml, row, &add), xml.replace(from, to));
        }
        // A Comment with a row of its own.
        let xml = "<r>\n  <!--c-->\n</r>";
        assert_eq!(edited(xml, "c", &add), xml.replace("c", "c2"));
    }

    #[test]
    fn attributes_are_added_changed_renamed_and_deleted() {
        let xml = "<r><a k=\"1\" m=\"2\"/></r>";
        let check = |keys: &dyn Fn(&mut App), expected: &str| {
            let mut app = app_at(xml, "a k=\"1\" m=\"2\"");
            press(&mut app, &[Tab]);
            keys(&mut app);
            assert!(app.field.is_none(), "{:?}", error(&app));
            assert_eq!(app.session.serialize(), format!("<r><a{expected}/></r>"));
            press(&mut app, &[Char('z')]);
            assert_eq!(app.session.serialize(), xml, "one undo step");
        };
        check(
            &|app| {
                press(app, &[Down, Down, Enter]);
                type_text(app, "&amp;");
                press(app, &[Enter]);
            },
            " k=\"1\" m=\"2&amp;\"",
        );
        check(
            &|app| press(app, &[Down, Char('n'), Backspace, Char('j'), Enter]),
            " j=\"1\" m=\"2\"",
        );
        check(&|app| press(app, &[Down, Char('d')]), " m=\"2\"");
        for open in [&[Char('a')][..], &[End, Enter]] {
            check(
                &|app| {
                    press(app, open);
                    type_text(app, "n");
                    press(app, &[Enter]);
                    type_text(app, "3");
                    press(app, &[Enter]);
                    assert_eq!(app.chosen_part(), Some(Part::Attribute(2)));
                },
                " k=\"1\" m=\"2\" n=\"3\"",
            );
        }
        // An empty value is a value.
        check(
            &|app| press(app, &[Char('a'), Char('n'), Enter, Enter]),
            " k=\"1\" m=\"2\" n=\"\"",
        );
        assert_eq!(
            edited(xml, "a k=\"1\" m=\"2\"", &|app| {
                press(app, &[Tab, Char('a'), Char('n'), Enter, Char('3'), Esc]);
            }),
            xml,
            "cancelled before the value"
        );
    }

    #[test]
    fn an_automatic_wrap_in_html_proposes_span() {
        let mut app = app_of("a.html", "<p>a</p>", 80, 14);
        press(&mut app, &[Char('9'), Down, Tab, Char('a')]);
        assert_eq!(app.field.as_ref().map(Field::text), Some("span".into()));
        press(&mut app, &[Enter]);
        assert_eq!(app.session.serialize(), "<p><span>a</span></p>");
    }

    #[test]
    fn markdown_gets_a_block_after_the_selected_one() {
        let mut app = app_of("a.md", "# a\n\n```\nb\n```\n", 80, 14);
        press(&mut app, &[Char('a')]);
        type_text(&mut app, "c");
        press(&mut app, &[Enter]);
        assert_eq!(app.session.serialize(), "# a\n\nc\n\n```\nb\n```\n");
        // Only what Markdown has a place for can be added.
        press(&mut app, &[Down, Tab, Char('a')]);
        type_text(&mut app, "id");
        press(&mut app, &[Enter]);
        assert!(error(&app).unwrap().contains("no place for this new"));
        press(&mut app, &[Esc, Char('a')]);
        type_text(&mut app, "info");
        press(&mut app, &[Enter]);
        type_text(&mut app, "js");
        press(&mut app, &[Enter]);
        assert_eq!(app.session.serialize(), "# a\n\nc\n\n```js\nb\n```\n");
    }

    #[test]
    fn a_page_without_anything_opens_as_text() {
        let mut app = app_of("a.html", "", 80, 14);
        type_text(&mut app, "<p>a");
        press(&mut app, &[Esc]);
        press(&mut app, &[Char('a')]);
        assert_eq!(app.session.serialize(), "<p>a");
    }

    #[test]
    fn a_text_gets_a_tag_before_its_attribute() {
        let mut app = app_at("<r>one</r>", "one");
        press(&mut app, &[Tab, Char('a'), Enter]);
        assert_eq!(error(&app), Some("a name cannot be empty"));
        type_text(&mut app, "b");
        press(&mut app, &[Enter]);
        type_text(&mut app, "k");
        press(&mut app, &[Enter]);
        type_text(&mut app, "v");
        press(&mut app, &[Enter]);
        assert_eq!(app.session.serialize(), "<r><b k=\"v\">one</b></r>");
        press(&mut app, &[Char('z')]);
        assert_eq!(app.session.serialize(), "<r><b>one</b></r>");
        press(&mut app, &[Char('z')]);
        assert_eq!(app.session.serialize(), "<r>one</r>");
        // Without a name, the tag stays.
        press(&mut app, &[Char('a'), Char('b'), Enter, Esc]);
        assert_eq!(app.session.serialize(), "<r><b>one</b></r>");
        assert_eq!((label(&app), app.focus), ("b", Focus::Detail));
    }

    #[test]
    fn a_new_attribute_name_is_checked_before_its_value() {
        let mut app = app_at("<r k=\"1\"/>", "r k=\"1\"");
        press(&mut app, &[Tab, Char('a'), Enter]);
        assert_eq!(error(&app), Some("a name cannot be empty"));
        press(&mut app, &[Char('1'), Enter]);
        assert_eq!(error(&app), Some("not a valid name: '1'"));
        press(&mut app, &[Backspace, Char('k'), Enter]);
        assert_eq!(error(&app), Some("'k' is already here; edit its value"));
    }

    #[test]
    fn the_trailing_comment_is_edited_and_deleted() {
        for (xml, row, down) in [
            ("<r><a/> <!--c--></r>", "a", 2),
            ("<r>one <!--c--></r>", "one ", 1),
        ] {
            let mut app = app_at(xml, row);
            press(&mut app, &[Tab]);
            press(&mut app, &vec![Down; down]);
            assert_eq!(app.chosen_part(), Some(Part::Comment));
            press(&mut app, &[Enter, Char('2'), Enter]);
            assert_eq!(app.session.serialize(), xml.replace("c", "c2"));
            press(&mut app, &[Char('d')]);
            assert!(!app.session.serialize().contains("<!--"));
            assert_eq!(app.notice, None);
        }
    }

    #[test]
    fn an_unchanged_field_makes_no_edit() {
        let xml = "<r><a>one\r\ntwo</a></r>";
        let mut app = app_at(xml, "one\r\ntwo");
        press(&mut app, &[Enter, Enter]);
        assert!(app.field.is_none() && !app.can_undo());
        press(&mut app, &[Enter, Char('x'), Backspace, Enter]);
        assert!(!app.can_undo());
        press(&mut app, &[Enter, Char('x'), Esc]);
        assert_eq!(app.session.serialize(), xml);
    }

    #[test]
    fn new_lines_are_typed_and_pasted_as_the_file_ends_its_lines() {
        for eol in ["\n", "\r\n"] {
            let xml = format!("<r>{eol}  <a>t</a>{eol}</r>");
            let mut app = app_at(&xml, "t");
            press(&mut app, &[Enter]);
            control(&mut app, 'j');
            type_text(&mut app, "q");
            app.on_key(KeyEvent::new(Enter, KeyModifiers::ALT));
            app.on_paste("u\rv\r\nw");
            assert!(app.field.is_some(), "a pasted line break is not Enter");
            press(&mut app, &[Enter]);
            let text = ["t", "q", "u", "v", "w"].join(eol);
            assert_eq!(
                app.session.serialize(),
                xml.replace(">t<", &format!(">{text}<"))
            );
        }
        // A name is one line.
        let mut app = app_at("<r/>", "r");
        press(&mut app, &[Enter]);
        control(&mut app, 'j');
        app.on_paste("a\nb");
        assert_eq!(error(&app), Some("a name is one line"));
        press(&mut app, &[Char('s'), Enter]);
        assert_eq!(app.session.serialize(), "<rs/>");
        // Without a field nothing happens.
        app.on_paste("dddq");
        assert_eq!(
            (app.session.serialize().as_str(), app.quit),
            ("<rs/>", false)
        );
    }

    #[test]
    fn a_field_has_the_usual_editing_keys() {
        let typed = |keys: &dyn Fn(&mut App)| {
            let mut app = app_at("<r><a>one two three</a></r>", "one two three");
            press(&mut app, &[Enter]);
            keys(&mut app);
            app.field.as_ref().map(|field| field.text())
        };
        let one = |text: &str| Some(text.to_string());
        assert_eq!(typed(&|app| control(app, 'w')), one("one two "));
        assert_eq!(typed(&|app| control(app, 'u')), one(""));
        assert_eq!(
            typed(&|app| {
                control(app, 'a');
                type_text(app, "q");
                control(app, 'k');
            }),
            one("q")
        );
        assert_eq!(
            typed(&|app| {
                press(app, &[Home, Delete, End, Left, Backspace]);
                control(app, 'z');
            }),
            one("ne two three")
        );
        assert_eq!(typed(&|app| control(app, 'c')), None, "cancels");
        assert_eq!(
            typed(&|app| press(app, &[Char('q'), Tab])),
            one("one two threeq")
        );
    }

    #[test]
    fn undo_and_redo_tell_when_there_is_nothing_left() {
        let mut app = app("<r/>", 80, 24);
        press(&mut app, &[Char('z')]);
        assert_eq!(app.notice.as_deref(), Some("nothing to undo"));
        press(&mut app, &[Enter, Char('s'), Enter, Char('z')]);
        assert_eq!(
            (app.session.serialize().as_str(), app.unsaved()),
            ("<r/>", false)
        );
        press(&mut app, &[Char('y'), Char('y')]);
        assert_eq!(app.session.serialize(), "<rs/>");
        assert_eq!(app.notice.as_deref(), Some("nothing to redo"));
        press(&mut app, &[Down]);
        assert_eq!(app.notice, None);
    }

    const LINES: &str = "<r>\n  <a/>\n  <b/>\n  <!--<c/>-->\n</r>\n";

    /// Runs `keys` on the row showing `text`, checks the document, then that
    /// one undo brings the old one back.
    #[track_caller]
    fn check(text: &str, keys: &dyn Fn(&mut App), expected: &str) {
        let mut app = app_at(LINES, text);
        keys(&mut app);
        assert_eq!((error(&app), app.notice.as_deref()), (None, None));
        assert_eq!(app.session.serialize(), expected);
        press(&mut app, &[Char('z')]);
        assert_eq!(app.session.serialize(), LINES);
        assert!(!app.can_undo());
    }

    #[test]
    fn an_insert_goes_after_inside_or_before() {
        let insert = |tabs: usize| {
            move |app: &mut App| {
                press(app, &[Char('a')]);
                press(app, &vec![Tab; tabs]);
                type_text(app, "<n/>");
                press(app, &[Enter]);
            }
        };
        let after = LINES.replace("<a/>", "<a/>\n  <n/>");
        let before = LINES.replace("<a/>", "<n/>\n  <a/>");
        check("a", &insert(0), &after);
        check("a", &insert(2), &before);
        check("a", &insert(3), &after);
        // The root takes it inside; a Leaf node has no inside.
        let last = LINES.replace("-->", "-->\n  <n/>");
        check("r", &insert(0), &last);
        let before = LINES.replace("<!--", "<n/>\n  <!--");
        check("<c/>", &insert(1), &before);

        let inside = LINES.replace("<a/>", "<a>\n    <n/>\n  </a>");
        check("a", &insert(1), &inside);

        let mut app = app_at(LINES, "a");
        press(&mut app, &[Char('a'), Char('x'), Enter]);
        let reason = "text here would join the text beside it; edit that text instead";
        assert_eq!(error(&app), Some(reason));
        press(&mut app, &[Tab, Enter]);
        assert_eq!(app.session.serialize(), LINES.replace("<a/>", "<a>x</a>"));
        // Nothing typed is nothing to do.
        press(&mut app, &[Char('a'), Enter]);
        assert!(app.field.is_none());
    }

    #[test]
    fn nodes_are_deleted_moved_wrapped_and_remarked() {
        check(
            "a",
            &|app| press(app, &[Char('d')]),
            &LINES.replace("  <a/>\n", ""),
        );
        check(
            "b",
            &|app| press(app, &[Delete]),
            &LINES.replace("  <b/>\n", ""),
        );
        let swapped = LINES.replace("<a/>\n  <b/>", "<b/>\n  <a/>");
        check("a", &|app| press(app, &[Char('J')]), &swapped);
        check("b", &|app| press(app, &[Char('K')]), &swapped);
        check(
            "a",
            &|app| press(app, &[Char('t'), Char('w'), Enter]),
            &LINES.replace("<a/>", "<w>\n    <a/>\n  </w>"),
        );
        check(
            "a",
            &|app| press(app, &[Char('r')]),
            &LINES.replace("<a/>", "<!--<a/>-->"),
        );
        check(
            "<c/>",
            &|app| press(app, &[Char('r')]),
            &LINES.replace("<!--<c/>-->", "<c/>"),
        );

        // There and back.
        let mut app = app_at(LINES, "a");
        press(&mut app, &[Char('t'), Char('w'), Enter, Char('T')]);
        assert_eq!(app.session.serialize(), LINES);
        press(&mut app, &[Char('r'), Char('r')]);
        assert_eq!(app.session.serialize(), LINES);
    }

    #[test]
    fn a_refused_change_says_why_and_changes_nothing() {
        for (row, key, reason) in [
            ("r", 'd', "cannot delete the document's only root Element"),
            ("a", 'K', "already the first among its siblings"),
            ("<c/>", 'J', "already the last among its siblings"),
            ("<c/>", 'T', "only an Element can be unwrapped"),
            ("a", 'v', "nothing copied yet: c copies a Node"),
        ] {
            let mut app = app_at(LINES, row);
            press(&mut app, &[Char(key)]);
            assert_eq!(app.notice.as_deref(), Some(reason));
            assert!(!app.unsaved());
        }
        let mut app = app_at(LINES, "a");
        press(&mut app, &[Char('t'), Enter]);
        assert_eq!(error(&app), Some("a name cannot be empty"));
    }

    #[test]
    fn a_copy_goes_to_the_clipboard_and_can_be_inserted() {
        let mut app = app_at(LINES, "a");
        press(&mut app, &[Char('c')]);
        assert_eq!(app.to_clipboard.take().as_deref(), Some("<a/>"));
        assert_eq!(app.notice.as_deref(), Some("copied"));
        press(&mut app, &[Down, Char('v'), Enter]);
        assert_eq!(
            app.session.serialize(),
            LINES.replace("<b/>", "<b/>\n  <a/>")
        );
        press(&mut app, &[Char('v')]);
        assert_eq!(app.field.as_ref().unwrap().text(), "<a/>", "more than once");
    }

    #[test]
    fn a_cut_node_goes_into_another_parent_with_its_comments() {
        let start = "<r>\n  <!--one-->\n  <a>\n    <b/>\n  </a> <!--side-->\n  <p/>\n</r>\n";
        let mut app = app_at(start, "a");
        press(&mut app, &[Char('X')]);
        assert_eq!(app.notice.as_deref(), Some("cut: v inserts it"));
        assert!(app.to_clipboard.take().unwrap().starts_with("<!--one-->"));
        assert_eq!(label(&app), "p");
        press(&mut app, &[Char('v'), Tab, Enter]);
        assert_eq!(
            app.session.serialize(),
            "<r>\n  <p>\n    <!--one-->\n    <a>\n      <b/>\n    </a> <!--side-->\n  </p>\n</r>\n"
        );
        assert_eq!(label(&app), "a");
        press(&mut app, &[Backspace, Backspace, Char('X')]);
        assert_eq!(
            app.notice.as_deref(),
            Some("cannot delete the document's only root Element")
        );
    }

    fn shift(app: &mut App, codes: &[KeyCode]) {
        for &code in codes {
            app.on_key(KeyEvent::new(code, KeyModifiers::SHIFT));
        }
    }

    #[test]
    fn several_nodes_are_selected_and_changed_together() {
        let count = |app: &App| app.several().map(|several| several.count);
        let mut app = app_at(LINES, "a");
        shift(&mut app, &[Down, Down, Down, Up]);
        assert_eq!((count(&app), label(&app)), (Some(2), "b"));
        for key in [Enter, Tab, Char('e'), Char('a'), Char('K'), Char('T')] {
            press(&mut app, &[key]);
            let notice = app.notice.take().unwrap();
            assert!(notice.contains("one Node only"), "{notice}");
            assert_eq!((count(&app), app.focus), (Some(2), Focus::Tree));
            assert!(app.field.is_none());
        }
        press(&mut app, &[Char('c')]);
        assert_eq!(app.to_clipboard.take().as_deref(), Some("<a/>\n  <b/>"));
        press(&mut app, &[Char('t'), Char('w'), Enter]);
        let wrapped = LINES.replace("<a/>\n  <b/>", "<w>\n    <a/>\n    <b/>\n  </w>");
        assert_eq!(app.session.serialize(), wrapped);
        assert_eq!((count(&app), label(&app)), (None, "w"));
        press(&mut app, &[Char('z'), Home, Down]);
        shift(&mut app, &[Down]);
        // What was copied goes after them; inside is no place.
        press(&mut app, &[Char('v'), Tab]);
        let target = &app.field.as_ref().unwrap().target;
        assert_eq!(target, &Target::Insert(InsertPosition::Before));
        press(&mut app, &[Tab, Enter]);
        assert_eq!(
            app.session.serialize(),
            LINES.replace("<b/>", "<b/>\n  <a/>\n  <b/>")
        );
        press(&mut app, &[Char('z'), Home, Down]);
        shift(&mut app, &[Down]);
        press(&mut app, &[Char('d')]);
        assert_eq!(
            app.session.serialize(),
            LINES.replace("  <a/>\n  <b/>\n", "")
        );
        press(&mut app, &[Char('z'), Home, Down]);
        shift(&mut app, &[Down]);
        press(&mut app, &[Up]);
        assert_eq!(count(&app), None, "a move ends it");
    }

    #[test]
    fn the_document_or_the_selected_nodes_are_formatted() {
        const FLAT: &str = "<r>\n  <a><b/></a>\n  <c><d/></c>\n  <e><f/></e>\n</r>\n";
        let a = FLAT.replace("<a><b/></a>", "<a>\n    <b/>\n  </a>");
        let two = a.replace("<c><d/></c>", "<c>\n    <d/>\n  </c>");
        let all = two.replace("<e><f/></e>", "<e>\n    <f/>\n  </e>");
        let run = |keys: &dyn Fn(&mut App), expected: &str| {
            let mut app = app_at(FLAT, "a");
            keys(&mut app);
            assert_eq!(app.notice.as_deref(), Some("formatted"));
            assert_eq!(app.session.serialize(), expected);
            app
        };
        let mut app = run(&|app| press(app, &[Char('=')]), &a);
        assert_eq!(label(&app), "a", "the selection stays");
        press(&mut app, &[Char('=')]);
        assert_eq!(app.notice.as_deref(), Some("nothing to format"));
        press(&mut app, &[Char('z')]);
        assert_eq!(app.session.serialize(), FLAT);
        assert!(!app.can_undo(), "one step, and none for the second");

        let several = |app: &mut App| {
            press(app, &[Left]);
            shift(app, &[Down]);
            press(app, &[Char('=')]);
        };
        let app = run(&several, &two);
        assert_eq!(app.several().map(|several| several.count), Some(2));

        run(&|app| press(app, &[Char('F')]), &all);
        // The whole document also from the Detail panel, where `=` does nothing.
        let mut app = run(&|app| press(app, &[Tab, Char('F')]), &all);
        press(&mut app, &[Char('z'), Char('=')]);
        assert_eq!((app.session.serialize(), app.notice), (FLAT.into(), None));
    }

    #[test]
    fn a_question_mark_opens_the_list_of_keys() {
        let mut app = app(TEN, 80, 14); // 10 rows of content
        press(&mut app, &[Char('?'), Down, Char('d')]);
        assert_eq!((app.keys_top, row(&app)), (Some(1), 0));
        press(&mut app, &[End, Down]);
        let last = ui::key_lines(false, 80, texts(Language::English)).len() - 10;
        assert_eq!(app.keys_top, Some(last));
        press(&mut app, &[Char('q')]);
        assert_eq!(
            (app.keys_top, app.quit),
            (None, false),
            "closes only the list"
        );
        press(&mut app, &[Enter]);
        type_text(&mut app, "?");
        assert_eq!(app.keys_top, None, "in a field it is text");
    }

    // --- Search, filter, hidden Comments -------------------------------------

    const FRUIT: &str =
        "<r>\n  <fig/>\n  <a>pear</a>\n  <!--fig-->\n  <b><pear/></b>\n  <c/>\n</r>";

    fn found(app: &App) -> Option<(Option<usize>, usize, bool)> {
        let search = app.search()?;
        Some((search.current, search.total, search.filter))
    }

    #[test]
    fn typing_counts_and_enter_goes_to_a_match() {
        let mut app = app(FRUIT, 80, 24);
        press(&mut app, &[Char('/')]);
        type_text(&mut app, "pear");
        assert_eq!(found(&app), Some((None, 2, false)));
        assert_eq!(label(&app), "r", "the selection stays");
        press(&mut app, &[Enter]);
        assert!(app.field.is_none());
        assert_eq!((label(&app), found(&app).unwrap().0), ("text", Some(0)));
        press(&mut app, &[Char('n')]);
        assert_eq!(label(&app), "pear");
        press(&mut app, &[Char('n')]);
        assert_eq!(label(&app), "text", "around the end");
        press(&mut app, &[Char('N')]);
        assert_eq!(label(&app), "pear");
        // On a Match already: stays.
        press(&mut app, &[Char('/'), Backspace, Enter]);
        assert_eq!((label(&app), found(&app).unwrap().0), ("pear", Some(1)));
        press(&mut app, &[Esc]);
        assert_eq!((label(&app), found(&app)), ("pear", None));
        assert!(!app.quit && !app.unsaved() && !app.can_undo());
    }

    #[test]
    fn enter_without_a_match_keeps_the_bar_open() {
        let mut app = app(FRUIT, 80, 24);
        press(&mut app, &[Char('/'), Char('z'), Enter]);
        assert!(app.field.is_some());
        press(&mut app, &[Backspace, Enter]);
        assert!(app.field.is_none(), "nothing typed: nothing to search for");
        assert_eq!(found(&app), None);
        control(&mut app, 'c');
        assert!(app.quit);
        let mut app = self::app(FRUIT, 80, 24);
        press(&mut app, &[Char('/'), Char('f'), Tab]);
        control(&mut app, 'c');
        assert_eq!((app.quit, found(&app)), (false, None), "in the bar: ends");
    }

    #[test]
    fn a_pasted_text_is_searched_for_too() {
        let mut app = app(FRUIT, 80, 24);
        press(&mut app, &[Char('/')]);
        app.on_paste("fig");
        assert_eq!(found(&app), Some((None, 2, false)));
        app.on_paste("a\nb");
        assert_eq!(error(&app), Some("one line only"));
        assert_eq!(found(&app), Some((None, 2, false)));
    }

    #[test]
    fn the_filter_goes_on_and_off_in_the_bar_and_the_tree() {
        let texts = |app: &App| -> Vec<String> {
            app.visible_rows().map(|row| row.1.text.clone()).collect()
        };
        let mut app = app(FRUIT, 80, 24);
        let all = texts(&app);
        press(&mut app, &[Char('f')]);
        assert!(app.field.is_some(), "asks for a text first");
        assert_eq!(texts(&app), all);
        type_text(&mut app, "pe");
        let pears = ["r", "a", "pear", "b", "pear"];
        assert_eq!(texts(&app), pears);
        press(&mut app, &[Tab]);
        assert_eq!(texts(&app), all);
        press(&mut app, &[Tab, Enter]);
        assert_eq!(texts(&app), pears);
        press(&mut app, &[Char('K')]);
        let reason = "end the filter first: this could pass Nodes it hides";
        assert_eq!(app.notice.as_deref(), Some(reason));
        press(&mut app, &[Char('f')]);
        assert_eq!(found(&app), Some((Some(0), 2, false)));
        press(&mut app, &[Char('f'), Char('d')]);
        assert_eq!(texts(&app), ["r", "b", "pear"]);
        assert_eq!(label(&app), "pear");
        press(&mut app, &[Esc]);
        assert_eq!(found(&app), None);
        assert_eq!(texts(&app), ["r", "fig", "a", "fig", "b", "pear", "c"]);
    }

    #[test]
    fn an_empty_filter_leaves_nothing_to_change() {
        let mut app = app(FRUIT, 80, 24);
        press(&mut app, &[Char('/'), Char('f'), Enter, Char('/')]);
        type_text(&mut app, "zz");
        // Not reachable by keys: leaves the bar with nothing found.
        app.field = None;
        press(&mut app, &[Char('f')]);
        assert_eq!(app.visible_rows().count(), 0);
        for key in ['e', 'd', 'a', 't', 'T', 'r', 'c', 'v', 'j', 'l', ' '] {
            press(&mut app, &[Char(key), Tab, Enter, Backspace]);
            assert!(app.field.is_none() && app.focus == Focus::Tree, "{key}");
        }
        assert_eq!(app.session.serialize(), FRUIT);
        press(&mut app, &[Esc]);
        assert_eq!((label(&app), row(&app)), ("fig", 1));
    }

    #[test]
    fn a_smaller_tree_is_scrolled_into_view() {
        let mut app = app(TEN, 80, 8);
        press(&mut app, &[End, Char('/')]);
        press(&mut app, &[Char('a'), Tab]);
        assert_eq!(app.top, 0);
        press(&mut app, &[Enter, Esc]);
        assert_eq!((label(&app), row(&app)), ("a", 1));
        // Only typing, so the selected row is not among the few.
        let mut app = self::app(TEN, 80, 8);
        press(&mut app, &[End, Char('f'), Char('a')]);
        assert_eq!((app.top, app.visible_rows().count()), (0, 2));
        assert_eq!(app.selection().unwrap().row, None);
        press(&mut app, &[Esc]);
        assert_eq!((label(&app), row(&app), app.top), ("i", 9, 6));
    }

    #[test]
    fn comments_are_hidden_until_an_edit_ends_on_one() {
        let mut app = app(FRUIT, 80, 24);
        press(&mut app, &[Down, Down, Down]);
        assert_eq!(label(&app), "comment");
        press(&mut app, &[Char('C')]);
        assert_eq!((app.comments_hidden(), label(&app)), (true, "b"));
        press(&mut app, &[Char('r')]);
        assert_eq!((app.comments_hidden(), label(&app)), (false, "comment"));
    }

    #[test]
    fn digits_open_and_close_the_whole_tree_or_a_level() {
        let mut app = app("<r><a><b>x</b></a><c/></r>", 80, 24);
        press(&mut app, &[Char('9'), End, Up]);
        assert_eq!((label(&app), row(&app)), ("text", 3));
        press(&mut app, &[Char('2')]);
        assert_eq!((label(&app), row(&app)), ("b", 2));
        press(&mut app, &[Char('0')]);
        assert_eq!((label(&app), row(&app)), ("r", 0));
        for rows in [1, 3, 4, 5] {
            assert_eq!(app.visible_rows().count(), rows);
            press(&mut app, &[Char('1')]);
        }
        assert!(!app.can_undo());
        // Typed, they are text.
        press(&mut app, &[Char('/'), Char('9'), Char('0')]);
        assert_eq!(app.visible_rows().count(), 5);
    }

    #[test]
    fn n_without_a_search_says_what_searches() {
        let mut app = app(FRUIT, 80, 24);
        press(&mut app, &[Char('n')]);
        assert_eq!(
            app.notice.as_deref(),
            Some("nothing searched for yet: / searches")
        );
    }

    // --- Saving and leaving -------------------------------------------------

    fn on_disk(folder: &tempfile::TempDir) -> App {
        let path = folder.path().join("a.xml");
        std::fs::write(&path, "<r/>").unwrap();
        let english = texts(Language::English);
        let mut file = File::new(&path);
        let session = file.load(english).unwrap();
        let mut app = App::new(session, file, english, true);
        app.resize(Size::new(80, 24));
        app
    }

    fn content(app: &App) -> String {
        std::fs::read_to_string(&app.file.path).unwrap()
    }

    #[test]
    fn w_and_ctrl_s_save() {
        let folder = tempfile::tempdir().unwrap();
        let mut app = on_disk(&folder);
        press(&mut app, &[Enter, Char('s'), Enter]);
        assert!(app.unsaved());
        press(&mut app, &[Char('w')]);
        assert_eq!((content(&app).as_str(), app.unsaved()), ("<rs/>", false));
        assert_eq!(app.notice.as_deref(), Some("saved"));
        press(&mut app, &[Char('z')]);
        assert!(app.unsaved(), "undo leads away from the saved state");
        control(&mut app, 's');
        assert_eq!((content(&app).as_str(), app.unsaved()), ("<r/>", false));
        press(&mut app, &[Char('q')]);
        assert!(app.quit);
    }

    #[test]
    fn leaving_with_unsaved_changes_asks() {
        let folder = tempfile::tempdir().unwrap();
        let mut app = on_disk(&folder);
        press(&mut app, &[Enter, Char('s'), Enter, Char('q')]);
        assert_eq!((app.quit, app.question), (false, Some(Question::Quit)));
        press(&mut app, &[Enter, Char('q'), Char('x')]);
        control(&mut app, 'c');
        assert_eq!((app.quit, app.question), (false, Some(Question::Quit)));
        press(&mut app, &[Esc]);
        assert_eq!((app.quit, app.question), (false, None));
        control(&mut app, 'c');
        assert_eq!(app.question, Some(Question::Quit));
        press(&mut app, &[Char('d')]);
        assert_eq!((app.quit, content(&app).as_str()), (true, "<r/>"));

        let mut app = on_disk(&folder);
        press(&mut app, &[Enter, Char('s'), Enter, Char('q'), Char('s')]);
        assert_eq!((app.quit, content(&app).as_str()), (true, "<rs/>"));
    }

    #[test]
    fn saving_over_another_programs_change_asks() {
        let folder = tempfile::tempdir().unwrap();
        let mut app = on_disk(&folder);
        press(&mut app, &[Enter, Char('s'), Enter]);
        std::fs::write(&app.file.path, "<other/>").unwrap();
        press(&mut app, &[Char('q'), Char('s')]);
        assert_eq!(app.question, Some(Question::Overwrite { quit: true }));
        press(&mut app, &[Esc]);
        assert_eq!((app.quit, app.unsaved()), (false, true));
        assert_eq!(content(&app), "<other/>");
        press(&mut app, &[Char('w'), Char('o')]);
        assert_eq!((content(&app).as_str(), app.unsaved()), ("<rs/>", false));
    }

    #[test]
    fn a_failed_save_keeps_the_changes_and_the_program_open() {
        let folder = tempfile::tempdir().unwrap();
        let mut app = on_disk(&folder);
        press(&mut app, &[Enter, Char('s'), Enter]);
        folder.close().unwrap();
        press(&mut app, &[Char('q'), Char('s')]);
        assert!(!app.quit && app.unsaved());
        let notice = app.notice.as_deref().unwrap();
        assert!(notice.starts_with("not saved: "), "{notice}");
    }

    // --- The Raw pane -----------------------------------------------------

    fn with(app: &mut App, modifiers: KeyModifiers, codes: &[KeyCode]) {
        for &code in codes {
            app.on_key(KeyEvent::new(code, modifiers));
        }
    }

    const CTRL: KeyModifiers = KeyModifiers::CONTROL;
    const ALT: KeyModifiers = KeyModifiers::ALT;
    const SHIFT: KeyModifiers = KeyModifiers::SHIFT;

    fn raw_app(xml: &str) -> App {
        let mut app = app(xml, 80, 24);
        press(&mut app, &[Char('x')]);
        with(&mut app, CTRL, &[Home]);
        app
    }

    /// The text with `|` at the caret.
    fn shown(app: &App) -> String {
        let pane = app.raw_pane().expect("the Raw pane");
        let mut text = app.session.raw_text(0..pane.len).unwrap().to_string();
        text.insert(pane.caret, '|');
        text
    }

    #[test]
    fn the_caret_moves_by_characters_words_and_lines() {
        let mut app = raw_app("<r>\r\n<a k='é一'/>\r\n\r\n</r>");
        type Step = (KeyModifiers, KeyCode, &'static str);
        let none = KeyModifiers::NONE;
        let steps: [Step; 27] = [
            (none, Left, "|<r>\r\n<a k='é一'/>\r\n\r\n</r>"),
            (none, End, "<r>|\r\n<a k='é一'/>\r\n\r\n</r>"),
            (none, Right, "<r>\r\n|<a k='é一'/>\r\n\r\n</r>"),
            (none, Left, "<r>|\r\n<a k='é一'/>\r\n\r\n</r>"),
            (none, Down, "<r>\r\n<a |k='é一'/>\r\n\r\n</r>"),
            (none, End, "<r>\r\n<a k='é一'/>|\r\n\r\n</r>"),
            // The wanted column stays through a shorter line.
            (none, Down, "<r>\r\n<a k='é一'/>\r\n|\r\n</r>"),
            (none, Down, "<r>\r\n<a k='é一'/>\r\n\r\n</r>|"),
            (none, Down, "<r>\r\n<a k='é一'/>\r\n\r\n</r>|"),
            (none, Up, "<r>\r\n<a k='é一'/>\r\n|\r\n</r>"),
            (none, Up, "<r>\r\n<a k='é一'/>|\r\n\r\n</r>"),
            (none, Left, "<r>\r\n<a k='é一'/|>\r\n\r\n</r>"),
            (none, Left, "<r>\r\n<a k='é一'|/>\r\n\r\n</r>"),
            (none, Left, "<r>\r\n<a k='é一|'/>\r\n\r\n</r>"),
            (CTRL, Left, "<r>\r\n<a k='|é一'/>\r\n\r\n</r>"),
            (ALT, Char('b'), "<r>\r\n<a k=|'é一'/>\r\n\r\n</r>"),
            (CTRL, Char('a'), "<r>\r\n|<a k='é一'/>\r\n\r\n</r>"),
            (ALT, Left, "<r>|\r\n<a k='é一'/>\r\n\r\n</r>"),
            (ALT, Left, "<r|>\r\n<a k='é一'/>\r\n\r\n</r>"),
            (CTRL, Right, "<r>|\r\n<a k='é一'/>\r\n\r\n</r>"),
            (ALT, Char('f'), "<r>\r\n|<a k='é一'/>\r\n\r\n</r>"),
            (ALT, Right, "<r>\r\n<|a k='é一'/>\r\n\r\n</r>"),
            (CTRL, Char('e'), "<r>\r\n<a k='é一'/>|\r\n\r\n</r>"),
            (none, PageUp, "<r>|\r\n<a k='é一'/>\r\n\r\n</r>"),
            (none, PageDown, "<r>\r\n<a k='é一'/>\r\n\r\n</r>|"),
            (CTRL, Home, "|<r>\r\n<a k='é一'/>\r\n\r\n</r>"),
            (CTRL, End, "<r>\r\n<a k='é一'/>\r\n\r\n</r>|"),
        ];
        for (number, (modifiers, code, expected)) in steps.into_iter().enumerate() {
            with(&mut app, modifiers, &[code]);
            assert_eq!(shown(&app), expected, "step {number}: {code:?}");
        }
        assert!(!app.unsaved());
    }

    #[test]
    fn letters_are_typed_and_deleted() {
        // From `a.xml` with CRLF line endings: a new line gets one too.
        let mut app = raw_app("<r>\r\nab cd e\u{301}</r>");
        press(&mut app, &[End]);
        type_text(&mut app, "q?x");
        press(&mut app, &[Tab, Enter]);
        with(&mut app, CTRL, &[Char('j')]);
        app.on_paste("1\r2\n3");
        let typed = "<r>q?x\t\r\n\r\n1\r\n2\r\n3";
        assert_eq!(shown(&app), format!("{typed}|\r\nab cd e\u{301}</r>"));
        press(&mut app, &[Delete, Backspace, Backspace, Backspace]);
        with(&mut app, CTRL, &[Char('w'), Char('h'), Char('k')]);
        assert_eq!(shown(&app), "<r>q?x\t\r\n\r\n|");
        with(&mut app, CTRL, &[Char('z')]);
        press(&mut app, &[End]);
        assert_eq!(shown(&app), "<r>q?x\t\r\n\r\nab cd e\u{301}</r>|");
        press(&mut app, &[Left, Left, Left, Left, Backspace]);
        assert_eq!(
            shown(&app),
            "<r>q?x\t\r\n\r\nab cd |</r>",
            "a whole character"
        );
        with(&mut app, CTRL, &[Char('w')]);
        assert_eq!(shown(&app), "<r>q?x\t\r\n\r\nab |</r>");
        with(&mut app, CTRL, &[Char('u'), Char('u')]);
        assert_eq!(
            shown(&app),
            "<r>q?x\t\r\n\r\n|</r>",
            "stops at the line's start"
        );
        with(&mut app, ALT, &[Char('d')]);
        assert_eq!(shown(&app), "<r>q?x\t\r\n\r\n|/r>");
        with(&mut app, CTRL, &[Char('r'), Char('q')]);
        with(&mut app, ALT, &[Char('z')]);
        assert_eq!(
            shown(&app),
            "<r>q?x\t\r\n\r\n|/r>",
            "neither types a letter"
        );
    }

    #[test]
    fn selected_text_is_cut_copied_and_replaced() {
        let mut app = raw_app("<r>one two</r>");
        with(&mut app, CTRL, &[Char('x'), Char('y')]);
        assert_eq!(app.notice.as_deref(), Some("nothing copied yet"));
        press(&mut app, &[Right, Right, Right]);
        with(&mut app, SHIFT, &[Right, Right, Right]);
        with(&mut app, ALT, &[Char('w')]);
        assert_eq!(app.to_clipboard.as_deref(), Some("one"));
        press(&mut app, &[Right]);
        with(&mut app, CTRL, &[Char('y')]);
        assert_eq!(shown(&app), "<r>one one|two</r>");

        // Ctrl+Space selects without Shift; Esc ends that and nothing else.
        with(&mut app, CTRL, &[Char(' '), Right, Char('x')]);
        assert_eq!(app.to_clipboard.as_deref(), Some("two"));
        assert_eq!(shown(&app), "<r>one one|</r>");
        with(&mut app, CTRL, &[Char(' '), Left]);
        press(&mut app, &[Esc]);
        assert!(app.raw_pane().is_some() && app.question.is_none());
        press(&mut app, &[Char('!')]);
        assert_eq!(shown(&app), "<r>one !|one</r>");

        with(&mut app, SHIFT, &[Home]);
        press(&mut app, &[Char('<')]);
        assert_eq!(shown(&app), "<|one</r>");
        with(&mut app, SHIFT, &[End]);
        press(&mut app, &[Backspace]);
        assert_eq!(shown(&app), "<|");
        // Moving without Shift lets go.
        with(&mut app, SHIFT, &[Left]);
        press(&mut app, &[Right, Char('r')]);
        assert_eq!(shown(&app), "<r|");
    }

    #[test]
    fn leaving_the_raw_pane_asks_about_changes() {
        let mut app = app(TEN, 80, 8);
        press(&mut app, &[Down, Down, Char('x')]);
        assert_eq!(shown(&app), TEN.replace("<b/>", "|<b/>"));
        press(&mut app, &[Down, Esc]);
        assert!(app.raw_pane().is_none());
        assert_eq!(label(&app), "b", "the same Node");

        let change = |app: &mut App| {
            press(app, &[Char('x')]);
            type_text(app, "<n/>");
            press(app, &[Esc]);
            assert_eq!(app.question, Some(Question::Apply));
        };
        change(&mut app);
        press(&mut app, &[Char('x'), Esc]);
        assert!(app.raw_pane().is_some_and(|pane| pane.changed), "goes on");
        press(&mut app, &[Esc, Char('d')]);
        assert_eq!(
            (app.raw_pane().is_none(), app.session.serialize()),
            (true, TEN.into())
        );
        change(&mut app);
        press(&mut app, &[Char('a')]);
        assert!(app.raw_pane().is_none());
        assert_eq!(app.session.serialize(), TEN.replace("<b/>", "<n/><b/>"));
        assert_eq!(label(&app), "b", "the caret was in front of it");
        press(&mut app, &[Char('z')]);
        assert_eq!(
            (app.session.serialize(), app.unsaved()),
            (TEN.into(), false)
        );
    }

    #[test]
    fn saving_applies_first_and_never_writes_text_with_errors() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("a.xml");
        std::fs::write(&path, "<r/>").unwrap();
        let english = texts(Language::English);
        let mut file = File::new(&path);
        let mut app = App::new(file.load(english).unwrap(), file, english, true);
        app.resize(Size::new(80, 24));
        let on_disk = || std::fs::read_to_string(&path).unwrap();

        press(&mut app, &[Char('x'), End]);
        type_text(&mut app, "<!--1-->");
        with(&mut app, CTRL, &[Char('s')]);
        assert_eq!((on_disk().as_str(), app.unsaved()), ("<r/><!--1-->", false));
        assert_eq!(app.notice.as_deref(), Some("saved"));
        assert!(app.raw_pane().is_some(), "typing goes on");

        type_text(&mut app, "x");
        with(&mut app, CTRL, &[Char('s')]);
        assert_eq!(on_disk(), "<r/><!--1-->");
        assert!(app.notice.is_some() && app.raw_pane().is_some_and(|pane| pane.changed));
        with(&mut app, CTRL, &[Char('c')]);
        assert_eq!(app.question, Some(Question::Quit));
        press(&mut app, &[Char('s')]);
        assert!(!app.quit, "it could not be saved");
        press(&mut app, &[Delete, Char(' ')]);
        with(&mut app, CTRL, &[Char('c')]);
        press(&mut app, &[Char('s')]);
        assert!(app.quit);
        assert_eq!(on_disk(), "<r/><!--1--> ");
    }

    const BROKEN: &str = "<r>\n  <a>1</r>\n";
    const FIXED: &str = "<r>\n  <a>1</a></r>\n";

    /// A broken file on disk, opened.
    fn broken(folder: &tempfile::TempDir, xml: &str) -> App {
        let path = folder.path().join("a.xml");
        std::fs::write(&path, xml).unwrap();
        let english = texts(Language::English);
        let mut file = File::new(&path);
        let mut app = App::new(file.load(english).unwrap(), file, english, true);
        app.resize(Size::new(80, 24));
        app
    }

    #[test]
    fn a_broken_file_is_loaded_repaired_and_saved_only_on_request() {
        let folder = tempfile::tempdir().unwrap();
        let mut app = broken(&folder, BROKEN);
        assert!(app.repair().is_some_and(|pane| pane.loading));
        press(&mut app, &[Enter, Char('x'), Char('z'), Tab]);
        app.on_paste("x");
        assert!(app.repair().is_some(), "nothing else answers it");
        press(&mut app, &[Char('a')]);
        assert!(app.repair().is_none() && app.raw_pane().is_none());
        assert_eq!((label(&app), app.unsaved()), ("r", true));
        assert_eq!(content(&app), BROKEN, "not before a save");
        press(&mut app, &[Char('z')]);
        assert_eq!(app.session.serialize(), FIXED, "part of opening");
        press(&mut app, &[Char('w')]);
        assert_eq!((content(&app).as_str(), app.unsaved()), (FIXED, false));
    }

    #[test]
    fn a_declined_repair_leaves_the_text_to_be_fixed_by_hand() {
        let folder = tempfile::tempdir().unwrap();
        for key in [Char('d'), Esc] {
            let mut app = broken(&folder, BROKEN);
            press(&mut app, &[key]);
            assert_eq!(shown(&app), "<r>\n  |<a>1</r>\n", "at the first error");
            assert!(app
                .areas
                .as_ref()
                .is_some_and(|areas| areas.detail.is_none()));
            press(&mut app, &[Esc]);
            assert!(app.raw_pane().is_some() && app.notice.is_some(), "no tree");
            press(&mut app, &[Right, Right, Right, Right]);
            type_text(&mut app, "2</a>");
            press(&mut app, &[Esc, Char('a')]);
            assert!(app.raw_pane().is_none());
            assert_eq!(content(&app), BROKEN);
            press(&mut app, &[Char('w')]);
            assert_eq!(content(&app), BROKEN.replace("1", "12</a>"));
        }
        // Quitting asks nothing: nothing was changed.
        for keys in [&[Char('q')][..], &[Char('d')]] {
            let mut app = broken(&folder, BROKEN);
            press(&mut app, keys);
            with(&mut app, CTRL, &[Char('c')]);
            assert!(app.quit);
            assert_eq!(content(&app), BROKEN);
        }
    }

    #[test]
    fn a_file_without_a_proposal_opens_as_text() {
        let folder = tempfile::tempdir().unwrap();
        for text in ["", "<a/><b/>", "<a><!-- "] {
            let app = broken(&folder, text);
            assert!(app.repair().is_none(), "{text}");
            assert!(app.raw_pane().is_some_and(|pane| !pane.has_tree), "{text}");
        }
    }

    #[test]
    fn typed_text_with_an_error_is_repaired_before_it_is_applied_or_saved() {
        let folder = tempfile::tempdir().unwrap();
        let start = "<r>\n</r>\n";
        let typed = "<r><a>\n</r>\n";
        let repaired = "<r><a></a>\n</r>\n";
        let typing = || {
            let mut app = broken(&folder, start);
            press(&mut app, &[Char('x'), End]);
            type_text(&mut app, "<a>");
            app
        };
        // To the tree: the document changes on accepting, the file does not.
        let mut app = typing();
        press(&mut app, &[Esc, Char('a')]);
        assert!(app.repair().is_some_and(|pane| !pane.loading));
        assert_eq!(app.session.serialize(), start);
        press(&mut app, &[Char('a')]);
        assert!(app.raw_pane().is_none());
        assert_eq!(
            (app.session.serialize().as_str(), content(&app).as_str()),
            (repaired, start)
        );
        press(&mut app, &[Char('z')]);
        assert_eq!(
            (app.session.serialize().as_str(), app.unsaved()),
            (start, false)
        );

        // Declined, the typed text is still there.
        let mut app = typing();
        with(&mut app, CTRL, &[Char('s')]);
        press(&mut app, &[Char('d')]);
        assert_eq!(shown(&app).replace('|', ""), typed);
        assert_eq!((app.then, content(&app).as_str()), (None, start));
        // Asked again, then accepted: saved, and the text stays open.
        with(&mut app, CTRL, &[Char('s')]);
        press(&mut app, &[Char('a')]);
        assert_eq!((content(&app).as_str(), app.unsaved()), (repaired, false));
        assert!(app.raw_pane().is_some());

        // Neither saving nor leaving gets around the answer.
        let mut app = broken(&folder, start);
        press(&mut app, &[Char('x'), End]);
        type_text(&mut app, "<a>");
        press(&mut app, &[Esc, Char('a')]);
        with(&mut app, CTRL, &[Char('s')]);
        assert!(app.repair().is_some() && app.notice.is_some());
        press(&mut app, &[Char('q')]);
        assert_eq!(app.question, Some(Question::Quit));
        press(&mut app, &[Char('s')]);
        assert_eq!((app.quit, content(&app).as_str()), (false, start));
        press(&mut app, &[Char('a')]);
        assert_eq!((app.quit, content(&app).as_str()), (true, repaired));
    }

    #[test]
    fn the_raw_pane_scrolls_with_its_caret_and_the_tree_keeps_its_place() {
        let lines: String = (0..30).map(|n| format!("  <n{n}/>\n")).collect();
        let mut app = app(&format!("<r>\n{lines}</r>\n"), 80, 8);
        press(&mut app, &[PageDown, PageDown, PageDown]);
        let top = app.top;
        press(&mut app, &[Char('x')]);
        // The root is line 0 and row 0, and so on.
        assert_eq!(app.raw_pane().unwrap().caret_line, 9);
        press(&mut app, &[Esc]);
        assert_eq!(app.top, top);
        press(&mut app, &[Char('x')]);
        with(&mut app, CTRL, &[End]);
        assert_eq!((app.raw.top, app.raw_pane().unwrap().lines.len()), (29, 4));
        with(&mut app, CTRL, &[Home]);
        assert_eq!(app.raw.top, 0);
        press(&mut app, &[Down, Down, Down, Down]);
        assert_eq!(app.raw.top, 1);
    }
}
