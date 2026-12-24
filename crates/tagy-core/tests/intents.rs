//! M2's mutating Intents (§Edit pipeline, Testing Decisions): a good test
//! drives the Session only, never `syntax`/`tree` internals directly — those
//! are private to the crate anyway. Mirrors `tests/roundtrip.rs`'s shape.

use std::ops::Range;
use tagy_core::{InsertPosition, Intent, MoveDirection, Session, ViewRowKind};

fn fixture(name: &str) -> String {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(name);
    std::fs::read_to_string(path).expect("read fixture")
}

/// The smallest byte range of `old` that differs from `new`, found by
/// comparing from both ends — a hand-rolled "changed only this span" check
/// (§Testing Decisions), not property-based testing.
fn changed_span(old: &str, new: &str) -> Range<usize> {
    let common_prefix = old
        .bytes()
        .zip(new.bytes())
        .take_while(|(a, b)| a == b)
        .count();
    let max_suffix = old.len().min(new.len()) - common_prefix;
    let common_suffix = old
        .bytes()
        .rev()
        .zip(new.bytes().rev())
        .take(max_suffix)
        .take_while(|(a, b)| a == b)
        .count();
    common_prefix..(old.len() - common_suffix)
}

// --- EditText -----------------------------------------------------------

#[test]
fn edit_text_changes_only_the_targeted_span() {
    let text = fixture("basic.xml");
    let mut session = Session::load(&text, "basic.xml").unwrap();

    // "title" is mixed-content, so it collapses by default (§View rows and
    // collapse); toggle it open to reach its Text child's row.
    let title_row = session
        .snapshot(0..usize::MAX)
        .rows
        .iter()
        .find(|r| r.text == "title")
        .expect("title row")
        .id;
    session.dispatch(Intent::ToggleCollapse(title_row)).unwrap();
    let text_row = session
        .snapshot(0..usize::MAX)
        .rows
        .iter()
        .find(|r| r.text == "Example")
        .expect("title's Text child row")
        .id;

    session
        .dispatch(Intent::EditText(text_row, "Renamed".to_string()))
        .unwrap();
    let new_text = session.serialize();

    let expected_start = text.find("Example").unwrap();
    let expected_end = expected_start + "Example".len();
    assert_eq!(changed_span(&text, &new_text), expected_start..expected_end);
    assert!(new_text.contains("<title>Renamed</title>"));
}

#[test]
fn edit_text_refuses_cdata_containing_close_bracket_sequence() {
    let text = fixture("cdata.xml");
    let mut session = Session::load(&text, "cdata.xml").unwrap();

    let script_row = session
        .snapshot(0..usize::MAX)
        .rows
        .iter()
        .find(|r| r.text == "script")
        .expect("script row")
        .id;
    session
        .dispatch(Intent::ToggleCollapse(script_row))
        .unwrap();
    let cdata_row = session
        .snapshot(0..usize::MAX)
        .rows
        .iter()
        .find(|r| matches!(r.kind, ViewRowKind::Text { cdata: true }))
        .expect("CDATA text row")
        .id;

    let err = session
        .dispatch(Intent::EditText(cdata_row, "broken]]>".to_string()))
        .unwrap_err();
    assert!(!err.reason.to_string().is_empty());
    assert_eq!(
        session.serialize(),
        text,
        "a refused edit must not change the document"
    );
}

#[test]
fn edit_text_refuses_a_non_text_target() {
    let text = fixture("basic.xml");
    let mut session = Session::load(&text, "basic.xml").unwrap();

    let catalog_row = session
        .snapshot(0..usize::MAX)
        .rows
        .iter()
        .find(|r| r.text == "catalog")
        .expect("catalog row")
        .id;

    let err = session
        .dispatch(Intent::EditText(catalog_row, "x".to_string()))
        .unwrap_err();
    assert!(!err.reason.to_string().is_empty());
    assert_eq!(session.serialize(), text);
}

// --- RenameTag ------------------------------------------------------------

#[test]
fn rename_tag_changes_both_tag_occurrences_and_nothing_else() {
    let text = fixture("basic.xml");
    let mut session = Session::load(&text, "basic.xml").unwrap();

    let book_row = session
        .snapshot(0..usize::MAX)
        .rows
        .iter()
        .find(|r| r.text.starts_with("book "))
        .expect("book row")
        .id;
    session
        .dispatch(Intent::RenameTag(book_row, "item".to_string()))
        .unwrap();

    let expected = text
        .replacen("<book", "<item", 1)
        .replacen("</book>", "</item>", 1);
    assert_eq!(session.serialize(), expected);
}

#[test]
fn rename_tag_on_a_self_closing_element_touches_only_its_one_tag() {
    let text = fixture("declarations.xml");
    let mut session = Session::load(&text, "declarations.xml").unwrap();

    let leaf_row = session
        .snapshot(0..usize::MAX)
        .rows
        .iter()
        .find(|r| r.text == "leaf")
        .expect("leaf row")
        .id;
    session
        .dispatch(Intent::RenameTag(leaf_row, "branch".to_string()))
        .unwrap();

    let expected = text.replacen("<leaf/>", "<branch/>", 1);
    assert_eq!(session.serialize(), expected);
}

#[test]
fn rename_tag_refuses_an_invalid_name() {
    let text = fixture("basic.xml");
    let mut session = Session::load(&text, "basic.xml").unwrap();

    let book_row = session
        .snapshot(0..usize::MAX)
        .rows
        .iter()
        .find(|r| r.text.starts_with("book "))
        .expect("book row")
        .id;
    let err = session
        .dispatch(Intent::RenameTag(book_row, "not valid".to_string()))
        .unwrap_err();
    assert!(!err.reason.to_string().is_empty());
    assert_eq!(session.serialize(), text);
}

// --- SetAttribute / RemoveAttribute ---------------------------------------

const QUOTING_A_TAG: &str = "<a single='value' double=\"value\"/>";

fn load_quoting() -> (String, Session, tagy_core::NodeId) {
    let text = fixture("quoting.xml");
    let session = Session::load(&text, "quoting.xml").unwrap();
    let a_row = session
        .snapshot(0..usize::MAX)
        .rows
        .iter()
        .find(|r| r.text.starts_with("a "))
        .expect("<a/> row")
        .id;
    (text, session, a_row)
}

#[test]
fn set_attribute_adds_a_new_attribute_touching_only_the_open_tag() {
    let (text, mut session, a_row) = load_quoting();
    session
        .dispatch(Intent::SetAttribute(
            a_row,
            "extra".to_string(),
            "val".to_string(),
        ))
        .unwrap();
    let new_text = session.serialize();

    let tag_start = text.find(QUOTING_A_TAG).unwrap();
    let tag_end = tag_start + QUOTING_A_TAG.len();
    let span = changed_span(&text, &new_text);
    assert!(span.start >= tag_start && span.end <= tag_end);
    assert!(new_text.contains("<a single='value' double=\"value\" extra=\"val\"/>"));
}

#[test]
fn set_attribute_edits_an_existing_attributes_value() {
    let (text, mut session, a_row) = load_quoting();
    session
        .dispatch(Intent::SetAttribute(
            a_row,
            "double".to_string(),
            "newval".to_string(),
        ))
        .unwrap();
    let new_text = session.serialize();

    let tag_start = text.find(QUOTING_A_TAG).unwrap();
    let tag_end = tag_start + QUOTING_A_TAG.len();
    let span = changed_span(&text, &new_text);
    assert!(span.start >= tag_start && span.end <= tag_end);
    assert!(new_text.contains("<a single='value' double=\"newval\"/>"));
}

#[test]
fn remove_attribute_removes_it_touching_only_the_open_tag() {
    let (text, mut session, a_row) = load_quoting();
    session
        .dispatch(Intent::RemoveAttribute(a_row, "single".to_string()))
        .unwrap();
    let new_text = session.serialize();

    let tag_start = text.find(QUOTING_A_TAG).unwrap();
    let tag_end = tag_start + QUOTING_A_TAG.len();
    let span = changed_span(&text, &new_text);
    assert!(span.start >= tag_start && span.end <= tag_end);
    assert!(new_text.contains("<a double=\"value\"/>"));
}

#[test]
fn set_attribute_refuses_an_invalid_attribute_name() {
    let (text, mut session, a_row) = load_quoting();
    let err = session
        .dispatch(Intent::SetAttribute(
            a_row,
            "bad name".to_string(),
            "x".to_string(),
        ))
        .unwrap_err();
    assert!(!err.reason.to_string().is_empty());
    assert_eq!(session.serialize(), text);
}

// --- EditComment ------------------------------------------------------------

#[test]
fn edit_comment_changes_only_the_targeted_span() {
    let text = fixture("basic.xml");
    let mut session = Session::load(&text, "basic.xml").unwrap();

    let comment_row = session
        .snapshot(0..usize::MAX)
        .rows
        .iter()
        .find(|r| matches!(r.kind, ViewRowKind::Comment))
        .expect("comment row")
        .id;
    session
        .dispatch(Intent::EditComment(comment_row, " updated ".to_string()))
        .unwrap();
    let new_text = session.serialize();

    let comment_start = text.find("<!--").unwrap();
    let comment_end = text.find("-->").unwrap() + "-->".len();
    let span = changed_span(&text, &new_text);
    assert!(span.start >= comment_start && span.end <= comment_end);
    assert!(new_text.contains("<!-- updated -->"));
}

#[test]
fn edit_comment_refuses_text_containing_a_double_hyphen() {
    let text = fixture("basic.xml");
    let mut session = Session::load(&text, "basic.xml").unwrap();

    let comment_row = session
        .snapshot(0..usize::MAX)
        .rows
        .iter()
        .find(|r| matches!(r.kind, ViewRowKind::Comment))
        .expect("comment row")
        .id;
    let err = session
        .dispatch(Intent::EditComment(comment_row, "bad--text".to_string()))
        .unwrap_err();
    assert!(!err.reason.to_string().is_empty());
    assert_eq!(session.serialize(), text);
}

#[test]
fn edit_comment_refuses_a_non_comment_target() {
    let text = fixture("basic.xml");
    let mut session = Session::load(&text, "basic.xml").unwrap();

    let catalog_row = session
        .snapshot(0..usize::MAX)
        .rows
        .iter()
        .find(|r| r.text == "catalog")
        .expect("catalog row")
        .id;
    let err = session
        .dispatch(Intent::EditComment(catalog_row, "x".to_string()))
        .unwrap_err();
    assert!(!err.reason.to_string().is_empty());
    assert_eq!(session.serialize(), text);
}

// --- EditDeclaration ---------------------------------------------------------

#[test]
fn edit_declaration_changes_an_xml_declarations_body() {
    let text = fixture("declarations.xml");
    let mut session = Session::load(&text, "declarations.xml").unwrap();

    let decl_row = session
        .snapshot(0..usize::MAX)
        .rows
        .iter()
        .find(|r| r.text == "<?xml version=\"1.0\"?>")
        .expect("xml declaration row")
        .id;
    session
        .dispatch(Intent::EditDeclaration(
            decl_row,
            "xml version=\"1.1\"".to_string(),
        ))
        .unwrap();

    assert!(session.serialize().starts_with("<?xml version=\"1.1\"?>"));
}

#[test]
fn edit_declaration_changes_a_processing_instructions_body() {
    let text = fixture("declarations.xml");
    let mut session = Session::load(&text, "declarations.xml").unwrap();

    let pi_row = session
        .snapshot(0..usize::MAX)
        .rows
        .iter()
        .find(|r| r.text == "<?custom-pi some data ?>")
        .expect("custom-pi row")
        .id;
    session
        .dispatch(Intent::EditDeclaration(
            pi_row,
            "custom-pi new data".to_string(),
        ))
        .unwrap();

    assert!(session.serialize().contains("<?custom-pi new data?>"));
}

#[test]
fn edit_declaration_changes_a_doctypes_body() {
    let text = fixture("declarations.xml");
    let mut session = Session::load(&text, "declarations.xml").unwrap();

    let doctype_row = session
        .snapshot(0..usize::MAX)
        .rows
        .iter()
        .find(|r| r.text.starts_with("<!DOCTYPE"))
        .expect("doctype row")
        .id;
    session
        .dispatch(Intent::EditDeclaration(doctype_row, " other".to_string()))
        .unwrap();

    assert!(session.serialize().contains("<!DOCTYPE other>"));
}

#[test]
fn edit_declaration_refuses_a_body_that_fails_to_reparse() {
    let text = fixture("declarations.xml");
    let mut session = Session::load(&text, "declarations.xml").unwrap();

    let decl_row = session
        .snapshot(0..usize::MAX)
        .rows
        .iter()
        .find(|r| r.text == "<?xml version=\"1.0\"?>")
        .expect("xml declaration row")
        .id;
    let err = session
        .dispatch(Intent::EditDeclaration(
            decl_row,
            "xml bad=unquoted".to_string(),
        ))
        .unwrap_err();
    assert!(!err.reason.to_string().is_empty());
    assert_eq!(session.serialize(), text);
}

#[test]
fn edit_declaration_refuses_a_non_declaration_target() {
    let text = fixture("declarations.xml");
    let mut session = Session::load(&text, "declarations.xml").unwrap();

    let leaf_row = session
        .snapshot(0..usize::MAX)
        .rows
        .iter()
        .find(|r| r.text == "leaf")
        .expect("leaf row")
        .id;
    let err = session
        .dispatch(Intent::EditDeclaration(leaf_row, "x".to_string()))
        .unwrap_err();
    assert!(!err.reason.to_string().is_empty());
    assert_eq!(session.serialize(), text);
}

// --- RenameAttribute ----------------------------------------------------------

#[test]
fn rename_attribute_renames_keeping_the_value() {
    let (text, mut session, a_row) = load_quoting();
    session
        .dispatch(Intent::RenameAttribute(
            a_row,
            "single".to_string(),
            "solo".to_string(),
        ))
        .unwrap();
    let new_text = session.serialize();

    let tag_start = text.find(QUOTING_A_TAG).unwrap();
    let tag_end = tag_start + QUOTING_A_TAG.len();
    let span = changed_span(&text, &new_text);
    assert!(span.start >= tag_start && span.end <= tag_end);
    assert!(new_text.contains("<a solo='value' double=\"value\"/>"));
}

#[test]
fn rename_attribute_refuses_a_missing_old_name() {
    let (text, mut session, a_row) = load_quoting();
    let err = session
        .dispatch(Intent::RenameAttribute(
            a_row,
            "missing".to_string(),
            "solo".to_string(),
        ))
        .unwrap_err();
    assert!(!err.reason.to_string().is_empty());
    assert_eq!(session.serialize(), text);
}

#[test]
fn rename_attribute_refuses_a_name_already_present() {
    let (text, mut session, a_row) = load_quoting();
    let err = session
        .dispatch(Intent::RenameAttribute(
            a_row,
            "single".to_string(),
            "double".to_string(),
        ))
        .unwrap_err();
    assert!(!err.reason.to_string().is_empty());
    assert_eq!(session.serialize(), text);
}

// --- InsertNode / DeleteNode (M4) -----------------------------------------

fn row_id(session: &Session, text: &str) -> tagy_core::NodeId {
    session
        .snapshot(0..usize::MAX)
        .rows
        .iter()
        .find(|r| r.text == text)
        .unwrap_or_else(|| panic!("no row with text {text:?}"))
        .id
}

fn all_ids(session: &Session) -> Vec<tagy_core::NodeId> {
    session
        .snapshot(0..usize::MAX)
        .rows
        .iter()
        .map(|r| r.id)
        .collect()
}

#[test]
fn insert_node_before_adds_a_sibling_keeping_every_other_id() {
    let text = fixture("basic.xml");
    let mut session = Session::load(&text, "basic.xml").unwrap();

    let catalog_id = row_id(&session, "catalog");
    let book_id = row_id(&session, "book id=\"b1\" lang=\"en\"");
    let title_id = row_id(&session, "title");
    let before_ids = all_ids(&session);

    session
        .dispatch(Intent::InsertNode(
            book_id,
            InsertPosition::Before,
            "<book id=\"b2\"/>".to_string(),
        ))
        .unwrap();
    let new_text = session.serialize();

    assert!(new_text.contains("<book id=\"b2\"/>\n  <book id=\"b1\" lang=\"en\">"));
    assert_eq!(row_id(&session, "catalog"), catalog_id);
    assert_eq!(row_id(&session, "book id=\"b1\" lang=\"en\""), book_id);
    assert_eq!(row_id(&session, "title"), title_id);
    let new_id = row_id(&session, "book id=\"b2\"");
    assert!(
        !before_ids.contains(&new_id),
        "the inserted Node must get an id never seen before"
    );
}

#[test]
fn insert_node_after_adds_a_sibling() {
    let text = fixture("basic.xml");
    let mut session = Session::load(&text, "basic.xml").unwrap();
    let book_id = row_id(&session, "book id=\"b1\" lang=\"en\"");

    session
        .dispatch(Intent::InsertNode(
            book_id,
            InsertPosition::After,
            "<book id=\"b2\"/>".to_string(),
        ))
        .unwrap();
    let new_text = session.serialize();

    assert!(new_text.contains("</book>\n  <book id=\"b2\"/>"));
    assert_eq!(row_id(&session, "book id=\"b1\" lang=\"en\""), book_id);
}

#[test]
fn insert_node_inside_appends_as_the_last_child() {
    let text = fixture("basic.xml");
    let mut session = Session::load(&text, "basic.xml").unwrap();
    let book_id = row_id(&session, "book id=\"b1\" lang=\"en\"");
    let price_id = row_id(&session, "price currency=\"USD\"");

    session
        .dispatch(Intent::InsertNode(
            book_id,
            InsertPosition::Inside,
            "<edition>2</edition>".to_string(),
        ))
        .unwrap();
    let new_text = session.serialize();

    assert!(new_text.contains("<edition>2</edition>\n  </book>"));
    assert_eq!(row_id(&session, "price currency=\"USD\""), price_id);
}

#[test]
fn insert_node_refuses_inside_a_self_closing_element() {
    let (text, mut session, a_row) = load_quoting();
    let err = session
        .dispatch(Intent::InsertNode(
            a_row,
            InsertPosition::Inside,
            "<c/>".to_string(),
        ))
        .unwrap_err();
    assert!(!err.reason.to_string().is_empty());
    assert_eq!(session.serialize(), text);
}

#[test]
fn insert_node_refuses_markup_that_fails_to_reparse() {
    let text = fixture("basic.xml");
    let mut session = Session::load(&text, "basic.xml").unwrap();
    let book_id = row_id(&session, "book id=\"b1\" lang=\"en\"");

    let err = session
        .dispatch(Intent::InsertNode(
            book_id,
            InsertPosition::Before,
            "<unclosed".to_string(),
        ))
        .unwrap_err();
    assert!(!err.reason.to_string().is_empty());
    assert_eq!(session.serialize(), text);
}

#[test]
fn insert_node_refuses_text_that_merges_with_an_adjacent_text_node() {
    let text = fixture("basic.xml");
    let mut session = Session::load(&text, "basic.xml").unwrap();

    let title_row = row_id(&session, "title");
    session.dispatch(Intent::ToggleCollapse(title_row)).unwrap();
    let text_row = row_id(&session, "Example");

    let err = session
        .dispatch(Intent::InsertNode(
            text_row,
            InsertPosition::After,
            "!!".to_string(),
        ))
        .unwrap_err();
    assert!(!err.reason.to_string().is_empty());
    assert_eq!(session.serialize(), text);
}

#[test]
fn delete_node_removes_exactly_its_lines_keeping_other_ids() {
    let text = fixture("basic.xml");
    let mut session = Session::load(&text, "basic.xml").unwrap();
    let book_id = row_id(&session, "book id=\"b1\" lang=\"en\"");

    session.dispatch(Intent::DeleteNode(book_id)).unwrap();
    let new_text = session.serialize();

    let book_start = text.find("<book").unwrap();
    let book_end = text.find("</book>").unwrap() + "</book>".len();
    let line_start = text[..book_start].rfind('\n').unwrap();
    let expected = format!("{}{}", &text[..line_start], &text[book_end..]);
    assert_eq!(new_text, expected, "deleting book must remove its lines");
}

#[test]
fn delete_node_keeps_untouched_siblings_ids() {
    let text = fixture("basic.xml");
    let mut session = Session::load(&text, "basic.xml").unwrap();
    let catalog_id = row_id(&session, "catalog");
    let book_id = row_id(&session, "book id=\"b1\" lang=\"en\"");
    session
        .dispatch(Intent::InsertNode(
            book_id,
            InsertPosition::After,
            "<extra/>".to_string(),
        ))
        .unwrap();
    let extra_id = row_id(&session, "extra");
    let book_id = row_id(&session, "book id=\"b1\" lang=\"en\"");

    session.dispatch(Intent::DeleteNode(book_id)).unwrap();

    assert_eq!(row_id(&session, "catalog"), catalog_id);
    assert_eq!(row_id(&session, "extra"), extra_id);
}

#[test]
fn delete_node_merges_boundary_whitespace_from_a_middle_sibling() {
    let text = "<root>\n  <a/>\n  <b/>\n  <c/>\n</root>".to_string();
    let mut session = Session::load(&text, "x.xml").unwrap();
    let root_id = row_id(&session, "root");
    let a_id = row_id(&session, "a");
    let b_id = row_id(&session, "b");
    let c_id = row_id(&session, "c");

    session.dispatch(Intent::DeleteNode(b_id)).unwrap();
    let new_text = session.serialize();

    assert_eq!(new_text, "<root>\n  <a/>\n  <c/>\n</root>");
    assert_eq!(row_id(&session, "root"), root_id);
    assert_eq!(row_id(&session, "a"), a_id);
    assert_eq!(row_id(&session, "c"), c_id);
}

#[test]
fn delete_node_refuses_the_documents_only_root_element() {
    let text = fixture("basic.xml");
    let mut session = Session::load(&text, "basic.xml").unwrap();
    let catalog_id = row_id(&session, "catalog");

    let err = session
        .dispatch(Intent::DeleteNode(catalog_id))
        .unwrap_err();
    assert!(!err.reason.to_string().is_empty());
    assert_eq!(session.serialize(), text);
}

#[test]
fn delete_node_refuses_an_id_that_no_longer_exists() {
    let text = fixture("basic.xml");
    let mut session = Session::load(&text, "basic.xml").unwrap();
    let book_id = row_id(&session, "book id=\"b1\" lang=\"en\"");

    session.dispatch(Intent::DeleteNode(book_id)).unwrap();
    let err = session.dispatch(Intent::DeleteNode(book_id)).unwrap_err();
    assert!(!err.reason.to_string().is_empty());
}

// --- Wrap / Unwrap (M5) ---------------------------------------------------

#[test]
fn wrap_puts_a_new_element_around_the_target_keeping_its_id() {
    let text = fixture("basic.xml");
    let mut session = Session::load(&text, "basic.xml").unwrap();
    let price_id = row_id(&session, "price currency=\"USD\"");
    let before_ids = all_ids(&session);

    session
        .dispatch(Intent::Wrap(price_id, "meta".to_string()))
        .unwrap();
    let new_text = session.serialize();

    assert!(new_text.contains("<meta><price currency=\"USD\">9.99</price></meta>"));
    assert_eq!(row_id(&session, "price currency=\"USD\""), price_id);
    let wrapper_id = row_id(&session, "meta");
    assert!(
        !before_ids.contains(&wrapper_id),
        "the wrapper Element must get an id never seen before"
    );
}

#[test]
fn wrap_a_text_node_keeps_its_id() {
    let text = fixture("basic.xml");
    let mut session = Session::load(&text, "basic.xml").unwrap();
    let title_id = row_id(&session, "title");
    session.dispatch(Intent::ToggleCollapse(title_id)).unwrap();
    let text_id = row_id(&session, "Example");

    session
        .dispatch(Intent::Wrap(text_id, "em".to_string()))
        .unwrap();
    let new_text = session.serialize();

    assert!(new_text.contains("<title><em>Example</em></title>"));
    // The new "em" wrapper defaults to collapsed (a non-whitespace Text
    // child), same as "title" did — expand it to see "Example" again.
    let em_id = row_id(&session, "em");
    session.dispatch(Intent::ToggleCollapse(em_id)).unwrap();
    assert_eq!(row_id(&session, "Example"), text_id);
}

#[test]
fn wrap_refuses_an_id_that_no_longer_exists() {
    let text = fixture("basic.xml");
    let mut session = Session::load(&text, "basic.xml").unwrap();
    let price_id = row_id(&session, "price currency=\"USD\"");
    session.dispatch(Intent::DeleteNode(price_id)).unwrap();

    let err = session
        .dispatch(Intent::Wrap(price_id, "meta".to_string()))
        .unwrap_err();
    assert!(!err.reason.to_string().is_empty());
}

#[test]
fn wrap_refuses_a_tag_that_fails_to_reparse() {
    let text = fixture("basic.xml");
    let mut session = Session::load(&text, "basic.xml").unwrap();
    let price_id = row_id(&session, "price currency=\"USD\"");

    let err = session
        .dispatch(Intent::Wrap(price_id, "not valid".to_string()))
        .unwrap_err();
    assert!(!err.reason.to_string().is_empty());
    assert_eq!(session.serialize(), text);
}

#[test]
fn unwrap_removes_exactly_the_open_and_close_tags_keeping_children_in_place() {
    let text = fixture("basic.xml");
    let mut session = Session::load(&text, "basic.xml").unwrap();
    let book_id = row_id(&session, "book id=\"b1\" lang=\"en\"");

    session.dispatch(Intent::Unwrap(book_id)).unwrap();
    let new_text = session.serialize();

    let open_start = text.find("<book").unwrap();
    let open_end = text[open_start..].find('>').unwrap() + open_start + 1;
    let close_start = text.find("</book>").unwrap();
    let close_end = close_start + "</book>".len();
    let expected = format!(
        "{}{}{}",
        &text[..open_start],
        &text[open_end..close_start],
        &text[close_end..]
    );
    assert_eq!(
        new_text, expected,
        "unwrap must remove exactly the open/close tags"
    );
}

#[test]
fn unwrap_keeps_each_childs_id_and_never_reuses_the_unwrapped_elements_id() {
    let text = fixture("basic.xml");
    let mut session = Session::load(&text, "basic.xml").unwrap();
    let book_id = row_id(&session, "book id=\"b1\" lang=\"en\"");
    let title_id = row_id(&session, "title");
    let price_id = row_id(&session, "price currency=\"USD\"");

    session.dispatch(Intent::Unwrap(book_id)).unwrap();

    assert_eq!(row_id(&session, "title"), title_id);
    assert_eq!(row_id(&session, "price currency=\"USD\""), price_id);
    assert!(!all_ids(&session).contains(&book_id));
}

#[test]
fn unwrap_refuses_a_leaf_node() {
    let text = fixture("basic.xml");
    let mut session = Session::load(&text, "basic.xml").unwrap();
    let title_id = row_id(&session, "title");
    session.dispatch(Intent::ToggleCollapse(title_id)).unwrap();
    let text_id = row_id(&session, "Example");

    let err = session.dispatch(Intent::Unwrap(text_id)).unwrap_err();
    assert!(!err.reason.to_string().is_empty());
    assert_eq!(session.serialize(), text);
}

#[test]
fn unwrap_refuses_the_top_level_root_element() {
    let text = fixture("basic.xml");
    let mut session = Session::load(&text, "basic.xml").unwrap();
    let catalog_id = row_id(&session, "catalog");

    let err = session.dispatch(Intent::Unwrap(catalog_id)).unwrap_err();
    assert!(!err.reason.to_string().is_empty());
    assert_eq!(session.serialize(), text);
}

#[test]
fn unwrap_refuses_an_id_that_no_longer_exists() {
    let text = fixture("basic.xml");
    let mut session = Session::load(&text, "basic.xml").unwrap();
    let price_id = row_id(&session, "price currency=\"USD\"");
    session.dispatch(Intent::DeleteNode(price_id)).unwrap();

    let err = session.dispatch(Intent::Unwrap(price_id)).unwrap_err();
    assert!(!err.reason.to_string().is_empty());
}

// --- Remark / Unremark (M6) ------------------------------------------------

#[test]
fn remark_an_element_with_one_child_gets_a_new_comment_id() {
    // Element with exactly one child: the shape Task 1's `unwrap_shape` fix
    // guards against being misread as an Unwrap.
    let text = fixture("basic.xml");
    let mut session = Session::load(&text, "basic.xml").unwrap();
    let price_id = row_id(&session, "price currency=\"USD\"");
    let before_ids = all_ids(&session);

    session.dispatch(Intent::Remark(vec![price_id])).unwrap();
    let new_text = session.serialize();

    assert!(new_text.contains("<!--<price currency=\"USD\">9.99</price>-->"));
    let comment_id = session
        .snapshot(0..usize::MAX)
        .rows
        .iter()
        .find(|r| matches!(r.kind, ViewRowKind::Comment) && !before_ids.contains(&r.id))
        .expect("new comment row")
        .id;
    assert!(
        !before_ids.contains(&comment_id),
        "the new Comment must get an id never seen before"
    );
    assert!(
        !all_ids(&session).contains(&price_id),
        "the remarked Node's id is not reused"
    );
}

#[test]
fn remark_a_text_node() {
    let text = fixture("basic.xml");
    let mut session = Session::load(&text, "basic.xml").unwrap();
    let title_id = row_id(&session, "title");
    session.dispatch(Intent::ToggleCollapse(title_id)).unwrap();
    let text_id = row_id(&session, "Example");

    session.dispatch(Intent::Remark(vec![text_id])).unwrap();
    let new_text = session.serialize();

    assert!(new_text.contains("<title><!--Example--></title>"));
    assert!(!all_ids(&session).contains(&text_id));
}

#[test]
fn remark_adjacent_siblings_into_one_comment() {
    let text = fixture("basic.xml");
    let mut session = Session::load(&text, "basic.xml").unwrap();
    let title_id = row_id(&session, "title");
    let price_id = row_id(&session, "price currency=\"USD\"");
    let rows = session.snapshot(0..usize::MAX).rows;
    let title_pos = rows.iter().position(|r| r.id == title_id).unwrap();
    let price_pos = rows.iter().position(|r| r.id == price_id).unwrap();
    // The hidden-whitespace Text Node sitting between "title" and "price"
    // (W7) has no row, so it is never in `targets` — tolerated as a gap
    // since it travels along with the range regardless (M16).
    let targets: Vec<_> = rows[title_pos..=price_pos].iter().map(|r| r.id).collect();
    let before_ids = all_ids(&session);

    let title_start = text.find("<title>").unwrap();
    let price_end = text.find("</price>").unwrap() + "</price>".len();
    let expected_inner = &text[title_start..price_end];

    session.dispatch(Intent::Remark(targets.clone())).unwrap();
    let new_text = session.serialize();

    assert!(new_text.contains(&format!("<!--{expected_inner}-->")));
    let after_ids = all_ids(&session);
    for id in &targets {
        assert!(
            !after_ids.contains(id),
            "every remarked Node's id is not reused"
        );
    }
    assert!(
        before_ids.len() == after_ids.len() + targets.len() - 1,
        "three Nodes replaced by one new Comment"
    );
}

#[test]
fn remark_refuses_an_empty_target_list() {
    let text = fixture("basic.xml");
    let mut session = Session::load(&text, "basic.xml").unwrap();

    let err = session.dispatch(Intent::Remark(vec![])).unwrap_err();
    assert!(!err.reason.to_string().is_empty());
    assert_eq!(session.serialize(), text);
}

#[test]
fn remark_refuses_targets_with_a_gap_between_them() {
    // No whitespace anywhere, so the gap between a and c is b itself —
    // a real sibling, unlike a hidden-whitespace one (M16), still refused.
    let text = "<root><a/><b/><c/></root>".to_string();
    let mut session = Session::load(&text, "x.xml").unwrap();
    let a_id = row_id(&session, "a");
    let c_id = row_id(&session, "c");

    let err = session
        .dispatch(Intent::Remark(vec![a_id, c_id]))
        .unwrap_err();
    assert!(!err.reason.to_string().is_empty());
    assert_eq!(session.serialize(), text);
}

#[test]
fn remark_refuses_targets_from_different_parents() {
    let text = fixture("basic.xml");
    let mut session = Session::load(&text, "basic.xml").unwrap();
    let book_id = row_id(&session, "book id=\"b1\" lang=\"en\"");
    let title_id = row_id(&session, "title");

    let err = session
        .dispatch(Intent::Remark(vec![book_id, title_id]))
        .unwrap_err();
    assert!(!err.reason.to_string().is_empty());
    assert_eq!(session.serialize(), text);
}

#[test]
fn remark_refuses_the_documents_only_root_element() {
    let text = fixture("basic.xml");
    let mut session = Session::load(&text, "basic.xml").unwrap();
    let catalog_id = row_id(&session, "catalog");

    let err = session
        .dispatch(Intent::Remark(vec![catalog_id]))
        .unwrap_err();
    assert!(!err.reason.to_string().is_empty());
    assert_eq!(session.serialize(), text);
}

#[test]
fn remark_refuses_an_id_that_no_longer_exists() {
    let text = fixture("basic.xml");
    let mut session = Session::load(&text, "basic.xml").unwrap();
    let price_id = row_id(&session, "price currency=\"USD\"");
    session.dispatch(Intent::DeleteNode(price_id)).unwrap();

    let err = session
        .dispatch(Intent::Remark(vec![price_id]))
        .unwrap_err();
    assert!(!err.reason.to_string().is_empty());
}

#[test]
fn unremark_restores_the_original_node_with_a_fresh_id() {
    let text = fixture("basic.xml");
    let mut session = Session::load(&text, "basic.xml").unwrap();
    let price_id = row_id(&session, "price currency=\"USD\"");
    let before_ids = all_ids(&session);

    session.dispatch(Intent::Remark(vec![price_id])).unwrap();
    let comment_id = session
        .snapshot(0..usize::MAX)
        .rows
        .iter()
        .find(|r| matches!(r.kind, ViewRowKind::Comment) && !before_ids.contains(&r.id))
        .expect("new comment row")
        .id;

    session.dispatch(Intent::Unremark(comment_id)).unwrap();
    let new_text = session.serialize();

    assert_eq!(new_text, text, "round trip restores the original text");
    let restored_id = row_id(&session, "price currency=\"USD\"");
    assert!(
        !before_ids.contains(&restored_id) && restored_id != comment_id,
        "un-Remark gives the restored Node a new id, not the original or the Comment's"
    );
}

#[test]
fn unremark_restores_every_node_from_a_multi_sibling_remark() {
    let text = fixture("basic.xml");
    let mut session = Session::load(&text, "basic.xml").unwrap();
    let title_id = row_id(&session, "title");
    let price_id = row_id(&session, "price currency=\"USD\"");
    let rows = session.snapshot(0..usize::MAX).rows;
    let title_pos = rows.iter().position(|r| r.id == title_id).unwrap();
    let price_pos = rows.iter().position(|r| r.id == price_id).unwrap();
    let targets: Vec<_> = rows[title_pos..=price_pos].iter().map(|r| r.id).collect();
    let before_ids = all_ids(&session);

    session.dispatch(Intent::Remark(targets)).unwrap();
    let comment_id = session
        .snapshot(0..usize::MAX)
        .rows
        .iter()
        .find(|r| matches!(r.kind, ViewRowKind::Comment) && !before_ids.contains(&r.id))
        .expect("new comment row")
        .id;

    session.dispatch(Intent::Unremark(comment_id)).unwrap();
    let new_text = session.serialize();

    assert_eq!(new_text, text, "round trip restores the original text");
    let restored_title_id = row_id(&session, "title");
    let restored_price_id = row_id(&session, "price currency=\"USD\"");
    assert!(!before_ids.contains(&restored_title_id));
    assert!(!before_ids.contains(&restored_price_id));
}

#[test]
fn unremark_refuses_a_non_comment_target() {
    let text = fixture("basic.xml");
    let mut session = Session::load(&text, "basic.xml").unwrap();
    let catalog_id = row_id(&session, "catalog");

    let err = session.dispatch(Intent::Unremark(catalog_id)).unwrap_err();
    assert!(!err.reason.to_string().is_empty());
    assert_eq!(session.serialize(), text);
}

#[test]
fn unremark_refuses_a_comment_whose_body_does_not_parse() {
    let text = fixture("basic.xml");
    let mut session = Session::load(&text, "basic.xml").unwrap();
    let comment_id = session
        .snapshot(0..usize::MAX)
        .rows
        .iter()
        .find(|r| matches!(r.kind, ViewRowKind::Comment))
        .expect("comment row")
        .id;

    let err = session.dispatch(Intent::Unremark(comment_id)).unwrap_err();
    assert!(!err.reason.to_string().is_empty());
    assert_eq!(session.serialize(), text);
}

#[test]
fn unremark_refuses_an_id_that_no_longer_exists() {
    let text = fixture("basic.xml");
    let mut session = Session::load(&text, "basic.xml").unwrap();
    let price_id = row_id(&session, "price currency=\"USD\"");
    session.dispatch(Intent::DeleteNode(price_id)).unwrap();

    let err = session.dispatch(Intent::Unremark(price_id)).unwrap_err();
    assert!(!err.reason.to_string().is_empty());
}

// --- Move (M7) --------------------------------------------------------------

#[test]
fn move_down_swaps_with_the_next_visible_sibling_skipping_whitespace() {
    let text = fixture("basic.xml");
    let mut session = Session::load(&text, "basic.xml").unwrap();
    let title_id = row_id(&session, "title");
    let price_id = row_id(&session, "price currency=\"USD\"");

    session
        .dispatch(Intent::Move(title_id, MoveDirection::Down))
        .unwrap();
    let new_text = session.serialize();

    let old_middle = "<title>Example</title>\n    <price currency=\"USD\">9.99</price>";
    let new_middle = "<price currency=\"USD\">9.99</price>\n    <title>Example</title>";
    assert_eq!(new_text, text.replacen(old_middle, new_middle, 1));
    assert_eq!(row_id(&session, "title"), title_id);
    assert_eq!(row_id(&session, "price currency=\"USD\""), price_id);
}

#[test]
fn move_up_swaps_with_the_previous_visible_sibling_skipping_whitespace() {
    let text = fixture("basic.xml");
    let mut session = Session::load(&text, "basic.xml").unwrap();
    let title_id = row_id(&session, "title");
    let price_id = row_id(&session, "price currency=\"USD\"");

    session
        .dispatch(Intent::Move(price_id, MoveDirection::Up))
        .unwrap();
    let new_text = session.serialize();

    let old_middle = "<title>Example</title>\n    <price currency=\"USD\">9.99</price>";
    let new_middle = "<price currency=\"USD\">9.99</price>\n    <title>Example</title>";
    assert_eq!(new_text, text.replacen(old_middle, new_middle, 1));
    assert_eq!(row_id(&session, "title"), title_id);
    assert_eq!(row_id(&session, "price currency=\"USD\""), price_id);
}

#[test]
fn move_swaps_directly_adjacent_nodes_with_nothing_between_them() {
    let text = "<root><a/><b/></root>".to_string();
    let mut session = Session::load(&text, "x.xml").unwrap();
    let root_id = row_id(&session, "root");
    let a_id = row_id(&session, "a");
    let b_id = row_id(&session, "b");

    session
        .dispatch(Intent::Move(a_id, MoveDirection::Down))
        .unwrap();
    let new_text = session.serialize();

    assert_eq!(new_text, "<root><b/><a/></root>");
    assert_eq!(row_id(&session, "root"), root_id);
    assert_eq!(row_id(&session, "a"), a_id);
    assert_eq!(row_id(&session, "b"), b_id);
}

#[test]
fn move_refuses_up_when_already_the_first_visible_sibling() {
    let text = fixture("basic.xml");
    let mut session = Session::load(&text, "basic.xml").unwrap();
    let title_id = row_id(&session, "title");

    let err = session
        .dispatch(Intent::Move(title_id, MoveDirection::Up))
        .unwrap_err();
    assert!(!err.reason.to_string().is_empty());
    assert_eq!(session.serialize(), text);
}

#[test]
fn move_refuses_down_when_already_the_last_visible_sibling() {
    let text = fixture("basic.xml");
    let mut session = Session::load(&text, "basic.xml").unwrap();
    let price_id = row_id(&session, "price currency=\"USD\"");

    let err = session
        .dispatch(Intent::Move(price_id, MoveDirection::Down))
        .unwrap_err();
    assert!(!err.reason.to_string().is_empty());
    assert_eq!(session.serialize(), text);
}

#[test]
fn move_refuses_an_id_that_no_longer_exists() {
    let text = fixture("basic.xml");
    let mut session = Session::load(&text, "basic.xml").unwrap();
    let price_id = row_id(&session, "price currency=\"USD\"");
    session.dispatch(Intent::DeleteNode(price_id)).unwrap();

    let err = session
        .dispatch(Intent::Move(price_id, MoveDirection::Up))
        .unwrap_err();
    assert!(!err.reason.to_string().is_empty());
}

// --- Copy / Cut (M8) -------------------------------------------------------

#[test]
fn copy_returns_exactly_the_targets_own_source_text() {
    let text = fixture("basic.xml");
    let session = Session::load(&text, "basic.xml").unwrap();
    let book_id = row_id(&session, "book id=\"b1\" lang=\"en\"");

    let copied = session.copy(book_id).unwrap();

    let book_start = text.find("<book").unwrap();
    let book_end = text.find("</book>").unwrap() + "</book>".len();
    assert_eq!(copied, text[book_start..book_end]);
    assert_eq!(session.serialize(), text, "copy must never mutate");
}

#[test]
fn copy_refuses_an_id_that_no_longer_exists() {
    let text = fixture("basic.xml");
    let mut session = Session::load(&text, "basic.xml").unwrap();
    let book_id = row_id(&session, "book id=\"b1\" lang=\"en\"");
    session.dispatch(Intent::DeleteNode(book_id)).unwrap();

    let err = session.copy(book_id).unwrap_err();
    assert!(!err.reason.to_string().is_empty());
}

#[test]
fn cut_returns_the_copied_text_and_removes_exactly_that_node() {
    let text = fixture("basic.xml");
    let mut session = Session::load(&text, "basic.xml").unwrap();
    let catalog_id = row_id(&session, "catalog");
    let book_id = row_id(&session, "book id=\"b1\" lang=\"en\"");

    let book_start = text.find("<book").unwrap();
    let book_end = text.find("</book>").unwrap() + "</book>".len();
    let expected_cut = text[book_start..book_end].to_string();
    let line_start = text[..book_start].rfind('\n').unwrap();
    let expected_text = format!("{}{}", &text[..line_start], &text[book_end..]);

    let cut = session.cut(book_id).unwrap();

    assert_eq!(cut, expected_cut);
    assert_eq!(session.serialize(), expected_text);
    assert_eq!(row_id(&session, "catalog"), catalog_id);
}

#[test]
fn cut_refuses_the_documents_only_root_element_leaving_it_unchanged() {
    let text = fixture("basic.xml");
    let mut session = Session::load(&text, "basic.xml").unwrap();
    let catalog_id = row_id(&session, "catalog");

    let err = session.cut(catalog_id).unwrap_err();
    assert!(!err.reason.to_string().is_empty());
    assert_eq!(session.serialize(), text);
}

#[test]
fn cut_refuses_an_id_that_no_longer_exists() {
    let text = fixture("basic.xml");
    let mut session = Session::load(&text, "basic.xml").unwrap();
    let book_id = row_id(&session, "book id=\"b1\" lang=\"en\"");
    session.dispatch(Intent::DeleteNode(book_id)).unwrap();

    let err = session.cut(book_id).unwrap_err();
    assert!(!err.reason.to_string().is_empty());
}

// --- Extent: Trailing blank lines (M9) -----------------------------------

#[test]
fn delete_node_removes_its_trailing_blank_line_run() {
    let text = "<root>\n  <a/>\n  <b/>\n\n\n  <c/>\n</root>".to_string();
    let mut session = Session::load(&text, "x.xml").unwrap();
    let root_id = row_id(&session, "root");
    let a_id = row_id(&session, "a");
    let c_id = row_id(&session, "c");
    let b_id = row_id(&session, "b");

    session.dispatch(Intent::DeleteNode(b_id)).unwrap();
    let new_text = session.serialize();

    // Both of b's own blank lines go with it; what remains is exactly the
    // same double-separator merge M4 already accepts for an ordinary delete
    // (`delete_node_merges_boundary_whitespace_from_a_middle_sibling`), not
    // the untouched three-blank-line run a Node-only delete would have left.
    assert_eq!(new_text, "<root>\n  <a/>\n  <c/>\n</root>");
    assert_eq!(row_id(&session, "root"), root_id);
    assert_eq!(row_id(&session, "a"), a_id);
    assert_eq!(row_id(&session, "c"), c_id);
}

#[test]
fn delete_node_as_the_last_child_is_unaffected() {
    let text = "<root><a/><b/></root>".to_string();
    let mut session = Session::load(&text, "x.xml").unwrap();
    let b_id = row_id(&session, "b");

    session.dispatch(Intent::DeleteNode(b_id)).unwrap();

    assert_eq!(session.serialize(), "<root><a/></root>");
}

#[test]
fn delete_node_followed_by_a_comment_with_no_whitespace_sweeps_it_too() {
    let text = "<root><a/><!-- c --></root>".to_string();
    let mut session = Session::load(&text, "x.xml").unwrap();
    let a_id = row_id(&session, "a");

    session.dispatch(Intent::DeleteNode(a_id)).unwrap();

    // The comment, directly after a with no separator, is a's own
    // Trailing comment (§Extent, M18) — it goes with a now.
    assert_eq!(session.serialize(), "<root></root>");
}

#[test]
fn cut_removes_the_blank_line_run_but_returns_only_the_targets_own_text() {
    let text = "<root>\n  <a/>\n  <b/>\n\n  <c/>\n</root>".to_string();
    let mut session = Session::load(&text, "x.xml").unwrap();
    let b_id = row_id(&session, "b");

    let cut = session.cut(b_id).unwrap();

    assert_eq!(cut, "<b/>");
    assert_eq!(session.serialize(), "<root>\n  <a/>\n  <c/>\n</root>");
}

// --- Extent: leading comments (M10) ---------------------------------------

#[test]
fn delete_node_removes_a_leading_comment_directly_above_it() {
    let text = "<root>\n  <a/>\n  <!-- c -->\n  <b/>\n</root>".to_string();
    let mut session = Session::load(&text, "x.xml").unwrap();
    let root_id = row_id(&session, "root");
    let a_id = row_id(&session, "a");

    session
        .dispatch(Intent::DeleteNode(row_id(&session, "b")))
        .unwrap();

    // The comment goes with b; the separator above the comment (ws1) and
    // the separator after b (ws3) merge, the same boundary merge M4
    // already accepts for an ordinary delete.
    assert_eq!(session.serialize(), "<root>\n  <a/>\n</root>");
    assert_eq!(row_id(&session, "root"), root_id);
    assert_eq!(row_id(&session, "a"), a_id);
}

#[test]
fn delete_node_removes_a_stack_of_leading_comments() {
    let text = "<root>\n  <a/>\n  <!-- c1 -->\n  <!-- c2 -->\n  <b/>\n</root>".to_string();
    let mut session = Session::load(&text, "x.xml").unwrap();

    session
        .dispatch(Intent::DeleteNode(row_id(&session, "b")))
        .unwrap();

    assert_eq!(session.serialize(), "<root>\n  <a/>\n</root>");
}

#[test]
fn delete_node_leaves_a_leading_comment_alone_across_a_blank_line() {
    let text = "<root>\n  <a/>\n  <!-- c -->\n\n  <b/>\n</root>".to_string();
    let mut session = Session::load(&text, "x.xml").unwrap();

    session
        .dispatch(Intent::DeleteNode(row_id(&session, "b")))
        .unwrap();

    // A blank line between the comment and b breaks attachment (same
    // `trailing_blank_run_len == 0` check M9 uses) — the comment is not
    // part of b's Extent, so only b itself is removed.
    assert_eq!(
        session.serialize(),
        "<root>\n  <a/>\n  <!-- c -->\n\n</root>"
    );
}

#[test]
fn delete_node_does_not_sweep_a_comment_that_follows_it() {
    let text = "<root>\n  <a/>\n  <!-- c -->\n</root>".to_string();
    let mut session = Session::load(&text, "x.xml").unwrap();

    session
        .dispatch(Intent::DeleteNode(row_id(&session, "a")))
        .unwrap();

    // The scan only ever looks backward from a target; a Comment after it
    // is some other Node's own leading comment (or nobody's), never swept
    // in from here.
    assert_eq!(session.serialize(), "<root>\n  <!-- c -->\n</root>");
}

#[test]
fn delete_node_removes_both_a_leading_comment_and_a_trailing_blank_run() {
    let text = "<root>\n  <a/>\n  <!-- c -->\n  <b/>\n\n\n  <c/>\n</root>".to_string();
    let mut session = Session::load(&text, "x.xml").unwrap();
    let root_id = row_id(&session, "root");
    let a_id = row_id(&session, "a");
    let c_id = row_id(&session, "c");

    session
        .dispatch(Intent::DeleteNode(row_id(&session, "b")))
        .unwrap();

    assert_eq!(session.serialize(), "<root>\n  <a/>\n  <c/>\n</root>");
    assert_eq!(row_id(&session, "root"), root_id);
    assert_eq!(row_id(&session, "a"), a_id);
    assert_eq!(row_id(&session, "c"), c_id);
}

#[test]
fn cut_removes_the_leading_comment_but_returns_only_the_targets_own_text() {
    let text = "<root>\n  <a/>\n  <!-- c -->\n  <b/>\n</root>".to_string();
    let mut session = Session::load(&text, "x.xml").unwrap();

    let cut = session.cut(row_id(&session, "b")).unwrap();

    assert_eq!(cut, "<b/>");
    assert_eq!(session.serialize(), "<root>\n  <a/>\n</root>");
}

// --- MoveTo (M11) -----------------------------------------------------------

#[test]
fn move_to_before_places_the_moved_node_and_its_subtree_before_any_target() {
    let text = "<root><a><m><c/></m></a><b><y/></b></root>".to_string();
    let mut session = Session::load(&text, "x.xml").unwrap();
    let root_id = row_id(&session, "root");
    let a_id = row_id(&session, "a");
    let b_id = row_id(&session, "b");
    let m_id = row_id(&session, "m");
    let c_id = row_id(&session, "c");
    let y_id = row_id(&session, "y");

    session
        .dispatch(Intent::MoveTo(m_id, y_id, InsertPosition::Before))
        .unwrap();

    assert_eq!(
        session.serialize(),
        "<root><a></a><b><m><c/></m><y/></b></root>"
    );
    assert_eq!(row_id(&session, "root"), root_id);
    assert_eq!(row_id(&session, "a"), a_id);
    assert_eq!(row_id(&session, "b"), b_id);
    assert_eq!(row_id(&session, "m"), m_id);
    assert_eq!(row_id(&session, "c"), c_id);
    assert_eq!(row_id(&session, "y"), y_id);
}

#[test]
fn move_to_after_places_the_moved_node_after_any_target() {
    let text = "<root><a><m/></a><b><y/></b></root>".to_string();
    let mut session = Session::load(&text, "x.xml").unwrap();
    let m_id = row_id(&session, "m");
    let y_id = row_id(&session, "y");

    session
        .dispatch(Intent::MoveTo(m_id, y_id, InsertPosition::After))
        .unwrap();

    assert_eq!(session.serialize(), "<root><a></a><b><y/><m/></b></root>");
    assert_eq!(row_id(&session, "m"), m_id);
    assert_eq!(row_id(&session, "y"), y_id);
}

#[test]
fn move_to_inside_appends_as_the_targets_last_child_in_another_parent() {
    let text = "<root><a><m/></a><b><y><z/></y></b></root>".to_string();
    let mut session = Session::load(&text, "x.xml").unwrap();
    let m_id = row_id(&session, "m");
    let y_id = row_id(&session, "y");
    let z_id = row_id(&session, "z");

    session
        .dispatch(Intent::MoveTo(m_id, y_id, InsertPosition::Inside))
        .unwrap();

    assert_eq!(
        session.serialize(),
        "<root><a></a><b><y><z/><m/></y></b></root>"
    );
    assert_eq!(row_id(&session, "m"), m_id);
    assert_eq!(row_id(&session, "y"), y_id);
    assert_eq!(row_id(&session, "z"), z_id);
}

#[test]
fn move_to_reorders_within_the_same_parent_to_a_nonadjacent_position() {
    let text = "<root><a/><b/><c/><d/></root>".to_string();
    let mut session = Session::load(&text, "x.xml").unwrap();
    let root_id = row_id(&session, "root");
    let a_id = row_id(&session, "a");
    let b_id = row_id(&session, "b");
    let c_id = row_id(&session, "c");
    let d_id = row_id(&session, "d");

    session
        .dispatch(Intent::MoveTo(a_id, d_id, InsertPosition::After))
        .unwrap();

    assert_eq!(session.serialize(), "<root><b/><c/><d/><a/></root>");
    assert_eq!(row_id(&session, "root"), root_id);
    assert_eq!(row_id(&session, "b"), b_id);
    assert_eq!(row_id(&session, "c"), c_id);
    assert_eq!(row_id(&session, "d"), d_id);
    assert_eq!(row_id(&session, "a"), a_id);
}

#[test]
fn move_to_refuses_moving_a_node_to_itself() {
    let text = "<root><a/><b/></root>".to_string();
    let mut session = Session::load(&text, "x.xml").unwrap();
    let a_id = row_id(&session, "a");

    let err = session
        .dispatch(Intent::MoveTo(a_id, a_id, InsertPosition::Before))
        .unwrap_err();
    assert!(!err.reason.to_string().is_empty());
    assert_eq!(session.serialize(), text);
}

#[test]
fn move_to_refuses_moving_a_node_into_its_own_descendant() {
    let text = "<root><a><b/></a><c/></root>".to_string();
    let mut session = Session::load(&text, "x.xml").unwrap();
    let a_id = row_id(&session, "a");
    let b_id = row_id(&session, "b");

    let err = session
        .dispatch(Intent::MoveTo(a_id, b_id, InsertPosition::Before))
        .unwrap_err();
    assert!(!err.reason.to_string().is_empty());
    assert_eq!(session.serialize(), text);
}

#[test]
fn move_to_refuses_inside_a_self_closing_element() {
    let text = "<root><a/><b/></root>".to_string();
    let mut session = Session::load(&text, "x.xml").unwrap();
    let a_id = row_id(&session, "a");
    let b_id = row_id(&session, "b");

    let err = session
        .dispatch(Intent::MoveTo(b_id, a_id, InsertPosition::Inside))
        .unwrap_err();
    assert!(!err.reason.to_string().is_empty());
    assert_eq!(session.serialize(), text);
}

#[test]
fn move_to_refuses_the_documents_only_root_element() {
    let text = "<!--c--><root><a/></root>".to_string();
    let mut session = Session::load(&text, "x.xml").unwrap();
    let root_id = row_id(&session, "root");
    let comment_id = row_id(&session, "c");

    let err = session
        .dispatch(Intent::MoveTo(root_id, comment_id, InsertPosition::Before))
        .unwrap_err();
    assert!(!err.reason.to_string().is_empty());
    assert_eq!(session.serialize(), text);
}

#[test]
fn move_to_refuses_a_nonexistent_moved_id() {
    let text = "<root><a/><b/></root>".to_string();
    let mut session = Session::load(&text, "x.xml").unwrap();
    let a_id = row_id(&session, "a");
    let b_id = row_id(&session, "b");
    session.dispatch(Intent::DeleteNode(a_id)).unwrap();

    let err = session
        .dispatch(Intent::MoveTo(a_id, b_id, InsertPosition::Before))
        .unwrap_err();
    assert!(!err.reason.to_string().is_empty());
}

#[test]
fn move_to_refuses_a_nonexistent_target_id() {
    let text = "<root><a/><b/></root>".to_string();
    let mut session = Session::load(&text, "x.xml").unwrap();
    let a_id = row_id(&session, "a");
    let b_id = row_id(&session, "b");
    session.dispatch(Intent::DeleteNode(b_id)).unwrap();

    let err = session
        .dispatch(Intent::MoveTo(a_id, b_id, InsertPosition::Before))
        .unwrap_err();
    assert!(!err.reason.to_string().is_empty());
    assert_eq!(session.serialize(), "<root><a/></root>");
}

// --- MoveTo Extent: Trailing blank lines (M12) -----------------------------

#[test]
fn move_to_after_carries_the_moved_nodes_trailing_blank_run_when_nothing_follows_the_target() {
    let text = "<root><p><m/>\n\n\n  <n/></p><q><y/></q></root>".to_string();
    let mut session = Session::load(&text, "x.xml").unwrap();
    let root_id = row_id(&session, "root");
    let p_id = row_id(&session, "p");
    let q_id = row_id(&session, "q");
    let m_id = row_id(&session, "m");
    let n_id = row_id(&session, "n");
    let y_id = row_id(&session, "y");

    session
        .dispatch(Intent::MoveTo(m_id, y_id, InsertPosition::After))
        .unwrap();

    // m's own blank-line run (the first two of its three newlines, the
    // same `trailing_blank_run_len` swallow M9 already locks in) goes with
    // it to the new position, right after m, not left behind at the old
    // one — y is q's only child, so nothing there to collide with.
    assert_eq!(
        session.serialize(),
        "<root><p>\n  <n/></p><q><y/><m/>\n\n</q></root>"
    );
    assert_eq!(row_id(&session, "root"), root_id);
    assert_eq!(row_id(&session, "p"), p_id);
    assert_eq!(row_id(&session, "q"), q_id);
    assert_eq!(row_id(&session, "m"), m_id);
    assert_eq!(row_id(&session, "n"), n_id);
    assert_eq!(row_id(&session, "y"), y_id);
}

#[test]
fn move_to_after_drops_the_trailing_blank_run_instead_of_refusing_when_the_target_is_not_the_last_child(
) {
    let text = "<root><p><m/>\n\n\n  <n/></p><q><y/>\n  <z/></q></root>".to_string();
    let mut session = Session::load(&text, "x.xml").unwrap();
    let m_id = row_id(&session, "m");
    let n_id = row_id(&session, "n");
    let y_id = row_id(&session, "y");
    let z_id = row_id(&session, "z");

    session
        .dispatch(Intent::MoveTo(m_id, y_id, InsertPosition::After))
        .unwrap();

    // The destination already has its own hidden-whitespace separator
    // right after y (before z) — carrying m's run there would merge the
    // two on reparse, so it is dropped instead of refusing the move: m
    // still lands exactly where asked, every other Node's own separator
    // untouched.
    assert_eq!(
        session.serialize(),
        "<root><p>\n  <n/></p><q><y/><m/>\n  <z/></q></root>"
    );
    assert_eq!(row_id(&session, "m"), m_id);
    assert_eq!(row_id(&session, "n"), n_id);
    assert_eq!(row_id(&session, "y"), y_id);
    assert_eq!(row_id(&session, "z"), z_id);
}

#[test]
fn move_to_before_carries_the_moved_nodes_trailing_blank_run() {
    let text = "<root><p><m/>\n\n\n  <n/></p><q><y/></q></root>".to_string();
    let mut session = Session::load(&text, "x.xml").unwrap();
    let m_id = row_id(&session, "m");
    let n_id = row_id(&session, "n");
    let y_id = row_id(&session, "y");

    session
        .dispatch(Intent::MoveTo(m_id, y_id, InsertPosition::Before))
        .unwrap();

    assert_eq!(
        session.serialize(),
        "<root><p>\n  <n/></p><q><m/>\n\n<y/></q></root>"
    );
    assert_eq!(row_id(&session, "m"), m_id);
    assert_eq!(row_id(&session, "n"), n_id);
    assert_eq!(row_id(&session, "y"), y_id);
}

#[test]
fn move_to_inside_carries_the_moved_nodes_trailing_blank_run() {
    let text = "<root><p><m/>\n\n\n  <n/></p><q><y><z/></y></q></root>".to_string();
    let mut session = Session::load(&text, "x.xml").unwrap();
    let m_id = row_id(&session, "m");
    let n_id = row_id(&session, "n");
    let y_id = row_id(&session, "y");
    let z_id = row_id(&session, "z");

    session
        .dispatch(Intent::MoveTo(m_id, y_id, InsertPosition::Inside))
        .unwrap();

    assert_eq!(
        session.serialize(),
        "<root><p>\n  <n/></p><q><y><z/><m/>\n\n</y></q></root>"
    );
    assert_eq!(row_id(&session, "m"), m_id);
    assert_eq!(row_id(&session, "n"), n_id);
    assert_eq!(row_id(&session, "y"), y_id);
    assert_eq!(row_id(&session, "z"), z_id);
}

#[test]
fn move_to_with_no_trailing_blank_run_behaves_exactly_as_m11() {
    let text = "<root><p><m/>\n  <n/></p><q><y/></q></root>".to_string();
    let mut session = Session::load(&text, "x.xml").unwrap();
    let m_id = row_id(&session, "m");
    let n_id = row_id(&session, "n");
    let y_id = row_id(&session, "y");

    session
        .dispatch(Intent::MoveTo(m_id, y_id, InsertPosition::After))
        .unwrap();

    // An ordinary one-line separator (one newline, not a blank-line run)
    // after m: `widen_for_trailing_blank` returns m's own unwidened span,
    // same as M11 before this plan.
    assert_eq!(
        session.serialize(),
        "<root><p>\n  <n/></p><q><y/><m/></q></root>"
    );
    assert_eq!(row_id(&session, "m"), m_id);
    assert_eq!(row_id(&session, "n"), n_id);
    assert_eq!(row_id(&session, "y"), y_id);
}

// --- MoveTo Extent: leading comments (M13) ---------------------------------

#[test]
fn move_to_carries_the_moved_nodes_one_leading_comment_keeping_its_own_id() {
    let text = "<root><p>\n  <!-- c -->\n  <m/></p><q><y/></q></root>".to_string();
    let mut session = Session::load(&text, "x.xml").unwrap();
    let root_id = row_id(&session, "root");
    let p_id = row_id(&session, "p");
    let q_id = row_id(&session, "q");
    let c_id = row_id(&session, " c ");
    let m_id = row_id(&session, "m");
    let y_id = row_id(&session, "y");

    session
        .dispatch(Intent::MoveTo(m_id, y_id, InsertPosition::After))
        .unwrap();

    // The comment goes with m, keeping its own id (§Node identity) —
    // unlike M12's carried Trailing blank-line Text, which gets a fresh
    // id, this is a Node that already existed before the move, only
    // relocated, not created. It now sits directly after y with no
    // separator at all, so it is y's own Trailing comment (M17) and has
    // no row of its own any more — `copy` still resolves its id, proving
    // it was not deleted and recreated.
    assert_eq!(
        session.serialize(),
        "<root><p>\n  </p><q><y/><!-- c -->\n  <m/></q></root>"
    );
    assert_eq!(row_id(&session, "root"), root_id);
    assert_eq!(row_id(&session, "p"), p_id);
    assert_eq!(row_id(&session, "q"), q_id);
    assert_eq!(session.copy(c_id).unwrap(), "<!-- c -->");
    assert_eq!(session.trailing_comment(y_id), Some(" c ".to_string()));
    assert_eq!(row_id(&session, "m"), m_id);
    assert_eq!(row_id(&session, "y"), y_id);
}

#[test]
fn move_to_carries_a_stack_of_two_leading_comments_keeping_both_their_own_ids() {
    let text = "<root><p>\n  <!-- c1 -->\n  <!-- c2 -->\n  <m/></p><q><y/></q></root>".to_string();
    let mut session = Session::load(&text, "x.xml").unwrap();
    let c1_id = row_id(&session, " c1 ");
    let c2_id = row_id(&session, " c2 ");
    let m_id = row_id(&session, "m");
    let y_id = row_id(&session, "y");

    session
        .dispatch(Intent::MoveTo(m_id, y_id, InsertPosition::After))
        .unwrap();

    // c1 now sits directly after y with no separator, so it is y's own
    // Trailing comment (M17) and has no row of its own any more; c2 still
    // has the "\n  " separator before it (between c1 and c2), so it keeps
    // its own row unaffected.
    assert_eq!(
        session.serialize(),
        "<root><p>\n  </p><q><y/><!-- c1 -->\n  <!-- c2 -->\n  <m/></q></root>"
    );
    assert_eq!(session.copy(c1_id).unwrap(), "<!-- c1 -->");
    assert_eq!(session.trailing_comment(y_id), Some(" c1 ".to_string()));
    assert_eq!(row_id(&session, " c2 "), c2_id);
    assert_eq!(row_id(&session, "m"), m_id);
    assert_eq!(row_id(&session, "y"), y_id);
}

#[test]
fn move_to_carries_both_a_leading_comment_and_a_trailing_blank_run_together() {
    let text = "<root><p>\n  <!-- c -->\n  <m/>\n\n\n  <n/></p><q><y/></q></root>".to_string();
    let mut session = Session::load(&text, "x.xml").unwrap();
    let c_id = row_id(&session, " c ");
    let m_id = row_id(&session, "m");
    let n_id = row_id(&session, "n");
    let y_id = row_id(&session, "y");

    session
        .dispatch(Intent::MoveTo(m_id, y_id, InsertPosition::After))
        .unwrap();

    // The leading comment (always carried, M13) and the trailing
    // blank-line run (best-effort carried, M12 — no collision here, y is
    // q's only child) both travel with m to the new site; n is left
    // behind in p with its own separator correctly shortened, same as
    // M9's own delete test already locks in. The comment now sits
    // directly after y with no separator, so it is y's own Trailing
    // comment (M17) and has no row of its own any more.
    assert_eq!(
        session.serialize(),
        "<root><p>\n  \n  <n/></p><q><y/><!-- c -->\n  <m/>\n\n</q></root>"
    );
    assert_eq!(session.copy(c_id).unwrap(), "<!-- c -->");
    assert_eq!(session.trailing_comment(y_id), Some(" c ".to_string()));
    assert_eq!(row_id(&session, "m"), m_id);
    assert_eq!(row_id(&session, "n"), n_id);
    assert_eq!(row_id(&session, "y"), y_id);
}

#[test]
fn move_to_before_the_first_child_inserts_a_leading_comment_at_the_front_correctly() {
    let text = "<root><p>\n  <!-- c -->\n  <m/></p><q><y/><z/></q></root>".to_string();
    let mut session = Session::load(&text, "x.xml").unwrap();
    let c_id = row_id(&session, " c ");
    let m_id = row_id(&session, "m");
    let y_id = row_id(&session, "y");
    let z_id = row_id(&session, "z");

    session
        .dispatch(Intent::MoveTo(m_id, y_id, InsertPosition::Before))
        .unwrap();

    // The carried leading block lands at q's very front, ahead of y and
    // z, both of which keep their own ids and positions relative to each
    // other untouched.
    assert_eq!(
        session.serialize(),
        "<root><p>\n  </p><q><!-- c -->\n  <m/><y/><z/></q></root>"
    );
    assert_eq!(row_id(&session, " c "), c_id);
    assert_eq!(row_id(&session, "m"), m_id);
    assert_eq!(row_id(&session, "y"), y_id);
    assert_eq!(row_id(&session, "z"), z_id);
}

#[test]
fn move_to_with_no_leading_comment_behaves_exactly_as_m12() {
    let text = "<root><p><a/>\n  <m/></p><q><y/></q></root>".to_string();
    let mut session = Session::load(&text, "x.xml").unwrap();
    let a_id = row_id(&session, "a");
    let m_id = row_id(&session, "m");
    let y_id = row_id(&session, "y");

    session
        .dispatch(Intent::MoveTo(m_id, y_id, InsertPosition::After))
        .unwrap();

    // m's preceding sibling is an Element, not a Comment —
    // `widen_for_leading_comments` stops immediately, same as if M13
    // were never added: a is left exactly where it was, only m moves.
    assert_eq!(
        session.serialize(),
        "<root><p><a/>\n  </p><q><y/><m/></q></root>"
    );
    assert_eq!(row_id(&session, "a"), a_id);
    assert_eq!(row_id(&session, "m"), m_id);
    assert_eq!(row_id(&session, "y"), y_id);
}

// --- MoveTo Extent: Trailing comment (M19) ---------------------------------
//
// A comment `widen_for_trailing_comment` can swallow must already sit
// with zero gap right after its owner, which makes it that owner's own
// Trailing comment (M17) before the move too. Unlike M13's leading
// comments, it never has a row of its own to capture an id from on
// either side of the move, so these tests check it travels correctly
// (`serialize`, `trailing_comment` on the new owner) rather than
// re-deriving an id `row_id` cannot reach.

#[test]
fn move_to_after_carries_the_moved_nodes_direct_trailing_comment() {
    let text = "<root><p><m/><!-- c --></p><q><y/></q></root>".to_string();
    let mut session = Session::load(&text, "x.xml").unwrap();
    let p_id = row_id(&session, "p");
    let q_id = row_id(&session, "q");
    let m_id = row_id(&session, "m");
    let y_id = row_id(&session, "y");

    session
        .dispatch(Intent::MoveTo(m_id, y_id, InsertPosition::After))
        .unwrap();

    // m's own Trailing comment, directly after it with no separator,
    // goes with it — same reasoning M13 already uses for leading
    // comments, mirrored on the trailing side: a Comment's own markup
    // delimiter can't merge with adjacent Text, so it is always carried.
    assert_eq!(
        session.serialize(),
        "<root><p></p><q><y/><m/><!-- c --></q></root>"
    );
    assert_eq!(row_id(&session, "p"), p_id);
    assert_eq!(row_id(&session, "q"), q_id);
    assert_eq!(row_id(&session, "m"), m_id);
    assert_eq!(session.trailing_comment(m_id), Some(" c ".to_string()));
    assert_eq!(row_id(&session, "y"), y_id);
}

#[test]
fn move_to_before_carries_the_moved_nodes_direct_trailing_comment() {
    let text = "<root><p><m/><!-- c --></p><q><y/></q></root>".to_string();
    let mut session = Session::load(&text, "x.xml").unwrap();
    let m_id = row_id(&session, "m");
    let y_id = row_id(&session, "y");

    session
        .dispatch(Intent::MoveTo(m_id, y_id, InsertPosition::Before))
        .unwrap();

    assert_eq!(
        session.serialize(),
        "<root><p></p><q><m/><!-- c --><y/></q></root>"
    );
    assert_eq!(row_id(&session, "m"), m_id);
    assert_eq!(session.trailing_comment(m_id), Some(" c ".to_string()));
    assert_eq!(row_id(&session, "y"), y_id);
}

#[test]
fn move_to_inside_carries_the_moved_nodes_direct_trailing_comment() {
    let text = "<root><p><m/><!-- c --></p><q><y><z/></y></q></root>".to_string();
    let mut session = Session::load(&text, "x.xml").unwrap();
    let m_id = row_id(&session, "m");
    let y_id = row_id(&session, "y");
    let z_id = row_id(&session, "z");

    session
        .dispatch(Intent::MoveTo(m_id, y_id, InsertPosition::Inside))
        .unwrap();

    assert_eq!(
        session.serialize(),
        "<root><p></p><q><y><z/><m/><!-- c --></y></q></root>"
    );
    assert_eq!(row_id(&session, "m"), m_id);
    assert_eq!(session.trailing_comment(m_id), Some(" c ".to_string()));
    assert_eq!(row_id(&session, "y"), y_id);
    assert_eq!(row_id(&session, "z"), z_id);
}

#[test]
fn move_to_carries_a_trailing_comment_and_a_trailing_blank_run_after_it_together() {
    let text = "<root><p><m/><!-- c -->\n\n\n  <n/></p><q><y/></q></root>".to_string();
    let mut session = Session::load(&text, "x.xml").unwrap();
    let m_id = row_id(&session, "m");
    let n_id = row_id(&session, "n");
    let y_id = row_id(&session, "y");

    session
        .dispatch(Intent::MoveTo(m_id, y_id, InsertPosition::After))
        .unwrap();

    // The Trailing comment (always carried, M19) and the blank-line run
    // right after it (best-effort carried, M12 — no collision here, y is
    // q's only child) both travel with m, in Extent's own order (Node,
    // Trailing comment, Trailing blank lines) — mirroring M18's
    // `delete_node` composition on the MoveTo side.
    assert_eq!(
        session.serialize(),
        "<root><p>\n  <n/></p><q><y/><m/><!-- c -->\n\n</q></root>"
    );
    assert_eq!(session.trailing_comment(m_id), Some(" c ".to_string()));
    assert_eq!(row_id(&session, "m"), m_id);
    assert_eq!(row_id(&session, "n"), n_id);
    assert_eq!(row_id(&session, "y"), y_id);
}

#[test]
fn move_to_after_keeps_the_trailing_comment_but_drops_the_blank_run_on_collision() {
    let text = "<root><p><m/><!-- c -->\n\n\n  <n/></p><q><y/>\n  <z/></q></root>".to_string();
    let mut session = Session::load(&text, "x.xml").unwrap();
    let m_id = row_id(&session, "m");
    let n_id = row_id(&session, "n");
    let y_id = row_id(&session, "y");
    let z_id = row_id(&session, "z");

    session
        .dispatch(Intent::MoveTo(m_id, y_id, InsertPosition::After))
        .unwrap();

    // The destination already has its own hidden-whitespace separator
    // right after y (before z) — carrying m's blank-line run there would
    // merge the two on reparse, so (same M12 convention) only the run is
    // dropped; the always-carried Trailing comment, markup-delimited and
    // never at merge risk, is untouched.
    assert_eq!(
        session.serialize(),
        "<root><p>\n  <n/></p><q><y/><m/><!-- c -->\n  <z/></q></root>"
    );
    assert_eq!(session.trailing_comment(m_id), Some(" c ".to_string()));
    assert_eq!(row_id(&session, "m"), m_id);
    assert_eq!(row_id(&session, "n"), n_id);
    assert_eq!(row_id(&session, "y"), y_id);
    assert_eq!(row_id(&session, "z"), z_id);
}

#[test]
fn move_to_with_no_trailing_comment_behaves_exactly_as_m12() {
    let text = "<root><p><m/>\n\n\n  <n/></p><q><y/></q></root>".to_string();
    let mut session = Session::load(&text, "x.xml").unwrap();
    let m_id = row_id(&session, "m");
    let n_id = row_id(&session, "n");
    let y_id = row_id(&session, "y");

    session
        .dispatch(Intent::MoveTo(m_id, y_id, InsertPosition::After))
        .unwrap();

    // m's next sibling is Text (the blank-line run), not a Comment —
    // `widen_for_trailing_comment` swallows nothing, same as if M19 were
    // never added: only the blank-line run is carried, same as M12.
    assert_eq!(
        session.serialize(),
        "<root><p>\n  <n/></p><q><y/><m/>\n\n</q></root>"
    );
    assert_eq!(row_id(&session, "m"), m_id);
    assert_eq!(row_id(&session, "n"), n_id);
    assert_eq!(row_id(&session, "y"), y_id);
}

// --- Move Extent: Trailing blank lines (M14) --------------------------------

#[test]
fn move_up_carries_the_targets_trailing_blank_run_past_an_ordinary_separator() {
    let text = "<root><p/>\n<t/>\n\n\n  <x/></root>".to_string();
    let mut session = Session::load(&text, "x.xml").unwrap();
    let p_id = row_id(&session, "p");
    let t_id = row_id(&session, "t");
    let x_id = row_id(&session, "x");

    session
        .dispatch(Intent::Move(t_id, MoveDirection::Up))
        .unwrap();

    // t is the swap's larger-index endpoint (`hi`) here — its own 2-blank-
    // line run (captured from the separator before x) travels with it to
    // the front, merging into the ordinary one-line separator that used to
    // sit between p and t (two adjacent plain Text spans cannot survive
    // reparse apart); the remainder of t's old separator ("\n  ", the
    // indentation leading into x) stays exactly where it was, now right
    // after p.
    assert_eq!(session.serialize(), "<root><t/>\n\n\n<p/>\n  <x/></root>");
    assert_eq!(row_id(&session, "p"), p_id);
    assert_eq!(row_id(&session, "t"), t_id);
    assert_eq!(row_id(&session, "x"), x_id);
}

#[test]
fn move_up_carries_the_targets_trailing_blank_run_with_no_separator_to_merge_into() {
    let text = "<root><p/><t/>\n\n\n  <x/></root>".to_string();
    let mut session = Session::load(&text, "x.xml").unwrap();
    let p_id = row_id(&session, "p");
    let t_id = row_id(&session, "t");

    session
        .dispatch(Intent::Move(t_id, MoveDirection::Up))
        .unwrap();

    // p and t are directly adjacent — nothing to merge the captured run
    // into, so it stands alone as its own fresh-id Text Node between them.
    assert_eq!(session.serialize(), "<root><t/>\n\n<p/>\n  <x/></root>");
    assert_eq!(row_id(&session, "p"), p_id);
    assert_eq!(row_id(&session, "t"), t_id);
}

#[test]
fn move_down_carries_the_partners_trailing_blank_run_not_the_targets_own() {
    let text = "<root><t/>\n<q/>\n\n\n  <x/></root>".to_string();
    let mut session = Session::load(&text, "x.xml").unwrap();
    let t_id = row_id(&session, "t");
    let q_id = row_id(&session, "q");

    session
        .dispatch(Intent::Move(t_id, MoveDirection::Down))
        .unwrap();

    // The user's own target is t (the swap's smaller-index endpoint, `lo`,
    // for a Down move) — it is q, t's swap partner, that plays `hi`'s role
    // and so carries *its own* trailing blank run forward; which Node is
    // `target` vs `partner` never decides this, only original sibling
    // order does (see the M14 plan, "Why only one side needs widening").
    assert_eq!(session.serialize(), "<root><q/>\n\n\n<t/>\n  <x/></root>");
    assert_eq!(row_id(&session, "t"), t_id);
    assert_eq!(row_id(&session, "q"), q_id);
}

#[test]
fn move_leaves_a_blank_run_between_the_swapped_pair_exactly_where_it_was() {
    let text = "<root><t/>\n\n\n  <q/>\n<x/></root>".to_string();
    let mut session = Session::load(&text, "x.xml").unwrap();
    let t_id = row_id(&session, "t");
    let q_id = row_id(&session, "q");

    session
        .dispatch(Intent::Move(t_id, MoveDirection::Down))
        .unwrap();

    // The blank-line run sits *between* the swapped pair (q, the swap's
    // `hi`, has no blank run of its own after it — the ordinary one-line
    // separator before x stays put, unaffected). `move_shape`'s own M7
    // rule already keeps whatever is strictly between two swapped Nodes
    // fixed in place, same order, regardless of its content — deliberately
    // not redistributed here (see the M14 plan, "Why only one side needs
    // widening").
    assert_eq!(session.serialize(), "<root><q/>\n\n\n  <t/>\n<x/></root>");
    assert_eq!(row_id(&session, "t"), t_id);
    assert_eq!(row_id(&session, "q"), q_id);
}

#[test]
fn move_with_no_blank_run_anywhere_behaves_exactly_as_m7() {
    let text = "<root><p/>\n<t/>\n<x/></root>".to_string();
    let mut session = Session::load(&text, "x.xml").unwrap();
    let p_id = row_id(&session, "p");
    let t_id = row_id(&session, "t");
    let x_id = row_id(&session, "x");

    session
        .dispatch(Intent::Move(t_id, MoveDirection::Up))
        .unwrap();

    // Every separator here is ordinary (no blank-line run) —
    // `widen_for_trailing_blank` never fires, so this is byte-for-byte
    // M7's own plain swap.
    assert_eq!(session.serialize(), "<root><t/>\n<p/>\n<x/></root>");
    assert_eq!(row_id(&session, "p"), p_id);
    assert_eq!(row_id(&session, "t"), t_id);
    assert_eq!(row_id(&session, "x"), x_id);
}

// --- Move Extent: leading comments (M15) ------------------------------------

#[test]
fn move_up_carries_the_targets_own_leading_comment_instead_of_swapping_with_it() {
    let text = "<root><p/>\n<!--c-->\n<t/></root>".to_string();
    let mut session = Session::load(&text, "x.xml").unwrap();
    let p_id = row_id(&session, "p");
    let c_id = row_id(&session, "c");
    let t_id = row_id(&session, "t");

    session
        .dispatch(Intent::Move(t_id, MoveDirection::Up))
        .unwrap();

    // Before M15, the partner search landed directly on t's own leading
    // comment (c is "visible" by the search's own rule) and swapped t
    // with it, stranding c behind t. Widening the search past t's own
    // leading-comment chain first finds p instead, the Node t actually
    // belongs ahead of; c travels with t to the front, and the old
    // p-to-c separator becomes the new t-to-p one.
    assert_eq!(session.serialize(), "<root><!--c-->\n<t/>\n<p/></root>");
    assert_eq!(row_id(&session, "p"), p_id);
    assert_eq!(row_id(&session, "c"), c_id);
    assert_eq!(row_id(&session, "t"), t_id);
}

#[test]
fn move_down_carries_the_partners_leading_comment_instead_of_detaching_it() {
    let text = "<root><t/>\n<!--c-->\n<e/></root>".to_string();
    let mut session = Session::load(&text, "x.xml").unwrap();
    let t_id = row_id(&session, "t");
    let c_id = row_id(&session, "c");
    let e_id = row_id(&session, "e");

    session
        .dispatch(Intent::Move(t_id, MoveDirection::Down))
        .unwrap();

    // Before M15, the forward search stopped at c itself (the first
    // non-hidden-whitespace sibling after t) and swapped t with the
    // comment, detaching c from e, the Node it actually documents.
    // Resolving the found comment forward to its real, terminal owner
    // (e) makes e the partner instead; c stays directly above e, and t
    // ends up last.
    assert_eq!(session.serialize(), "<root><!--c-->\n<e/>\n<t/></root>");
    assert_eq!(row_id(&session, "t"), t_id);
    assert_eq!(row_id(&session, "c"), c_id);
    assert_eq!(row_id(&session, "e"), e_id);
}

#[test]
fn move_swaps_with_an_orphaned_comment_as_its_own_visible_sibling() {
    let text = "<root><!--c-->\n\n<t/></root>".to_string();
    let mut session = Session::load(&text, "x.xml").unwrap();
    let c_id = row_id(&session, "c");
    let t_id = row_id(&session, "t");

    session
        .dispatch(Intent::Move(t_id, MoveDirection::Up))
        .unwrap();

    // A blank line sits between c and t on both sides (c has nothing
    // attached ahead of it either) — c is not t's own leading comment,
    // an ordinary standalone comment the search already treated as a
    // plain visible sibling before M15; it swaps with t directly, same
    // as M7.
    assert_eq!(session.serialize(), "<root><t/>\n\n<!--c--></root>");
    assert_eq!(row_id(&session, "c"), c_id);
    assert_eq!(row_id(&session, "t"), t_id);
}

#[test]
fn move_with_no_leading_comments_anywhere_behaves_exactly_as_m14() {
    let text = "<root><p/>\n<t/>\n<x/></root>".to_string();
    let mut session = Session::load(&text, "x.xml").unwrap();
    let p_id = row_id(&session, "p");
    let t_id = row_id(&session, "t");
    let x_id = row_id(&session, "x");

    session
        .dispatch(Intent::Move(t_id, MoveDirection::Up))
        .unwrap();

    // No Comment anywhere here — `widen_for_leading_comments` and
    // `widen_for_following_comments` both return their own input index
    // unchanged, so this is byte-for-byte M14's own plain swap.
    assert_eq!(session.serialize(), "<root><t/>\n<p/>\n<x/></root>");
    assert_eq!(row_id(&session, "p"), p_id);
    assert_eq!(row_id(&session, "t"), t_id);
    assert_eq!(row_id(&session, "x"), x_id);
}

#[test]
fn remark_tolerates_a_hidden_whitespace_gap_no_host_can_name() {
    // a and b are not adjacent in `targets` (the hidden-whitespace sibling
    // between them has no row, M16, so a host naming only what it can see
    // cannot name it either) — still succeeds, unlike a real-Node gap
    // (`remark_refuses_targets_with_a_gap_between_them`).
    let text = "<root><a/>\n<b/></root>".to_string();
    let mut session = Session::load(&text, "x.xml").unwrap();
    let a_id = row_id(&session, "a");
    let b_id = row_id(&session, "b");

    session.dispatch(Intent::Remark(vec![a_id, b_id])).unwrap();

    assert_eq!(session.serialize(), "<root><!--<a/>\n<b/>--></root>");
}

// --- Move Extent: Trailing comment (M20) ------------------------------------

#[test]
fn move_down_carries_the_targets_own_trailing_comment_instead_of_swapping_with_it() {
    let text = "<root><a/><!-- c --><b/></root>".to_string();
    let mut session = Session::load(&text, "x.xml").unwrap();
    let a_id = row_id(&session, "a");
    let b_id = row_id(&session, "b");

    session
        .dispatch(Intent::Move(a_id, MoveDirection::Down))
        .unwrap();

    // Before M20, the forward search landed directly on a's own Trailing
    // comment (a bare Comment is "visible" by the search's own rule) and
    // swapped a with it, never actually reaching b. Starting the search
    // past a's own Trailing comment instead finds b, the real partner;
    // the comment travels with a to the new (last) position.
    assert_eq!(session.serialize(), "<root><b/><a/><!-- c --></root>");
    assert_eq!(row_id(&session, "a"), a_id);
    assert_eq!(row_id(&session, "b"), b_id);
    assert_eq!(session.trailing_comment(a_id), Some(" c ".to_string()));
}

#[test]
fn move_up_no_longer_detaches_the_preceding_siblings_trailing_comment() {
    let text = "<root><a/><!-- c --><b/></root>".to_string();
    let mut session = Session::load(&text, "x.xml").unwrap();
    let a_id = row_id(&session, "a");
    let b_id = row_id(&session, "b");

    session
        .dispatch(Intent::Move(b_id, MoveDirection::Up))
        .unwrap();

    // Before M20, the backward search landed on c itself (the first
    // non-hidden-whitespace sibling before b) and swapped b with the
    // comment, detaching c from a, the Node it actually trails.
    // Resolving the found comment to its real owner (a) makes a the
    // partner instead; c stays with a, and both converge on the same
    // result the Down-direction test above does.
    assert_eq!(session.serialize(), "<root><b/><a/><!-- c --></root>");
    assert_eq!(row_id(&session, "a"), a_id);
    assert_eq!(row_id(&session, "b"), b_id);
    assert_eq!(session.trailing_comment(a_id), Some(" c ".to_string()));
}

#[test]
fn move_carries_both_endpoints_own_trailing_comments_at_once() {
    let text = "<root><a/><!-- ac --><b/><!-- bc --></root>".to_string();
    let mut session = Session::load(&text, "x.xml").unwrap();
    let a_id = row_id(&session, "a");
    let b_id = row_id(&session, "b");

    session
        .dispatch(Intent::Move(a_id, MoveDirection::Down))
        .unwrap();

    // Both a and b have their own Trailing comment; each keeps its own
    // after the swap, in Extent's own order (Node, Trailing comment).
    assert_eq!(
        session.serialize(),
        "<root><b/><!-- bc --><a/><!-- ac --></root>"
    );
    assert_eq!(row_id(&session, "a"), a_id);
    assert_eq!(row_id(&session, "b"), b_id);
    assert_eq!(session.trailing_comment(a_id), Some(" ac ".to_string()));
    assert_eq!(session.trailing_comment(b_id), Some(" bc ".to_string()));
}

#[test]
fn move_with_no_trailing_comments_anywhere_behaves_exactly_as_m15() {
    let text = "<root><p/>\n<!--c-->\n<t/></root>".to_string();
    let mut session = Session::load(&text, "x.xml").unwrap();
    let p_id = row_id(&session, "p");
    let c_id = row_id(&session, "c");
    let t_id = row_id(&session, "t");

    session
        .dispatch(Intent::Move(t_id, MoveDirection::Up))
        .unwrap();

    // No Node here has its own zero-gap Trailing comment (c is p's
    // leading comment, M15's own case) — `widen_for_trailing_comment`
    // and `widen_for_preceding_comment` both return their own input
    // index unchanged, so this is byte-for-byte M15's own result.
    assert_eq!(session.serialize(), "<root><!--c-->\n<t/>\n<p/></root>");
    assert_eq!(row_id(&session, "p"), p_id);
    assert_eq!(row_id(&session, "c"), c_id);
    assert_eq!(row_id(&session, "t"), t_id);
}

// --- View rows: hidden whitespace (M16, W7) --------------------------------

#[test]
fn line_break_whitespace_between_siblings_gets_no_row() {
    let text = "<root><a/>\n<b/></root>".to_string();
    let session = Session::load(&text, "x.xml").unwrap();
    let snapshot = session.snapshot(0..usize::MAX);

    // root, a, b: the "\n" indentation between a and b is hidden (W7),
    // so total_rows drops to 3 instead of 4 and no row's text is it.
    assert_eq!(snapshot.total_rows, 3);
    assert!(
        !snapshot.rows.iter().any(|r| r.text == "\n"),
        "line-break whitespace should produce no row"
    );
}

#[test]
fn same_line_whitespace_between_siblings_keeps_its_own_row() {
    let text = "<root><a/> <b/></root>".to_string();
    let session = Session::load(&text, "x.xml").unwrap();
    let snapshot = session.snapshot(0..usize::MAX);

    // A single same-line space has no line break, so W7's hidden-
    // whitespace rule does not apply: it still shows as content.
    assert_eq!(snapshot.total_rows, 4);
    assert!(
        snapshot
            .rows
            .iter()
            .any(|r| matches!(r.kind, ViewRowKind::Text { cdata: false }) && r.text == " "),
        "same-line whitespace should keep its own row"
    );
}

#[test]
fn whitespace_only_cdata_keeps_its_own_row() {
    let text = "<root><![CDATA[   ]]></root>".to_string();
    let session = Session::load(&text, "x.xml").unwrap();
    let snapshot = session.snapshot(0..usize::MAX);

    // W7's CDATA exception: whitespace-only CDATA is always shown, a
    // regression guard on `is_hidden_whitespace`'s existing CDATA
    // exclusion rather than new M16 behavior.
    assert_eq!(snapshot.total_rows, 2);
    assert!(
        snapshot
            .rows
            .iter()
            .any(|r| matches!(r.kind, ViewRowKind::Text { cdata: true }) && r.text == "   "),
        "whitespace-only CDATA should keep its own row"
    );
}

// --- View rows / query surface: Trailing comment (M17, §Extent) -----------

#[test]
fn trailing_comment_directly_after_a_node_gets_no_row() {
    let text = "<root><a/><!--c--></root>".to_string();
    let session = Session::load(&text, "x.xml").unwrap();
    let a_id = row_id(&session, "a");
    let snapshot = session.snapshot(0..usize::MAX);

    // root, a: the comment right after a, same line, no row of its own.
    assert_eq!(snapshot.total_rows, 2);
    assert!(
        !snapshot.rows.iter().any(|r| r.kind == ViewRowKind::Comment),
        "a same-line Trailing comment should produce no row"
    );
    assert_eq!(session.trailing_comment(a_id), Some("c".to_string()));
}

#[test]
fn comment_on_its_own_next_line_still_gets_a_row() {
    let text = "<root><a/>\n<!--c--></root>".to_string();
    let session = Session::load(&text, "x.xml").unwrap();
    let a_id = row_id(&session, "a");
    let snapshot = session.snapshot(0..usize::MAX);

    // root, a, c: a line break between a and the comment means it is an
    // ordinary (standalone) comment, not a Trailing comment.
    assert_eq!(snapshot.total_rows, 3);
    assert!(snapshot.rows.iter().any(|r| r.kind == ViewRowKind::Comment));
    assert_eq!(session.trailing_comment(a_id), None);
}

#[test]
fn comment_after_a_space_trails_the_node_before_it() {
    let text = "<root><a/> <!--c--></root>".to_string();
    let session = Session::load(&text, "x.xml").unwrap();
    let a_id = row_id(&session, "a");
    let snapshot = session.snapshot(0..usize::MAX);

    // root, a: neither the comment nor the space before it has a row.
    assert_eq!(snapshot.total_rows, 2);
    assert_eq!(session.trailing_comment(a_id), Some("c".to_string()));
}

#[test]
fn a_comment_first_in_its_sibling_list_is_never_trailing() {
    let text = "<root><!--c--><a/></root>".to_string();
    let session = Session::load(&text, "x.xml").unwrap();
    let snapshot = session.snapshot(0..usize::MAX);

    // root, c, a: nothing precedes the comment in its own sibling list, so
    // there is nothing for it to trail — it keeps its own row.
    assert_eq!(snapshot.total_rows, 3);
    assert!(snapshot.rows.iter().any(|r| r.kind == ViewRowKind::Comment));
}

#[test]
fn trailing_comment_is_none_for_a_node_with_no_comment_after_it() {
    let text = "<root><a/><b/></root>".to_string();
    let session = Session::load(&text, "x.xml").unwrap();
    let a_id = row_id(&session, "a");

    assert_eq!(session.trailing_comment(a_id), None);
}

// --- Extent: Trailing comment for Delete and Cut (M18) ---------------------

#[test]
fn delete_node_removes_a_direct_trailing_comment() {
    let text = "<root><a/><b/><!--c--></root>".to_string();
    let mut session = Session::load(&text, "x.xml").unwrap();
    let a_id = row_id(&session, "a");

    session
        .dispatch(Intent::DeleteNode(row_id(&session, "b")))
        .unwrap();

    // b's own Trailing comment, directly after it with no separator, goes
    // with it.
    assert_eq!(session.serialize(), "<root><a/></root>");
    assert_eq!(row_id(&session, "a"), a_id);
}

#[test]
fn delete_node_removes_a_trailing_comment_and_a_trailing_blank_run_after_it() {
    let text = "<root>\n  <a/>\n  <b/><!-- c -->\n\n\n  <c/>\n</root>".to_string();
    let mut session = Session::load(&text, "x.xml").unwrap();
    let a_id = row_id(&session, "a");
    let c_id = row_id(&session, "c");

    session
        .dispatch(Intent::DeleteNode(row_id(&session, "b")))
        .unwrap();

    // The Trailing comment goes with b, then the blank-line run right
    // after that comment goes too — Extent's own order (Node, Trailing
    // comment, Trailing blank lines).
    assert_eq!(session.serialize(), "<root>\n  <a/>\n  <c/>\n</root>");
    assert_eq!(row_id(&session, "a"), a_id);
    assert_eq!(row_id(&session, "c"), c_id);
}

#[test]
fn delete_node_does_not_sweep_a_comment_on_its_own_next_line() {
    let text = "<root><a/>\n<!--c--></root>".to_string();
    let mut session = Session::load(&text, "x.xml").unwrap();

    session
        .dispatch(Intent::DeleteNode(row_id(&session, "a")))
        .unwrap();

    // A line break before the comment means it is not a Trailing comment
    // at all (same check M17's own query surface uses) — it is left
    // standing, with its own row.
    assert_eq!(session.serialize(), "<root>\n<!--c--></root>");
}

#[test]
fn delete_node_does_not_sweep_a_leading_comment_of_another_node() {
    let text = "<root>\n  <!-- c -->\n  <a/>\n  <b/>\n</root>".to_string();
    let mut session = Session::load(&text, "x.xml").unwrap();

    session
        .dispatch(Intent::DeleteNode(row_id(&session, "b")))
        .unwrap();

    // The comment is a's own leading comment, not b's Trailing comment —
    // M10's own sweep is unaffected by this change.
    assert_eq!(session.serialize(), "<root>\n  <!-- c -->\n  <a/>\n</root>");
}

#[test]
fn cut_removes_the_trailing_comment_but_returns_only_the_targets_own_text() {
    let text = "<root><a/><b/><!--c--></root>".to_string();
    let mut session = Session::load(&text, "x.xml").unwrap();

    let cut = session.cut(row_id(&session, "b")).unwrap();

    assert_eq!(cut, "<b/>");
    assert_eq!(session.serialize(), "<root><a/></root>");
}

// --- Content edits after a structural edit (O41) ------------------------

/// Each structural edit leaves Node ids out of document order; every content
/// edit must still work afterwards, on a Node the first edit did not touch.
#[test]
fn every_content_edit_works_after_every_structural_edit() {
    type Edit = fn(&Session) -> Intent;
    let structural: [(&str, Edit); 7] = [
        ("InsertNode", |s| {
            Intent::InsertNode(row_id(s, "a"), InsertPosition::After, "<n/>".into())
        }),
        ("DeleteNode", |s| Intent::DeleteNode(row_id(s, "a"))),
        ("Wrap", |s| Intent::Wrap(row_id(s, "a"), "w".into())),
        ("Unwrap", |s| Intent::Unwrap(row_id(s, "b"))),
        ("Remark", |s| Intent::Remark(vec![row_id(s, "a")])),
        ("Move", |s| {
            Intent::Move(row_id(s, "a"), MoveDirection::Down)
        }),
        ("MoveTo", |s| {
            Intent::MoveTo(row_id(s, "a"), row_id(s, "z"), InsertPosition::After)
        }),
    ];
    let content: [(&str, Edit, &str); 7] = [
        (
            "EditText",
            |s| Intent::EditText(row_id(s, "words"), "new".into()),
            "<t>new</t>",
        ),
        (
            "RenameTag",
            |s| Intent::RenameTag(row_id(s, "z k=\"1\""), "y".into()),
            "<y k=\"1\"/>",
        ),
        (
            "SetAttribute",
            |s| Intent::SetAttribute(row_id(s, "z k=\"1\""), "k".into(), "2".into()),
            "<z k=\"2\"/>",
        ),
        (
            "RemoveAttribute",
            |s| Intent::RemoveAttribute(row_id(s, "z k=\"1\""), "k".into()),
            "<z/>",
        ),
        (
            "RenameAttribute",
            |s| Intent::RenameAttribute(row_id(s, "z k=\"1\""), "k".into(), "j".into()),
            "<z j=\"1\"/>",
        ),
        (
            "EditComment",
            |s| Intent::EditComment(row_id(s, " note "), " new ".into()),
            "<!-- new -->",
        ),
        (
            "EditDeclaration",
            |s| Intent::EditDeclaration(row_id(s, "<?p x?>"), "p y".into()),
            "<?p y?>",
        ),
    ];
    let text = "<r>\n  <a/>\n  <b><c/></b>\n  <z/>\n  <t>words</t>\n\n  <!-- note -->\n\n  <?p x?>\n  <z k=\"1\"/>\n</r>";
    for (first_name, first) in &structural {
        for (second_name, second, expected) in &content {
            let mut session = Session::load(text, "x.xml").unwrap();
            session
                .dispatch(Intent::ToggleCollapse(row_id(&session, "t")))
                .unwrap();
            session.dispatch(first(&session)).unwrap();
            let before = all_ids(&session);
            session
                .dispatch(second(&session))
                .unwrap_or_else(|e| panic!("{second_name} after {first_name}: {}", e.reason));
            assert!(
                session.serialize().contains(expected),
                "{second_name} after {first_name}: {}",
                session.serialize()
            );
            assert_eq!(
                all_ids(&session),
                before,
                "{second_name} after {first_name}"
            );
        }
    }
}
