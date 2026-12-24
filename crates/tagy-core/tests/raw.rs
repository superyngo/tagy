//! M26: the Raw pane. Drives the Session only.

use tagy_core::{Fold, InsertPosition, Intent, NodeId, RawPane, Session, ViewRow};

const BOOKS: &str = "<?xml version=\"1.0\"?>\n<catalog>\n  <book id=\"b1\">\n    \
     <title>One</title>\n    <price currency=\"USD\">19.99</price> <!-- cheap -->\n  </book>\n\n  \
     <!-- next -->\n  <book id=\"b2\"><title>Two</title></book>\n</catalog>\n";

fn load(text: &str) -> Session {
    Session::load(text, "x.xml").unwrap()
}

/// With the Raw pane shown.
fn load_raw(text: &str) -> Session {
    let mut session = load(text);
    session.dispatch(Intent::ShowRaw).unwrap();
    session
}

fn raw(session: &Session) -> RawPane {
    session.snapshot(0..usize::MAX).raw.expect("the Raw pane")
}

fn text(session: &Session) -> String {
    session.raw_text(0..raw(session).len).unwrap().to_string()
}

fn put(session: &mut Session, intent: Intent) {
    let shown = format!("{intent:?}");
    if let Err(refusal) = session.dispatch(intent) {
        panic!("{shown}: {}", refusal.reason);
    }
}

/// Replaces the first `old` in the shown text.
fn replace(session: &mut Session, old: &str, new: &str) {
    let at = text(session).find(old).expect("the old text is there");
    put(session, Intent::EditBuffer(at..at + old.len(), new.into()));
}

fn type_in(session: &mut Session, letters: &str) {
    for letter in letters.chars() {
        let caret = raw(session).caret;
        put(session, Intent::EditBuffer(caret..caret, letter.into()));
    }
}

fn caret_at(session: &mut Session, before: &str) {
    let at = text(session).find(before).expect("a place in the text");
    put(session, Intent::MoveCaret(at));
}

/// The labels of the Breadcrumb.
fn selected(session: &Session) -> String {
    let selection = session.snapshot(0..0).selection.expect("a selection");
    let labels: Vec<_> = selection.breadcrumb.into_iter().map(|c| c.label).collect();
    labels.join(" ")
}

/// Every row, with all Elements open.
fn rows(session: &mut Session) -> Vec<ViewRow> {
    put(session, Intent::ShowTree);
    loop {
        let rows = session.snapshot(0..usize::MAX).rows;
        let closed = rows.iter().find(|r| r.fold == Some(Fold::Collapsed));
        let Some(row) = closed else {
            put(session, Intent::ShowRaw);
            return rows;
        };
        put(session, Intent::ToggleCollapse(row.id));
    }
}

fn ids(session: &mut Session) -> Vec<(String, NodeId)> {
    let rows = rows(session);
    rows.into_iter().map(|row| (row.text, row.id)).collect()
}

fn id(session: &mut Session, text: &str) -> NodeId {
    let ids = ids(session);
    let found = ids.iter().find(|(row, _)| row == text);
    found.unwrap_or_else(|| panic!("no row {text:?}")).1
}

// --- The text ---------------------------------------------------------------

#[test]
fn it_shows_the_lines_in_the_window_without_their_line_breaks() {
    let mut session = load("<r>\r\n  <a/>\n\n</r>\r\n");
    assert_eq!(session.snapshot(0..9).raw, None);
    assert_eq!(session.raw_line(0), None);
    put(&mut session, Intent::ShowRaw);
    let snapshot = session.snapshot(1..3);
    assert!(snapshot.rows.is_empty());
    let pane = snapshot.raw.unwrap();
    let lines: Vec<_> = pane.lines.iter().map(|l| (l.start, &*l.text)).collect();
    assert_eq!(lines, [(5, "  <a/>"), (12, "")]);
    assert_eq!(pane.total_lines, 5);
    assert_eq!(session.raw_line(4).unwrap().text, "");
    assert_eq!(session.raw_line(5), None);
    assert!(!pane.changed);
    put(&mut session, Intent::ToggleWhitespace);
    assert!(raw(&session).whitespace_shown);
}

#[test]
fn typing_changes_the_text_but_not_the_document() {
    let mut session = load_raw("<r>é</r>");
    put(&mut session, Intent::MoveCaret(5));
    type_in(&mut session, "x\ny");
    assert_eq!(text(&session), "<r>éx\ny</r>");
    assert_eq!(session.serialize(), "<r>é</r>");
    let pane = raw(&session);
    assert_eq!((pane.caret, pane.caret_line, pane.total_lines), (8, 1, 2));
    assert!(pane.changed && session.snapshot(0..0).unsaved);

    for range in [0..99, 4..5, 4..4] {
        assert!(session
            .dispatch(Intent::EditBuffer(range, "z".into()))
            .is_err());
    }
    // Inside the é: the caret goes before it.
    put(&mut session, Intent::MoveCaret(4));
    assert_eq!(raw(&session).caret, 3);
    put(&mut session, Intent::Cancel);
    assert_eq!(text(&session), "<r>é</r>");
    assert_eq!(raw(&session).caret, 5, "where the typing began");
    assert!(!raw(&session).changed && !session.snapshot(0..0).unsaved);
}

#[test]
fn until_apply_or_cancel_the_document_cannot_be_edited() {
    let mut session = load_raw(BOOKS);
    let price = id(&mut session, "price currency=\"USD\"");
    replace(&mut session, "One", "1");
    let refused = [
        Intent::ShowTree,
        Intent::DeleteNode(price),
        Intent::InsertNode(price, InsertPosition::After, "<n/>".into()),
    ];
    for intent in refused {
        let refusal = session.dispatch(intent).unwrap_err();
        assert_eq!(
            refusal.reason.to_string(),
            "apply or cancel the changes to the text first"
        );
    }
    assert!(session.cut(price).is_err());
    assert_eq!(session.serialize(), BOOKS);

    put(&mut session, Intent::Apply);
    put(&mut session, Intent::DeleteNode(price));
    assert_eq!(text(&session), session.serialize());
    assert!(!text(&session).contains("price"));
    put(&mut session, Intent::ShowTree);
    for intent in [Intent::MoveCaret(0), Intent::Apply, Intent::Cancel] {
        assert!(session.dispatch(intent).is_err(), "no Raw pane");
    }
}

// --- Undo ---------------------------------------------------------------------

#[test]
fn undo_takes_back_typing_word_by_word_and_then_edits() {
    let mut session = load_raw(BOOKS);
    let b2 = id(&mut session, "book id=\"b2\"");
    put(
        &mut session,
        Intent::SetAttribute(b2, "id".into(), "b3".into()),
    );
    let edited = session.serialize();
    caret_at(&mut session, "One");
    type_in(&mut session, "to be ");
    let typed = text(&session);
    // Two deletes in a row are one step.
    for _ in 0..2 {
        let caret = raw(&session).caret;
        put(
            &mut session,
            Intent::EditBuffer(caret..caret + 1, String::new()),
        );
    }
    let mut seen = Vec::new();
    while session.snapshot(0..0).can_undo {
        put(&mut session, Intent::Undo);
        seen.push(text(&session));
    }
    let to = edited.replace("One", "to One");
    assert_eq!(seen, [typed, to, edited.clone(), BOOKS.to_string()]);
    assert!(!session.snapshot(0..0).unsaved);

    // The edit has made the text another one: only the edit is left to redo.
    put(&mut session, Intent::Redo);
    assert_eq!(text(&session), edited);
    assert!(session.dispatch(Intent::Redo).is_err());
}

#[test]
fn moving_the_caret_starts_a_new_step() {
    let mut session = load_raw("<r></r>");
    put(&mut session, Intent::MoveCaret(3));
    type_in(&mut session, "ab");
    put(&mut session, Intent::MoveCaret(5));
    type_in(&mut session, "c");
    put(&mut session, Intent::Undo);
    assert_eq!(text(&session), "<r>ab</r>");
    put(&mut session, Intent::Redo);
    assert_eq!(
        (text(&session).as_str(), raw(&session).caret),
        ("<r>abc</r>", 6)
    );
}

#[test]
fn an_apply_is_one_step_and_the_caret_goes_to_it() {
    let mut session = load_raw(BOOKS);
    let before = ids(&mut session);
    replace(&mut session, "One", "First");
    replace(&mut session, "Two", "Second");
    replace(&mut session, "id=\"b1\"", "id=\"b9\" new=\"\"");
    let typed = text(&session);
    put(&mut session, Intent::Apply);
    assert_eq!(session.serialize(), typed);
    let after = ids(&mut session);
    assert!(!raw(&session).changed && session.snapshot(0..0).unsaved);

    for _ in 0..2 {
        put(&mut session, Intent::Undo);
        assert_eq!(session.serialize(), BOOKS);
        assert_eq!(ids(&mut session), before);
        assert!(!session.snapshot(0..0).can_undo);
        put(&mut session, Intent::Redo);
        assert_eq!(session.serialize(), typed);
        assert_eq!(ids(&mut session), after);
    }

    // Redone and undone in the tree too, with something selected.
    put(&mut session, Intent::ShowTree);
    put(&mut session, Intent::Undo);
    let snapshot = session.snapshot(0..0);
    assert!(snapshot.selection.unwrap().row.is_some());
}

#[test]
fn applying_what_was_there_is_no_step() {
    let mut session = load_raw(BOOKS);
    put(&mut session, Intent::Apply);
    replace(&mut session, "One", "1");
    replace(&mut session, "1</title>", "One</title>");
    assert!(!raw(&session).changed);
    put(&mut session, Intent::Apply);
    assert!(!session.snapshot(0..0).can_undo);
}

#[test]
fn text_that_does_not_parse_stays_as_typed() {
    let mut session = load_raw(BOOKS);
    replace(&mut session, "</title>", "");
    let typed = text(&session);
    put(&mut session, Intent::Apply);
    assert!(session.snapshot(0..0).repair.is_some());
    put(&mut session, Intent::DeclineRepair);
    assert_eq!((text(&session), session.serialize()), (typed, BOOKS.into()));
}

// --- Ids ------------------------------------------------------------------------

/// Applies one replacement and returns the rows that are new, and those that
/// have gone, by their text.
fn changed_rows(old: &str, new: &str) -> (Vec<String>, Vec<String>) {
    let mut session = load_raw(BOOKS);
    let before = ids(&mut session);
    replace(&mut session, old, new);
    put(&mut session, Intent::Apply);
    let after = ids(&mut session);
    let not_in = |of: &[(String, NodeId)], other: &[(String, NodeId)]| {
        let missing = of.iter().filter(|(_, id)| other.iter().all(|o| o.1 != *id));
        missing.map(|(text, _)| text.clone()).collect()
    };
    (not_in(&after, &before), not_in(&before, &after))
}

#[test]
fn only_what_changed_gets_a_new_id() {
    for (old, new, added, gone) in [
        ("One", "First", vec!["First"], vec!["One"]),
        ("id=\"b1\"", "id=\"b9\"", vec![], vec![]),
        (
            "  <book id=\"b2\"",
            "  <new/>\n  <book id=\"b2\"",
            vec!["new"],
            vec![],
        ),
        ("<title>Two</title>", "", vec![], vec!["title", "Two"]),
        // The end of one Node and the start of the next: the first one takes
        // the children of both.
        (
            "</book>\n\n  <!-- next -->\n  <book id=\"b2\">",
            "",
            vec!["title", "Two"],
            vec![" next ", "book id=\"b2\"", "title", "Two"],
        ),
        ("USD\">19.99</price>", "USD\"/>", vec![], vec!["19.99"]),
        ("USD\">19", "USD\"><b/>19", vec!["b"], vec![]),
        ("USD\">", "USD\"><b/>", vec!["b"], vec![]),
        (
            "catalog>\n  <book",
            "catalog><!--1-->\n  <book",
            vec!["1"],
            vec![],
        ),
        (
            "<?xml version=\"1.0\"?>",
            "",
            vec![],
            vec!["<?xml version=\"1.0\"?>"],
        ),
    ] {
        assert_eq!(
            changed_rows(old, new),
            (own(&added), own(&gone)),
            "{old} => {new}"
        );
    }
}

fn own(texts: &[&str]) -> Vec<String> {
    texts.iter().map(|text| text.to_string()).collect()
}

/// Wherever a block of text goes among its siblings, it is the same Node.
#[test]
fn a_node_that_was_moved_as_text_keeps_its_id() {
    let mut session = load_raw("<r><a>1</a><b>2</b><c>3</c></r>");
    let mut before = ids(&mut session);
    replace(
        &mut session,
        "<a>1</a><b>2</b><c>3</c>",
        "<c>3</c><a>1</a><b>2</b>",
    );
    put(&mut session, Intent::Apply);
    let mut after = ids(&mut session);
    before.sort_by(|a, b| a.0.cmp(&b.0));
    after.sort_by(|a, b| a.0.cmp(&b.0));
    assert_eq!(before, after);
}

#[test]
fn a_changed_document_keeps_what_is_open_and_closed() {
    let mut session = load(BOOKS);
    let b1 = session.snapshot(0..9).rows[2].id;
    put(&mut session, Intent::ToggleCollapse(b1));
    let rows_before = session.snapshot(0..0).total_rows;
    put(&mut session, Intent::ShowRaw);
    replace(&mut session, "One", "1");
    replace(&mut session, "Two", "2");
    caret_at(&mut session, "<catalog>");
    put(&mut session, Intent::Apply);
    put(&mut session, Intent::ShowTree);
    assert_eq!(session.snapshot(0..0).total_rows, rows_before);
}

// --- Caret and Node ---------------------------------------------------------------

#[test]
fn the_caret_selects_the_innermost_node() {
    let mut session = load_raw(BOOKS);
    for (before, expected) in [
        ("?xml", "declaration"),
        ("catalog>", "catalog"),
        ("One", "catalog book title text"),
        ("/title>", "catalog book title"),
        ("currency", "catalog book price"),
        ("    <title>One", "catalog book title"),
        ("  <title>One", "catalog book title"),
        // The comment on the same line, and the space before it.
        (" <!-- cheap", "catalog book price"),
        ("cheap", "catalog book price"),
        // Line ends, an empty line, and the line of an end tag.
        ("\n    <price", "catalog book title"),
        ("\n\n  <!-- next", "catalog book"),
        ("\n  <!-- next", "catalog"),
        ("  </book>", "catalog book"),
        ("next", "catalog comment"),
        ("\n  <book id=\"b2", "catalog comment"),
        ("</catalog>", "catalog"),
    ] {
        caret_at(&mut session, before);
        assert_eq!(selected(&session), expected, "at {before:?}");
    }
    let end = raw(&session).len;
    put(&mut session, Intent::MoveCaret(end - 1));
    assert_eq!(selected(&session), "catalog");
    put(&mut session, Intent::MoveCaret(usize::MAX));
    assert_eq!(
        (raw(&session).caret, selected(&session).as_str()),
        (end, "catalog")
    );
}

#[test]
fn it_pauses_while_there_are_changes() {
    let mut session = load_raw(BOOKS);
    caret_at(&mut session, "One");
    type_in(&mut session, "x");
    caret_at(&mut session, "Two");
    assert_eq!(selected(&session), "catalog book title text");
    assert!(raw(&session).lines.iter().all(|line| !line.selected));
    caret_at(&mut session, "<!-- next");
    put(&mut session, Intent::Apply);
    assert_eq!(selected(&session), "catalog comment");
}

#[test]
fn the_selected_node_gives_the_caret_and_its_lines() {
    let mut session = load(BOOKS);
    let b1 = session.snapshot(0..9).rows[2].id;
    put(&mut session, Intent::SelectNode(b1));
    put(&mut session, Intent::ShowRaw);
    assert_eq!(raw(&session).caret, BOOKS.find("<book").unwrap());
    let marked: Vec<_> = (raw(&session).lines.iter())
        .map(|line| line.selected)
        .collect();
    assert_eq!(
        marked,
        [false, false, true, true, true, true, false, false, false, false, false]
    );
    // Picked in the Breadcrumb.
    let root = session.snapshot(0..0).selection.unwrap().breadcrumb[0].id;
    put(&mut session, Intent::SelectNode(root));
    assert_eq!(raw(&session).caret, BOOKS.find("<catalog").unwrap());
}

/// Going through the text opens nothing; showing the tree opens what is
/// around the last Node.
#[test]
fn the_tree_opens_around_the_node_at_the_caret() {
    let mut session = load(BOOKS);
    let before = session.snapshot(0..0).total_rows;
    put(&mut session, Intent::ShowRaw);
    caret_at(&mut session, "One");
    caret_at(&mut session, "Two");
    put(&mut session, Intent::ShowTree);
    let snapshot = session.snapshot(0..99);
    assert_eq!(snapshot.total_rows, before + 1);
    let row = snapshot.selection.unwrap().row.expect("it has a row");
    assert_eq!(snapshot.rows[row].text, "Two");
}

#[test]
fn a_filter_shows_the_node_at_the_caret() {
    let mut session = load(BOOKS);
    put(&mut session, Intent::Search("Two".into()));
    put(&mut session, Intent::ToggleFilter);
    put(&mut session, Intent::ShowRaw);
    put(&mut session, Intent::NextMatch);
    assert_eq!(selected(&session), "catalog book title text");
    assert_eq!(raw(&session).caret, BOOKS.find("Two").unwrap());
    caret_at(&mut session, "currency");
    replace(&mut session, "19", "18");
    caret_at(&mut session, "18");
    put(&mut session, Intent::Apply);
    put(&mut session, Intent::ShowTree);
    assert!(session.snapshot(0..0).selection.unwrap().row.is_some());
}

// --- Bytes and random changes --------------------------------------------------------

#[test]
fn bytes_that_were_not_typed_over_stay() {
    let mixed = "<r>\r\n\t<a  k = '1' />  \n\n  <b>é</b >\r\n</r>\r\n";
    let mut session = load_raw(mixed);
    replace(&mut session, "é", "ü\r\n");
    put(&mut session, Intent::Apply);
    assert_eq!(session.serialize(), mixed.replace("é", "ü\r\n"));
}

#[test]
fn a_file_at_the_nesting_limit_can_be_edited_as_text() {
    let deep = |middle: &str| format!("{}{middle}{}", "<a>".repeat(1000), "</a>".repeat(1000));
    let mut session = load_raw(&deep("x"));
    replace(&mut session, "x", "y");
    put(&mut session, Intent::Apply);
    replace(&mut session, &deep("y"), &format!("<!--c-->{}", deep("z")));
    put(&mut session, Intent::Apply);
    put(&mut session, Intent::Undo);
    put(&mut session, Intent::Undo);
    assert_eq!(session.serialize(), deep("x"));
    replace(&mut session, "x", "<b/>");
    assert!(session.dispatch(Intent::Apply).is_err());
}

/// xorshift: the same sequence on every run and platform.
struct Random(u64);

impl Random {
    fn below(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % n as u64) as usize
    }
}

/// A piece of the text goes, comes twice, or gets something in its place. A
/// debug build compares the tree with a new parse after each Apply.
#[test]
fn random_changes_apply_undo_and_redo() {
    const PIECES: [&str; 12] = [
        "x",
        " ",
        "\n",
        "é",
        "<n/>",
        "<n>",
        "</n>",
        "<!--c-->",
        "</book><book>",
        " k=\"1\"",
        "<![CDATA[<]]>",
        "&amp;",
    ];
    let (mut applied, mut repaired) = (0, 0);
    for seed in 1..=20 {
        let mut random = Random(seed);
        let mut session = load_raw(BOOKS);
        if seed % 2 == 0 {
            put(&mut session, Intent::Search("o".into()));
        }
        let mut states = vec![(BOOKS.to_string(), ids(&mut session))];
        for _ in 0..150 {
            for _ in 0..1 + random.below(3) {
                let shown = text(&session);
                let mut places: Vec<usize> = shown.char_indices().map(|(i, _)| i).collect();
                places.push(shown.len());
                // Mostly where markup starts or ends, so that more parses.
                if random.below(3) > 0 {
                    places.retain(|&i| {
                        shown[i..].starts_with('<') || shown[..i].ends_with(['>', '"'])
                    });
                }
                let start = random.below(places.len());
                let end = (start + random.below(4)).min(places.len() - 1);
                let range = places[start]..places[end];
                let new = match random.below(4) {
                    0 => String::new(),
                    1 => shown[range.clone()].repeat(2),
                    _ => PIECES[random.below(PIECES.len())].to_string(),
                };
                put(&mut session, Intent::EditBuffer(range, new));
            }
            let typed = text(&session);
            let parses = load(&typed).errors().is_empty();
            let before = session.serialize();
            let applied_at_once = session.dispatch(Intent::Apply).is_ok();
            let asked = session.snapshot(0..0).repair.is_some();
            assert_eq!(applied_at_once && !asked, parses, "{typed}");
            assert!(parses || session.serialize() == before);
            if asked && random.below(4) == 0 {
                put(&mut session, Intent::AcceptRepair);
                repaired += 1;
            } else if !parses {
                if asked {
                    put(&mut session, Intent::DeclineRepair);
                }
                assert_eq!(text(&session), typed);
                put(&mut session, Intent::Cancel);
                continue;
            }
            let typed = if parses { typed } else { text(&session) };
            assert_eq!(session.serialize(), typed);
            let ids = ids(&mut session);
            let mut distinct: Vec<_> = ids.iter().map(|(_, id)| format!("{id:?}")).collect();
            distinct.sort();
            distinct.dedup();
            assert_eq!(distinct.len(), ids.len());
            if states.last().unwrap().0 != typed {
                states.push((typed, ids));
                applied += 1;
            }
        }
        let last = states.pop().unwrap();
        for state in states.iter().rev() {
            put(&mut session, Intent::Undo);
            assert_eq!(
                (&session.serialize(), &ids(&mut session)),
                (&state.0, &state.1)
            );
        }
        assert!(!session.snapshot(0..0).can_undo);
        for state in states[1..].iter().chain([&last]) {
            put(&mut session, Intent::Redo);
            assert_eq!(
                (&session.serialize(), &ids(&mut session)),
                (&state.0, &state.1)
            );
        }
    }
    assert!(applied > 300, "only {applied} changes parsed");
    assert!(repaired > 100, "only {repaired} repaired");
}
