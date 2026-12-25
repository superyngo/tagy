//! **Lint** (M31): the rule for duplicate IDs, the marks of the rows, and the
//! **Problems list**.

use tagy_core::{Intent, NodeId, Reason, Session, Severity, Snapshot};

fn load(xml: &str) -> Session {
    Session::load(xml, "a.xml").expect("opens")
}

fn checked(xml: &str) -> Session {
    let mut session = load(xml);
    send(&mut session, Intent::Lint);
    session
}

#[track_caller]
fn send(session: &mut Session, intent: Intent) {
    session.dispatch(intent).expect("does it");
}

fn all(session: &Session) -> Snapshot {
    session.snapshot(0..usize::MAX)
}

/// The Node of the first row that starts with `text`.
#[track_caller]
fn node(session: &Session, text: &str) -> NodeId {
    let rows = all(session).rows;
    let row = rows.iter().find(|row| row.text.starts_with(text));
    row.unwrap_or_else(|| panic!("no row {text}")).id
}

/// The messages, in the order of the list.
fn messages(session: &Session) -> Vec<String> {
    let list = session.problems(0..usize::MAX);
    assert_eq!(list.len(), all(session).problems.total);
    list.iter().map(|p| p.message.to_string()).collect()
}

/// The rows with a mark.
fn marked(session: &Session) -> Vec<String> {
    let rows = all(session).rows.into_iter();
    rows.filter(|row| row.problem == Some(Severity::Warning))
        .map(|row| row.text)
        .collect()
}

#[test]
fn an_id_that_others_have_too() {
    let session = checked("<r id='x'><a id='y'/><b><c id='x'/></b><d xml:id='x'/><e id='y'/></r>");
    let expected = [
        ("x", 1, 3),
        ("y", 1, 2),
        ("x", 2, 3),
        ("x", 3, 3),
        ("y", 2, 2),
    ];
    let expected =
        expected.map(|(id, nth, of)| format!("the ID '{id}' is not unique ({nth} of {of})"));
    assert_eq!(messages(&session), expected);
    let list = session.problems(1..3);
    assert_eq!(list.len(), 2);
    assert_eq!(list[0].node, node(&session, "a"));
    assert_eq!(list[0].severity, Severity::Warning);
    assert_eq!(list[0].message, Reason::DuplicateId("y".into(), 1, 2));
    assert_eq!(marked(&session).len(), 5);
    assert_eq!(session.problems(5..9), []);
    #[allow(clippy::reversed_empty_ranges)]
    let backwards = session.problems(4..2);
    assert_eq!(backwards, []);
}

#[test]
fn what_is_no_duplicate() {
    for xml in [
        "<r/>",
        "<r id='a'><a id='b'/></r>",
        "<r><a id='A'/><a id='a'/></r>",
        "<r><a id='a'/><a id='a '/></r>",
        "<r><a id=''/><a id=''/></r>",
        "<r><a id='a' xml:id='a'/></r>",
        "<r><a ID='a'/><a ID='a'/></r>",
        "<r><a n:id='a'/><a n:id='a'/></r>",
        "<r><a id='a'/><!--<a id='a'/>--><![CDATA[<a id='a'/>]]></r>",
    ] {
        let session = checked(xml);
        assert_eq!(messages(&session), [""; 0], "{xml}");
        assert_eq!(marked(&session), [""; 0], "{xml}");
    }
}

#[test]
fn an_element_with_two_ids_can_have_two_problems() {
    let session = checked("<r><a id='x' xml:id='y'/><b id='y'/><c id='x'/></r>");
    assert_eq!(session.problems(0..9).len(), 4);
    assert_eq!(
        session.problems(0..1)[0].node,
        session.problems(1..2)[0].node
    );
    assert_eq!(marked(&session).len(), 3);
}

#[test]
fn a_check_is_due_after_opening_and_after_each_change() {
    let mut session = load("<r><a id='1'/><b id='1'/></r>");
    let due = |session: &Session| all(session).problems.check_due;
    assert!(due(&session));
    assert_eq!(all(&session).problems.total, 0);
    send(&mut session, Intent::Lint);
    assert!(!due(&session));

    let b = node(&session, "b");
    send(&mut session, Intent::SelectNode(b));
    send(&mut session, Intent::CollapseAll);
    send(&mut session, Intent::Search("a".into()));
    assert!(!due(&session), "the document is the same");
    assert!(session
        .dispatch(Intent::DeleteNode(node(&session, "r")))
        .is_err());
    assert!(!due(&session), "refused");

    let new_id = Intent::SetAttribute(b, "id".into(), "2".into());
    for (intent, after) in [(new_id, 0), (Intent::Undo, 2), (Intent::Redo, 0)] {
        let before = messages(&session);
        send(&mut session, intent);
        assert!(due(&session));
        assert_eq!(messages(&session), before, "the last result stays");
        send(&mut session, Intent::Lint);
        assert!(!due(&session));
        assert_eq!(messages(&session).len(), after);
    }
}

#[test]
fn what_is_typed_counts_when_it_is_applied() {
    let xml = "<r><a id='1'/><b id='2'/></r>";
    let mut session = checked(xml);
    let at = xml.find('2').expect("there");
    send(&mut session, Intent::ShowRaw);
    send(&mut session, Intent::EditBuffer(at..at + 1, "1".into()));
    assert!(!all(&session).problems.check_due);
    send(&mut session, Intent::Lint);
    assert_eq!(all(&session).problems.total, 0);
    assert!(all(&session).raw.expect("shown").changed);
    send(&mut session, Intent::Apply);
    assert!(all(&session).problems.check_due);
    send(&mut session, Intent::Lint);
    assert_eq!(all(&session).problems.total, 2);
}

#[test]
fn a_repair_comes_first() {
    let mut session = load("<r><a id='1'><b id='1'/></r>");
    assert!(all(&session).repair.is_some());
    assert!(!all(&session).problems.check_due);
    send(&mut session, Intent::AcceptRepair);
    assert!(all(&session).problems.check_due);
    send(&mut session, Intent::Lint);
    assert_eq!(messages(&session).len(), 2);
}

#[test]
fn a_check_changes_nothing_else() {
    let xml = "<r>\n  <a id='1'/>\n  <b id='1'/>\n</r>";
    let mut session = load(xml);
    let (a, b) = (node(&session, "a"), node(&session, "b"));
    send(&mut session, Intent::SelectNode(a));
    send(&mut session, Intent::SelectTo(b));
    let before = all(&session);
    send(&mut session, Intent::Lint);
    let after = all(&session);
    assert_eq!(session.serialize(), xml);
    assert_eq!(after.selection, before.selection, "several stay selected");
    assert!(after.selection.expect("selected").several.is_some());
    assert!(!after.can_undo && !after.can_redo && !after.unsaved);

    // What was undone can still be done again.
    send(&mut session, Intent::DeleteNode(a));
    send(&mut session, Intent::Undo);
    send(&mut session, Intent::Lint);
    assert!(all(&session).can_redo && !all(&session).unsaved);
}

#[test]
fn a_closed_row_has_the_mark_of_what_is_inside() {
    let mut session = checked("<r><a><b><c id='1'/></b></a><d><e id='1'/></d><f/></r>");
    assert_eq!(marked(&session), ["c id=\"1\"", "e id=\"1\""]);
    let (a, r) = (node(&session, "a"), node(&session, "r"));
    send(&mut session, Intent::ToggleCollapse(a));
    assert_eq!(marked(&session), ["a", "e id=\"1\""]);
    send(&mut session, Intent::ToggleCollapse(r));
    assert_eq!(marked(&session), ["r"]);
}

#[test]
fn selecting_an_entry_shows_its_node() {
    let mut session = checked("<r><a><b><c id='1'/></b></a><d id='1'/><z/></r>");
    let c = node(&session, "c");
    send(&mut session, Intent::CollapseAll);
    send(&mut session, Intent::SelectProblem(0));
    let selection = all(&session).selection.expect("selected");
    assert_eq!(selection.id, c);
    assert!(selection.row.is_some());
    assert_eq!(all(&session).problems.current, Some(0));

    send(&mut session, Intent::Search("z".into()));
    send(&mut session, Intent::ToggleFilter);
    assert_eq!(all(&session).problems.current, None);
    send(&mut session, Intent::SelectProblem(0));
    let selection = all(&session).selection.expect("selected");
    assert_eq!((selection.id, selection.row.is_some()), (c, true));
    send(&mut session, Intent::SelectProblem(1));
    assert_eq!(all(&session).problems.current, Some(1));
    assert!(session.dispatch(Intent::SelectProblem(2)).is_err());
}

#[test]
fn an_entry_of_a_node_that_is_gone() {
    let mut session = checked("<r><a id='1'/><b id='1'/></r>");
    let a = node(&session, "a");
    send(&mut session, Intent::DeleteNode(a));
    let refusal = session
        .dispatch(Intent::SelectProblem(0))
        .expect_err("gone");
    assert_eq!(refusal.reason, Reason::NoSuchNode);
    let b = node(&session, "b");
    send(&mut session, Intent::SelectProblem(1));
    assert_eq!(all(&session).selection.expect("selected").id, b);
}

/// `cargo test --release -p tagy-core --test lint -- --ignored --nocapture`
#[test]
#[ignore = "slow; for its times"]
fn a_check_of_10_mb() {
    for (kind, same) in [
        ("no ID", 0),
        ("all differ", 1),
        ("each twice", 2),
        ("all the same", usize::MAX),
    ] {
        let mut xml = String::from("<r>\n");
        for i in 0.. {
            if xml.len() > 10_000_000 {
                break;
            }
            let name = if same == 0 { "n" } else { "id" };
            let id = i / same.max(1);
            xml += &format!("  <b {name}=\"n{id}\"><t>x{i}</t></b>\n");
        }
        xml += "</r>\n";
        let mut session = load(&xml);
        let mut time = |intent: fn() -> Intent| {
            let mut times: Vec<_> = (0..15)
                .map(|_| {
                    let start = std::time::Instant::now();
                    let _ = session.dispatch(intent());
                    session.snapshot(0..50);
                    session.problems(0..50);
                    start.elapsed()
                })
                .collect();
            times.sort();
            (times[7], times[14])
        };
        println!(
            "{kind}: check {:?}, select the last {:?} (median, worst)",
            time(|| Intent::Lint),
            time(|| Intent::SelectProblem(270_000)),
        );
    }
}
