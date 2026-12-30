//! Session seam tests for what a tree view draws: fold marks, the selection,
//! the Breadcrumb, and Detail panel content (§The Session seam).

use tagy_core::{
    DeclarationKind, Detail, DetailBody, Fold, Intent, NodeId, Selection, Session, ViewRow,
    ViewRowKind,
};

fn load(text: &str) -> Session {
    Session::load(text, "test.xml").unwrap()
}

fn row(session: &Session, text: &str) -> ViewRow {
    session
        .snapshot(0..usize::MAX)
        .rows
        .into_iter()
        .find(|r| r.text == text)
        .unwrap_or_else(|| panic!("no row {text:?}"))
}

fn select(session: &mut Session, id: NodeId) -> Selection {
    let before = session.serialize();
    session.dispatch(Intent::SelectNode(id)).unwrap();
    let selection = session.snapshot(0..0).selection.expect("a selection");
    assert_eq!(session.serialize(), before, "selecting is read-only");
    selection
}

fn toggle(session: &mut Session, id: NodeId) {
    let before = session.serialize();
    session.dispatch(Intent::ToggleCollapse(id)).unwrap();
    assert_eq!(session.serialize(), before, "collapsing is read-only");
}

fn labels(selection: &Selection) -> Vec<&str> {
    selection
        .breadcrumb
        .iter()
        .map(|c| c.label.as_str())
        .collect()
}

// --- the whole tree, or one level ---------------------------------------

/// `m` holds text, so it is closed at first.
const DEEP: &str = "<!--top--><r><a><b><c/></b><m>x<i>y</i></m></a><d><e/></d></r>";

fn put(session: &mut Session, intent: Intent) {
    session.dispatch(intent).unwrap();
}

/// The rows, and the text of the selected one.
fn shown(session: &Session) -> (String, String) {
    let snapshot = session.snapshot(0..usize::MAX);
    let texts: Vec<_> = snapshot.rows.iter().map(|r| r.text.as_str()).collect();
    let row = snapshot.selection.and_then(|selection| selection.row);
    let selected = row.map_or("", |row| texts[row]).to_string();
    (texts.join(" "), selected)
}

#[track_caller]
fn shows(session: &Session, rows: &str, selected: &str) {
    assert_eq!(shown(session), (rows.to_string(), selected.to_string()));
}

#[test]
fn all_opens_with_text_and_closes_to_the_first_level() {
    let mut session = load(DEEP);
    put(&mut session, Intent::ExpandAll);
    shows(&session, "top r a b c m x i y d e", "");
    let y = row(&session, "y").id;
    put(&mut session, Intent::SelectNode(y));
    put(&mut session, Intent::CollapseAll);
    shows(&session, "top r", "r");
    // What is there already stays selected.
    let top = row(&session, "top").id;
    put(&mut session, Intent::SelectNode(top));
    put(&mut session, Intent::ExpandAll);
    shows(&session, "top r a b c m x i y d e", "top");
    put(&mut session, Intent::CollapseAll);
    shows(&session, "top r", "top");
    let r = row(&session, "r").id;
    put(&mut session, Intent::ExpandLevel(r));
    shows(&session, "top r a d", "top");

    assert_eq!(session.serialize(), DEEP);
    assert!(!session.snapshot(0..0).can_undo);
}

#[test]
fn a_level_opens_inside_the_element_only() {
    let mut session = load(DEEP);
    put(&mut session, Intent::CollapseAll);
    let r = row(&session, "r").id;
    put(&mut session, Intent::ExpandLevel(r));
    shows(&session, "top r a d", "");
    let a = row(&session, "a").id;
    put(&mut session, Intent::SelectNode(a));
    put(&mut session, Intent::ExpandLevel(a));
    shows(&session, "top r a b m d", "a");
    put(&mut session, Intent::ExpandLevel(a));
    shows(&session, "top r a b c m x i d", "a");
    // The nearest level with a closed one comes first.
    put(&mut session, Intent::ExpandLevel(r));
    shows(&session, "top r a b c m x i d e", "a");
    put(&mut session, Intent::ExpandLevel(r));
    shows(&session, "top r a b c m x i y d e", "a");
    put(&mut session, Intent::ExpandLevel(r));
    shows(&session, "top r a b c m x i y d e", "a");
    assert_eq!(session.serialize(), DEEP);
}

#[test]
fn a_level_closes_up_to_the_first_one() {
    let mut session = load(DEEP);
    put(&mut session, Intent::ExpandAll);
    let y = row(&session, "y").id;
    put(&mut session, Intent::SelectNode(y));
    for (rows, selected) in [
        ("top r a b c m x i d e", "i"),
        ("top r a b c m d e", "m"),
        ("top r a d e", "a"),
        ("top r", "r"),
        ("top r", "r"),
    ] {
        let id = session.snapshot(0..0).selection.unwrap().id;
        put(&mut session, Intent::CollapseLevel(id));
        shows(&session, rows, selected);
    }
    // An open one closes itself, also at the top.
    let r = row(&session, "r").id;
    put(&mut session, Intent::ExpandAll);
    let (a, d) = (row(&session, "a").id, row(&session, "d").id);
    put(&mut session, Intent::CollapseLevel(a));
    put(&mut session, Intent::CollapseLevel(d));
    shows(&session, "top r a d", "d");
    put(&mut session, Intent::CollapseLevel(r));
    shows(&session, "top r", "r");
    assert_eq!(session.serialize(), DEEP);
}

// --- fold ---------------------------------------------------------------

#[test]
fn fold_follows_the_default_and_flips_on_toggle() {
    let mut session = load("<r><p>prose</p></r>");
    let p = row(&session, "p");
    assert_eq!(row(&session, "r").fold, Some(Fold::Expanded));
    assert_eq!(p.fold, Some(Fold::Collapsed), "mixed content");

    toggle(&mut session, p.id);
    assert_eq!(row(&session, "p").fold, Some(Fold::Expanded));
    assert_eq!(row(&session, "prose").fold, None);
}

#[test]
fn a_row_with_nothing_to_open_has_no_fold() {
    let mut session = load(
        "<?pi x?><r>\n<self/>\n<empty></empty>\n<blank>\n</blank>\n<!--c-->\n<p><![CDATA[d]]></p></r>",
    );
    let p = row(&session, "p").id;
    toggle(&mut session, p);
    for text in ["<?pi x?>", "self", "empty", "blank", "c", "d"] {
        assert_eq!(row(&session, text).fold, None, "{text}");
    }
}

#[test]
fn fold_always_agrees_with_the_rows_below() {
    // Each Element's only visible child is of a different kind.
    let session = load("<r><a><b/></a><c>\n<!--x-->\n</c><d> </d><e><!--y--></e></r>");
    let rows = session.snapshot(0..usize::MAX).rows;
    for (i, row) in rows.iter().enumerate() {
        let has_child_row = rows.get(i + 1).is_some_and(|next| next.depth > row.depth);
        assert_eq!(
            row.fold == Some(Fold::Expanded),
            has_child_row,
            "{}",
            row.text
        );
        assert_ne!(row.fold, Some(Fold::Collapsed), "{}", row.text);
    }
    assert_eq!(rows.iter().filter(|r| r.fold.is_some()).count(), 5);
}

// --- selection ----------------------------------------------------------

#[test]
fn nothing_is_selected_after_load() {
    assert_eq!(load("<r/>").snapshot(0..1).selection, None);
}

#[test]
fn selection_row_counts_all_rows_not_the_window() {
    let mut session = load("<r><a/><b/><c/></r>");
    let c = row(&session, "c").id;
    select(&mut session, c);
    let snapshot = session.snapshot(1..2);
    assert_eq!(snapshot.rows.len(), 1);
    assert_eq!(snapshot.selection.unwrap().row, Some(3));
}

#[test]
fn collapsing_an_ancestor_moves_the_selection_to_it() {
    let mut session = load("<r><a><b><c/></b></a></r>");
    let (a, c) = (row(&session, "a").id, row(&session, "c").id);
    select(&mut session, c);
    toggle(&mut session, a);

    let selection = session.snapshot(0..0).selection.unwrap();
    assert_eq!(selection.id, a);
    assert_eq!(selection.row, Some(1));

    // Expanding again leaves it there.
    toggle(&mut session, a);
    assert_eq!(session.snapshot(0..0).selection.unwrap().id, a);
}

#[test]
fn collapsing_elsewhere_or_the_selected_element_keeps_the_selection() {
    let mut session = load("<r><a><b/></a><c><d/></c></r>");
    let (a, c) = (row(&session, "a").id, row(&session, "c").id);
    select(&mut session, a);
    toggle(&mut session, c);
    toggle(&mut session, a);
    assert_eq!(session.snapshot(0..0).selection.unwrap().id, a);
}

#[test]
fn a_selected_node_under_a_collapsed_element_has_no_row() {
    let mut session = load("<r><p>prose</p></r>");
    let p = row(&session, "p").id;
    toggle(&mut session, p);
    let prose = row(&session, "prose").id;
    toggle(&mut session, p);

    let selection = select(&mut session, prose);
    assert_eq!(selection.id, prose);
    assert_eq!(selection.row, None);
}

#[test]
fn deleting_the_selected_node_selects_its_neighbor() {
    let mut session = load("<r><a/><b/></r>");
    let a = row(&session, "a").id;
    let b = row(&session, "b").id;
    select(&mut session, a);
    session.dispatch(Intent::DeleteNode(a)).unwrap();
    let selection = session.snapshot(0..0).selection.unwrap();
    assert_eq!((selection.id, selection.row), (b, Some(1)));
}

#[test]
fn an_unrelated_edit_keeps_the_selection_and_updates_its_row() {
    let mut session = load("<r><a/><b/></r>");
    let (a, b) = (row(&session, "a").id, row(&session, "b").id);
    select(&mut session, b);
    session.dispatch(Intent::DeleteNode(a)).unwrap();
    let selection = session.snapshot(0..0).selection.unwrap();
    assert_eq!((selection.id, selection.row), (b, Some(1)));
}

// --- Breadcrumb and Detail panel ----------------------------------------

#[test]
fn breadcrumb_runs_from_the_root_to_the_selected_node() {
    let mut session = load("<?pi x?><r><a><b/></a></r>");
    let ids = ["r", "a", "b"].map(|text| row(&session, text).id);
    let selection = select(&mut session, ids[2]);
    assert_eq!(labels(&selection), ["r", "a", "b"]);
    assert_eq!(
        selection
            .breadcrumb
            .iter()
            .map(|c| c.id)
            .collect::<Vec<_>>(),
        ids
    );

    let pi = row(&session, "<?pi x?>").id;
    assert_eq!(labels(&select(&mut session, pi)), ["declaration"]);
}

#[test]
fn breadcrumb_ends_in_the_kind_of_a_leaf_node() {
    let mut session = load("<r><p><!--c-->\n<b/>\ntail</p></r>");
    let p = row(&session, "p").id;
    toggle(&mut session, p);
    let comment = row(&session, "c").id;
    let text = row(&session, "\ntail").id;
    assert_eq!(
        labels(&select(&mut session, comment)),
        ["r", "p", "comment"]
    );
    assert_eq!(labels(&select(&mut session, text)), ["r", "p", "text"]);
}

#[test]
fn detail_gives_an_elements_attributes_in_source_order() {
    let mut session = load("<r z=\"1\" a='2' m=\"&amp;\"/>");
    let root = session.snapshot(0..1).rows[0].id;
    let pairs = [("z", "1"), ("a", "2"), ("m", "&amp;")];
    assert_eq!(
        select(&mut session, root).detail,
        Detail {
            body: DetailBody::Element {
                tag: "r".to_string(),
                attributes: pairs.map(|(n, v)| (n.to_string(), v.to_string())).into(),
            },
            trailing_comment: None,
        }
    );
}

#[test]
fn detail_gives_each_leaf_kinds_own_content() {
    let mut session = load("<?pi x?><r><p>\n<!--c-->\n<![CDATA[d<]]><b/>text</p></r>");
    let p = row(&session, "p").id;
    toggle(&mut session, p);
    let expected = [
        (
            "<?pi x?>",
            DetailBody::Declaration {
                kind: DeclarationKind::Generic,
                body: "pi x".to_string(),
            },
        ),
        (
            "c",
            DetailBody::Comment {
                content: "c".to_string(),
            },
        ),
        (
            "d<",
            DetailBody::Text {
                content: "d<".to_string(),
                cdata: true,
            },
        ),
        (
            "text",
            DetailBody::Text {
                content: "text".to_string(),
                cdata: false,
            },
        ),
    ];
    for (text, body) in expected {
        let id = row(&session, text).id;
        assert_eq!(select(&mut session, id).detail.body, body);
    }
}

#[test]
fn a_declaration_body_can_be_edited_back_unchanged() {
    let text = "<?xml version=\"1.0\"?>\n<!DOCTYPE r>\n<r/>";
    let mut session = load(text);
    for row in session.snapshot(0..usize::MAX).rows {
        if !matches!(row.kind, ViewRowKind::Declaration(_)) {
            continue;
        }
        let DetailBody::Declaration { body, .. } = select(&mut session, row.id).detail.body else {
            panic!("expected a Declaration body");
        };
        session
            .dispatch(Intent::EditDeclaration(row.id, body))
            .unwrap();
        assert_eq!(session.serialize(), text);
    }
}

#[test]
fn detail_shows_a_trailing_comment_on_any_node_kind() {
    let mut session = load("<r><p><b/><!--one-->hello <!--two--> world</p></r>");
    let p = row(&session, "p").id;
    toggle(&mut session, p);
    for (text, comment) in [
        ("b", Some("one")),
        ("hello ", Some("two")),
        (" world", None),
    ] {
        let id = row(&session, text).id;
        assert_eq!(
            select(&mut session, id)
                .detail
                .trailing_comment
                .map(|c| c.content),
            comment.map(str::to_string),
            "{text:?}"
        );
    }
}

/// Each colored part of a row's text, with its kind.
fn colored(text: &str, name: &str) -> Vec<Vec<String>> {
    let session = Session::load(text, name).unwrap();
    let rows = session.snapshot(0..usize::MAX).rows;
    let of_row = |row: &tagy_core::ViewRow| {
        let part = |c: &tagy_core::Colored| format!("{:?} {}", c.kind, &row.text[c.start..c.end]);
        row.colors.iter().map(part).collect()
    };
    rows.iter().map(of_row).collect()
}

#[test]
fn a_row_tells_the_colors_of_an_element() {
    let row = [
        "Tag 書",
        "Name 名",
        "Mark =",
        "Value \"a=\"b\"",
        "Name x",
        "Mark =",
        "Value \"\"",
    ];
    let xml = "<?xml version=\"1.0\"?>\n<!--c-->\n<書 名='a=\"b' x=''>t<![CDATA[u]]></書>";
    let rows = colored(xml, "x.xml");
    assert_eq!(rows[2], row);
    let others = rows.iter().enumerate().filter(|(at, _)| *at != 2);
    assert!(others.into_iter().all(|(_, colors)| colors.is_empty()));

    let rows = colored("# T\n\n[a](b)\n", "x.md").concat();
    assert_eq!(
        rows[..4],
        ["Tag heading", "Name level", "Mark =", "Value \"1\""]
    );
}

#[test]
fn a_very_long_row_has_colors_at_its_start_only() {
    let attributes: String = (0..5000).map(|i| format!(" a{i}=\"v\"")).collect();
    let rows = colored(&format!("<r{attributes}/>"), "x.xml");
    assert!((1000..5000).contains(&rows[0].len()), "{}", rows[0].len());
}
