//! M25: search, filter, and hidden Comments (stories 24, 57, 58). Drives the
//! Session only.

use tagy_core::{InsertPosition, Intent, MoveDirection, NodeId, Session, Snapshot, ViewRow};
use InsertPosition::{After, Before, Inside};

fn load(text: &str) -> Session {
    Session::load(text, "x.xml").unwrap()
}

fn all(session: &Session) -> Snapshot {
    session.snapshot(0..usize::MAX)
}

fn texts(session: &Session) -> Vec<String> {
    all(session).rows.into_iter().map(|r| r.text).collect()
}

fn id(session: &Session, text: &str) -> NodeId {
    let rows = all(session).rows;
    let row = rows.iter().find(|r| r.text == text);
    row.unwrap_or_else(|| panic!("no row {text:?}")).id
}

fn select(session: &mut Session, text: &str) {
    let id = id(session, text);
    session.dispatch(Intent::SelectNode(id)).unwrap();
}

fn selected(session: &Session) -> ViewRow {
    let snapshot = all(session);
    let row = snapshot.selection.expect("a selection").row;
    snapshot.rows[row.expect("it has a row")].clone()
}

fn search(session: &mut Session, text: &str) {
    session.dispatch(Intent::Search(text.into())).unwrap();
}

/// `(selected Match from 1, how many)`.
fn count(session: &Session) -> (Option<usize>, usize) {
    let state = session.snapshot(0..0).search.expect("a search");
    (state.current.map(|n| n + 1), state.total)
}

const LIBRARY: &str = "<?xml version=\"1.0\"?>\n<!--Price list-->\n<lib>\n  <book id=\"b1\">\n    \
     <price cur=\"USD\">10</price> <!--old price-->\n    <note><![CDATA[a <price>]]></note>\n  \
     </book>\n  <!--no price here-->\n  <book id=\"b2\">\n    <title>Cheap PRICES</title>\n  \
     </book>\n  <shop/>\n</lib>\n";

// --- Search ----------------------------------------------------------------

#[test]
fn a_search_finds_every_kind_of_row_and_a_trailing_comment() {
    #[rustfmt::skip]
    let cases = [
        ("shop", 1), ("SHOP", 1),          // tag
        ("cur", 1), ("usd", 1),            // Attribute name, value
        ("id=\"b1\"", 1), ("book id", 2),  // the row as shown
        ("cheap", 1), ("a <price>", 1),    // text, CDATA
        ("list", 1), ("xml version", 1),   // Comment, Declaration
        ("old", 1),                        // Trailing comment
        ("<shop", 0), ("nowhere", 0), ("\n", 0),
        ("price", 5),
    ];
    for (text, expected) in cases {
        let mut session = load(LIBRARY);
        search(&mut session, text);
        assert_eq!(count(&session), (None, expected), "{text:?}");
        assert!(session.snapshot(0..0).selection.is_none());
    }
}

#[test]
fn stepping_goes_in_document_order_opens_what_is_closed_and_wraps() {
    let mut session = load(LIBRARY);
    search(&mut session, "price");
    let order = [
        "Price list",
        "price cur=\"USD\"",
        "a <price>",
        "no price here",
        "Cheap PRICES",
    ];
    for round in 0..2 {
        for (index, expected) in order.iter().enumerate() {
            session.dispatch(Intent::NextMatch).unwrap();
            assert_eq!(selected(&session).text, *expected, "round {round}");
            assert_eq!(count(&session), (Some(index + 1), 5));
        }
    }
    for expected in order.iter().rev().skip(1).chain([&order[4]]) {
        session.dispatch(Intent::PreviousMatch).unwrap();
        assert_eq!(selected(&session).text, *expected);
    }
}

#[test]
fn stepping_starts_at_the_selection() {
    let mut session = load(LIBRARY);
    search(&mut session, "price");
    for (intent, expected) in [
        (Intent::NextMatch, "Cheap PRICES"),
        (Intent::PreviousMatch, "no price here"),
    ] {
        select(&mut session, "book id=\"b2\"");
        assert_eq!(count(&session), (None, 5));
        session.dispatch(intent).unwrap();
        assert_eq!(selected(&session).text, expected);
    }
    // Nothing selected at all.
    let mut session = load(LIBRARY);
    search(&mut session, "price");
    session.dispatch(Intent::PreviousMatch).unwrap();
    assert_eq!(count(&session), (Some(5), 5));
}

#[test]
fn stepping_without_a_match_is_refused() {
    let mut session = load(LIBRARY);
    for text in ["", "nowhere"] {
        search(&mut session, text);
        for intent in [Intent::NextMatch, Intent::PreviousMatch] {
            assert_eq!(
                session.dispatch(intent).unwrap_err().reason.to_string(),
                "no match"
            );
        }
    }
}

#[test]
fn a_row_tells_where_the_text_is() {
    // `İ` is two characters in lower case, `Ａ` is three bytes.
    let mut session = load("<r a=\"xX\">\n  <b>İx Ａ é</b>\n</r>");
    let b = id(&session, "b");
    session.dispatch(Intent::ToggleCollapse(b)).unwrap();
    let places = |session: &mut Session, text: &str, row: usize| {
        search(session, text);
        let row = all(session).rows.remove(row);
        let found: Vec<String> = row
            .matches
            .iter()
            .map(|r| row.text[r.clone()].into())
            .collect();
        found
    };
    assert_eq!(places(&mut session, "x", 0), ["x", "X"]);
    assert_eq!(places(&mut session, "x", 2), ["x"]);
    assert_eq!(places(&mut session, "ａ É", 2), ["Ａ é"]);
    assert_eq!(places(&mut session, "i", 2), ["İ"]);
    assert!(places(&mut session, "", 0).is_empty());
}

#[test]
fn the_matches_follow_every_edit() {
    let mut session = load(LIBRARY);
    search(&mut session, "price");
    session.dispatch(Intent::NextMatch).unwrap();
    session.dispatch(Intent::NextMatch).unwrap();
    let price = selected(&session).id;
    let edits = [
        (Intent::RenameTag(price, "cost".into()), (Some(2), 5)), // its Trailing comment
        (
            Intent::SetAttribute(price, "k".into(), "v".into()),
            (Some(2), 5),
        ),
        (Intent::DeleteNode(price), (None, 4)),
        (Intent::Undo, (Some(2), 5)),
        (Intent::Redo, (None, 4)),
    ];
    for (intent, expected) in edits {
        session.dispatch(intent.clone()).unwrap();
        assert_eq!(count(&session), expected, "{intent:?}");
    }
    search(&mut session, "");
    assert!(session.snapshot(0..0).search.is_none());
    assert!(all(&session).rows.iter().all(|r| r.matches.is_empty()));
}

// --- Hidden Comments ---------------------------------------------------------

#[test]
fn hidden_comments_have_no_row_and_no_match() {
    let mut session = load(LIBRARY);
    let before = texts(&session);
    session.dispatch(Intent::ToggleComments).unwrap();
    assert!(session.snapshot(0..0).comments_hidden);
    let kept: Vec<_> = before
        .iter()
        .filter(|t| !["Price list", "no price here"].contains(&t.as_str()))
        .cloned()
        .collect();
    assert_eq!(texts(&session), kept);
    search(&mut session, "price");
    assert_eq!(count(&session), (None, 3));
    search(&mut session, "old");
    assert_eq!(
        count(&session),
        (None, 1),
        "the Detail panel still shows it"
    );
    session.dispatch(Intent::ToggleComments).unwrap();
    assert_eq!(texts(&session), before);
    search(&mut session, "price");
    assert_eq!(count(&session), (None, 5));
}

#[test]
fn an_element_with_only_comments_has_nothing_to_open_while_they_are_hidden() {
    for inside in ["<!--a-->", "<!--a--><!--b-->", "\n<!--a-->\n<!--b-->\n"] {
        let mut session = load(&format!("<r><e>{inside}</e></r>"));
        let e = |session: &Session| all(session).rows.remove(1);
        assert!(e(&session).fold.is_some());
        session.dispatch(Intent::ToggleComments).unwrap();
        assert!(e(&session).fold.is_none(), "{inside:?}");
    }
}

#[test]
fn hiding_a_selected_comment_selects_a_neighbor() {
    for (text, comment, expected) in [
        ("<r><a/>\n<!--c-->\n<b/></r>", "c", "b"),
        ("<r><a/>\n<!--c-->\n<!--d--></r>", "c", "a"),
        ("<r><!--c--></r>", "c", "r"),
        ("<!--c-->\n<r/>", "c", "r"),
        ("<r/>\n<!--c-->", "c", "r"),
    ] {
        let mut session = load(text);
        select(&mut session, comment);
        session.dispatch(Intent::ToggleComments).unwrap();
        assert_eq!(selected(&session).text, expected, "{text}");
        assert_eq!(session.serialize(), text);
    }
}

#[test]
fn an_edit_that_ends_on_a_comment_shows_them_all() {
    let hidden = |session: &Session| session.snapshot(0..0).comments_hidden;
    let mut session = load("<r>\n  <a/> <!--t-->\n  <!--c-->\n  <b/>\n</r>");
    session.dispatch(Intent::ToggleComments).unwrap();
    select(&mut session, "a");
    let a = selected(&session).id;

    let set = Intent::SetAttribute(a, "k".into(), "1".into());
    session.dispatch(set).unwrap();
    let side = session.snapshot(0..0).selection.unwrap().detail;
    let side = side.trailing_comment.unwrap().id;
    let edit = Intent::EditComment(side, "u".into());
    session.dispatch(edit).unwrap();
    assert!(hidden(&session), "neither ends on a Comment with a row");

    let b = id(&session, "b");
    session.dispatch(Intent::Remark(vec![b])).unwrap();
    assert!(!hidden(&session));
    assert_eq!(selected(&session).text, "<b/>");

    session.dispatch(Intent::ToggleComments).unwrap();
    session.dispatch(Intent::Undo).unwrap();
    assert!(hidden(&session), "it ends on <a>");
    session.dispatch(Intent::Redo).unwrap();
    assert!(!hidden(&session));
    assert_eq!(selected(&session).text, "<b/>");
}

// --- Filter -------------------------------------------------------------------

/// `LIBRARY`, `text` searched for, the filter on.
fn filtered(text: &str) -> Session {
    let mut session = load(LIBRARY);
    select(&mut session, "lib");
    search(&mut session, text);
    session.dispatch(Intent::ToggleFilter).unwrap();
    session
}

const PRICES: [&str; 9] = [
    "Price list",
    "lib",
    "book id=\"b1\"",
    "price cur=\"USD\"",
    "note",
    "a <price>",
    "no price here",
    "book id=\"b2\"",
    "title",
];

#[test]
fn the_filter_shows_matches_and_their_ancestors() {
    let session = filtered("price");
    assert_eq!(texts(&session)[..9], PRICES);
    assert_eq!(texts(&session)[9..], ["Cheap PRICES"]);
    assert!(session.snapshot(0..0).search.unwrap().filter);
    assert_eq!(texts(&filtered("shop")), ["lib", "shop"]);
}

#[test]
fn ending_the_filter_gives_the_tree_back() {
    let mut session = load(LIBRARY);
    let b1 = id(&session, "book id=\"b1\"");
    session.dispatch(Intent::ToggleCollapse(b1)).unwrap();
    select(&mut session, "lib");
    let before = texts(&session);
    for end in [Intent::ToggleFilter, Intent::Search(String::new())] {
        search(&mut session, "price");
        session.dispatch(Intent::ToggleFilter).unwrap();
        // Closing something while filtered is forgotten too.
        let title = id(&session, "title");
        session.dispatch(Intent::ToggleCollapse(title)).unwrap();
        assert_ne!(texts(&session), before);
        session.dispatch(end.clone()).unwrap();
        assert_eq!(texts(&session), before);
        if matches!(end, Intent::Search(_)) {
            let state = session.snapshot(0..0).search.expect("the filter waits");
            assert!(state.filter && state.total == 0);
        }
    }
    // Only what is around the selection opens.
    search(&mut session, "price");
    select(&mut session, "lib");
    session.dispatch(Intent::NextMatch).unwrap();
    assert_eq!(selected(&session).text, "price cur=\"USD\"");
    session.dispatch(Intent::ToggleFilter).unwrap();
    assert_eq!(selected(&session).text, "price cur=\"USD\"");
}

#[test]
fn opening_and_closing_all_brings_nothing_hidden_into_the_filter() {
    let mut session = load(LIBRARY);
    let before = texts(&session);
    search(&mut session, "price");
    session.dispatch(Intent::ToggleFilter).unwrap();
    let shown = texts(&session);
    session.dispatch(Intent::CollapseAll).unwrap();
    let closed = texts(&session);
    assert!(closed.contains(&"book id=\"b1\"".into()), "{closed:?}");
    assert!(!closed.contains(&PRICES[4].into()), "{closed:?}");
    session.dispatch(Intent::ExpandAll).unwrap();
    assert_eq!(texts(&session), shown);
    let lib = id(&session, "lib");
    for _ in 0..3 {
        session.dispatch(Intent::ExpandLevel(lib)).unwrap();
    }
    assert_eq!(texts(&session), shown);
    session.dispatch(Intent::CollapseAll).unwrap();
    session.dispatch(Intent::ToggleFilter).unwrap();
    // The selection may open what is around it, nothing else.
    session.dispatch(Intent::SelectNode(lib)).unwrap();
    assert_eq!(texts(&session), before);
}

#[test]
fn a_match_opens_to_everything_in_it() {
    let mut session = filtered("book");
    let books = ["lib", "book id=\"b1\"", "book id=\"b2\""];
    assert_eq!(texts(&session), books);
    let b1 = id(&session, books[1]);
    assert_eq!(all(&session).rows[1].fold, Some(tagy_core::Fold::Collapsed));
    session.dispatch(Intent::ToggleCollapse(b1)).unwrap();
    let open = [books[0], books[1], "price cur=\"USD\"", "note", books[2]];
    assert_eq!(texts(&session), open);
    // An edit in there leaves the rest in place.
    select(&mut session, "price cur=\"USD\"");
    let price = selected(&session).id;
    session
        .dispatch(Intent::RenameTag(price, "cost".into()))
        .unwrap();
    assert_eq!(texts(&session)[2..4], ["cost cur=\"USD\"", "note"]);
    session.dispatch(Intent::DeleteNode(price)).unwrap();
    assert_eq!(selected(&session).text, "note", "the next one in there");
}

#[test]
fn turning_the_filter_on_selects_the_next_match_when_it_hides_the_selection() {
    for (text, from, expected) in [
        ("price", "shop", "Price list"),
        ("price", "book id=\"b2\"", "book id=\"b2\""),
        ("title", "book id=\"b1\"", "title"),
    ] {
        let mut session = load(LIBRARY);
        select(&mut session, from);
        search(&mut session, text);
        session.dispatch(Intent::ToggleFilter).unwrap();
        assert_eq!(selected(&session).text, expected, "{from}");
    }
    let session = filtered("nowhere");
    let snapshot = all(&session);
    assert!(snapshot.rows.is_empty());
    assert_eq!(snapshot.selection.unwrap().row, None);
}

#[test]
fn an_edited_or_new_node_stays_shown_until_the_search_changes() {
    let mut session = filtered("shop");
    let shop = id(&session, "shop");
    select(&mut session, "shop");
    session
        .dispatch(Intent::RenameTag(shop, "store".into()))
        .unwrap();
    assert_eq!(texts(&session), ["lib", "store"]);
    assert_eq!(count(&session), (None, 0));
    let insert = Intent::InsertNode(shop, After, "<x/><y/>".into());
    session.dispatch(insert).unwrap();
    assert_eq!(texts(&session), ["lib", "store", "x", "y"]);
    assert_eq!(selected(&session).text, "x");
    session.dispatch(Intent::Undo).unwrap();
    session.dispatch(Intent::Undo).unwrap();
    assert_eq!(texts(&session), ["lib", "shop"]);
    session.dispatch(Intent::Redo).unwrap();
    assert_eq!(selected(&session).text, "store");
    search(&mut session, "sho");
    assert!(texts(&session).is_empty());
}

#[test]
fn deleting_in_the_filter_goes_to_the_next_match() {
    let mut session = filtered("price");
    let price = "price cur=\"USD\"";
    for (row, expected) in [
        (price, "note"),           // the next row beside it
        ("note", "no price here"), // <book> goes too: nothing left inside
        ("no price here", "book id=\"b2\""),
        ("title", "Price list"), // none after it
    ] {
        select(&mut session, row);
        let id = selected(&session).id;
        session.dispatch(Intent::DeleteNode(id)).unwrap();
        assert_eq!(selected(&session).text, expected, "after {row}");
    }
}

#[test]
fn deleting_the_last_match_still_selects_something() {
    let mut session = load("<!--a-->\n<r/>");
    select(&mut session, "a");
    let a = selected(&session).id;
    search(&mut session, "a");
    session.dispatch(Intent::ToggleFilter).unwrap();
    session.dispatch(Intent::DeleteNode(a)).unwrap();
    assert_eq!(texts(&session), ["r"]);
    assert_eq!(selected(&session).text, "r");
}

#[test]
fn a_move_that_could_pass_hidden_nodes_is_refused() {
    let mut session = filtered("price");
    let id = id(&session, "note");
    let up = Intent::Move(id, MoveDirection::Up);
    assert_eq!(
        session.dispatch(up.clone()).unwrap_err().reason.to_string(),
        "end the filter first: this could pass Nodes it hides"
    );
    session.dispatch(Intent::ToggleFilter).unwrap();
    session.dispatch(up).unwrap();
}

// --- View state only -----------------------------------------------------------

#[test]
fn looking_changes_no_byte_and_is_no_step() {
    let mut session = load(LIBRARY);
    for intent in [
        Intent::Search("price".into()),
        Intent::NextMatch,
        Intent::PreviousMatch,
        Intent::ToggleFilter,
        Intent::ToggleComments,
        Intent::ToggleComments,
        Intent::Search(String::new()),
    ] {
        session.dispatch(intent).unwrap();
        let snapshot = session.snapshot(0..0);
        assert!(!snapshot.can_undo && !snapshot.unsaved);
        assert_eq!(session.serialize(), LIBRARY);
    }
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

fn random_edit(id: NodeId, other: NodeId, random: &mut Random) -> Intent {
    let next = random.below(1000);
    let position = [Before, After, Inside][next % 3];
    let word = ["a", "bb", "ab", "c"][next % 4].to_string();
    match random.below(16) {
        0 => Intent::EditText(id, word),
        1 => Intent::RenameTag(id, word),
        2 => Intent::SetAttribute(id, "k".into(), word),
        3 => Intent::RemoveAttribute(id, "k".into()),
        4 => Intent::EditComment(id, word),
        5 => Intent::InsertNode(id, position, format!("<{word}><c/>x</{word}>")),
        6 => Intent::InsertNode(id, position, format!("<!--{word}-->")),
        7 => Intent::DeleteNode(id),
        8 => Intent::Wrap(id, word),
        9 => Intent::Unwrap(id),
        10 => Intent::Remark(vec![id]),
        11 => Intent::Unremark(id),
        12 => Intent::Move(id, [MoveDirection::Up, MoveDirection::Down][next % 2]),
        13 => Intent::MoveTo(id, other, position),
        14 => Intent::Undo,
        _ => Intent::Redo,
    }
}

/// A debug build also compares the Matches with a new search after every
/// edit (`Session::check`).
#[test]
fn a_long_random_sequence_keeps_the_selection_in_view() {
    const START: &str = "<!--a-->\n<r>\n  <a k='bb'/> <!--b-->\n  <!--a-->\n  <b>ab<c/>x</b>\n\n  \
         <c><a>b</a><!--bb--></c>\n</r>\n";
    for seed in 1..=20 {
        let mut random = Random(seed);
        let mut session = load(START);
        select(&mut session, "r");
        let mut edits = 0;
        for _ in 0..400 {
            let view = match random.below(24) {
                0 => {
                    let text = ["a", "b", "ab", "k=", "zz", ""][random.below(6)];
                    search(&mut session, text);
                    Some(Intent::NextMatch)
                }
                1 => Some(Intent::ToggleComments),
                7 | 8 => Some(Intent::ToggleFilter),
                2 | 3 => Some(Intent::NextMatch),
                4 => Some(Intent::PreviousMatch),
                5 | 6 => {
                    let rows = all(&session).rows;
                    let row = rows.get(random.below(rows.len().max(1)));
                    row.map(|row| Intent::ToggleCollapse(row.id))
                }
                _ => None,
            };
            // The filter found nothing: only another view helps.
            if all(&session).rows.is_empty() {
                session.dispatch(Intent::ToggleFilter).unwrap();
            }
            let rows = all(&session).rows;
            let row = rows[random.below(rows.len())].id;
            let is_view = view.is_some();
            let intent = view.unwrap_or_else(|| {
                session.dispatch(Intent::SelectNode(row)).unwrap();
                random_edit(row, rows[random.below(rows.len())].id, &mut random)
            });
            let before = session.serialize();
            let done = session.dispatch(intent.clone()).is_ok();
            assert!(done && !is_view || session.serialize() == before);
            edits += usize::from(done && !is_view);
            let snapshot = all(&session);
            let selection = snapshot.selection.expect("a selection");
            let shown = selection.row.is_some() || snapshot.rows.is_empty();
            assert!(shown, "seed {seed}: {intent:?}");
        }
        assert!(edits > 50, "seed {seed}: only {edits} edits");
        if all(&session).search.is_some_and(|search| search.filter) {
            session.dispatch(Intent::ToggleFilter).unwrap();
        }
        while session.dispatch(Intent::Undo).is_ok() {
            selected(&session);
        }
        assert_eq!(session.serialize(), START);
    }
}

// --- The kept rows ---------------------------------------------------------

/// A Snapshot of a debug build lists the rows again and compares them with
/// those it kept. So each kind of action, on every row, only needs one before
/// and one after it.
#[test]
fn the_kept_rows_are_those_of_a_new_list() {
    let text = "<lib><!--note--><book><price>10</price><!--old--></book>\n<shop><a><b id='1'/></a><price/></shop><c id='1'/></lib>";
    let on = |id: NodeId| {
        let inner = || "<price/>".to_string();
        vec![
            vec![Intent::SelectNode(id)],
            vec![Intent::ExtendSelection(MoveDirection::Down)],
            vec![Intent::SelectTo(id)],
            vec![Intent::ToggleCollapse(id), Intent::ToggleCollapse(id)],
            vec![Intent::CollapseLevel(id), Intent::ExpandLevel(id)],
            vec![Intent::CollapseAll, Intent::Lint, Intent::SelectProblem(0)],
            vec![Intent::Lint, Intent::SelectProblem(0)],
            vec![Intent::Lint, Intent::SelectProblem(1)],
            vec![Intent::CollapseAll, Intent::NextMatch],
            vec![Intent::CollapseAll, Intent::PreviousMatch],
            vec![Intent::ExpandAll],
            vec![Intent::EditText(id, "price".into())],
            vec![Intent::RenameTag(id, "price".into())],
            vec![Intent::InsertNode(id, Inside, inner())],
            vec![Intent::InsertNode(id, After, inner())],
            vec![Intent::DeleteNode(id), Intent::Undo, Intent::Redo],
            vec![Intent::Wrap(id, "w".into()), Intent::Undo],
            vec![Intent::Unwrap(id)],
            vec![Intent::Remark(vec![id])],
            vec![Intent::Unremark(id)],
            vec![Intent::Move(id, MoveDirection::Up)],
            vec![Intent::FormatDocument],
            vec![Intent::Search("b".into())],
            vec![Intent::Search(String::new())],
            vec![Intent::ToggleFilter, Intent::ToggleFilter],
            vec![Intent::ToggleComments, Intent::ToggleComments],
            vec![
                Intent::ShowRaw,
                Intent::EditBuffer(5..5, "<price/>".into()),
                Intent::Apply,
                Intent::ShowTree,
            ],
        ]
    };
    for filter in [false, true] {
        let new = || {
            let mut session = load(text);
            search(&mut session, "price");
            if filter {
                session.dispatch(Intent::ToggleFilter).unwrap();
            }
            session
        };
        let mut session = new();
        session.dispatch(Intent::Lint).unwrap();
        assert!(all(&session).problems.total > 0, "one to select");
        let first = all(&new());
        for (at, row) in first.rows.iter().enumerate() {
            let one = new().snapshot(at..at + 1).rows;
            assert_eq!((one[0].id, &one[0].text), (row.id, &row.text));
            for steps in on(row.id) {
                let mut session = new();
                for intent in steps {
                    all(&session);
                    // A refusal changes no row either.
                    let _ = session.dispatch(intent);
                    all(&session);
                }
            }
            let mut session = new();
            all(&session);
            let _ = session.cut(row.id);
            all(&session);
        }
    }
}
