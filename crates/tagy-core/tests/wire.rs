//! What a host in another language sends and gets survives JSON and back.

use serde::de::DeserializeOwned;
use serde::Serialize;
use serde_json::Value;
use tagy_core::{
    InsertPosition, Intent, MoveDirection, Reason, Refusal, ResourceError, Session, Snapshot,
};

/// Returns the JSON, after checking that reading it gives the same again.
#[track_caller]
fn survives<T: Serialize + DeserializeOwned>(value: &T) -> Value {
    let json = serde_json::to_value(value).expect("writes");
    let back: T = serde_json::from_value(json.clone()).expect("reads");
    assert_eq!(serde_json::to_value(&back).expect("writes"), json);
    json
}

#[test]
fn every_intent() {
    let session = Session::load("<a/>", "a.xml").expect("loads");
    let id = session.snapshot(0..1).rows[0].id;
    let s = || "x".to_string();
    let intents = [
        Intent::SelectNode(id),
        Intent::ExtendSelection(MoveDirection::Up),
        Intent::SelectTo(id),
        Intent::ToggleCollapse(id),
        Intent::ExpandAll,
        Intent::CollapseAll,
        Intent::ExpandLevel(id),
        Intent::CollapseLevel(id),
        Intent::EditText(id, s()),
        Intent::RenameTag(id, s()),
        Intent::SetAttribute(id, s(), s()),
        Intent::RemoveAttribute(id, s()),
        Intent::RenameAttribute(id, s(), s()),
        Intent::EditComment(id, s()),
        Intent::EditDeclaration(id, s()),
        Intent::InsertNode(id, InsertPosition::Before, s()),
        Intent::InsertNode(id, InsertPosition::After, s()),
        Intent::InsertNode(id, InsertPosition::Inside, s()),
        Intent::DeleteNode(id),
        Intent::Wrap(id, s()),
        Intent::Unwrap(id),
        Intent::Remark(vec![id]),
        Intent::Unremark(id),
        Intent::Move(id, MoveDirection::Up),
        Intent::Move(id, MoveDirection::Down),
        Intent::MoveTo(id, id, InsertPosition::After),
        Intent::FormatDocument,
        Intent::Format(id),
        Intent::Undo,
        Intent::Redo,
        Intent::Search(s()),
        Intent::NextMatch,
        Intent::PreviousMatch,
        Intent::ToggleFilter,
        Intent::ToggleComments,
        Intent::ShowRaw,
        Intent::ShowTree,
        Intent::EditBuffer(1..2, s()),
        Intent::MoveCaret(1),
        Intent::Apply,
        Intent::Cancel,
        Intent::AcceptRepair,
        Intent::DeclineRepair,
        Intent::ToggleWhitespace,
        Intent::Lint,
        Intent::SelectProblem(1),
        Intent::ResourceLoaded(s(), Ok(vec![1])),
        Intent::ResourceLoaded(s(), Err(ResourceError::NoFiles)),
    ];
    for intent in &intents {
        survives(intent);
    }
    survives(&Refusal {
        reason: Reason::AtLine(1, Box::new(Reason::BadName(s()))),
    });
}

/// Every kind of **Detail panel**, row, **Raw pane** and **Repair**.
#[test]
fn every_kind_of_snapshot() {
    let xml = "<?xml version=\"1.0\"?>\n<!DOCTYPE r>\n<r k=\"v\"><a/><!--t-->\n  <!--c--><![CDATA[d]]>text<?p q?></r>";
    let mut session = Session::load(xml, "a.xml").expect("loads");
    let mut seen = Vec::new();
    let mut check = |snapshot: Snapshot| seen.push(survives(&snapshot).to_string());

    session
        .dispatch(Intent::Search("t".into()))
        .expect("searches");
    let mut row = 0;
    while let Some(next) = session.snapshot(row..row + 1).rows.first() {
        let (id, closed) = (next.id, next.fold.is_some() && row > 0);
        session.dispatch(Intent::SelectNode(id)).expect("selects");
        if closed || next.text.starts_with("<r") {
            session
                .dispatch(Intent::ToggleCollapse(id))
                .expect("toggles");
        }
        check(session.snapshot(0..100));
        row += 1;
    }
    session.dispatch(Intent::ShowRaw).expect("shows");
    check(session.snapshot(0..100));

    let mut twice = Session::load("<r><a id='1'/><a id='1'/></r>", "a.xml").expect("loads");
    twice.dispatch(Intent::Lint).expect("checks");
    check(twice.snapshot(0..100));
    survives(&twice.problems(0..1));

    let mut broken = Session::load("<a><b></a>", "a.xml").expect("opens");
    check(broken.snapshot(0..100));
    broken.dispatch(Intent::DeclineRepair).expect("declines");
    check(broken.snapshot(0..100));

    let all = seen.concat();
    for part in [
        "\"Element\":{",
        "\"Text\":{",
        "\"Comment\":{",
        "\"Declaration\":{",
        "\"cdata\":true",
        "\"trailing_comment\":{",
        "\"search\":{",
        "\"raw\":{",
        "\"repair\":{",
        "\"Error\":{",
        "\"Old\":{",
        "\"New\":{",
        "\"error\":{",
        "\"Expanded\"",
        "\"Collapsed\"",
        "\"problem\":\"Warning\"",
    ] {
        assert!(all.contains(part), "no {part}");
    }
}
