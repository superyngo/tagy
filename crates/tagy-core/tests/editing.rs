//! M22: undo and redo, the selection after an edit, and edits that keep the
//! file's layout. Drives the Session only.

use tagy_core::{DetailBody, InsertPosition, Intent, MoveDirection, NodeId, Session, ViewRow};
use InsertPosition::{After, Before, Inside};

fn load(text: &str) -> Session {
    Session::load(text, "x.xml").unwrap()
}

fn rows(session: &Session) -> Vec<ViewRow> {
    session.snapshot(0..usize::MAX).rows
}

fn id(session: &Session, text: &str) -> NodeId {
    rows(session)
        .iter()
        .find(|r| r.text == text)
        .unwrap_or_else(|| panic!("no row {text:?}"))
        .id
}

fn select(session: &mut Session, text: &str) -> NodeId {
    let node = id(session, text);
    session.dispatch(Intent::SelectNode(node)).unwrap();
    node
}

fn selected(session: &Session) -> Option<NodeId> {
    session.snapshot(0..0).selection.map(|s| s.id)
}

/// The text of the selected row; panics when the selection has no row.
fn selected_row(session: &Session) -> String {
    let row = session.snapshot(0..0).selection.expect("a selection").row;
    rows(session)[row.expect("the selection has a row")]
        .text
        .clone()
}

/// Everything undo must bring back: the text, each row's id, depth, text
/// and fold state, and the selection.
fn state(session: &Session) -> String {
    let rows: Vec<String> = rows(session)
        .iter()
        .map(|r| format!("{:?} {} {:?} {:?}", r.id, r.depth, r.text, r.fold))
        .collect();
    format!(
        "{}\n{}\n{:?}",
        session.serialize(),
        rows.join("\n"),
        selected(session)
    )
}

const MIXED: &str = "<?xml version=\"1.0\"?>\n<r>\n  <a k='1'/>\n  <b><c/><d/></b>\n\n  \
     <!--<note/>-->\n  <e/> <!-- side -->\n  <t>one <i>two</i></t>\n  <p><q/></p>\n</r>\n";

type Edit = fn(&Session) -> Intent;

const EVERY_EDIT: [(&str, Edit); 17] = [
    ("EditText", |s| Intent::EditText(id(s, "one "), "é ".into())),
    ("RenameTag", |s| Intent::RenameTag(id(s, "b"), "bb".into())),
    ("SetAttribute", |s| {
        Intent::SetAttribute(id(s, "a k=\"1\""), "k".into(), "2".into())
    }),
    ("RemoveAttribute", |s| {
        Intent::RemoveAttribute(id(s, "a k=\"1\""), "k".into())
    }),
    ("RenameAttribute", |s| {
        Intent::RenameAttribute(id(s, "a k=\"1\""), "k".into(), "j".into())
    }),
    ("EditComment", |s| {
        Intent::EditComment(id(s, "<note/>"), " x ".into())
    }),
    ("EditDeclaration", |s| {
        Intent::EditDeclaration(
            id(s, "<?xml version=\"1.0\"?>"),
            "xml version=\"1.1\"".into(),
        )
    }),
    ("InsertNode", |s| {
        Intent::InsertNode(id(s, "e"), After, "<n><m/></n>".into())
    }),
    ("DeleteNode", |s| Intent::DeleteNode(id(s, "b"))),
    ("Wrap", |s| Intent::Wrap(id(s, "e"), "w".into())),
    ("Unwrap", |s| Intent::Unwrap(id(s, "b"))),
    ("Remark", |s| {
        Intent::Remark(vec![id(s, "a k=\"1\""), id(s, "b")])
    }),
    ("Unremark", |s| Intent::Unremark(id(s, "<note/>"))),
    ("Move", |s| Intent::Move(id(s, "b"), MoveDirection::Down)),
    ("MoveTo", |s| Intent::MoveTo(id(s, "c"), id(s, "p"), Inside)),
    ("FormatDocument", |_| Intent::FormatDocument),
    ("Format", |s| Intent::Format(id(s, "b"))),
];

// --- Undo and redo --------------------------------------------------------

#[test]
fn undo_and_redo_restore_text_ids_rows_and_selection_for_every_edit() {
    for (name, edit) in EVERY_EDIT {
        let mut session = load(MIXED);
        // Open the mixed-content Element; select a Node most edits leave.
        let t = id(&session, "t");
        session.dispatch(Intent::ToggleCollapse(t)).unwrap();
        select(&mut session, "b");
        let before = state(&session);

        let intent = edit(&session);
        session
            .dispatch(intent)
            .unwrap_or_else(|e| panic!("{name}: {}", e.reason));
        let after = state(&session);
        assert_ne!(session.serialize(), MIXED, "{name} changed nothing");
        selected_row(&session);

        for _ in 0..2 {
            session.dispatch(Intent::Undo).unwrap();
            assert_eq!(state(&session), before, "undo {name}");
            session.dispatch(Intent::Redo).unwrap();
            assert_eq!(state(&session), after, "redo {name}");
        }
    }
}

#[test]
fn cut_is_one_step() {
    let mut session = load(MIXED);
    let b = id(&session, "b");
    assert_eq!(session.cut(b).unwrap(), "<b><c/><d/></b>");
    session.dispatch(Intent::Undo).unwrap();
    assert_eq!(session.serialize(), MIXED);
    assert!(!session.snapshot(0..0).can_undo);
}

#[test]
fn cut_takes_the_comments_along_and_paste_puts_all_back() {
    let start = "<r>\n  <p>\n    <!-- one -->\n    <!-- two -->\n    <a>\n      <b/>\n    </a> <!-- side -->\n\n    <c/>\n  </p>\n  <q/>\n</r>\n";
    let mut session = load(start);
    let a = select(&mut session, "a");
    let text = session.cut(a).unwrap();
    assert_eq!(
        text,
        "<!-- one -->\n    <!-- two -->\n    <a>\n      <b/>\n    </a> <!-- side -->"
    );
    assert_eq!(selected_row(&session), "c");
    let without = "<r>\n  <p>\n    <c/>\n  </p>\n  <q/>\n</r>\n";
    assert_eq!(session.serialize(), without);

    let q = id(&session, "q");
    session
        .dispatch(Intent::InsertNode(q, Before, text.clone()))
        .unwrap();
    assert_eq!(
        session.serialize(),
        "<r>\n  <p>\n    <c/>\n  </p>\n  <!-- one -->\n  <!-- two -->\n  <a>\n    <b/>\n  </a> <!-- side -->\n  <q/>\n</r>\n"
    );
    assert_eq!(selected_row(&session), "a");
    let again = selected(&session).unwrap();
    session.cut(again).unwrap();
    assert_eq!(session.serialize(), without);
    session
        .dispatch(Intent::InsertNode(q, Inside, text))
        .unwrap();
    assert_eq!(selected_row(&session), "a");
}

#[test]
fn undo_and_redo_refuse_when_there_is_nothing_to_do() {
    let mut session = load(MIXED);
    for (intent, reason) in [
        (Intent::Undo, "nothing to undo"),
        (Intent::Redo, "nothing to redo"),
    ] {
        assert_eq!(
            session.dispatch(intent).unwrap_err().reason.to_string(),
            reason
        );
    }
}

#[test]
fn a_new_edit_drops_the_steps_that_could_be_redone() {
    let mut session = load("<r><a/></r>");
    let a = id(&session, "a");
    session.dispatch(Intent::RenameTag(a, "b".into())).unwrap();
    session.dispatch(Intent::Undo).unwrap();
    assert!(session.snapshot(0..0).can_redo);
    session.dispatch(Intent::RenameTag(a, "c".into())).unwrap();
    assert!(!session.snapshot(0..0).can_redo);
    assert!(session.dispatch(Intent::Redo).is_err());
    assert_eq!(session.serialize(), "<r><c/></r>");
}

#[test]
fn edits_that_change_nothing_and_view_changes_are_not_steps() {
    let mut session = load(MIXED);
    let (a, b) = (id(&session, "a k=\"1\""), id(&session, "b"));
    for intent in [
        Intent::SetAttribute(a, "k".into(), "1".into()),
        Intent::RemoveAttribute(a, "absent".into()),
        Intent::RenameAttribute(a, "k".into(), "k".into()),
        Intent::RenameTag(b, "b".into()),
        Intent::SelectNode(b),
        Intent::ToggleCollapse(b),
    ] {
        session.dispatch(intent).unwrap();
    }
    let snapshot = session.snapshot(0..0);
    assert!(!snapshot.can_undo && !snapshot.unsaved);
}

/// Swapping two identical Nodes leaves the text as it was, but not the ids.
#[test]
fn moving_past_an_identical_sibling_can_be_undone() {
    let mut session = load("<r><a/><a/><b/></r>");
    let first = select(&mut session, "a");
    session
        .dispatch(Intent::RenameTag(id(&session, "b"), "c".into()))
        .unwrap();
    let before = state(&session);
    for _ in 0..2 {
        session
            .dispatch(Intent::Move(first, MoveDirection::Down))
            .unwrap();
    }
    assert_eq!(session.serialize(), "<r><a/><c/><a/></r>");
    for _ in 0..2 {
        session.dispatch(Intent::Undo).unwrap();
    }
    assert_eq!(state(&session), before);
}

#[test]
fn unsaved_follows_the_saved_state_through_undo_and_redo() {
    let mut session = load("<r><a/></r>");
    let a = id(&session, "a");
    let rename = |to: &str| Intent::RenameTag(a, to.into());
    let unsaved = |s: &Session| s.snapshot(0..0).unsaved;
    assert!(!unsaved(&session));

    session.dispatch(rename("b")).unwrap();
    assert!(unsaved(&session));
    session.mark_saved();
    assert!(!unsaved(&session));
    session.dispatch(rename("c")).unwrap();
    assert!(unsaved(&session));
    session.dispatch(Intent::Undo).unwrap();
    assert!(!unsaved(&session));
    session.dispatch(Intent::Undo).unwrap();
    assert!(unsaved(&session));
    session.dispatch(Intent::Redo).unwrap();
    assert!(!unsaved(&session));

    // Past the save, a new edit makes the saved state unreachable, even
    // with the same number of steps applied.
    session.dispatch(Intent::Undo).unwrap();
    session.dispatch(rename("d")).unwrap();
    assert!(unsaved(&session));
    session.dispatch(Intent::Undo).unwrap();
    assert!(unsaved(&session));
}

// --- Selection after an edit ----------------------------------------------

fn selected_after(text: &str, start: &str, edit: impl Fn(NodeId) -> Intent) -> String {
    let mut session = load(text);
    let node = select(&mut session, start);
    session.dispatch(edit(node)).unwrap();
    selected_row(&session)
}

#[test]
fn an_insert_selects_the_first_inserted_node() {
    let text = "<r>\n  <a/>\n  <b/>\n</r>";
    for (start, position) in [("a", Before), ("a", After), ("r", Inside)] {
        let row = selected_after(text, start, |id| {
            Intent::InsertNode(id, position, "<n/><m/>".into())
        });
        assert_eq!(row, "n", "{position:?}");
    }
}

#[test]
fn a_delete_selects_the_next_sibling_else_the_previous_else_the_parent() {
    let text = "<r>\n  <a/>\n\n  <b/><!-- side -->\n  <c/>\n</r>";
    assert_eq!(selected_after(text, "a", Intent::DeleteNode), "b");
    assert_eq!(selected_after(text, "b", Intent::DeleteNode), "c");
    // The comment beside b has no row, so it is skipped.
    assert_eq!(selected_after(text, "c", Intent::DeleteNode), "b");
    assert_eq!(
        selected_after("<r>\n  <a/>\n</r>", "a", Intent::DeleteNode),
        "r"
    );
}

#[test]
fn a_delete_keeps_a_selection_it_did_not_remove() {
    let mut session = load("<r><a/><b><c/></b></r>");
    let (a, b) = (id(&session, "a"), id(&session, "b"));
    let r = select(&mut session, "r");
    session.dispatch(Intent::DeleteNode(a)).unwrap();
    assert_eq!(selected(&session), Some(r));
    // Deleting the parent removes the selected child too.
    select(&mut session, "c");
    session.dispatch(Intent::DeleteNode(b)).unwrap();
    assert_eq!(selected(&session), Some(r));
}

#[test]
fn wrap_unwrap_remark_and_unremark_select_their_result() {
    let text = "<r>\n  <a>\n    <b/>\n  </a>\n  <e></e>\n  <c/>\n</r>";
    let wrap = |id| Intent::Wrap(id, "w".into());
    assert_eq!(selected_after(text, "a", wrap), "w");
    assert_eq!(selected_after(text, "a", Intent::Unwrap), "b");
    assert_eq!(selected_after(text, "e", Intent::Unwrap), "c");
    let remark = |id| Intent::Remark(vec![id]);
    assert_eq!(selected_after(text, "c", remark), "<c/>");
    let unremark = Intent::Unremark;
    let commented = "<r>\n  <a/>\n  <!--<b/><c/>-->\n</r>";
    assert_eq!(selected_after(commented, "<b/><c/>", unremark), "b");
}

#[test]
fn moves_and_content_edits_keep_the_selection() {
    let text = "<r>\n  <a/>\n  <b/>\n</r>";
    let down = |id| Intent::Move(id, MoveDirection::Down);
    assert_eq!(selected_after(text, "a", down), "a");
    let rename = |id| Intent::RenameTag(id, "z".into());
    assert_eq!(selected_after(text, "a", rename), "z");
}

/// A comment put right after a Node becomes its Trailing comment, and text
/// can become hidden whitespace. Neither has a row.
#[test]
fn the_selection_goes_to_the_nearest_row_when_its_own_has_gone() {
    let insert = |id| Intent::InsertNode(id, After, "<!--c-->".into());
    assert_eq!(selected_after("<r><a/><b/></r>", "a", insert), "a");
    let blank = |id| Intent::EditText(id, "\n".into());
    assert_eq!(selected_after("<r><a/> <b/></r>", " ", blank), "b");
}

#[test]
fn an_insert_into_a_closed_element_opens_it() {
    let mut session = load("<r>\n  <a><b/></a>\n</r>");
    let (r, a) = (id(&session, "r"), id(&session, "a"));
    for node in [a, r] {
        session.dispatch(Intent::ToggleCollapse(node)).unwrap();
    }
    session
        .dispatch(Intent::InsertNode(a, Inside, "<n/>".into()))
        .unwrap();
    assert_eq!(selected_row(&session), "n");
}

// --- Whitespace -----------------------------------------------------------

/// Inserts `<n/>` and checks the result; then deletes it again, which must
/// give back `restored`.
fn check_insert(text: &str, at: &str, position: InsertPosition, expected: &str, restored: &str) {
    let mut session = load(text);
    let target = id(&session, at);
    session
        .dispatch(Intent::InsertNode(target, position, "<n/>".into()))
        .unwrap();
    assert_eq!(session.serialize(), expected, "{position:?} {at}");
    let inserted = id(&session, "n");
    session.dispatch(Intent::DeleteNode(inserted)).unwrap();
    assert_eq!(session.serialize(), restored, "delete after {position:?}");
}

#[test]
fn an_insert_gets_its_own_line_and_deleting_it_leaves_no_trace() {
    #[rustfmt::skip]
    let cases = [
        ("<r>\n  <a/>\n  <b/>\n</r>", "a", Before, "<r>\n  <n/>\n  <a/>\n  <b/>\n</r>"),
        ("<r>\n  <a/>\n  <b/>\n</r>", "a", After, "<r>\n  <a/>\n  <n/>\n  <b/>\n</r>"),
        ("<r>\n  <a/>\n  <b/>\n</r>", "b", Before, "<r>\n  <a/>\n  <n/>\n  <b/>\n</r>"),
        ("<r>\n  <a/>\n  <b/>\n</r>", "b", After, "<r>\n  <a/>\n  <b/>\n  <n/>\n</r>"),
        ("<r>\n  <a/>\n  <b/>\n</r>", "r", Inside, "<r>\n  <a/>\n  <b/>\n  <n/>\n</r>"),
        // Tabs, and CRLF.
        ("<r>\r\n\t<a/>\r\n</r>", "a", Before, "<r>\r\n\t<n/>\r\n\t<a/>\r\n</r>"),
        ("<r>\r\n\t<a/>\r\n</r>", "a", After, "<r>\r\n\t<a/>\r\n\t<n/>\r\n</r>"),
        // Blank lines above and below stay.
        ("<r>\n\n  <a/>\n\n</r>", "a", Before, "<r>\n\n  <n/>\n  <a/>\n\n</r>"),
        // A comment stays with the Node it belongs to.
        ("<r>\n  <!--c-->\n  <a/>\n</r>", "a", Before, "<r>\n  <n/>\n  <!--c-->\n  <a/>\n</r>"),
        // Inside a line nothing is added.
        ("<r><a/> <b/></r>", "a", After, "<r><a/><n/> <b/></r>"),
        ("<r><a/> <b/></r>", "b", Before, "<r><a/> <n/><b/></r>"),
        ("<r>\n  <a/><b/>\n</r>", "a", After, "<r>\n  <a/><n/><b/>\n</r>"),
        // Beside the root: no whitespace Nodes there.
        ("<!--c-->\n<r/>\n", "r", Before, "<!--c-->\n<n/>\n<r/>\n"),
    ];
    for (text, at, position, expected) in cases {
        if at == "r" && position == Before {
            // Only one root is allowed, so a comment stands in for `<n/>`.
            let mut session = load(text);
            let r = id(&session, "r");
            session
                .dispatch(Intent::InsertNode(r, Before, "<!--n-->".into()))
                .unwrap();
            assert_eq!(session.serialize(), expected.replace("<n/>", "<!--n-->"));
            let n = id(&session, "n");
            session.dispatch(Intent::DeleteNode(n)).unwrap();
            assert_eq!(session.serialize(), text);
            continue;
        }
        check_insert(text, at, position, expected, text);
    }
}

#[test]
fn an_insert_goes_after_the_trailing_comment_of_the_node_before_it() {
    #[rustfmt::skip]
    let cases = [
        ("<r>\n  <a/><!--c-->\n</r>", "a", After, "<r>\n  <a/><!--c-->\n  <n/>\n</r>"),
        ("<r>\n  <a/> <!--c-->\n</r>", "a", After, "<r>\n  <a/> <!--c-->\n  <n/>\n</r>"),
        ("<r>\n  <a/> <!--c-->\n</r>", "r", Inside, "<r>\n  <a/> <!--c-->\n  <n/>\n</r>"),
        ("<r>\n  <x/><!--c-->\n  <a/>\n</r>", "a", Before, "<r>\n  <x/><!--c-->\n  <n/>\n  <a/>\n</r>"),
        ("<r>\n  <x/> <!--c-->\n  <a/>\n</r>", "a", Before, "<r>\n  <x/> <!--c-->\n  <n/>\n  <a/>\n</r>"),
    ];
    for (text, at, position, expected) in cases {
        let mut session = load(text);
        let target = id(&session, at);
        session
            .dispatch(Intent::InsertNode(target, position, "<n/>".into()))
            .unwrap();
        assert_eq!(session.serialize(), expected, "{position:?} {at}");
        let n = id(&session, "n");
        session.dispatch(Intent::DeleteNode(n)).unwrap();
        assert_eq!(session.serialize(), text, "delete after {position:?} {at}");
    }
}

/// BACKLOG O45: the comment is `x`'s **Trailing comment**, not a leading
/// comment of `a` on the next line.
#[test]
fn a_node_leaves_the_trailing_comment_of_the_node_above_alone() {
    const TEXT: &str = "<r>\n  <x/><!--c-->\n  <a/>\n</r>";
    const SWAPPED: &str = "<r>\n  <a/>\n  <x/><!--c-->\n</r>";
    type Edit = fn(&Session) -> Intent;
    let cases: [(Edit, &str); 4] = [
        (
            |s| Intent::DeleteNode(id(s, "a")),
            "<r>\n  <x/><!--c-->\n</r>",
        ),
        (|s| Intent::Move(id(s, "a"), MoveDirection::Up), SWAPPED),
        (|s| Intent::Move(id(s, "x"), MoveDirection::Down), SWAPPED),
        (
            |s| Intent::MoveTo(id(s, "a"), id(s, "x"), Before),
            "<r>\n  <a/><x/><!--c-->\n  \n</r>",
        ),
    ];
    for (edit, expected) in cases {
        let mut session = load(TEXT);
        let (x, a) = (id(&session, "x"), id(&session, "a"));
        let intent = edit(&session);
        session.dispatch(intent.clone()).unwrap();
        assert_eq!(session.serialize(), expected, "{intent:?}");
        assert_eq!(id(&session, "x"), x);
        assert_eq!(session.trailing_comment(x), Some("c".into()));
        if !matches!(intent, Intent::DeleteNode(_)) {
            assert_eq!(id(&session, "a"), a);
        }
        session.dispatch(Intent::Undo).unwrap();
        assert_eq!(session.serialize(), TEXT);
    }
}

#[test]
fn a_leading_comment_moves_down_past_its_node() {
    let cases = [
        (
            "<r>\n  <!--c-->\n  <a/>\n</r>",
            "<r>\n  <a/>\n  <!--c-->\n</r>",
        ),
        ("<r><!--c-->\n  <a/></r>", "<r><a/>\n  <!--c--></r>"),
        // The other leading comment stays with `a`.
        (
            "<r>\n  <!--c-->\n  <!--d-->\n  <a/>\n</r>",
            "<r>\n  <!--d-->\n  <a/>\n  <!--c-->\n</r>",
        ),
    ];
    for (text, expected) in cases {
        let mut session = load(text);
        let (c, a) = (select(&mut session, "c"), id(&session, "a"));
        session
            .dispatch(Intent::Move(c, MoveDirection::Down))
            .unwrap();
        assert_eq!(session.serialize(), expected);
        assert_eq!((id(&session, "c"), id(&session, "a")), (c, a));
        assert_eq!(selected(&session), Some(c));
    }
}

/// The rows below the root, each with its **Trailing comment**.
fn owners(text: &str) -> Vec<(String, Option<String>)> {
    let mut session = load(text);
    // Mixed content starts closed.
    if rows(&session).len() == 1 {
        let root = rows(&session)[0].id;
        session.dispatch(Intent::ToggleCollapse(root)).unwrap();
    }
    rows(&session)
        .into_iter()
        .skip(1)
        .map(|r| (r.text, session.trailing_comment(r.id)))
        .collect()
}

#[test]
fn a_trailing_comment_belongs_to_the_node_before_it_on_its_line() {
    let check = |text: &str, expected: &[(&str, Option<&str>)]| {
        let expected: Vec<_> = expected
            .iter()
            .map(|(row, comment)| (row.to_string(), comment.map(str::to_string)))
            .collect();
        assert_eq!(owners(text), expected, "{text:?}");
    };
    check(
        "<r><a/> <!--c-->\n  <b/></r>",
        &[("a", Some("c")), ("b", None)],
    );
    check("<r><a/>\t <!--c--></r>", &[("a", Some("c"))]);
    // A second comment on the line has a row of its own.
    check(
        "<r><a/><!--c--><!--d--></r>",
        &[("a", Some("c")), ("d", None)],
    );
    check(
        "<r><a/> <!--c--> <!--d--></r>",
        &[("a", Some("c")), (" ", None), ("d", None)],
    );
    // After an open tag there is no Node to belong to.
    check(
        "<r> <!--c-->\n  <b/></r>",
        &[(" ", None), ("c", None), ("b", None)],
    );
    // Text owns a comment on its last line only.
    check(
        "<r><z/>one <!--c--> two</r>",
        &[("z", None), ("one ", Some("c")), (" two", None)],
    );
    check(
        "<r><z/>one\n  <!--c-->\n  <b/></r>",
        &[("z", None), ("one\n  ", None), ("c", None), ("b", None)],
    );
    // A no-break space is text, not a space between.
    check(
        "<r><a/>\u{a0}<!--c--></r>",
        &[("a", None), ("\u{a0}", Some("c"))],
    );
}

#[test]
fn a_trailing_comment_after_a_space_goes_with_its_node() {
    const TEXT: &str = "<r>\n  <a/> <!--c-->\n  <b/>\n  <p><q/></p>\n</r>\n";
    let check = |edit: &dyn Fn(&Session) -> Intent, expected: &str| {
        let mut session = load(TEXT);
        let before = state(&session);
        let intent = edit(&session);
        session.dispatch(intent).unwrap();
        assert_eq!(session.serialize(), expected);
        session.dispatch(Intent::Undo).unwrap();
        assert_eq!(state(&session), before);
    };
    check(
        &|s| Intent::DeleteNode(id(s, "a")),
        "<r>\n  <b/>\n  <p><q/></p>\n</r>\n",
    );
    check(
        &|s| Intent::DeleteNode(id(s, "b")),
        "<r>\n  <a/> <!--c-->\n  <p><q/></p>\n</r>\n",
    );
    let moved = "<r>\n  <b/>\n  <a/> <!--c-->\n  <p><q/></p>\n</r>\n";
    check(&|s| Intent::Move(id(s, "a"), MoveDirection::Down), moved);
    check(&|s| Intent::Move(id(s, "b"), MoveDirection::Up), moved);
    check(
        &|s| Intent::MoveTo(id(s, "a"), id(s, "q"), After),
        "<r>\n  \n  <b/>\n  <p><q/><a/> <!--c--></p>\n</r>\n",
    );
    check(
        &|s| Intent::InsertNode(id(s, "a"), After, "<n/>".into()),
        "<r>\n  <a/> <!--c-->\n  <n/>\n  <b/>\n  <p><q/></p>\n</r>\n",
    );

    let mut session = load(TEXT);
    let a = id(&session, "a");
    assert_eq!(session.cut(a).unwrap(), "<a/> <!--c-->");
    assert_eq!(session.serialize(), "<r>\n  <b/>\n  <p><q/></p>\n</r>\n");
}

#[test]
fn a_leading_comment_starts_its_own_line() {
    let delete_b = |text: &str| {
        let mut session = load(text);
        let b = id(&session, "b");
        session.dispatch(Intent::DeleteNode(b)).unwrap();
        session.serialize()
    };
    assert_eq!(delete_b("<r>\n  <!--c-->\n  <b/>\n</r>"), "<r>\n</r>");
    // After an open tag it is about the parent.
    assert_eq!(delete_b("<r> <!--c-->\n  <b/>\n</r>"), "<r> <!--c-->\n</r>");
    assert_eq!(delete_b("<r><!--c-->\n  <b/>\n</r>"), "<r><!--c-->\n</r>");
    // The second comment on a line stays there.
    assert_eq!(
        delete_b("<r>\n  <a/><!--c--><!--d-->\n  <b/>\n</r>"),
        "<r>\n  <a/><!--c--><!--d-->\n</r>"
    );

    // Moving steps over that comment alone, not over the next line's Node.
    let mut session = load("<r>\n  <a/><!--c--><!--d-->\n  <b/>\n</r>");
    let b = id(&session, "b");
    session
        .dispatch(Intent::Move(b, MoveDirection::Up))
        .unwrap();
    assert_eq!(
        session.serialize(),
        "<r>\n  <a/><!--c--><b/>\n  <!--d-->\n</r>"
    );
}

/// A debug build also checks after every edit that no two Nodes share an ID
/// (`Session::check`).
#[test]
fn moving_among_equal_comments_keeps_every_id() {
    let mut session = load("<r><!---->\n  <!--c-->\n  <!--c--></r>");
    let last = rows(&session)[3].id;
    session
        .dispatch(Intent::Move(last, MoveDirection::Up))
        .unwrap();
    assert_eq!(
        session.serialize(),
        "<r><!--c-->\n  <!--c-->\n  <!----></r>"
    );

    // Every way to put up to three Nodes on lines of their own or not.
    let mut texts = vec!["<r>".to_string(), "<r>\n  ".to_string()];
    for _ in 0..3 {
        let mut longer = Vec::new();
        for text in &texts {
            for node in ["<!--c-->", "<!--d-->", "<a/>"] {
                for space in ["", "\n  ", "\n\n  "] {
                    longer.push(format!("{text}{node}{space}"));
                }
            }
        }
        texts = longer;
        for text in &texts {
            check_moves(&format!("{text}</r>"));
        }
    }
}

/// Moves each Node up and down, each time undoing and redoing it.
fn check_moves(text: &str) {
    let mut session = load(text);
    for row in &rows(&session)[1..] {
        for direction in [MoveDirection::Up, MoveDirection::Down] {
            session.dispatch(Intent::SelectNode(row.id)).unwrap();
            let before = state(&session);
            if session.dispatch(Intent::Move(row.id, direction)).is_err() {
                continue;
            }
            let after = state(&session);
            session.dispatch(Intent::Undo).unwrap();
            assert_eq!(state(&session), before);
            session.dispatch(Intent::Redo).unwrap();
            assert_eq!(state(&session), after);
            session.dispatch(Intent::Undo).unwrap();
        }
    }
}

#[test]
fn an_insert_into_an_empty_parent_goes_one_level_deeper() {
    #[rustfmt::skip]
    let cases = [
        // The unit comes from the file.
        ("<r>\n    <a></a>\n</r>", "a", "<r>\n    <a>\n        <n/>\n    </a>\n</r>", "<r>\n    <a>\n    </a>\n</r>"),
        ("<r>\r\n\t<a>\r\n\t</a>\r\n</r>", "a", "<r>\r\n\t<a>\r\n\t\t<n/>\r\n\t</a>\r\n</r>", "<r>\r\n\t<a>\r\n\t</a>\r\n</r>"),
        // Nothing to go by: two spaces.
        ("<r></r>", "r", "<r>\n  <n/>\n</r>", "<r>\n</r>"),
        // A parent inside a line stays on it.
        ("<r><a></a></r>", "a", "<r><a><n/></a></r>", "<r><a></a></r>"),
    ];
    for (text, at, expected, restored) in cases {
        check_insert(text, at, Inside, expected, restored);
    }
}

#[test]
fn plain_text_goes_in_as_typed() {
    let mut session = load("<r>\n  <a></a>\n</r>");
    let a = id(&session, "a");
    session
        .dispatch(Intent::InsertNode(a, Inside, "hi ".into()))
        .unwrap();
    assert_eq!(session.serialize(), "<r>\n  <a>hi </a>\n</r>");
    assert_eq!(selected_row(&session), "hi ");
}

#[test]
fn pasted_markup_loses_its_last_line_break() {
    let mut session = load("<r>\n  <a/>\n</r>");
    let a = id(&session, "a");
    session
        .dispatch(Intent::InsertNode(a, After, "<b>\n    <c/>\n</b>\n".into()))
        .unwrap();
    assert_eq!(
        session.serialize(),
        "<r>\n  <a/>\n  <b>\n      <c/>\n  </b>\n</r>"
    );
}

#[test]
fn a_delete_takes_whole_lines() {
    #[rustfmt::skip]
    let cases = [
        ("<r>\n  <a/>\n\n  <b/>\n\n  <c/>\n</r>", "b", "<r>\n  <a/>\n\n  <c/>\n</r>"),
        ("<r>\n  <a/>\n\n  <b/>\n</r>", "b", "<r>\n  <a/>\n\n</r>"),
        ("<r>\r\n  <a/>\r\n\r\n  <b/>\r\n</r>", "a", "<r>\r\n  <b/>\r\n</r>"),
        // Spaces after the Node go too.
        ("<r>\n  <a/>  \n  <b/>\n</r>", "a", "<r>\n  <b/>\n</r>"),
        ("<r>\n  <!--c-->\n  <a/><!--d-->\n\n  <b/>\n</r>", "a", "<r>\n  <b/>\n</r>"),
        // Text on the lines around it keeps its own line break.
        ("<r>one\n  <a/>\n  two</r>", "a", "<r>one\n  two</r>"),
        // Not alone on its line.
        ("<r>\n  <a/><b/>\n</r>", "b", "<r>\n  <a/>\n</r>"),
        ("<r>\n  <a/><b/>\n</r>", "a", "<r>\n  <b/>\n</r>"),
        // Outside the root, where whitespace is not a Node; and first in
        // the file, with no line break before it.
        ("<?xml version=\"1.0\"?>\n<!--a-->\n<r/>\n", "a", "<?xml version=\"1.0\"?>\n<r/>\n"),
        ("<r/>\n<!--a-->", "a", "<r/>"),
        ("<!--a-->\n\n<r/>\n", "a", "<r/>\n"),
        // Mixed line endings: the lines around it keep their own.
        ("<r>\n  <a/>\n  <b/>\r\n  <c/>\n</r>", "b", "<r>\n  <a/>\n  <c/>\n</r>"),
        ("<r>\r\n  <a/>\r\n  <b/>\n  <c/>\r\n</r>", "b", "<r>\r\n  <a/>\r\n  <c/>\r\n</r>"),
        ("<r>one\n  <a/>  \r\n  two</r>", "a", "<r>one\n  two</r>"),
        ("<r>\n  <!--c-->\r\n  <a/><!--d-->\r\n\r\n  <b/>\n</r>", "a", "<r>\n  <b/>\n</r>"),
        ("<r/>\n<!--a-->\r\n<!--b-->", "a", "<r/>\n<!--b-->"),
        ("<r/>\n<!--a-->\r\n", "a", "<r/>\n"),
        ("<r/>\r\n<!--a-->  ", "a", "<r/>"),
    ];
    for (text, at, expected) in cases {
        let mut session = load(text);
        if rows(&session).iter().all(|r| r.text != at) {
            let r = id(&session, "r");
            session.dispatch(Intent::ToggleCollapse(r)).unwrap();
        }
        let node = id(&session, at);
        session.dispatch(Intent::DeleteNode(node)).unwrap();
        assert_eq!(session.serialize(), expected, "from {text:?}");
        assert_consistent(&session);
        session.dispatch(Intent::Undo).unwrap();
        assert_eq!(session.serialize(), text);
    }
}

// --- Attributes -----------------------------------------------------------

/// Runs one Attribute edit on the open tag `tag` (with and without a close
/// tag) and compares the whole tag.
fn check_attribute(tag: &str, edit: impl Fn(NodeId) -> Intent, expected: &str) {
    for close in ["/>", "></a>"] {
        let mut session = load(&format!("<r>{tag}{close}</r>"));
        let a = rows(&session)[1].id;
        session.dispatch(edit(a)).unwrap();
        assert_eq!(session.serialize(), format!("<r>{expected}{close}</r>"));
    }
}

fn set(name: &'static str, value: &'static str) -> impl Fn(NodeId) -> Intent {
    move |id| Intent::SetAttribute(id, name.into(), value.into())
}

fn remove(name: &'static str) -> impl Fn(NodeId) -> Intent {
    move |id| Intent::RemoveAttribute(id, name.into())
}

#[test]
fn an_attribute_edit_changes_only_that_attribute() {
    let tag = "<a k='say \"hi\"'\n   j = \"it's\"\n   m='1' ";
    let rename = |id| Intent::RenameAttribute(id, "j".into(), "jj".into());
    #[rustfmt::skip]
    let edits: [(&dyn Fn(NodeId) -> Intent, &str); 6] = [
        (&set("j", "2"), "<a k='say \"hi\"'\n   j = \"2\"\n   m='1' "),
        (&set("n", "2"), "<a k='say \"hi\"'\n   j = \"it's\"\n   m='1'\n   n=\"2\" "),
        (&rename, "<a k='say \"hi\"'\n   jj = \"it's\"\n   m='1' "),
        (&remove("k"), "<a\n   j = \"it's\"\n   m='1' "),
        (&remove("j"), "<a k='say \"hi\"'\n   m='1' "),
        (&remove("m"), "<a k='say \"hi\"'\n   j = \"it's\" "),
    ];
    for (edit, expected) in edits {
        check_attribute(tag, edit, expected);
    }
    check_attribute("<a", set("k", "1"), "<a k=\"1\"");
}

#[test]
fn a_value_switches_quotes_only_when_it_has_to() {
    check_attribute("<a k='1'", set("k", "say \"hi\""), "<a k='say \"hi\"'");
    check_attribute("<a k='1'", set("k", "it's"), "<a k=\"it's\"");
    check_attribute("<a k=\"1\"", set("k", "say \"hi\""), "<a k='say \"hi\"'");
    check_attribute("<a", set("k", "say \"hi\""), "<a k='say \"hi\"'");

    let mut session = load("<r><a k='1'/></r>");
    let a = id(&session, "a k=\"1\"");
    let both = set("k", "it's \"it\"")(a);
    let err = session.dispatch(both).unwrap_err();
    assert!(
        err.reason.to_string().contains("&quot;"),
        "{}",
        err.reason.to_string()
    );
    assert_eq!(session.serialize(), "<r><a k='1'/></r>");
}

// --- Refusals a user meets while typing (tagy-tui 2, task 1) --------------

const TYPED: &str = "<r>\n  <a k=\"1\">x &amp; y</a> <!--tc-->\n  <e/>\n  \
     <!--plain words-->\n  <?p x?>\n  <n><!--c--></n>\n</r>";

#[test]
fn a_refusal_says_what_to_type_instead() {
    const LT: &str = "write < as &lt;";
    const AMP: &str = "write & as &amp;";
    const COMMENT: &str = "a comment cannot contain -- or end in -";
    const JOINS: &str = "text here would join the text beside it; edit that text instead";
    let text = |new: &str| Intent::EditText(typed_id("x &amp; y"), new.into());
    let a = typed_id("a k=\"1\"");
    let e = typed_id("e");
    let r = typed_id("r");
    let comment = typed_id("plain words");
    let set = |name: &str, value: &str| Intent::SetAttribute(a, name.into(), value.into());
    let insert = |at, position, text: &str| Intent::InsertNode(at, position, text.into());
    let cases = [
        (text("a < b"), LT),
        (text("<b>q</b>"), LT),
        (text("a & b"), AMP),
        (text("a ]]> b"), "write ]]> as ]]&gt;"),
        (text(""), "text cannot be empty; delete it instead"),
        (
            Intent::RenameTag(a, "a b".into()),
            "not a valid name: 'a b'",
        ),
        (Intent::RenameTag(a, "1a".into()), "not a valid name: '1a'"),
        (
            Intent::RenameTag(a, "b>c".into()),
            "not a valid name: 'b>c'",
        ),
        (Intent::RenameTag(a, "".into()), "a name cannot be empty"),
        (Intent::Wrap(a, "w x".into()), "not a valid name: 'w x'"),
        (set("n n", "1"), "not a valid name: 'n n'"),
        (
            Intent::RenameAttribute(a, "k".into(), "=".into()),
            "not a valid name: '='",
        ),
        (set("k", "a < b"), LT),
        (set("k", "a & b"), AMP),
        (Intent::EditComment(comment, "a--b".into()), COMMENT),
        (Intent::EditComment(comment, "a-".into()), COMMENT),
        (
            Intent::EditDeclaration(typed_id("<?p x?>"), "p?><z/>".into()),
            "this would add or remove other Nodes",
        ),
        (
            insert(e, After, "<n>"),
            "expected </n>, found the end of the text",
        ),
        (
            insert(e, After, "<n></m>"),
            "end tag </m> does not match any open element",
        ),
        (insert(e, After, "</r>"), "</r> closes nothing here"),
        (insert(e, After, "hello"), JOINS),
        (
            insert(comment, Inside, "<n/>"),
            "only an Element can hold other Nodes",
        ),
        (
            insert(r, After, "<n/>"),
            "beside the root Element only comments and declarations can stand",
        ),
        (Intent::Unremark(comment), "this comment holds no markup"),
        (
            Intent::Remark(vec![typed_id("n")]),
            "this already holds a comment or --, so it cannot become a comment",
        ),
    ];
    for (intent, expected) in cases {
        let mut session = open_typed();
        let refusal = session.dispatch(intent.clone()).expect_err("a refusal");
        assert_eq!(refusal.reason.to_string(), expected, "{intent:?}");
        assert_eq!(session.serialize(), TYPED);
        assert!(!session.snapshot(0..0).can_undo);
    }
}

/// `TYPED` with every row open.
fn open_typed() -> Session {
    let mut session = load(TYPED);
    let a = id(&session, "a k=\"1\"");
    session.dispatch(Intent::ToggleCollapse(a)).unwrap();
    session
}

fn typed_id(text: &str) -> NodeId {
    id(&open_typed(), text)
}

#[test]
fn a_move_that_would_join_texts_says_so() {
    let mut session = load("<r> <!--c-->\n  <b/>\n</r>");
    let c = id(&session, "c");
    let refusal = session.dispatch(Intent::Move(c, MoveDirection::Up));
    assert_eq!(
        refusal.unwrap_err().reason.to_string(),
        "this would join two texts into one"
    );
}

#[test]
fn a_trailing_comment_can_be_edited_and_deleted_by_its_id() {
    let check = |text: &str, edit: &dyn Fn(NodeId) -> Intent, expected: &str| {
        let mut session = load(text);
        // Mixed content starts closed.
        if rows(&session).len() == 1 {
            let root = rows(&session)[0].id;
            session.dispatch(Intent::ToggleCollapse(root)).unwrap();
        }
        let a = select(&mut session, "a");
        let detail = session.snapshot(0..0).selection.unwrap().detail;
        let comment = detail.trailing_comment.expect("a Trailing comment");
        assert_eq!(comment.content, "c");
        session.dispatch(edit(comment.id)).unwrap();
        assert_eq!(session.serialize(), expected);
        assert_eq!(selected(&session), Some(a));
        session.dispatch(Intent::Undo).unwrap();
        assert_eq!(session.serialize(), text);
    };
    let edit = |id| Intent::EditComment(id, "d".into());
    check("<r><a/> <!--c--></r>", &edit, "<r><a/> <!--d--></r>");
    // The space before it goes too; the Node's blank lines stay.
    #[rustfmt::skip]
    let deletes = [
        ("<r><a/> <!--c--></r>", "<r><a/></r>"),
        ("<r><a/><!--c--></r>", "<r><a/></r>"),
        ("<r>\n  <a/> <!--c-->\n  <b/>\n</r>", "<r>\n  <a/>\n  <b/>\n</r>"),
        ("<r>\n  <a/>\t<!--c-->\n\n  <b/>\n</r>", "<r>\n  <a/>\n\n  <b/>\n</r>"),
        ("<r><a/> <!--c--> tail</r>", "<r><a/> tail</r>"),
    ];
    for (text, expected) in deletes {
        check(text, &Intent::DeleteNode, expected);
    }
}

// --- Edits that parse only what they touch ---------------------------------

/// Every content edit, on the root and deep inside, with wide characters and
/// CRLF before, in and after it.
const WIDE: &str =
    "<?xml version=\"1.0\"?>\r\n<!--前-->\r\n<根 屬='甲'>\r\n  <子 a=\"é\">字<i/>尾</子>\r\n  \
     <![CDATA[<乙>]]>\r\n  <?pi 丙?>\r\n  <!--註-->\r\n  <空/>\r\n</根>\r\n<!--後-->\r\n";

type OnNode = fn(NodeId) -> Intent;

#[test]
fn a_content_edit_changes_only_its_own_bytes() {
    #[rustfmt::skip]
    let edits: [(&str, OnNode, &str, &str); 11] = [
        ("根 屬=\"甲\"", |id| Intent::SetAttribute(id, "屬".into(), "丁丁".into()), "屬='甲'", "屬='丁丁'"),
        ("根 屬=\"甲\"", |id| Intent::SetAttribute(id, "新".into(), "1".into()), "屬='甲'", "屬='甲' 新=\"1\""),
        ("根 屬=\"甲\"", |id| Intent::RemoveAttribute(id, "屬".into()), " 屬='甲'", ""),
        ("子 a=\"é\"", |id| Intent::RenameAttribute(id, "a".into(), "名".into()), "a=\"é\"", "名=\"é\""),
        ("空", |id| Intent::RenameTag(id, "x".into()), "<空/>", "<x/>"),
        ("字", |id| Intent::EditText(id, "多行\r\n字".into()), "字", "多行\r\n字"),
        ("<乙>", |id| Intent::EditText(id, "".into()), "<乙>", ""),
        ("註", |id| Intent::EditComment(id, "".into()), "註", ""),
        ("<?pi 丙?>", |id| Intent::EditDeclaration(id, "pi 戊戊".into()), "pi 丙", "pi 戊戊"),
        ("前", |id| Intent::EditComment(id, "前前".into()), "前", "前前"),
        ("後", |id| Intent::EditComment(id, "x".into()), "後", "x"),
    ];
    for (row, edit, from, to) in edits {
        let mut session = load(WIDE);
        open_all(&mut session);
        let node = select(&mut session, row);
        let before = state(&session);
        session.dispatch(edit(node)).unwrap();
        assert_eq!(session.serialize(), WIDE.replacen(from, to, 1), "{row}");
        assert_eq!(selected(&session), Some(node), "{row}");
        session.dispatch(Intent::Undo).unwrap();
        assert_eq!(state(&session), before, "undo {row}");
        session.dispatch(Intent::Redo).unwrap();
        assert_eq!(session.serialize(), WIDE.replacen(from, to, 1), "{row}");
    }

    // Both tags of the Element that holds everything.
    let mut session = load(WIDE);
    let root = select(&mut session, "根 屬=\"甲\"");
    session
        .dispatch(Intent::RenameTag(root, "r".into()))
        .unwrap();
    assert_eq!(session.serialize(), WIDE.replace('根', "r"));
    session.dispatch(Intent::Undo).unwrap();
    assert_eq!(session.serialize(), WIDE);
}

#[test]
fn an_emptied_comment_or_cdata_text_takes_text_again() {
    type Edit = fn(NodeId, String) -> Intent;
    let cases: [(&str, &str, Edit); 2] = [
        ("<!--", "-->", Intent::EditComment),
        ("<![CDATA[", "]]>", Intent::EditText),
    ];
    for (open, close, edit) in cases {
        // An edit before it moves where its content is.
        for before in ["", "<a/>\n"] {
            let with = |text: &str| format!("<r>{before}{open}{text}{close}<b/></r>");
            let mut session = load(&with("é"));
            open_all(&mut session);
            let node = session.snapshot(0..9).rows[if before.is_empty() { 1 } else { 2 }].id;
            for text in ["", "x", "", " ", "", "字"] {
                session.dispatch(edit(node, text.into())).unwrap();
                assert_eq!(session.serialize(), with(text));
            }
            for text in ["", " ", "", "x", "", "é"] {
                session.dispatch(Intent::Undo).unwrap();
                assert_eq!(session.serialize(), with(text));
            }
            session.dispatch(edit(node, String::new())).unwrap();
            let root = session.snapshot(0..1).rows[0].id;
            session
                .dispatch(Intent::RenameTag(root, "root".into()))
                .unwrap();
            session.dispatch(edit(node, "y".into())).unwrap();
            let renamed = with("y")
                .replace("<r>", "<root>")
                .replace("</r>", "</root>");
            assert_eq!(session.serialize(), renamed);
        }
        // Empty in the file.
        let mut session = load(&format!("<r>{open}{close}</r>"));
        open_all(&mut session);
        let node = session.snapshot(0..9).rows[1].id;
        session.dispatch(edit(node, " ".into())).unwrap();
        assert_eq!(session.serialize(), format!("<r>{open} {close}</r>"));
    }
}

#[test]
fn blank_text_cannot_move_outside_the_root() {
    for text in ["<r> </r>", "<!--c--><r> </r><!--d-->"] {
        let mut session = load(text);
        open_all(&mut session);
        let rows = session.snapshot(0..9).rows;
        let blank = rows.iter().find(|r| r.depth == 1).unwrap().id;
        for target in rows.iter().filter(|r| r.depth == 0) {
            for position in [Before, After] {
                let before = state(&session);
                let refused = session
                    .dispatch(Intent::MoveTo(blank, target.id, position))
                    .unwrap_err();
                assert_eq!(
                    refused.reason.to_string(),
                    "text cannot stand outside the root Element"
                );
                assert_eq!(state(&session), before);
            }
        }
    }
}

#[test]
fn a_refused_content_edit_changes_nothing() {
    let refused: [(&str, OnNode, &str); 4] = [
        (
            "子 a=\"é\"",
            |id| Intent::SetAttribute(id, "a".into(), "<".into()),
            "write < as &lt;",
        ),
        (
            "根 屬=\"甲\"",
            |id| Intent::SetAttribute(id, "b".into(), "&".into()),
            "write & as &amp;",
        ),
        (
            "字",
            |id| Intent::EditText(id, "a & b".into()),
            "write & as &amp;",
        ),
        (
            "<?pi 丙?>",
            |id| Intent::EditDeclaration(id, "pi?><x/><?pi".into()),
            "this would add or remove other Nodes",
        ),
    ];
    for (row, edit, reason) in refused {
        let mut session = load(WIDE);
        open_all(&mut session);
        let comment = id(&session, "註");
        session
            .dispatch(Intent::EditComment(comment, "x".into()))
            .unwrap();
        session.dispatch(Intent::Undo).unwrap();
        let node = select(&mut session, row);
        let before = state(&session);
        let refusal = session.dispatch(edit(node)).unwrap_err();
        assert_eq!(refusal.reason.to_string(), reason, "{row}");
        assert_eq!(state(&session), before, "{row}");
        // The step that could be redone still can be.
        let snapshot = session.snapshot(0..0);
        assert!(!snapshot.can_undo && snapshot.can_redo, "{row}");
        session.dispatch(Intent::Redo).unwrap();
    }
}

#[test]
fn an_edit_of_the_first_last_or_only_child_can_be_undone() {
    for text in [
        "<r><a/></r>",
        "<r><a/><b/></r>",
        "<r><b/><a/></r>",
        "<r>x<a/>y</r>",
        "<r><b/>x<a/>y<c/></r>",
        "<r>\r\n  <b/>\r\n\r\n  <!--前--><a/> <!--後-->\r\n\r\n  <c/>\r\n</r>",
    ] {
        #[rustfmt::skip]
        let edits: [OnNode; 8] = [
            Intent::DeleteNode,
            |id| Intent::Wrap(id, "w".into()),
            |id| Intent::Remark(vec![id]),
            |id| Intent::InsertNode(id, Before, "<n>字</n>".into()),
            |id| Intent::InsertNode(id, After, "<n>字</n>".into()),
            |id| Intent::Move(id, MoveDirection::Up),
            |id| Intent::Move(id, MoveDirection::Down),
            Intent::Unwrap,
        ];
        for edit in edits {
            let mut session = load(text);
            open_all(&mut session);
            let a = select(&mut session, "a");
            let before = state(&session);
            if session.dispatch(edit(a)).is_err() {
                assert_eq!(state(&session), before, "{text}");
                continue;
            }
            let after = state(&session);
            assert_consistent(&session);
            session.dispatch(Intent::Undo).unwrap();
            assert_eq!(state(&session), before, "{text}");
            session.dispatch(Intent::Redo).unwrap();
            assert_eq!(state(&session), after, "{text}");
        }
    }
}

/// `MoveTo` takes out first and puts in after; the second can be refused.
#[test]
fn a_refused_move_puts_the_node_back() {
    let mut session = load("<r>\n  <a>x</a>\n\n  <b>y</b>\n  <c/>\n</r>");
    open_all(&mut session);
    let (x, y, c) = (id(&session, "x"), id(&session, "y"), id(&session, "c"));
    let a = select(&mut session, "a");
    let before = state(&session);
    for (moved, to, position) in [(a, c, Inside), (x, y, Before), (x, y, After)] {
        let intent = Intent::MoveTo(moved, to, position);
        session.dispatch(intent).unwrap_err();
        assert_eq!(state(&session), before);
        assert!(!session.snapshot(0..0).can_undo);
    }
}

// --- Lines after an edit -----------------------------------------------------

/// `edit` on the row `row`, also with tabs and with CRLF. One step undoes it, and
/// every row that is still there keeps its id.
fn check_lines(text: &str, row: &str, edit: impl Fn(NodeId) -> Intent, expected: &str) {
    let forms: [fn(&str) -> String; 3] = [
        |text| text.to_string(),
        |text| text.replace("  ", "\t"),
        |text| text.replace('\n', "\r\n"),
    ];
    for form in forms {
        let mut session = load(&form(text));
        open_all(&mut session);
        let target = select(&mut session, row);
        let before = state(&session);
        let intent = match edit(target) {
            Intent::InsertNode(id, position, markup) => {
                Intent::InsertNode(id, position, form(&markup))
            }
            other => other,
        };
        session.dispatch(intent).unwrap();
        assert_eq!(session.serialize(), form(expected), "{row} in {text}");
        assert_consistent(&session);
        selected_row(&session);
        session.dispatch(Intent::Undo).unwrap();
        assert_eq!(state(&session), before, "{text}");
        assert!(!session.snapshot(0..0).can_undo);
    }
}

#[test]
fn inserted_lines_follow_to_their_new_depth() {
    let put = |position, markup: &'static str| {
        move |id| Intent::InsertNode(id, position, markup.to_string())
    };
    let text = "<r>\n  <a>\n    <b/>\n  </a>\n  <e></e>\n</r>";
    // Copied from a deeper and from a higher place.
    let deep = "<n>\n        <m/>\n\n        t\n      </n>";
    let high = "<n>\n  <m/>\n\n  t\n</n>";
    for markup in [deep, high] {
        let there = "\n    <n>\n      <m/>\n\n      t\n    </n>";
        let after = text.replace("<b/>", &format!("<b/>{there}"));
        check_lines(text, "b", put(After, markup), &after);
        check_lines(text, "a", put(Inside, markup), &after);
        let before = text.replace("\n    <b/>", &format!("{there}\n    <b/>"));
        check_lines(text, "b", put(Before, markup), &before);
        let inside = text.replace("<e>", &format!("<e>{there}\n  "));
        check_lines(text, "e", put(Inside, markup), &inside);
    }
    // Several Nodes, and a comment that comes along.
    let several = "<!--c-->\n      <n/>\n      <m>\n        <o/></m>";
    let there = "<!--c-->\n    <n/>\n    <m>\n      <o/></m>";
    let after = text.replace("<b/>", &format!("<b/>\n    {there}"));
    check_lines(text, "b", put(After, several), &after);
}

#[test]
fn lines_where_spaces_are_content_do_not_move() {
    let fixed = "<n k='1\n      2'\n      j=''>\n      <![CDATA[\n      x\n      ]]>\n      <p xml:space=\"preserve\">\n      <q/>\n      </p>\n      <?pi\n      x?>\n    </n>";
    let there = "<n k='1\n      2'\n    j=''>\n    <![CDATA[\n      x\n      ]]>\n    <p xml:space=\"preserve\">\n      <q/>\n      </p>\n    <?pi\n      x?>\n  </n>";
    let mut session = load("<r>\n  <a/>\n</r>");
    let a = id(&session, "a");
    session
        .dispatch(Intent::InsertNode(a, After, fixed.into()))
        .unwrap();
    let expected = format!("<r>\n  <a/>\n  {there}\n</r>");
    assert_eq!(session.serialize(), expected);
}

#[test]
fn a_self_closing_element_opens_for_what_goes_inside() {
    let put = |markup: &'static str| move |id| Intent::InsertNode(id, Inside, markup.into());
    let text = "<r>\n  <e k='1' />\n</r>";
    let with = |inner: &str| text.replace(" />", &format!(">{inner}</e>"));
    check_lines(text, "e k=\"1\"", put("<n/>"), &with("\n    <n/>\n  "));
    check_lines(text, "e k=\"1\"", put("t"), &with("t"));
    check_lines("<e/>", "e", put("t"), "<e>t</e>");
    // Nothing in the file is indented yet: two spaces.
    let mut session = load("<e/>\n");
    let e = id(&session, "e");
    session.dispatch(put("<n/>")(e)).unwrap();
    assert_eq!(session.serialize(), "<e>\n  <n/>\n</e>\n");

    check_lines("<r>a<e/>b</r>", "e", put("<n/>"), "<r>a<e><n/></e>b</r>");
    check_lines("<r>a<e/>b</r>", "e", put("t"), "<r>a<e>t</e>b</r>");

    let mut session = load(text);
    let e = id(&session, "e k=\"1\"");
    session.dispatch(put("<n/>")(e)).unwrap();
    assert_eq!(id(&session, "e k=\"1\""), e);
    assert_eq!(selected(&session), Some(id(&session, "n")));
}

#[test]
fn unwrap_leaves_no_trace_of_the_tags() {
    let unwrap = Intent::Unwrap;
    let text = "<r>\n  <w>\n    <b>\n      <c/>\n    </b>\n\n    <!--d-->\n  </w>\n  <e/>\n</r>";
    let without = "<r>\n  <b>\n    <c/>\n  </b>\n\n  <!--d-->\n  <e/>\n</r>";
    check_lines(text, "w", unwrap, without);
    check_lines(
        &text.replace("</w>", "</w> <!--t-->"),
        "w",
        unwrap,
        &without.replace("<!--d-->", "<!--d--> <!--t-->"),
    );
    // Empty ones go with their line.
    for empty in ["<w/>", "<w></w>", "<w>\n  </w>"] {
        let text = format!("<r>\n  <a/>\n  {empty}\n  <e/>\n</r>");
        check_lines(&text, "w", unwrap, "<r>\n  <a/>\n  <e/>\n</r>");
    }
    // Text, and anything inside a line.
    for (text, expected) in [
        ("<r>\n  <w>t</w>\n</r>", "<r>\n  t\n</r>"),
        (
            "<r>\n  <w>\n    t\n    u\n  </w>\n</r>",
            "<r>\n  t\n  u\n</r>",
        ),
        ("<r>a <w>b</w> c</r>", "<r>a b c</r>"),
        ("<r>a<w/>b</r>", "<r>ab</r>"),
        ("<r>a<w>\n</w>b</r>", "<r>a\nb</r>"),
        ("<r><w><b/><c/></w></r>", "<r><b/><c/></r>"),
    ] {
        check_lines(text, "w", unwrap, expected);
    }
}

#[test]
fn wrap_puts_the_tags_on_lines_of_their_own() {
    let wrap = |id| Intent::Wrap(id, "w".into());
    let text = "<r>\n  <a>\n    <b/>\n\n    t\n  </a>\n  <e/>\n</r>";
    let with = "<r>\n  <w>\n    <a>\n      <b/>\n\n      t\n    </a>\n  </w>\n  <e/>\n</r>";
    check_lines(text, "a", wrap, with);
    check_lines(
        "<r>\n  <a/>\n</r>\n",
        "r",
        wrap,
        "<w>\n  <r>\n    <a/>\n  </r>\n</w>\n",
    );
    // In place: beside a Trailing comment, inside a line, text, and a file on one line.
    for (text, row) in [
        ("<r>\n  [<a/>] <!--c-->\n</r>", "a"),
        ("<r>\n  x [<a/>]\n</r>", "a"),
        ("<r>\n  <b>[t]</b>\n</r>", "t"),
        ("[<r><a/></r>]\n", "r"),
    ] {
        let plain = text.replace(['[', ']'], "");
        let wrapped = text.replace('[', "<w>").replace(']', "</w>");
        check_lines(&plain, row, wrap, &wrapped);
    }
}

/// What Unwrap takes away is what Wrap put there.
#[test]
fn unwrap_undoes_wrap() {
    let mut session = load(MIXED);
    open_all(&mut session);
    for row in rows(&session).into_iter().filter(|row| row.depth > 0) {
        let before = format!("{:?}", rows(&session));
        session.dispatch(Intent::Wrap(row.id, "w".into())).unwrap();
        let w = selected(&session).unwrap();
        session.dispatch(Intent::Unwrap(w)).unwrap();
        assert_eq!(session.serialize(), MIXED);
        open_all(&mut session);
        assert_eq!(format!("{:?}", rows(&session)), before);
    }
}

// --- xml:space="preserve" (story 68) -------------------------------------------

const PRESERVED: &str = "<r>\n  <p xml:space=\"preserve\">\n    <a/> <!--c-->\n    <d xml:space=\"default\">\n      <b/>\n    </d>\n  </p>\n</r>";

#[test]
fn spaces_have_a_row_where_they_are_content() {
    let texts = |session: &Session| -> Vec<String> {
        rows(session).into_iter().map(|row| row.text).collect()
    };
    let p = "p xml:space=\"preserve\"";
    let d = "d xml:space=\"default\"";
    let mut session = load(PRESERVED);
    let with = ["r", p, "\n    ", "a", " ", "\n    ", d, "b", "\n  "];
    assert_eq!(texts(&session), with);
    // The comment belongs to the space right before it.
    let space = id(&session, " ");
    assert_eq!(session.trailing_comment(space).as_deref(), Some("c"));

    // They come and go with the Attribute, for a search too.
    session.dispatch(Intent::Search(" ".into())).unwrap();
    let found = |session: &Session| session.snapshot(0..0).search.unwrap().total;
    assert_eq!(found(&session), 6);
    let target = id(&session, p);
    let remove = Intent::RemoveAttribute(target, "xml:space".into());
    session.dispatch(remove).unwrap();
    assert_eq!(texts(&session), ["r", "p", "a", d, "b"]);
    assert_eq!(found(&session), 1);
    session.dispatch(Intent::Undo).unwrap();
    assert_eq!(texts(&session), with);
    assert_eq!(found(&session), 6);
}

#[test]
fn an_edit_changes_no_spaces_where_they_are_content() {
    let edits: [(&str, OnNode, &str, &str); 8] = [
        (
            "a",
            |id| Intent::InsertNode(id, After, "<n>\n</n>".into()),
            "<a/>",
            "<a/><n>\n</n>",
        ),
        (
            "a",
            |id| Intent::InsertNode(id, Before, "<n/>".into()),
            "<a/>",
            "<n/><a/>",
        ),
        (
            "a",
            |id| Intent::InsertNode(id, Inside, "<n/>".into()),
            "<a/>",
            "<a><n/></a>",
        ),
        ("a", Intent::DeleteNode, "<a/>", ""),
        (
            "a",
            |id| Intent::Wrap(id, "w".into()),
            "<a/>",
            "<w><a/></w>",
        ),
        ("a", Intent::Unwrap, "<a/>", ""),
        (
            "d xml:space=\"default\"",
            |id| Intent::Wrap(id, "w".into()),
            "<d xml:space=\"default\">\n      <b/>\n    </d>",
            "<w><d xml:space=\"default\">\n      <b/>\n    </d></w>",
        ),
        (
            "d xml:space=\"default\"",
            Intent::Unwrap,
            "<d xml:space=\"default\">\n      <b/>\n    </d>",
            "\n      <b/>\n    ",
        ),
    ];
    for (row, edit, old, new) in edits {
        let mut session = load(PRESERVED);
        let target = select(&mut session, row);
        session.dispatch(edit(target)).unwrap();
        assert_eq!(session.serialize(), PRESERVED.replace(old, new), "{row}");
        assert_consistent(&session);
    }
    // Inside the inner default, lines are tidied as anywhere else.
    let mut session = load(PRESERVED);
    let b = select(&mut session, "b");
    session.dispatch(Intent::DeleteNode(b)).unwrap();
    assert_eq!(session.serialize(), PRESERVED.replace("      <b/>\n", ""));
    // A Node changes places with the next one, not with the spaces between.
    let mut session = load("<r xml:space=\"preserve\">\n  <a/>\n\n <b/> </r>");
    let a = select(&mut session, "a");
    session
        .dispatch(Intent::Move(a, MoveDirection::Down))
        .unwrap();
    assert_eq!(
        session.serialize(),
        "<r xml:space=\"preserve\">\n  <b/>\n\n <a/> </r>"
    );
}

// --- A long random sequence -----------------------------------------------

fn open_all(session: &mut Session) {
    while let Some(row) = rows(session)
        .iter()
        .find(|r| r.fold == Some(tagy_core::Fold::Collapsed))
    {
        session.dispatch(Intent::ToggleCollapse(row.id)).unwrap();
    }
}

/// The tree the Session holds is the one its own text gives.
fn assert_consistent(session: &Session) {
    let mut fresh = load(&session.serialize());
    open_all(&mut fresh);
    let fresh_rows: Vec<_> = rows(&fresh)
        .into_iter()
        .map(|r| (r.depth, r.kind, r.text))
        .collect();
    // Rows the live Session shows must appear in the fresh one, in order.
    let mut fresh_rows = fresh_rows.iter();
    for row in rows(session) {
        assert!(
            fresh_rows.any(|(d, k, t)| (*d, *k, t) == (row.depth, row.kind, &row.text)),
            "row {row:?} is not in the reloaded document"
        );
    }
    let mut ids: Vec<String> = rows(session)
        .iter()
        .map(|r| format!("{:?}", r.id))
        .collect();
    let count = ids.len();
    ids.sort();
    ids.dedup();
    assert_eq!(ids.len(), count, "two rows share an id");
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

fn random_intent(session: &Session, random: &mut Random) -> Intent {
    let rows = rows(session);
    let mut any = || rows[random.below(rows.len())].id;
    let (id, other) = (any(), any());
    let next = random.below(1000);
    let position = [Before, After, Inside][next % 3];
    let name = ["k", "j", "m"][next % 3].to_string();
    match random.below(18) {
        0 => Intent::EditText(id, format!("text é{next}")),
        1 => Intent::RenameTag(id, format!("t{next}")),
        2 if next.is_multiple_of(2) => {
            let space = ["preserve", "default", "preserve"][next % 3];
            Intent::SetAttribute(id, "xml:space".into(), space.into())
        }
        2 => Intent::SetAttribute(id, name, ["1", "it's", "\"q\""][next % 3].into()),
        3 if next.is_multiple_of(2) => Intent::RemoveAttribute(id, "xml:space".into()),
        3 => Intent::RemoveAttribute(id, name),
        4 => Intent::RenameAttribute(id, name, "z".into()),
        5 => Intent::EditComment(id, format!(" c{next} ")),
        6 | 7 => Intent::InsertNode(id, position, format!("<n{next}>\n  x</n{next}>")),
        8 => Intent::InsertNode(id, position, format!("<!-- {next} -->")),
        9 if next.is_multiple_of(2) => {
            let markup = "<!--c-->\n    <n>\n      <m/>\n\n      t\n    </n>";
            Intent::InsertNode(id, position, markup.into())
        }
        9 => Intent::DeleteNode(id),
        10 => Intent::Wrap(id, "w".into()),
        11 => Intent::Unwrap(id),
        12 => Intent::Remark(vec![id]),
        13 => Intent::Unremark(id),
        16 => Intent::Format(id),
        17 => Intent::FormatDocument,
        14 => Intent::Move(id, [MoveDirection::Up, MoveDirection::Down][next % 2]),
        _ => Intent::MoveTo(id, other, position),
    }
}

/// Selects some Nodes side by side, for an Intent that acts on them all.
fn several_intent(session: &mut Session, random: &mut Random) -> Intent {
    let all = rows(session);
    let start = all[random.below(all.len())].id;
    session.dispatch(Intent::SelectNode(start)).unwrap();
    let direction = [MoveDirection::Up, MoveDirection::Down][random.below(2)];
    for _ in 0..random.below(4) {
        session
            .dispatch(Intent::ExtendSelection(direction))
            .unwrap();
    }
    let id = selected(session).unwrap();
    match random.below(6) {
        0 => Intent::DeleteNode(id),
        1 => Intent::Remark(vec![id]),
        2 => Intent::InsertNode(id, [Before, After][random.below(2)], "<i>\n</i>".into()),
        _ => Intent::Wrap(id, "several".into()),
    }
}

#[test]
fn a_long_random_sequence_undoes_to_the_start_and_redoes_to_the_end() {
    for seed in 1..=10 {
        let mut random = Random(seed);
        let mut session = load(MIXED);
        let r = id(&session, "r");
        session.dispatch(Intent::SelectNode(r)).unwrap();
        let mut texts = vec![session.serialize()];
        for _ in 0..400 {
            let intent = match random.below(4) {
                0 => several_intent(&mut session, &mut random),
                _ => random_intent(&session, &mut random),
            };
            let before = session.serialize();
            let could_undo = session.snapshot(0..0).can_undo;
            if session.dispatch(intent.clone()).is_err() {
                assert_eq!(session.serialize(), before, "a refusal changed the text");
                assert_eq!(session.snapshot(0..0).can_undo, could_undo);
                continue;
            }
            assert_consistent(&session);
            let after = format!("{before}\n=> {intent:?}\n=> {}", session.serialize());
            assert!(selected(&session).is_some(), "no selection: {after}");
            selected_row(&session);
            if session.serialize() != before {
                texts.push(session.serialize());
            }
        }
        assert!(texts.len() > 50, "seed {seed}: only {} edits", texts.len());

        let first_ids = |s: &Session| rows(s).iter().map(|r| r.id).collect::<Vec<_>>();
        let end = (session.serialize(), first_ids(&session));
        while session.snapshot(0..0).can_undo {
            session.dispatch(Intent::Undo).unwrap();
            assert_consistent(&session);
        }
        assert_eq!(session.serialize(), MIXED);
        assert!(!session.snapshot(0..0).unsaved);
        let fresh = load(MIXED);
        assert_eq!(id(&session, "r"), id(&fresh, "r"));
        while session.snapshot(0..0).can_redo {
            session.dispatch(Intent::Redo).unwrap();
            assert_consistent(&session);
        }
        assert_eq!(session.serialize(), end.0);
        assert_eq!(first_ids(&session), end.1);
    }
}

#[test]
fn the_detail_panel_follows_an_undone_edit() {
    let mut session = load("<r><a/></r>");
    let a = select(&mut session, "a");
    session.dispatch(set("k", "1")(a)).unwrap();
    session.dispatch(Intent::Undo).unwrap();
    let body = session.snapshot(0..0).selection.unwrap().detail.body;
    assert_eq!(
        body,
        DetailBody::Element {
            tag: "a".into(),
            attributes: vec![]
        }
    );
}

// --- Several Nodes ----------------------------------------------------------

const LIST: &str = "<r>\n  <!--one-->\n  <a/> <!--side-->\n  <b>\n    <c/>\n  </b>\n\n  <d/>\n  text\n  <e/>\n</r>\n";

fn load_list() -> Session {
    let mut session = load(LIST);
    let r = id(&session, "r");
    session.dispatch(Intent::ToggleCollapse(r)).unwrap();
    session
}

/// Selects from the row `from` to the row `to`.
fn select_from(session: &mut Session, from: &str, to: &str) -> NodeId {
    select(session, from);
    let to = id(session, to);
    session.dispatch(Intent::SelectTo(to)).unwrap();
    selected(session).unwrap()
}

/// How many are selected, and the texts of their rows.
fn several(session: &Session) -> Option<(usize, Vec<String>)> {
    let snapshot = session.snapshot(0..usize::MAX);
    let several = snapshot.selection?.several?;
    let rows = &snapshot.rows[several.rows];
    Some((
        several.count,
        rows.iter().map(|r| r.text.trim().to_string()).collect(),
    ))
}

fn extend(session: &mut Session, direction: MoveDirection, times: usize) {
    for _ in 0..times {
        session
            .dispatch(Intent::ExtendSelection(direction))
            .unwrap();
    }
}

#[test]
fn a_selection_grows_shrinks_and_turns_over_among_siblings() {
    use MoveDirection::{Down, Up};
    let list = |names: &[&str]| names.iter().map(|n| n.to_string()).collect::<Vec<_>>();
    let mut session = load_list();
    let r = id(&session, "r");
    select(&mut session, "b");
    assert_eq!(several(&session), None);
    extend(&mut session, Down, 1);
    assert_eq!(several(&session), Some((2, list(&["b", "c", "d"]))));
    extend(&mut session, Down, 9);
    assert_eq!(
        several(&session),
        Some((4, list(&["b", "c", "d", "text", "e"]))),
        "stops at the last"
    );
    extend(&mut session, Up, 3);
    assert_eq!(
        (several(&session), selected_row(&session)),
        (None, "b".into())
    );
    extend(&mut session, Up, 1);
    assert_eq!(several(&session), Some((2, list(&["a", "b", "c"]))));
    extend(&mut session, Up, 5);
    assert_eq!(several(&session).unwrap().0, 3);

    let d = id(&session, "d");
    session.dispatch(Intent::SelectTo(d)).unwrap();
    assert_eq!(several(&session), Some((2, list(&["b", "c", "d"]))));
    // Something inside a sibling means that sibling.
    select(&mut session, "d");
    let c = id(&session, "c");
    session.dispatch(Intent::SelectTo(c)).unwrap();
    assert_eq!(several(&session), Some((2, list(&["b", "c", "d"]))));
    // Another parent: refused, and nothing changes.
    let refused = session.dispatch(Intent::SelectTo(r)).unwrap_err();
    assert_eq!(
        refused.reason.to_string(),
        "only Nodes side by side in one parent can be selected together"
    );
    assert_eq!(several(&session).unwrap().0, 2);
    // Any other move ends it.
    session.dispatch(Intent::SelectNode(c)).unwrap();
    assert_eq!(several(&session), None);
}

#[test]
fn an_edit_acts_on_all_selected_nodes() {
    type Act = fn(&mut Session, NodeId) -> Option<String>;
    let send = |session: &mut Session, intent: Intent| {
        session.dispatch(intent).unwrap();
        None
    };
    let check = |act: &dyn Fn(&mut Session, NodeId) -> Option<String>, expected: &str| {
        let mut texts = Vec::new();
        for (from, to) in [("a", "b"), ("b", "a")] {
            let mut session = load_list();
            let id = select_from(&mut session, from, to);
            let before = state(&session);
            texts.push(act(&mut session, id));
            assert_eq!(session.serialize(), expected);
            assert_eq!(several(&session), None);
            selected_row(&session);
            session.dispatch(Intent::Undo).unwrap();
            assert_eq!(state(&session), before);
        }
        assert_eq!(texts[0], texts[1]);
        texts.remove(0)
    };
    let rest = "<r>\n  <d/>\n  text\n  <e/>\n</r>\n";
    check(&|s, id| send(s, Intent::DeleteNode(id)), rest);
    let cut: Act = |s, id| Some(s.cut(id).unwrap());
    assert_eq!(
        check(&cut, rest).unwrap(),
        "<!--one-->\n  <a/> <!--side-->\n  <b>\n    <c/>\n  </b>"
    );
    check(
        &|s, id| send(s, Intent::Wrap(id, "w".into())),
        "<r>\n  <!--one-->\n  <w>\n    <a/> <!--side-->\n    <b>\n      <c/>\n    </b>\n  </w>\n\n  <d/>\n  text\n  <e/>\n</r>\n",
    );
    check(
        &|s, id| send(s, Intent::InsertNode(id, Before, "<n/>".into())),
        &LIST.replace("  <!--one-->", "  <n/>\n  <!--one-->"),
    );
    check(
        &|s, id| send(s, Intent::InsertNode(id, After, "<n/>".into())),
        &LIST.replace("  </b>\n", "  </b>\n  <n/>\n"),
    );

    let mut session = load_list();
    let id_b = select_from(&mut session, "a", "b");
    assert_eq!(
        session.copy(id_b).unwrap(),
        "<a/> <!--side-->\n  <b>\n    <c/>\n  </b>"
    );
    // A comment is between them.
    let refused = session.dispatch(Intent::Remark(vec![id_b])).unwrap_err();
    assert!(refused
        .reason
        .to_string()
        .contains("already holds a comment"));
    assert_eq!(several(&session).unwrap().0, 2, "a refusal keeps them");
    let id_e = select_from(&mut session, "b", "e");
    session.dispatch(Intent::Remark(vec![id_e])).unwrap();
    assert_eq!(
        session.serialize(),
        LIST.replace("<b>", "<!--<b>").replace("<e/>", "<e/>-->")
    );
}

#[test]
fn what_works_on_one_node_is_refused_for_several() {
    let mut session = load_list();
    let b = select_from(&mut session, "a", "b");
    let d = id(&session, "d");
    for intent in [
        Intent::Move(b, MoveDirection::Down),
        Intent::MoveTo(b, d, After),
        Intent::Unwrap(b),
        Intent::Unremark(b),
        Intent::InsertNode(b, Inside, "<n/>".into()),
    ] {
        let refused = session.dispatch(intent).unwrap_err();
        assert!(refused.reason.to_string().contains("one Node only"));
        assert_eq!(several(&session).unwrap().0, 2);
    }
    assert_eq!(session.serialize(), LIST);
}

#[test]
fn the_root_element_stays_whatever_is_selected_with_it() {
    let text = "<!--a-->\n<r/>\n<!--b-->\n";
    let mut session = load(text);
    let b = select_from(&mut session, "a", "b");
    for intent in [Intent::DeleteNode(b), Intent::Remark(vec![b])] {
        let refused = session.dispatch(intent).unwrap_err();
        assert!(refused.reason.to_string().contains("only root Element"));
    }
    assert!(session.cut(b).is_err());
    assert_eq!(several(&session).unwrap().0, 3);
    session.dispatch(Intent::Wrap(b, "w".into())).unwrap();
    assert_eq!(
        session.serialize(),
        "<w>\n  <!--a-->\n  <r/>\n  <!--b-->\n</w>\n"
    );
}

#[test]
fn hidden_nodes_are_not_selected_unseen() {
    // Hidden comments go along as they do with one Node, but do not count.
    let mut session = load("<r>\n  <a/>\n  <!--c-->\n  <b/>\n  <d/>\n</r>");
    session.dispatch(Intent::ToggleComments).unwrap();
    select(&mut session, "a");
    extend(&mut session, MoveDirection::Down, 1);
    assert_eq!(several(&session), Some((2, vec!["a".into(), "b".into()])));
    let b = selected(&session).unwrap();
    session.dispatch(Intent::DeleteNode(b)).unwrap();
    assert_eq!(session.serialize(), "<r>\n  <d/>\n</r>");

    // With the Filter on, `b` cannot be seen between the two.
    let mut session = load("<r><a k='x'/><b/><c k='x'/><d k='x'/></r>");
    session.dispatch(Intent::Search("x".into())).unwrap();
    session.dispatch(Intent::ToggleFilter).unwrap();
    select(&mut session, "a k=\"x\"");
    let refused = session.dispatch(Intent::ExtendSelection(MoveDirection::Down));
    let reason = refused.unwrap_err().reason.to_string();
    assert!(reason.contains("end the filter first"), "{reason}");
    select(&mut session, "c k=\"x\"");
    extend(&mut session, MoveDirection::Down, 1);
    assert_eq!(several(&session).unwrap().0, 2);
    let d = selected(&session).unwrap();
    session.dispatch(Intent::DeleteNode(d)).unwrap();
    assert_eq!(session.serialize(), "<r><a k='x'/><b/></r>");
}
