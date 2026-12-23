//! Session seam integration tests (§The Session seam, Testing Decisions): a
//! good test drives the Session only, never `syntax`/`tree` internals
//! directly — those are private to the crate anyway.

use tagy_core::{Intent, LoadError, Session};

const FIXTURES: &[&str] = &[
    "basic.xml",
    "crlf.xml",
    "quoting.xml",
    "entities.xml",
    "cdata.xml",
    "declarations.xml",
];

fn fixture(name: &str) -> String {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(name);
    std::fs::read_to_string(path).expect("read fixture")
}

#[test]
fn every_fixture_loads_and_serializes_unchanged() {
    for name in FIXTURES {
        let text = fixture(name);
        let session = Session::load(&text, name).unwrap_or_else(|e| panic!("{name}: {e:?}"));
        assert_eq!(session.serialize(), text, "{name} did not round-trip");
    }
}

#[test]
fn snapshot_reports_total_row_count_regardless_of_window() {
    let text = fixture("basic.xml");
    let session = Session::load(&text, "basic.xml").unwrap();
    let full = session.snapshot(0..usize::MAX);
    let windowed = session.snapshot(0..2);
    assert_eq!(windowed.total_rows, full.total_rows);
    assert_eq!(windowed.rows.len(), 2);
}

#[test]
fn select_and_toggle_collapse_are_read_only_intents() {
    let text = fixture("basic.xml");
    let mut session = Session::load(&text, "basic.xml").unwrap();
    let before = session.snapshot(0..usize::MAX);
    let catalog_row = before
        .rows
        .iter()
        .find(|r| r.text == "catalog")
        .expect("catalog row");

    session
        .dispatch(Intent::SelectNode(catalog_row.id))
        .unwrap();
    let selection = session.snapshot(0..0).selection.expect("a selection");
    assert_eq!(selection.id, catalog_row.id);

    // "title" is mixed-content, so it's collapsed by default (§View rows and
    // collapse); toggling it should reveal its Text child as its own row.
    let title_row = before
        .rows
        .iter()
        .find(|r| r.text == "title")
        .expect("title row");
    session
        .dispatch(Intent::ToggleCollapse(title_row.id))
        .unwrap();
    let after = session.snapshot(0..usize::MAX);

    assert_eq!(
        session.serialize(),
        text,
        "collapse/selection must never touch the document"
    );
    assert!(
        after.total_rows > before.total_rows,
        "expanding title should add at least one row"
    );
}

#[test]
fn unrecognized_extension_is_a_load_error() {
    let err = Session::load("<a/>", "file.txt").unwrap_err();
    assert!(matches!(err, LoadError::UnrecognizedExtension));
}

#[test]
fn malformed_xml_waits_for_an_answer() {
    let session = Session::load("<a><b></a>", "file.xml").unwrap();
    assert!(session.snapshot(0..0).repair.is_some());
    assert_eq!(session.errors().len(), 1);
}
