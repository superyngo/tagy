//! Nesting has a limit: the parser and every walk over the tree call
//! themselves for each level, and a crash would lose unsaved work.

use tagy_core::{InsertPosition, Intent, LoadError, NodeId, Session};

const LIMIT: usize = 1000;

fn nested(levels: usize) -> String {
    format!("{}x{}", "<a>".repeat(levels), "</a>".repeat(levels))
}

fn load(text: &str) -> Session {
    Session::load(text, "deep.xml").expect("loads")
}

fn message(result: Result<Session, LoadError>) -> (usize, String) {
    match result {
        Err(LoadError::NotWellFormed { pos, message }) => (pos, message),
        other => panic!("expected an error, got {other:?}"),
    }
}

/// The innermost Element, the last one with a row.
fn innermost(session: &Session) -> NodeId {
    let snapshot = session.snapshot(0..usize::MAX);
    snapshot.rows.last().expect("a row").id
}

#[test]
fn a_level_too_many_is_an_error_at_that_tag() {
    load(&nested(LIMIT));
    let (pos, message) = message(Session::load(&nested(LIMIT + 1), "deep.xml"));
    assert_eq!(pos, LIMIT * "<a>".len());
    assert_eq!(message, "more than 1000 Elements inside each other");
}

/// The two files that crashed the release build.
#[test]
fn very_deep_files_are_errors() {
    message(Session::load(&nested(18_000), "deep.xml"));
    let unclosed = format!("<r>{}</r>", "line<br>".repeat(30_000));
    message(Session::load(&unclosed, "deep.xml"));
}

/// In a debug build and on a test's 2 MB stack, both the tightest there is.
#[test]
fn a_file_at_the_limit_can_be_edited_searched_and_undone() {
    let text = nested(LIMIT);
    let mut session = load(&text);
    let id = innermost(&session);
    for intent in [
        Intent::SelectNode(id),
        Intent::Search("x".into()),
        Intent::ToggleFilter,
        Intent::NextMatch,
        Intent::ToggleFilter,
        Intent::InsertNode(id, InsertPosition::After, "<!--c-->".into()),
        Intent::RenameTag(id, "b".into()),
        Intent::Remark(vec![id]),
        Intent::Undo,
        Intent::Undo,
        Intent::Undo,
    ] {
        session.dispatch(intent).expect("not refused");
    }
    assert_eq!(session.serialize(), text);
}

/// Edits parse only a part, which knows nothing of the levels around it.
#[test]
fn no_edit_goes_past_the_limit() {
    let text = nested(LIMIT);
    let mut session = load(&text);
    let id = innermost(&session);
    let too_deep = "more than 1000 Elements inside each other";
    for intent in [
        Intent::Wrap(id, "w".into()),
        Intent::InsertNode(id, InsertPosition::Inside, "<b/>".into()),
        Intent::InsertNode(id, InsertPosition::After, "<b><c/></b>".into()),
    ] {
        let refusal = session.dispatch(intent).expect_err("refused");
        assert_eq!(refusal.message, too_deep);
        assert_eq!(session.serialize(), text);
    }
    let beside = Intent::InsertNode(id, InsertPosition::After, "<b/>".into());
    session.dispatch(beside).expect("as deep as its sibling");
}
