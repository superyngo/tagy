//! M24: every small list of siblings, with every structural Intent on every
//! row. Debug builds also compare the tree with a fresh parse of the text
//! after each edit, undo and redo.

use tagy_core::{Fold, InsertPosition, Intent, MoveDirection, NodeId, Session};
use InsertPosition::{After, Before, Inside};

const PIECES: [&str; 7] = [
    "<a/>",
    "<b>t<i/></b>",
    "<!--<c/>-->",
    "\n  ",
    "\n\n  ",
    " ",
    "é",
];
/// From here on `PIECES` are texts: two in a row would be one.
const TEXTS: usize = 3;

/// Calls `f` with every list of exactly `len` pieces.
fn each_list(len: usize, last_is_text: bool, body: &mut String, f: &mut dyn FnMut(&str)) {
    if len == 0 {
        return f(body);
    }
    for (i, piece) in PIECES.iter().enumerate() {
        let is_text = i >= TEXTS;
        if !(is_text && last_is_text) {
            let end = body.len();
            body.push_str(piece);
            each_list(len - 1, is_text, body, f);
            body.truncate(end);
        }
    }
}

/// Text, selection, and each row's id, depth and text.
fn state(session: &Session) -> (String, Option<NodeId>, Vec<(NodeId, u32, String)>) {
    let snapshot = session.snapshot(0..usize::MAX);
    (
        session.serialize(),
        snapshot.selection.map(|s| s.id),
        snapshot
            .rows
            .into_iter()
            .map(|r| (r.id, r.depth, r.text))
            .collect(),
    )
}

fn open_all(session: &mut Session) {
    while let Some(row) = session
        .snapshot(0..usize::MAX)
        .rows
        .iter()
        .find(|r| r.fold == Some(Fold::Collapsed))
    {
        session.dispatch(Intent::ToggleCollapse(row.id)).unwrap();
    }
}

fn structural_intents(id: NodeId, others: &[NodeId]) -> Vec<Intent> {
    let mut intents = vec![
        Intent::DeleteNode(id),
        Intent::Wrap(id, "w".into()),
        Intent::Unwrap(id),
        Intent::Remark(vec![id]),
        Intent::Unremark(id),
        Intent::Move(id, MoveDirection::Up),
        Intent::Move(id, MoveDirection::Down),
    ];
    for position in [Before, After, Inside] {
        intents.push(Intent::InsertNode(id, position, "<n/>".into()));
        intents.push(Intent::InsertNode(id, position, "n".into()));
        intents.push(Intent::InsertNode(id, position, "<n>\n t\n</n>".into()));
        for &other in others {
            intents.push(Intent::MoveTo(id, other, position));
        }
    }
    intents
}

const PLAIN: &str = "<r>";
/// White space is content.
const PRESERVED: &str = "<r xml:space=\"preserve\">";

fn check(open: &str, body: &str) {
    let mut session = Session::load(&format!("{open}{body}</r>"), "x.xml").unwrap();
    open_all(&mut session);
    let rows: Vec<NodeId> = state(&session).2.iter().map(|r| r.0).collect();
    for &id in &rows {
        for intent in structural_intents(id, &rows) {
            session.dispatch(Intent::SelectNode(id)).unwrap();
            let before = state(&session);
            let what = format!("{intent:?} on {:?}", before.0);
            if session.dispatch(intent).is_err() {
                assert_eq!(state(&session), before, "a refused {what}");
                continue;
            }
            let selection = session.snapshot(0..0).selection;
            assert!(selection.is_some_and(|s| s.row.is_some()), "{what}");
            let after = state(&session);
            if after.0 == before.0 {
                continue; // it may have recorded no step to undo
            }
            session.dispatch(Intent::Undo).unwrap();
            assert_eq!(state(&session), before, "undo {what}");
            session.dispatch(Intent::Redo).unwrap();
            assert_eq!(state(&session), after, "redo {what}");
            session.dispatch(Intent::Undo).unwrap();
        }
    }
    move_two(&mut session, &rows);
}

/// `MoveTo` with each two selected Nodes, to every place.
fn move_two(session: &mut Session, rows: &[NodeId]) {
    for &first in rows {
        session.dispatch(Intent::SelectNode(first)).unwrap();
        let down = Intent::ExtendSelection(MoveDirection::Down);
        let selection = match session.dispatch(down.clone()) {
            Ok(()) => session.snapshot(0..0).selection,
            Err(_) => continue,
        };
        let Some(id) = selection.filter(|s| s.several.is_some()).map(|s| s.id) else {
            continue;
        };
        for position in [Before, After, Inside] {
            for &other in rows {
                session.dispatch(Intent::SelectNode(first)).unwrap();
                session.dispatch(down.clone()).unwrap();
                let before = state(session);
                let intent = Intent::MoveTo(id, other, position);
                let what = format!("two, {intent:?} on {:?}", before.0);
                if session.dispatch(intent).is_err() {
                    assert_eq!(state(session), before, "a refused {what}");
                    continue;
                }
                let selection = session.snapshot(0..0).selection;
                assert!(selection.is_some_and(|s| s.row.is_some()), "{what}");
                if state(session).0 != before.0 {
                    session.dispatch(Intent::Undo).unwrap();
                    assert_eq!(state(session).0, before.0, "undo {what}");
                }
            }
        }
    }
}

/// Checks every list of exactly `len` pieces, one thread per first piece.
fn check_lists(open: &str, len: usize) {
    std::thread::scope(|scope| {
        for (i, first) in PIECES.iter().enumerate() {
            scope.spawn(move || {
                each_list(len - 1, i >= TEXTS, &mut first.to_string(), &mut |body| {
                    check(open, body)
                });
            });
        }
    });
}

#[test]
fn every_list_of_up_to_four_siblings() {
    check(PLAIN, "");
    for len in 1..=4 {
        check_lists(PLAIN, len);
    }
    for len in 1..=3 {
        check_lists(PRESERVED, len);
    }
}

#[test]
#[ignore = "slow: run with --release -- --ignored"]
fn every_list_of_five_siblings() {
    check_lists(PLAIN, 5);
    check_lists(PRESERVED, 5);
}
