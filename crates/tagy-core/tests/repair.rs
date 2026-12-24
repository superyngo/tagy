//! M26: files that are not well-formed. Drives the Session only.

use tagy_core::{Intent, RepairPane, RepairRow, Session};

fn open(text: &str) -> Session {
    Session::load(text, "x.xml").expect("opens")
}

fn put(session: &mut Session, intent: Intent) {
    if let Err(refusal) = session.dispatch(intent) {
        panic!("{}", refusal.reason);
    }
}

fn repair(session: &Session) -> RepairPane {
    let repair = session.snapshot(0..usize::MAX).repair;
    repair.unwrap_or_else(|| {
        panic!(
            "no Repair for {:?}: {:?}",
            session.serialize(),
            session.errors()
        )
    })
}

/// The rows as they are drawn in the plan: `✖ 4:12 …`, `- 4 …`, `+ 4 …`.
fn shown(repair: &RepairPane) -> Vec<String> {
    (repair.rows.iter())
        .map(|row| match row {
            RepairRow::Error(e) => format!("✖ {}:{} {}", e.line, e.column, e.reason),
            RepairRow::Old { line, text, .. } => format!("- {line} {text}"),
            RepairRow::New { line, text, .. } => format!("+ {line} {text}"),
        })
        .collect()
}

/// Errors as `column message`; the text has one line.
fn check(text: &str, errors: &[&str], repaired: &str) {
    let mut session = open(text);
    let found: Vec<_> = (session.errors().iter())
        .map(|error| format!("{} {}", error.column, error.reason))
        .collect();
    assert_eq!(found, errors, "{text}");
    assert_eq!(repair(&session).errors, errors.len());
    assert!(repair(&session).loading);
    put(&mut session, Intent::AcceptRepair);
    assert_eq!(session.serialize(), repaired);
}

// --- What is proposed -------------------------------------------------------

#[test]
fn every_kind_of_error_with_a_sure_fix() {
    let no_eq = "expected '=' in attribute";
    let quote = "attribute value must be quoted";
    let open_quote = "unterminated attribute value";
    let amp = "write & as &amp;";
    let lt = "write < as &lt;";
    let dashes = "a comment cannot contain -- or end in -";
    let twice = "attribute 'k' appears more than once";
    let space = "missing whitespace before the next attribute";
    let bad_ref = "character reference does not resolve to a legal XML character";
    let bad_char = "character not allowed in XML";
    let at = |column: usize, message: &str| format!("{column} {message}");
    for (text, errors, repaired) in [
        // End tags.
        (
            "<a><b>x</a>",
            vec!["4 <b> has no end tag".into()],
            "<a><b>x</b></a>",
        ),
        (
            "<a><b>x ",
            vec!["1 <a> has no end tag".into(), "4 <b> has no end tag".into()],
            "<a><b>x</b></a> ",
        ),
        (
            "<a>x</b></a>",
            vec!["5 end tag </b> does not match any open element".into()],
            "<a>x</a>",
        ),
        ("<a/></b >", vec!["5 </b > closes nothing".into()], "<a/>"),
        ("</b><a/>", vec!["1 </b> closes nothing".into()], "<a/>"),
        (
            "<Ab></ab>",
            vec!["5 end tag </ab> does not match any open element".into()],
            "<Ab></Ab>",
        ),
        (
            "<r><title>x</titel>y</r>",
            vec!["12 end tag </titel> does not match any open element".into()],
            "<r><title>x</title>y</r>",
        ),
        (
            "<a><b></b</a>",
            vec!["10 unterminated end tag".into()],
            "<a><b></b></a>",
        ),
        (
            "<a><b k='1'<c/></b></a>",
            vec!["12 unterminated start tag".into()],
            "<a><b k='1'><c/></b></a>",
        ),
        (
            "<a",
            vec![
                "1 <a> has no end tag".into(),
                "3 unterminated start tag".into(),
            ],
            "<a></a>",
        ),
        // Attributes.
        (
            "<a k=1 j=x/y>&amp;</a>",
            vec![at(6, quote), at(10, quote)],
            "<a k=\"1\" j=\"x/y\">&amp;</a>",
        ),
        ("<a k=x&y/>", vec![at(6, quote)], "<a k=\"x&amp;y\"/>"),
        ("<a k= />", vec![at(7, quote)], "<a k= \"\"/>"),
        ("<a on k='1'/>", vec![at(7, no_eq)], "<a on=\"on\" k='1'/>"),
        ("<a on/>", vec![at(6, no_eq)], "<a on=\"on\"/>"),
        (
            "<a k='1' k='2&' j=''/>",
            vec![at(10, twice)],
            "<a k='1' j=''/>",
        ),
        ("<a k='1'j='2'/>", vec![at(9, space)], "<a k='1' j='2'/>"),
        (
            "<a k=\"1>x<b j=\"2\"/></a>",
            vec![at(6, open_quote)],
            "<a k=\"1\">x<b j=\"2\"/></a>",
        ),
        (
            "<a><b k='1/></a>",
            vec![at(9, open_quote)],
            "<a><b k='1'/></a>",
        ),
        (
            "<a k='1 > 0 < 2'/>",
            vec![at(13, lt)],
            "<a k='1 > 0 &lt; 2'/>",
        ),
        // Characters.
        (
            "<a>x & y &b; &#x0; &#65;</a>",
            vec![at(6, amp), at(14, bad_ref)],
            "<a>x &amp; y &b; &amp;#x0; &#65;</a>",
        ),
        (
            "<a k='&'>1 < 2</a>",
            vec![at(7, amp), at(12, lt)],
            "<a k='&amp;'>1 &lt; 2</a>",
        ),
        (
            "<a>]]></a>",
            vec![at(4, "write ]]> as ]]&gt;")],
            "<a>]]&gt;</a>",
        ),
        (
            "<a>\u{1}é\u{b}</a>",
            vec![at(4, bad_char), at(6, bad_char)],
            "<a>é</a>",
        ),
        (
            "<a><!-- x -- y ---></a>",
            vec![at(11, dashes), at(16, dashes)],
            "<a><!-- x - - y - --></a>",
        ),
        ("<a><!-----></a>", vec![at(8, dashes)], "<a><!--- --></a>"),
        // Before the root.
        (
            " <?xml version='1.0'?><a/>",
            vec!["1 nothing can stand before the XML declaration, not even a space".into()],
            "<?xml version='1.0'?><a/>",
        ),
        (
            "<!doctype a><a/>",
            vec!["1 write <!DOCTYPE in capitals".into()],
            "<!DOCTYPE a><a/>",
        ),
    ] {
        let errors: Vec<&str> = errors.iter().map(String::as_str).collect();
        check(text, &errors, repaired);
    }
}

#[test]
fn an_error_without_a_sure_fix_opens_the_text_at_once() {
    for (text, line, column) in [
        ("", 1, 1),
        ("  \n", 2, 1),
        ("just text", 1, 1),
        ("<a/>\n<b/>", 2, 1),
        ("<a/>x", 1, 5),
        ("<a>\n<!-- x</a>", 2, 1),
        ("<a><![CDATA[x</a>", 1, 4),
        ("<a><?p x</a>", 1, 4),
        ("<!DOCTYPE a [<a/>", 1, 1),
        ("<a 1='x'/>", 1, 4),
        ("<a><?xml version='1.0'?></a>", 1, 9),
    ] {
        let mut session = open(text);
        let snapshot = session.snapshot(0..9);
        assert!(snapshot.repair.is_none(), "{text:?}");
        let raw = snapshot.raw.expect("the text");
        assert!(!raw.has_tree && !raw.changed && !snapshot.unsaved);
        let errors = session.errors();
        assert_eq!(
            (errors[0].line, errors[0].column),
            (line, column),
            "{text:?}"
        );
        assert_eq!(raw.caret_line, line - 1);
        assert_eq!(raw.lines[line - 1].error.as_ref(), Some(&errors[0].reason));
        assert!(session.dispatch(Intent::ShowTree).is_err());
        assert!(session.dispatch(Intent::Apply).is_err());
        // Written by hand.
        put(
            &mut session,
            Intent::EditBuffer(0..text.len(), "<a/>".into()),
        );
        assert_eq!(session.serialize(), text);
        put(&mut session, Intent::Apply);
        put(&mut session, Intent::ShowTree);
        let snapshot = session.snapshot(0..9);
        assert_eq!(
            (session.serialize().as_str(), snapshot.total_rows),
            ("<a/>", 1)
        );
        assert!(snapshot.unsaved && !snapshot.can_undo);
    }
}

// --- What is shown ------------------------------------------------------------

#[test]
fn each_error_comes_with_its_lines() {
    let session = open(
        "<notes>\n  <p class=intro>Draft</p>\n  <p>Hello <b>world</p>\r\n  <i>1 & 2 & 3</i>\n  <x>\n    <y/>\n</notes>\n",
    );
    let rows = [
        "✖ 2:12 attribute value must be quoted",
        "- 2   <p class=intro>Draft</p>",
        "+ 2   <p class=\"intro\">Draft</p>",
        "✖ 3:12 <b> has no end tag",
        "- 3   <p>Hello <b>world</p>",
        "+ 3   <p>Hello <b>world</b></p>",
        "✖ 4:8 write & as &amp;",
        "✖ 4:12 write & as &amp;",
        "- 4   <i>1 & 2 & 3</i>",
        "+ 4   <i>1 &amp; 2 &amp; 3</i>",
        // The change is not where the error is.
        "✖ 5:3 <x> has no end tag",
        "- 6     <y/>",
        "+ 6     <y/></x>",
    ];
    let pane = repair(&session);
    assert_eq!(shown(&pane), rows);
    assert_eq!((pane.total_rows, pane.errors), (rows.len(), 5));
    for start in 0..=rows.len() + 1 {
        for len in 0..4 {
            let part = session.snapshot(start..start + len).repair.unwrap();
            let end = (start + len).min(rows.len());
            assert_eq!(shown(&part), rows[start.min(end)..end]);
        }
    }
}

#[test]
fn what_changes_in_a_line_is_marked() {
    let long = "x".repeat(200);
    for (text, old, new) in [
        (
            "<a k=v><b></a>".to_string(),
            vec!["v"],
            vec!["\"v\"", "</b>"],
        ),
        (format!("<a>{long}é&é{long}</a>"), vec!["&"], vec!["&amp;"]),
        (
            "<a k='1'\n k='2'>é&</a>".into(),
            vec![" k='2'", "&"],
            vec!["&amp;"],
        ),
    ] {
        let mut found = (Vec::new(), Vec::new());
        let pane = repair(&open(&text));
        for row in &pane.rows {
            let (into, text, changed) = match row {
                RepairRow::Error(_) => continue,
                RepairRow::Old { text, changed, .. } => (&mut found.0, text, changed),
                RepairRow::New { text, changed, .. } => (&mut found.1, text, changed),
            };
            into.extend(changed.iter().map(|place| &text[place.clone()]));
        }
        assert_eq!(found, (old, new), "{text}");
    }
}

#[test]
fn line_numbers_follow_a_line_break_that_goes() {
    let session = open("\n\n<?xml version='1.0'?>\n<a>&</a>");
    assert_eq!(
        shown(&repair(&session)),
        [
            "✖ 1:1 nothing can stand before the XML declaration, not even a space",
            "- 1 ",
            "- 2 ",
            "- 3 <?xml version='1.0'?>",
            "+ 1 <?xml version='1.0'?>",
            "✖ 4:4 write & as &amp;",
            "- 4 <a>&</a>",
            "+ 2 <a>&amp;</a>",
        ]
    );
}

#[test]
fn a_long_line_is_cut_around_each_change() {
    let far = "é".repeat(500);
    let session = open(&format!("<a>{far}&{far}&&{far}</a>"));
    let rows = shown(&repair(&session));
    let around = "é".repeat(20);
    let expected = [
        "✖ 1:504 write & as &amp;".to_string(),
        format!("- 1 …{around}&{around}…"),
        format!("+ 1 …{around}&amp;{around}…"),
        "✖ 1:1005 write & as &amp;".to_string(),
        "✖ 1:1006 write & as &amp;".to_string(),
        format!("- 1 …{around}&&{around}…"),
        format!("+ 1 …{around}&amp;&amp;{around}…"),
    ];
    assert_eq!(rows, expected);

    // Many close to each other: still in pieces, with nothing left out.
    let session = open(&format!("<a>{}</a>", "x & ".repeat(5000)));
    let pane = repair(&session);
    let old: String = (pane.rows.iter())
        .filter_map(|row| match row {
            RepairRow::Old { text, .. } => Some(text.trim_matches('…')),
            _ => None,
        })
        .collect();
    assert_eq!(old, session.serialize());
    let longest = shown(&pane).iter().map(String::len).max().unwrap();
    assert!(longest < 400, "a row of {longest} bytes");
}

// --- Accept and decline ---------------------------------------------------------

const BROKEN: &str = "<r>\n  <a>1 & 2</a>\n  <b>\n</r>\n";
const REPAIRED: &str = "<r>\n  <a>1 &amp; 2</a>\n  <b></b>\n</r>\n";

#[test]
fn nothing_else_happens_while_it_waits() {
    let mut session = open(BROKEN);
    let snapshot = session.snapshot(0..99);
    assert!(snapshot.rows.is_empty() && snapshot.raw.is_none());
    for intent in [
        Intent::ShowRaw,
        Intent::ShowTree,
        Intent::Undo,
        Intent::Apply,
    ] {
        let refusal = session.dispatch(intent).unwrap_err();
        assert_eq!(
            refusal.reason.to_string(),
            "accept or decline the changes first"
        );
    }
    assert_eq!(session.serialize(), BROKEN);
    let mut session = open("<a/>");
    assert!(session.dispatch(Intent::AcceptRepair).is_err());
    assert!(session.dispatch(Intent::DeclineRepair).is_err());
}

#[test]
fn accepting_after_opening_gives_an_unsaved_tree() {
    let mut session = open(BROKEN);
    assert!(!session.snapshot(0..0).unsaved);
    put(&mut session, Intent::AcceptRepair);
    let snapshot = session.snapshot(0..99);
    assert_eq!(session.serialize(), REPAIRED);
    assert_eq!(snapshot.total_rows, 3);
    assert!(snapshot.raw.is_none() && snapshot.repair.is_none());
    assert!(snapshot.unsaved && !snapshot.can_undo);
    assert_eq!(session.errors(), []);
    session.mark_saved();
    assert!(!session.snapshot(0..0).unsaved);
}

#[test]
fn declining_after_opening_shows_the_text_and_its_errors() {
    let mut session = open(BROKEN);
    put(&mut session, Intent::DeclineRepair);
    let snapshot = session.snapshot(0..99);
    let raw = snapshot.raw.expect("the text");
    assert!(!raw.has_tree && !raw.changed && !snapshot.unsaved);
    assert_eq!(raw.caret, BROKEN.find('&').unwrap());
    let marked = |session: &Session| -> Vec<usize> {
        let raw = session.snapshot(0..99).raw.unwrap();
        let lines = raw.lines.iter().enumerate();
        lines
            .filter(|(_, l)| l.error.is_some())
            .map(|(i, _)| i)
            .collect()
    };
    assert_eq!(marked(&session), [1, 2]);

    // The marks stay with their lines, also through undo.
    put(&mut session, Intent::EditBuffer(3..3, "\n<c/>".into()));
    assert_eq!(marked(&session), [2, 3]);
    put(&mut session, Intent::Undo);
    assert_eq!(marked(&session), [1, 2]);
    put(&mut session, Intent::EditBuffer(3..3, "x".into()));
    put(&mut session, Intent::Cancel);
    assert_eq!(marked(&session), [1, 2]);

    // The same question again.
    put(&mut session, Intent::Apply);
    assert!(repair(&session).loading);
    put(&mut session, Intent::AcceptRepair);
    let raw = session.snapshot(0..99).raw.expect("still the text");
    assert!(raw.has_tree && raw.lines.iter().all(|line| line.error.is_none()));
    assert_eq!(session.serialize(), REPAIRED);
}

#[test]
fn an_apply_that_does_not_parse_asks_and_can_be_undone() {
    let mut session = open(REPAIRED);
    put(&mut session, Intent::ShowRaw);
    put(
        &mut session,
        Intent::EditBuffer(0..REPAIRED.len(), BROKEN.into()),
    );
    let caret = BROKEN.find("<b>").unwrap();
    put(&mut session, Intent::MoveCaret(caret));
    put(&mut session, Intent::Apply);
    assert!(!repair(&session).loading);
    assert_eq!(session.serialize(), REPAIRED);
    put(&mut session, Intent::DeclineRepair);
    let raw = session.snapshot(0..99).raw.unwrap();
    assert!(raw.changed && raw.has_tree);
    assert_eq!(session.raw_text(0..raw.len), Some(BROKEN));

    // What was typed can still be taken back.
    put(&mut session, Intent::Undo);
    assert_eq!(session.raw_text(0..REPAIRED.len()), Some(REPAIRED));
    let x = REPAIRED.find("1 ").unwrap();
    put(&mut session, Intent::EditBuffer(x..x + 1, "<i>1".into()));
    let caret = REPAIRED.find("<b>").unwrap() + 3;
    put(&mut session, Intent::MoveCaret(caret));
    put(&mut session, Intent::Apply);
    put(&mut session, Intent::AcceptRepair);
    let accepted = REPAIRED.replace("1 &amp; 2", "<i>1 &amp; 2</i>");
    assert_eq!(session.serialize(), accepted);
    let raw = session.snapshot(0..0).raw.unwrap();
    assert_eq!(raw.caret, accepted.find("<b>").unwrap());
    put(&mut session, Intent::Undo);
    assert_eq!(session.serialize(), REPAIRED);
    assert!(!session.snapshot(0..0).can_undo);
}

#[test]
fn the_caret_inside_something_taken_out_goes_to_its_place() {
    let mut session = open("<r>x</r>");
    put(&mut session, Intent::ShowRaw);
    put(&mut session, Intent::EditBuffer(8..8, "</stray>".into()));
    put(&mut session, Intent::MoveCaret(15));
    put(&mut session, Intent::Apply);
    put(&mut session, Intent::AcceptRepair);
    assert_eq!(session.serialize(), "<r>x</r>");
    assert_eq!(session.snapshot(0..0).raw.unwrap().caret, 8);
}

// --- Every proposal parses --------------------------------------------------------

/// Opens it, and accepts what is proposed. Whether there was something.
fn survives(text: &str) -> bool {
    let mut session = open(text);
    let errors = session.errors();
    if errors.is_empty() {
        return true;
    }
    let sorted = errors
        .windows(2)
        .all(|two| (two[0].line, two[0].column) <= (two[1].line, two[1].column));
    assert!(sorted, "{text}");
    if session.snapshot(0..usize::MAX).repair.is_none() {
        put(&mut session, Intent::MoveCaret(0));
        return false;
    }
    put(&mut session, Intent::AcceptRepair);
    let repaired = open(&session.serialize());
    assert_eq!(repaired.errors(), [], "{text}");
    true
}

const FIXTURES: [&str; 6] = [
    include_str!("fixtures/basic.xml"),
    include_str!("fixtures/crlf.xml"),
    include_str!("fixtures/quoting.xml"),
    include_str!("fixtures/entities.xml"),
    include_str!("fixtures/cdata.xml"),
    include_str!("fixtures/declarations.xml"),
];

#[test]
fn any_character_can_be_missing_or_wrong() {
    let (mut all, mut proposed) = (0, 0);
    for text in FIXTURES {
        for (at, c) in text.char_indices() {
            for new in ["", "<", ">", "&", "\"", "/", "-", " "] {
                let broken = format!("{}{new}{}", &text[..at], &text[at + c.len_utf8()..]);
                all += 1;
                proposed += usize::from(survives(&broken));
            }
        }
    }
    eprintln!("{proposed} of {all} parse or get a proposal");
    assert!(proposed * 10 > all * 7);
}

/// The W3C files that are not well-formed. Needs `spike/corpus/xml/`
/// (`spike/corpus/fetch.sh`); not part of the default test run.
#[test]
#[ignore]
fn conformance_files_that_are_not_well_formed() {
    #[derive(serde::Deserialize)]
    struct Entry {
        path: String,
        #[serde(rename = "type")]
        typ: String,
    }
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../spike/corpus/xml");
    let manifest = std::fs::read_to_string(root.join("manifest.json"))
        .expect("run spike/corpus/fetch.sh first");
    let manifest: Vec<Entry> = serde_json::from_str(&manifest).expect("a list");
    let (mut errors, mut proposed) = (0, 0);
    for entry in manifest.iter().filter(|entry| entry.typ == "not-wf") {
        let bytes = std::fs::read(root.join("xmlconf/xmlconf").join(&entry.path));
        let Some(text) = bytes.ok().and_then(|bytes| String::from_utf8(bytes).ok()) else {
            continue;
        };
        if open(&text).errors().is_empty() {
            continue;
        }
        errors += 1;
        proposed += usize::from(survives(&text));
    }
    println!("{proposed} of {errors} files with errors get a proposal");
    assert!(errors > 0);
}
