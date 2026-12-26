//! `MoveTo`: a moved Node looks hand-written in its new place (M36), and every
//! Node keeps its id.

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

/// The row with this text; `li#2` is the second of them.
#[track_caller]
fn id(session: &Session, row: &str) -> NodeId {
    let (text, nth) = match row.split_once('#') {
        Some((text, nth)) => (text, nth.parse().unwrap()),
        None => (row, 1usize),
    };
    let rows = rows(session);
    let found = rows.iter().filter(|r| r.text == text).nth(nth - 1);
    found
        .unwrap_or_else(|| panic!("no row {row:?} in {rows:?}"))
        .id
}

/// Moves, and checks that the moved Node keeps its id and its row, and that
/// undo and redo lead back and forth.
#[track_caller]
fn moved(name: &str, text: &str, node: &str, position: InsertPosition, target: &str, want: &str) {
    let mut session = open(text, name);
    let (node, target) = (id(&session, node), id(&session, target));
    session.dispatch(Intent::SelectNode(node)).unwrap();
    session
        .dispatch(Intent::MoveTo(node, target, position))
        .unwrap();
    assert_eq!(session.serialize(), want);
    let selection = session.snapshot(0..0).selection.unwrap();
    assert_eq!(selection.id, node);
    assert!(selection.row.is_some());
    if want == text {
        assert!(!session.snapshot(0..0).can_undo, "a step for nothing");
        return;
    }
    session.dispatch(Intent::Undo).unwrap();
    assert_eq!(session.serialize(), text);
    session.dispatch(Intent::Redo).unwrap();
    assert_eq!(session.serialize(), want);
}

const NESTED: &str = "<r>\n  <a>\n    <m k=\"1\">\n      <x/>\n    </m>\n    <b/>\n  </a>\n  <c>\n    <d/>\n  </c>\n</r>\n";

#[test]
fn the_lines_get_the_indentation_of_the_new_place() {
    moved(
        "x.xml",
        NESTED,
        "m k=\"1\"",
        Inside,
        "r",
        "<r>\n  <a>\n    <b/>\n  </a>\n  <c>\n    <d/>\n  </c>\n  <m k=\"1\">\n    <x/>\n  </m>\n</r>\n",
    );
    moved(
        "x.xml",
        "<r>\n\t<a>\n\t\t<m>\n\t\t\t<x/>\n\t\t</m>\n\t</a>\n\t<b/>\n</r>\n",
        "m",
        After,
        "b",
        "<r>\n\t<a>\n\t</a>\n\t<b/>\n\t<m>\n\t\t<x/>\n\t</m>\n</r>\n",
    );
    moved(
        "x.xml",
        "<r>\r\n  <a>\r\n    <m>\r\n      <x/>\r\n    </m>\r\n  </a>\r\n  <c>\r\n  </c>\r\n</r>\r\n",
        "m",
        Inside,
        "c",
        "<r>\r\n  <a>\r\n  </a>\r\n  <c>\r\n    <m>\r\n      <x/>\r\n    </m>\r\n  </c>\r\n</r>\r\n",
    );
}

#[test]
fn no_line_of_spaces_stays_and_the_node_gets_its_own() {
    moved(
        "x.xml",
        "<r>\n  <a>\n    <m/>\n  </a>\n  <b/>\n</r>\n",
        "m",
        After,
        "b",
        "<r>\n  <a>\n  </a>\n  <b/>\n  <m/>\n</r>\n",
    );
}

#[test]
fn comments_stay_with_their_nodes() {
    let leading = "<r>\n  <a/>\n  <b/>\n  <!-- about m -->\n  <m/>\n</r>\n";
    moved(
        "x.xml",
        leading,
        "m",
        After,
        "a",
        "<r>\n  <a/>\n  <!-- about m -->\n  <m/>\n  <b/>\n</r>\n",
    );
    moved(
        "x.xml",
        "<r>\n  <a/> <!-- ta -->\n  <b/>\n  <m/>\n</r>\n",
        "m",
        After,
        "a",
        "<r>\n  <a/> <!-- ta -->\n  <m/>\n  <b/>\n</r>\n",
    );
    moved(
        "x.xml",
        "<r>\n  <!-- ca -->\n  <a/>\n  <m/>\n</r>\n",
        "m",
        Before,
        "a",
        "<r>\n  <m/>\n  <!-- ca -->\n  <a/>\n</r>\n",
    );
    moved(
        "x.xml",
        "<r>\n  <!-- c -->\n  <a>\n    <b/>\n  </a>\n</r>\n",
        " c ",
        After,
        "b",
        "<r>\n  <a>\n    <b/>\n    <!-- c -->\n  </a>\n</r>\n",
    );
    moved(
        "x.xml",
        "<!--c-->\n<r>\n  <a/>\n</r>\n",
        "c",
        Before,
        "a",
        "<r>\n  <!--c-->\n  <a/>\n</r>\n",
    );
    moved(
        "x.xml",
        "<r>\n  <!--c-->\n  <a/>\n</r>\n",
        "c",
        Before,
        "r",
        "<!--c-->\n<r>\n  <a/>\n</r>\n",
    );
}

#[test]
fn an_empty_parent_gets_lines_of_its_own() {
    let want = "<r>\n  <e>\n    <m/>\n  </e>\n</r>\n";
    moved(
        "x.xml",
        "<r>\n  <m/>\n  <e></e>\n</r>\n",
        "m",
        Inside,
        "e",
        want,
    );
    moved(
        "x.xml",
        "<r>\n  <m/>\n  <e>\n  </e>\n</r>\n",
        "m",
        Inside,
        "e",
        want,
    );
}

#[test]
fn an_element_of_one_tag_gets_an_end_tag() {
    moved(
        "x.xml",
        "<r>\n  <m/>\n  <e/>\n</r>\n",
        "m",
        Inside,
        "e",
        "<r>\n  <e>\n    <m/>\n  </e>\n</r>\n",
    );
    moved(
        "x.xml",
        "<r>\n  <!--c-->\n  <m>\n    <x/>\n  </m> <!--t-->\n\n  <e k=\"1\" />\n</r>\n",
        "m",
        Inside,
        "e k=\"1\"",
        "<r>\n  <e k=\"1\">\n    <!--c-->\n    <m>\n      <x/>\n    </m> <!--t-->\n  </e>\n</r>\n",
    );
    moved(
        "x.xml",
        "<r><t>x</t><e/></r>",
        "x",
        Inside,
        "e",
        "<r><t></t><e>x</e></r>",
    );
}

#[test]
fn to_where_it_is_nothing_happens() {
    moved("x.xml", NESTED, "b", After, "m k=\"1\"", NESTED);
    moved("x.xml", NESTED, "b", Inside, "a", NESTED);
    moved("x.xml", NESTED, "m k=\"1\"", Before, "b", NESTED);
}

#[test]
fn blank_lines_go_along_unless_the_node_is_last() {
    let text = "<r>\n  <m/>\n\n  <a/>\n  <b/>\n</r>\n";
    moved(
        "x.xml",
        text,
        "m",
        After,
        "a",
        "<r>\n  <a/>\n  <m/>\n\n  <b/>\n</r>\n",
    );
    moved(
        "x.xml",
        text,
        "m",
        After,
        "b",
        "<r>\n  <a/>\n  <b/>\n  <m/>\n</r>\n",
    );
}

#[test]
fn html_is_indented_and_preformatted_text_stays() {
    moved(
        "x.html",
        "<body>\n  <div>\n    <p>m</p>\n  </div>\n  <section>\n    <h1>t</h1>\n  </section>\n</body>\n",
        "p",
        After,
        "h1",
        "<body>\n  <div>\n  </div>\n  <section>\n    <h1>t</h1>\n    <p>m</p>\n  </section>\n</body>\n",
    );
    moved(
        "x.html",
        "<body>\n  <div>\n    <pre>\n a\n  b</pre>\n  </div>\n  <p>x</p>\n</body>\n",
        "pre",
        After,
        "p",
        "<body>\n  <div>\n  </div>\n  <p>x</p>\n  <pre>\n a\n  b</pre>\n</body>\n",
    );
}

#[test]
fn an_html_element_without_end_tag_moves_up() {
    moved(
        "x.html",
        "<ul>\n  <li>one\n  <li>two\n  <li>six\n</ul>\n",
        "li#3",
        Before,
        "li#1",
        // The line of `</ul>` keeps the spaces that stood before `six`, as
        // after a delete: they are in the text of `two` there.
        "<ul>\n  <li>six\n  <li>one\n  <li>two\n  </ul>\n",
    );
    moved(
        "x.html",
        "<ul>\n  <li>one\n  <li>two\n  <li>six\n</ul>\n",
        "li#1",
        After,
        "li#2",
        "<ul>\n  <li>two\n  <li>one\n  <li>six\n</ul>\n",
    );
}

/// Selects the row `first` and the `more` below it, and moves them.
#[track_caller]
fn moved_several(
    name: &str,
    text: &str,
    (first, more): (&str, usize),
    position: InsertPosition,
    target: &str,
    want: &str,
) {
    let mut session = open(text, name);
    let (node, target) = (id(&session, first), id(&session, target));
    session.dispatch(Intent::SelectNode(node)).unwrap();
    for _ in 0..more {
        let down = Intent::ExtendSelection(MoveDirection::Down);
        session.dispatch(down).unwrap();
    }
    let selected = session.snapshot(0..0).selection.unwrap();
    let count = selected.several.as_ref().map(|s| s.count);
    session
        .dispatch(Intent::MoveTo(selected.id, target, position))
        .unwrap();
    assert_eq!(session.serialize(), want);
    let after = session.snapshot(0..0).selection.unwrap();
    assert_eq!(after.id, selected.id);
    assert_eq!(after.several.map(|s| s.count), count);
    session.dispatch(Intent::Undo).unwrap();
    assert_eq!(session.serialize(), text);
}

#[test]
fn several_selected_nodes_move_together() {
    let text =
        "<r>\n  <a/> <!-- a -->\n  <!-- b -->\n  <b>\n    <x/>\n  </b>\n  <c>\n  </c>\n</r>\n";
    moved_several(
        "x.xml",
        text,
        ("a", 2),
        Inside,
        "c",
        "<r>\n  <c>\n    <a/> <!-- a -->\n    <!-- b -->\n    <b>\n      <x/>\n    </b>\n  </c>\n</r>\n",
    );
    moved_several(
        "x.xml",
        "<r>\n  <a/>\n  <b/>\n  <c/>\n  <d/>\n</r>\n",
        ("a", 1),
        After,
        "c",
        "<r>\n  <c/>\n  <a/>\n  <b/>\n  <d/>\n</r>\n",
    );
    moved_several(
        "x.md",
        "- a\n- b\n- c\n- d\n",
        ("item", 1),
        After,
        "item#3",
        "- c\n- a\n- b\n- d\n",
    );
    moved_several(
        "x.md",
        "one\n\ntwo\n\n> q\n",
        ("paragraph", 1),
        Inside,
        "block_quote",
        "> q\n>\n> one\n>\n> two\n",
    );
}

#[test]
fn a_move_into_a_selected_node_or_under_the_filter_is_refused() {
    let text = "<r>\n  <a/>\n  <b>\n    <x/>\n  </b>\n</r>\n";
    for target in ["b", "x"] {
        let mut session = open(text, "x.xml");
        let (a, target) = (id(&session, "a"), id(&session, target));
        session.dispatch(Intent::SelectNode(a)).unwrap();
        session
            .dispatch(Intent::ExtendSelection(MoveDirection::Down))
            .unwrap();
        let b = session.snapshot(0..0).selection.unwrap().id;
        assert!(session.dispatch(Intent::MoveTo(b, target, Inside)).is_err());
        assert_eq!(session.serialize(), text);
    }
    for (name, text, moved, target) in [
        ("x.xml", text, "x", "a"),
        ("x.md", "one\n\ntwo\n", "one", "two"),
    ] {
        let mut session = open(text, name);
        let (moved, target) = (id(&session, moved), id(&session, target));
        session.dispatch(Intent::Search("a".into())).unwrap();
        session.dispatch(Intent::ToggleFilter).unwrap();
        let refused = session.dispatch(Intent::MoveTo(moved, target, Before));
        let reason = refused.unwrap_err().reason;
        assert!(reason.text(tagy_core::Language::English).contains("filter"));
        assert_eq!(session.serialize(), text);
    }
}

/// Outside the two places, not a byte changes: what a move leaves is what a
/// delete leaves, with one stretch put in.
#[test]
fn only_the_two_places_change() {
    let text = "<r>\r\n <a  x = '1' >  \n\t\t<!--c-->\n\t\t<b/> <!--t-->\n\n     <c><d/></c></a>\n<e>\n</e>  \n  <f> t <g/> </f>\r\n<h xml:space=\"preserve\">  <i/>  </h>\n</r>";
    let ids: Vec<NodeId> = rows(&open(text, "x.xml")).iter().map(|r| r.id).collect();
    let mut done = 0;
    for &node in &ids {
        for &target in &ids {
            for position in [Before, After, Inside] {
                let mut session = open(text, "x.xml");
                // An Element of one tag is written anew to hold something.
                let one_tag = session.copy(target).is_ok_and(|t| t.ends_with("/>"));
                if position == Inside && one_tag {
                    continue;
                }
                if session
                    .dispatch(Intent::MoveTo(node, target, position))
                    .is_err()
                    || session.serialize() == text
                {
                    continue;
                }
                let new = session.serialize();
                let mut cut = open(text, "x.xml");
                cut.dispatch(Intent::DeleteNode(node)).unwrap();
                let left = cut.serialize();
                let same = |pairs: &mut dyn Iterator<Item = (u8, u8)>| {
                    pairs.take_while(|(a, b)| a == b).count()
                };
                let before = same(&mut left.bytes().zip(new.bytes()));
                let after = same(&mut left.bytes().rev().zip(new.bytes().rev()));
                assert!(
                    before + after >= left.len(),
                    "{node:?} {position:?} {target:?}: {left:?} became {new:?}"
                );
                done += 1;
            }
        }
    }
    assert!(done > 100, "only {done} moves");
}
