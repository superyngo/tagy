//! `Session::drop_at`: what a drag over a row means (M36).

use tagy_core::DropZone::{self, Bottom, Middle, Top};
use tagy_core::InsertPosition::{self, After, Before, Inside};
use tagy_core::{Intent, MoveDirection, NodeId, Session, ViewRow};

fn open(text: &str, name: &str) -> Session {
    let mut session = Session::load(text, name).unwrap();
    session.dispatch(Intent::ExpandAll).unwrap();
    session
}

fn rows(session: &Session) -> Vec<ViewRow> {
    session.snapshot(0..usize::MAX).rows
}

/// The index of the row with this text.
#[track_caller]
fn row(session: &Session, text: &str) -> usize {
    let rows = rows(session);
    let found = rows.iter().position(|row| row.text == text);
    found.unwrap_or_else(|| panic!("no row {text:?} in {rows:?}"))
}

fn id(session: &Session, text: &str) -> NodeId {
    rows(session)[row(session, text)].id
}

/// Where it goes, as the position, the target's text, and where to draw.
type Found = Result<Option<(InsertPosition, String, usize, usize)>, String>;

/// Drags the row `moved` over `zone` of the row `over`; "" is below the tree.
fn drop(session: &Session, moved: &str, over: &str, zone: DropZone, depth: usize) -> Found {
    let rows = rows(session);
    let at = match over {
        "" => rows.len(),
        over => row(session, over),
    };
    let found = session.drop_at(id(session, moved), at, zone, depth);
    let found = found.map_err(|refused| refused.reason.to_string())?;
    Ok(found.map(|place| {
        let target = rows.iter().find(|row| row.id == place.target).unwrap();
        (
            place.position,
            target.text.clone(),
            place.line_row,
            place.line_depth,
        )
    }))
}

fn at(position: InsertPosition, target: &str, line_row: usize, line_depth: usize) -> Found {
    Ok(Some((position, target.to_string(), line_row, line_depth)))
}

#[track_caller]
fn refused(found: Found, reason: &str) {
    let why = found.expect_err("it can be");
    assert!(why.contains(reason), "{why}");
}

/// Rows: r, a, b, c, d, e at the depths 0, 1, 1, 2, 3, 1.
const TREE: &str = "<r>\n  <a/>\n  <b>\n    <c>\n      <d/>\n    </c>\n  </b>\n  <e/>\n</r>";

#[test]
fn the_zones_of_a_row() {
    let session = open(TREE, "x.xml");
    assert_eq!(drop(&session, "e", "a", Top, 0), at(Before, "a", 1, 1));
    assert_eq!(drop(&session, "e", "a", Middle, 0), at(Inside, "a", 1, 1));
    assert_eq!(drop(&session, "e", "a", Bottom, 0), at(After, "a", 2, 1));
    // Below an open Element is its first child.
    assert_eq!(drop(&session, "e", "b", Bottom, 0), at(Before, "c", 3, 2));
}

#[test]
fn how_far_in_the_pointer_is_chooses_the_level() {
    let session = open(TREE, "x.xml");
    // `d` ends `c` and `b`.
    assert_eq!(drop(&session, "a", "d", Bottom, 9), at(After, "d", 5, 3));
    assert_eq!(drop(&session, "a", "d", Bottom, 2), at(After, "c", 5, 2));
    assert_eq!(drop(&session, "a", "d", Bottom, 1), at(After, "b", 5, 1));
    // No Element can stand after the root: the nearest level that can be.
    assert_eq!(drop(&session, "a", "d", Bottom, 0), at(After, "b", 5, 1));
    assert_eq!(drop(&session, "a", "e", Bottom, 0), at(After, "e", 6, 1));
}

#[test]
fn a_comment_can_stand_after_the_root() {
    let session = open("<r>\n  <!--c-->\n  <a/>\n</r>", "x.xml");
    assert_eq!(drop(&session, "c", "a", Bottom, 0), at(After, "r", 3, 0));
}

#[test]
fn below_the_tree() {
    let session = open(TREE, "x.xml");
    assert_eq!(drop(&session, "a", "", Top, 0), at(Inside, "r", 0, 0));
    assert_eq!(drop(&session, "e", "", Top, 0), Ok(None));
    let session = open("<p>a</p>\n<p>b</p>\n<i>c</i>\n", "x.html");
    assert_eq!(drop(&session, "i", "", Top, 0), Ok(None));
    let session = open("one\n\ntwo\n", "x.md");
    assert_eq!(
        drop(&session, "one", "", Top, 0),
        at(After, "paragraph", 4, 0)
    );
}

#[test]
fn nothing_happens_on_itself_and_where_it_is() {
    let session = open(TREE, "x.xml");
    for zone in [Top, Middle, Bottom] {
        for over in ["b", "c", "d"] {
            assert_eq!(drop(&session, "b", over, zone, 9), Ok(None), "{over}");
        }
    }
    assert_eq!(drop(&session, "b", "a", Bottom, 0), Ok(None));
    assert_eq!(drop(&session, "b", "e", Top, 0), Ok(None));
    assert_eq!(drop(&session, "e", "r", Middle, 0), Ok(None));
    // Out of the Elements around is a move.
    assert_eq!(drop(&session, "d", "d", Bottom, 3), Ok(None));
    assert_eq!(drop(&session, "d", "d", Bottom, 1), at(After, "b", 5, 1));
}

#[test]
fn where_the_nodes_cannot_be_the_reason_is_told() {
    let session = open("<r>\n  <!--c-->\n  <a>t</a>\n  <b/>\n</r>", "x.xml");
    refused(drop(&session, "b", "c", Middle, 0), "only an Element");
    refused(drop(&session, "b", "r", Top, 0), "beside the root");
    refused(drop(&session, "r", "b", Middle, 0), "root");
    let session = open("<br>\n<p>x</p>\n", "x.html");
    refused(
        drop(&session, "p", "br", Middle, 0),
        "nothing can go inside",
    );
    let mut session = open(TREE, "x.xml");
    session.dispatch(Intent::Search("a".into())).unwrap();
    session.dispatch(Intent::ToggleFilter).unwrap();
    refused(drop(&session, "a", "r", Middle, 0), "filter");
}

#[test]
fn several_selected_nodes_are_one() {
    let mut session = open(TREE, "x.xml");
    let a = id(&session, "a");
    session.dispatch(Intent::SelectNode(a)).unwrap();
    session
        .dispatch(Intent::ExtendSelection(MoveDirection::Down))
        .unwrap();
    // `a` and `b` are selected; `d` is inside `b`.
    assert_eq!(drop(&session, "b", "d", Top, 0), Ok(None));
    assert_eq!(drop(&session, "b", "a", Top, 0), Ok(None));
    assert_eq!(drop(&session, "b", "e", Bottom, 1), at(After, "e", 6, 1));
}

/// The texts of the rows that go with the row `moved`.
fn dragged(session: &Session, moved: &str) -> Vec<String> {
    let rows = session.dragged(id(session, moved)).unwrap();
    let all = session.snapshot(rows).rows.into_iter();
    all.map(|row| row.text).collect()
}

#[test]
fn the_rows_that_go_along() {
    let text =
        "<r>\n  <!--1-->\n  <!--2-->\n  <a><x/></a> <!--t-->\n\n  <!--3-->\n  <b/>\n  <c/>\n</r>";
    let mut session = open(text, "x.xml");
    assert_eq!(dragged(&session, "a"), ["1", "2", "a", "x"]);
    assert_eq!(dragged(&session, "2"), ["1", "2"]);
    assert_eq!(dragged(&session, "c"), ["c"]);
    let select = |session: &mut Session, text| {
        let id = id(session, text);
        session.dispatch(Intent::SelectNode(id)).unwrap();
    };
    select(&mut session, "b");
    session
        .dispatch(Intent::ExtendSelection(MoveDirection::Down))
        .unwrap();
    assert_eq!(dragged(&session, "c"), ["3", "b", "c"]);
    session.dispatch(Intent::ToggleComments).unwrap();
    assert_eq!(dragged(&session, "a"), ["a", "x"]);
    session.dispatch(Intent::Search("a".into())).unwrap();
    session.dispatch(Intent::ToggleFilter).unwrap();
    let refused = session.dragged(id(&session, "a")).unwrap_err();
    assert!(refused.reason.to_string().contains("filter"));

    let session = open("one\n\n<!-- c -->\n\n- a\n- b\n", "x.md");
    assert_eq!(
        dragged(&session, "list type=\"bullet\" tight=\"true\"")[0],
        "list type=\"bullet\" tight=\"true\""
    );
}

/// Where a place is given, `MoveTo` changes the text or says why not.
#[test]
fn every_place_is_a_move() {
    let texts = [
        (TREE, "x.xml"),
        (
            "<r>\n  <!--c-->\n  <a k=\"1\">t</a> <!--t-->\n\n  <b/>\n</r>\n<!--z-->\n",
            "x.xml",
        ),
        (
            "<ul>\n  <li>one\n  <li>two\n</ul>\n<p>x<br></p>\n",
            "x.html",
        ),
        ("# h\n\none\n\n> q\n\n- a\n- b\n  - c\n", "x.md"),
    ];
    for (text, name) in texts {
        let all = rows(&open(text, name));
        for moved in &all {
            for row in 0..=all.len() {
                for zone in [Top, Middle, Bottom] {
                    for depth in 0..4 {
                        let mut session = open(text, name);
                        let Ok(Some(place)) = session.drop_at(moved.id, row, zone, depth) else {
                            continue;
                        };
                        let intent = Intent::MoveTo(moved.id, place.target, place.position);
                        if session.dispatch(intent.clone()).is_ok() {
                            assert_ne!(session.serialize(), text, "{intent:?} in {text:?}");
                        }
                    }
                }
            }
        }
    }
}
