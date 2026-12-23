//! Layout and drawing. Every user-visible string of the screen is here.

use ratatui::layout::{Rect, Size};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;
use ratatui::Frame;
use tagy_core::{Detail, DetailBody, Fold, ViewRow, ViewRowKind};
use unicode_width::{UnicodeWidthChar, UnicodeWidthStr};

use crate::app::{App, Focus};

/// From this width on, the tree and the Detail panel show side by side.
pub const TWO_REGIONS: u16 = 60;
const MIN_WIDTH: u16 = 20;
const MIN_HEIGHT: u16 = 6;

const TREE_TITLE: &str = "DOCUMENT TREE";
const DETAIL_TITLE: &str = "DETAIL PANEL";
const TOO_SMALL: &str = "too small";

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

    fn dim(&self) -> Style {
        Style::new().add_modifier(Modifier::DIM)
    }
}

/// Where each part goes. A region is a title row, then `page` content rows.
pub struct Areas {
    title: Rect,
    breadcrumb: Rect,
    tree: Option<Rect>,
    pub detail: Option<Rect>,
    hints: Rect,
    pub page: usize,
}

/// `None` when the window is too small.
pub fn areas(size: Size, focus: Focus, show_detail: bool) -> Option<Areas> {
    let Size { width, height } = size;
    if width < MIN_WIDTH || height < MIN_HEIGHT {
        return None;
    }
    let row = |y| Rect::new(0, y, width, 1);
    let region = |x, width| Some(Rect::new(x, 2, width, height - 3));
    let (tree, detail) = if width < TWO_REGIONS {
        match focus {
            Focus::Tree => (region(0, width), None),
            Focus::Detail => (None, region(0, width)),
        }
    } else if show_detail {
        let detail = (width / 3).clamp(24, 48);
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
        hints: row(height - 1),
        page: usize::from(height - 4),
    })
}

pub fn draw(frame: &mut Frame, app: &mut App) {
    app.resize(frame.area().as_size());
    let Some(areas) = &app.areas else {
        frame.render_widget(TOO_SMALL, frame.area());
        return;
    };

    let version = concat!("tagy ", env!("CARGO_PKG_VERSION"));
    frame.render_widget(
        ends(&app.file_name, version, areas.title.width),
        areas.title,
    );
    if let Some(selection) = app.selection() {
        let labels: Vec<&str> = selection
            .breadcrumb
            .iter()
            .map(|crumb| crumb.label.as_str())
            .collect();
        let width = usize::from(areas.breadcrumb.width) - 2;
        frame.render_widget(format!(" {}", breadcrumb(&labels, width)), areas.breadcrumb);
    }
    if let Some(area) = areas.tree {
        draw_tree(frame, app, area);
    }
    if let Some(area) = areas.detail {
        let end = app.detail_lines.len().min(app.detail_top + areas.page);
        let mut lines = vec![region_title(app, Focus::Detail, area.width)];
        for line in &app.detail_lines[app.detail_top..end] {
            let mut line = line.clone();
            line.spans.insert(0, " ".into());
            lines.push(line);
        }
        frame.render_widget(Paragraph::new(lines), area);
        if area.x > 0 {
            let divider = Rect::new(area.x - 1, area.y, 1, area.height);
            let bars = vec![Line::styled("│", app.palette.dim()); usize::from(area.height)];
            frame.render_widget(Paragraph::new(bars), divider);
        }
    }

    let position = if app.focus == Focus::Detail && app.detail_end() > 0 {
        format!(
            "{}-{}/{}",
            app.detail_top + 1,
            app.detail_top + areas.page,
            app.detail_lines.len()
        )
    } else {
        String::new()
    };
    let room = usize::from(areas.hints.width).saturating_sub(position.width() + 3);
    frame.render_widget(
        ends(&hints(app, room), &position, areas.hints.width),
        areas.hints,
    );
}

fn draw_tree(frame: &mut Frame, app: &App, area: Rect) {
    let selected = app.selection().map(|selection| selection.id);
    let width = usize::from(area.width);
    let mut lines = vec![region_title(app, Focus::Tree, area.width)];
    for row in app.visible_rows() {
        let line = tree_row(row, width, &app.palette);
        lines.push(if Some(row.id) != selected {
            line
        } else {
            // One style for the whole row, up to its right edge.
            let style = match app.focus {
                Focus::Tree => app.palette.strong(),
                Focus::Detail => app.palette.weak(),
            };
            Line::styled(filled(&line.to_string(), width), style)
        });
    }
    frame.render_widget(Paragraph::new(lines), area);
}

fn region_title(app: &App, region: Focus, width: u16) -> Line<'static> {
    let title = match region {
        Focus::Tree => TREE_TITLE,
        Focus::Detail => DETAIL_TITLE,
    };
    let style = if app.focus == region {
        app.palette.strong()
    } else {
        app.palette.dim()
    };
    Line::styled(filled(&format!(" {title}"), usize::from(width)), style)
}

fn tree_row(row: &ViewRow, width: usize, palette: &Palette) -> Line<'static> {
    let marker = match row.fold {
        Some(Fold::Expanded) => '▾',
        Some(Fold::Collapsed) => '▸',
        None => ' ',
    };
    // Deep rows stop moving right, so their text stays readable.
    let indent = (row.depth as usize * 2).min(width / 2);
    let mut spans = vec![Span::raw(format!(" {:indent$}{marker} ", ""))];
    let (text, style) = match row.kind {
        ViewRowKind::Element => (format!("<{}>", row.text), Style::new()),
        ViewRowKind::Text { cdata } => {
            if cdata {
                spans.push(Span::styled("CDATA ", palette.dim()));
            }
            (row.text.clone(), Style::new())
        }
        ViewRowKind::Comment => (
            format!("<!--{}-->", row.text),
            palette.dim().add_modifier(Modifier::ITALIC),
        ),
        ViewRowKind::Declaration(_) => (row.text.clone(), palette.dim()),
    };
    let used: usize = spans.iter().map(Span::width).sum();
    spans.push(Span::styled(fit(&text, width.saturating_sub(used)), style));
    Line::from(spans)
}

/// The Detail panel's content, wrapped to `width` columns.
pub fn detail_lines(detail: &Detail, width: u16, palette: &Palette) -> Vec<Line<'static>> {
    let width = usize::from(width);
    let plain = |text: &str| -> Vec<Line<'static>> {
        wrap(text, width).into_iter().map(Line::from).collect()
    };
    let mut lines = match &detail.body {
        DetailBody::Element { tag, attributes } => {
            let rows = || {
                std::iter::once(("tag", tag.as_str()))
                    .chain(attributes.iter().map(|(n, v)| (n.as_str(), v.as_str())))
            };
            let names = rows()
                .map(|(name, _)| name.width())
                .max()
                .unwrap_or(0)
                .min(width / 2);
            let mut lines = Vec::new();
            for (name, value) in rows() {
                let mut name = filled(&fit(name, names), names);
                for part in wrap(value, width - names - 2) {
                    lines.push(Line::from(vec![
                        Span::styled(format!("{name}  "), palette.dim()),
                        Span::raw(part),
                    ]));
                    name = " ".repeat(names);
                }
            }
            lines
        }
        DetailBody::Text { content, .. } | DetailBody::Comment { content } => plain(content),
        DetailBody::Declaration { body, .. } => plain(body),
    };
    if let Some(comment) = &detail.trailing_comment {
        lines.push(Line::default());
        for part in wrap(&format!("<!--{}-->", comment.content), width) {
            lines.push(Line::styled(part, palette.dim()));
        }
    }
    lines
}

/// `left` and `right` at the two ends of a row, one column in from each edge;
/// `left` is cut when they do not both fit.
fn ends(left: &str, right: &str, width: u16) -> String {
    let room = usize::from(width).saturating_sub(right.width() + 3);
    format!(" {} {right} ", filled(&fit(left, room), room))
}

/// Labels joined by `›`. When too wide, the middle folds to `…`, then the
/// root goes, then the last label is cut.
fn breadcrumb(labels: &[&str], width: usize) -> String {
    let all = labels.join(" › ");
    if all.width() <= width {
        return all;
    }
    let count = labels.len();
    for kept in (1..count.saturating_sub(1)).rev() {
        let text = format!("{} › … › {}", labels[0], labels[count - kept..].join(" › "));
        if text.width() <= width {
            return text;
        }
    }
    let last = labels.last().copied().unwrap_or_default();
    if count > 1 {
        format!("… › {}", fit(last, width.saturating_sub(4)))
    } else {
        fit(last, width)
    }
}

/// Only keys that do something now. The highest number drops first when they
/// do not all fit.
fn hints(app: &App, width: usize) -> String {
    let mut hints: Vec<(u8, &str)> = Vec::new();
    let wide = app
        .areas
        .as_ref()
        .is_some_and(|areas| areas.hints.width >= TWO_REGIONS);
    match app.focus {
        Focus::Tree => {
            let folds = app.fold().is_some();
            let parent = app.parent().is_some();
            hints.push((1, "↑↓ move"));
            if folds || parent {
                hints.push((2, "←→ fold"));
            }
            if folds {
                hints.push((4, "space toggle"));
            }
            if parent {
                hints.push((5, "⌫ parent"));
            }
            hints.push((3, "tab detail"));
        }
        Focus::Detail => {
            if app.detail_end() > 0 {
                hints.push((1, "↑↓ scroll"));
            }
            hints.push((2, "esc tree"));
        }
    }
    if wide {
        let label = if app.show_detail {
            "i hide detail"
        } else {
            "i show detail"
        };
        hints.push((6, label));
    }
    hints.push((0, "q quit"));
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
    let mut out = String::new();
    let mut used = 0;
    let mut rest = text;
    while let Some(first) = rest.chars().next() {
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
        out.push_str(piece);
        if used > width {
            while used + 1 > width {
                match out.pop() {
                    Some(c) => used -= c.width().unwrap_or(0),
                    None => return out,
                }
            }
            out.push('…');
            return out;
        }
    }
    out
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
    use crate::app::tests::{app, press};
    use ratatui::backend::TestBackend;
    use ratatui::buffer::Buffer;
    use ratatui::crossterm::event::KeyCode::{
        self, Char, Down, End, Home, Left, PageUp, Right, Tab, Up,
    };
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
            " ↑↓ move  ←→ fold  space toggle  ⌫ parent  tab detail  i hide detail  q quit"
        );
    }

    #[test]
    fn a_trailing_comment_shows_in_the_detail_panel() {
        let rows = after("<r><a/><!-- why --></r>", &[Down], 80, 24);
        assert!(rows[3].ends_with("│ tag  a"), "{rows:#?}");
        assert!(rows[5].ends_with("│ <!-- why -->"), "{rows:#?}");
    }

    #[test]
    fn a_long_text_wraps_and_shows_its_position() {
        let text = "one two three four five six seven eight nine ten ".repeat(5);
        let xml = format!("<r><a>{text}</a></r>");
        let rows = after(&xml, &[Down, Right, Down, Tab, Down], 80, 10);
        assert_eq!(rows[1], " r › a › text");
        assert!(rows[3].ends_with("│ six seven eight nine ten"), "{rows:#?}");
        assert!(rows[5].contains('…'), "{rows:#?}");
        assert!(rows[9].starts_with(" ↑↓ scroll  esc tree  i hide detail  q quit"));
        assert!(rows[9].ends_with(" 2-7/10"), "{rows:#?}");
    }

    #[test]
    fn a_narrow_window_shows_one_region() {
        let rows = after(BOOKS, &[End, Up, Up, Up], 40, 10);
        assert_eq!(rows[2], " DOCUMENT TREE");
        assert!(!rows.concat().contains(DETAIL_TITLE));
        assert_eq!(rows[9], " ↑↓ move  ←→ fold  tab detail  q quit");
        let rows = after(BOOKS, &[End, Up, Up, Up, Tab], 40, 10);
        assert_eq!(rows[2], " DETAIL PANEL");
        assert_eq!(rows[3], " tag   book");
        assert_eq!(rows[9], " esc tree  q quit");
    }

    #[test]
    fn a_hidden_detail_panel_leaves_the_tree_the_whole_width() {
        let rows = after(BOOKS, &[Char('i')], 80, 10);
        assert!(!rows.concat().contains('│'));
        assert_eq!(rows[9], " ↑↓ move  tab detail  i show detail  q quit");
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
        }
        assert_eq!(after(BOOKS, &[], 19, 5)[0], TOO_SMALL);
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
        assert_eq!(breadcrumb(&labels, 40), "catalog › book › notes › text");
        assert_eq!(breadcrumb(&labels, 28), "catalog › … › notes › text");
        assert_eq!(breadcrumb(&labels, 20), "catalog › … › text");
        assert_eq!(breadcrumb(&labels, 12), "… › text");
        assert_eq!(breadcrumb(&labels, 7), "… › te…");
        assert_eq!(breadcrumb(&["catalog"], 4), "cat…");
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
    }
}
