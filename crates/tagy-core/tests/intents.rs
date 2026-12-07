//! M2's mutating Intents (§Edit pipeline, Testing Decisions): a good test
//! drives the Session only, never `syntax`/`tree` internals directly — those
//! are private to the crate anyway. Mirrors `tests/roundtrip.rs`'s shape.

use std::ops::Range;
use tagy_core::{Intent, Session, ViewRowKind};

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
    assert!(!err.message.is_empty());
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
    assert!(!err.message.is_empty());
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
    assert!(!err.message.is_empty());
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
    assert!(new_text.contains("<a single=\"value\" double=\"value\" extra=\"val\"/>"));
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
    assert!(new_text.contains("<a single=\"value\" double=\"newval\"/>"));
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
    assert!(!err.message.is_empty());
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
    assert!(!err.message.is_empty());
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
    assert!(!err.message.is_empty());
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
    assert!(!err.message.is_empty());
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
    assert!(!err.message.is_empty());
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
    assert!(new_text.contains("<a solo=\"value\" double=\"value\"/>"));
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
    assert!(!err.message.is_empty());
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
    assert!(!err.message.is_empty());
    assert_eq!(session.serialize(), text);
}
