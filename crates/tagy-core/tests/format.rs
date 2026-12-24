//! M30: **Format**. Drives the Session only.

use tagy_core::{Fold, FormatStyle, Intent, MoveDirection, NodeId, Reason, Session, ViewRow};

fn load(text: &str) -> Session {
    Session::load(text, "x.xml").expect("well-formed")
}

fn rows(session: &Session) -> Vec<ViewRow> {
    session.snapshot(0..usize::MAX).rows
}

fn id(session: &Session, text: &str) -> NodeId {
    let found = rows(session).into_iter().find(|r| r.text == text);
    found.unwrap_or_else(|| panic!("no row {text:?}")).id
}

fn refused(session: &mut Session, intent: Intent) -> Reason {
    session.dispatch(intent).expect_err("refused").reason
}

/// The text without any white space.
fn letters(text: &str) -> String {
    text.split_whitespace().collect()
}

/// Formats the document, and checks what must hold for every one.
#[track_caller]
fn formatted(text: &str) -> String {
    let mut session = load(text);
    session.dispatch(Intent::ExpandAll).unwrap();
    let markup = |session: &Session| -> Vec<_> {
        let rows = rows(session).into_iter();
        // A space that becomes a line break loses its row.
        rows.filter(|r| !r.text.trim().is_empty())
            .map(|r| (r.id, r.depth, letters(&r.text), r.fold))
            .collect()
    };
    let before = (markup(&session), format!("{:?}", rows(&session)));
    let result = session.dispatch(Intent::FormatDocument);
    let after = session.serialize();
    assert_eq!(result.is_err(), after == text, "{text:?}: {result:?}");
    assert_eq!(session.snapshot(0..0).can_undo, result.is_ok());
    assert_eq!(letters(&after), letters(text));
    assert_eq!(markup(&session), before.0, "{text:?} -> {after:?}");
    if result.is_ok() {
        let again = refused(&mut session, Intent::FormatDocument);
        assert_eq!(again, Reason::NothingToFormat, "{text:?} -> {after:?}");
        session.dispatch(Intent::Undo).unwrap();
        assert_eq!(session.serialize(), text);
        assert_eq!(format!("{:?}", rows(&session)), before.1);
        session.dispatch(Intent::Redo).unwrap();
        assert_eq!(session.serialize(), after);
    }
    after
}

#[test]
fn a_document_gets_one_child_per_line() {
    for (text, expected) in [
        // On one line.
        (
            "<r><a><b/></a><c/></r>",
            "<r>\n  <a>\n    <b/>\n  </a>\n  <c/>\n</r>",
        ),
        // Every line too deep, or not deep enough; the file's own unit.
        (
            "<r>\n    <a>\n<b/>\n  </a>\n    <c/> <d/>\n    </r>\n",
            "<r>\n    <a>\n        <b/>\n    </a>\n    <c/>\n    <d/>\n</r>\n",
        ),
        (
            "<r>\n\t<a><b/></a>\n</r>",
            "<r>\n\t<a>\n\t\t<b/>\n\t</a>\n</r>",
        ),
        // Its own line ending.
        (
            "<r>\r\n<a><b/></a></r>\r\n",
            "<r>\r\n  <a>\r\n    <b/>\r\n  </a>\r\n</r>\r\n",
        ),
        // Blank lines stay, empty.
        (
            "<r>  \n \n<a/>\t\n\n   \n<b/>\n\n</r> \n \n",
            "<r>\n\n  <a/>\n\n\n  <b/>\n\n</r>\n\n",
        ),
        // Comments, also beside a Node, and instructions.
        (
            "<r><!--1--><a/> <!--2--><!--3--><?p?>\n</r>",
            "<r>\n  <!--1-->\n  <a/> <!--2-->\n  <!--3-->\n  <?p?>\n</r>",
        ),
        // Around the root.
        (
            "<?xml version=\"1.0\"?><!DOCTYPE r>\n  <!--c--> <r/>  \n<?p?>",
            "<?xml version=\"1.0\"?>\n<!DOCTYPE r>\n<!--c-->\n<r/>\n<?p?>",
        ),
        ("\n  <r/>", "\n<r/>"),
        // An empty Element.
        (
            "<r>\n<a>\n\n</a><b> </b><c></c></r>",
            "<r>\n  <a>\n\n  </a>\n  <b> </b>\n  <c></c>\n</r>",
        ),
        // Attributes stay as they are written.
        (
            "<r><a  x='1'\n     y=\"2\" /></r>",
            "<r>\n  <a  x='1'\n     y=\"2\" />\n</r>",
        ),
    ] {
        assert_eq!(formatted(text), expected);
    }
}

#[test]
fn what_white_space_means_something_in_stays() {
    for inside in [
        "<p>one <b><i/><i/></b> \n two</p>",
        "<p><b/>&#160;</p>",
        "<p>\u{a0}\n<b/></p>",
        "<p><b/>\n<![CDATA[ ]]></p>",
        "<p xml:space=\"preserve\"> <b><i/> \n<i/></b></p>",
        "<p><![CDATA[ a \n b ]]></p>",
        "<!-- a \n  b -->",
        "<?p a \n b?>",
        "<p a=\"1 \n 2\"/>",
    ] {
        let text = format!("<r>{inside}</r>");
        assert_eq!(formatted(&text), format!("<r>\n  {inside}\n</r>"));
    }
    // From an inner `default` on, white space is layout again.
    assert_eq!(
        formatted("<r><p xml:space=\"preserve\"> <d xml:space=\"default\"><a/></d> </p></r>"),
        "<r>\n  <p xml:space=\"preserve\"> <d xml:space=\"default\">\n    <a/>\n  </d> </p>\n</r>"
    );
}

#[test]
fn a_text_loses_only_the_spaces_at_its_line_ends() {
    assert_eq!(
        formatted("<r>\n<a> one \t\n\n   two  \r\n three </a>\n</r>"),
        "<r>\n  <a> one\n\n   two\r\n three </a>\n</r>"
    );
}

/// Files with one stray indentation follow the one most lines have.
#[test]
fn the_unit_is_the_one_most_children_have() {
    assert_eq!(
        formatted("<r>\n       <a/>\n   <b/>\n   <c/>\n</r>"),
        "<r>\n   <a/>\n   <b/>\n   <c/>\n</r>"
    );
}

const PARTS: &str = "<r>\n     <a><b/></a>\n  <c><d/></c> <e/>\n <t>x <i><u/></i></t>\n</r>\n";

#[test]
fn a_part_changes_only_inside_and_keeps_its_indentation() {
    for (row, old, new) in [
        ("a", "<a><b/></a>", "<a>\n       <b/>\n     </a>"),
        ("c", "<c><d/></c>", "<c>\n    <d/>\n  </c>"),
    ] {
        // One more child makes two spaces the unit of the file.
        let text = PARTS.replace("<e/>\n", "<e/>\n  <f/>\n");
        let mut session = load(&text);
        session.dispatch(Intent::ExpandAll).unwrap();
        let target = id(&session, row);
        session.dispatch(Intent::Format(target)).unwrap();
        assert_eq!(session.serialize(), text.replace(old, new));
        let again = refused(&mut session, Intent::Format(target));
        assert_eq!(again, Reason::NothingToFormat);
        session.dispatch(Intent::Undo).unwrap();
        assert_eq!(session.serialize(), text);
    }
    // Inside **Mixed content**, at any depth.
    let mut session = load(PARTS);
    session.dispatch(Intent::ExpandAll).unwrap();
    for row in ["i", "u", "x "] {
        let target = id(&session, row);
        let reason = refused(&mut session, Intent::Format(target));
        assert_eq!(reason, Reason::NothingToFormat);
    }
}

#[test]
fn several_nodes_are_formatted_together_and_stay_selected() {
    let mut session = load("<r>\n  <a><b/></a><c/>\n <d/>\n   <e/>\n</r>");
    let a = id(&session, "a");
    session.dispatch(Intent::SelectNode(a)).unwrap();
    for _ in 0..2 {
        let down = Intent::ExtendSelection(MoveDirection::Down);
        session.dispatch(down).unwrap();
    }
    let d = id(&session, "d");
    let several = |s: &Session| s.snapshot(0..0).selection.unwrap().several.unwrap().count;
    assert_eq!(several(&session), 3);
    session.dispatch(Intent::Format(d)).unwrap();
    assert_eq!(
        session.serialize(),
        "<r>\n  <a>\n    <b/>\n  </a>\n  <c/>\n  <d/>\n   <e/>\n</r>"
    );
    assert_eq!(several(&session), 3);
    session.dispatch(Intent::FormatDocument).unwrap();
    assert_eq!(several(&session), 3);
}

#[test]
fn the_selection_and_the_closed_rows_stay() {
    let mut session = load("<r><a><b/></a><c><d/></c></r>");
    session.dispatch(Intent::ExpandAll).unwrap();
    let (a, d) = (id(&session, "a"), id(&session, "d"));
    session.dispatch(Intent::ToggleCollapse(a)).unwrap();
    session.dispatch(Intent::SelectNode(d)).unwrap();
    session.dispatch(Intent::FormatDocument).unwrap();
    let snapshot = session.snapshot(0..usize::MAX);
    assert_eq!(snapshot.selection.unwrap().id, d);
    let a = snapshot.rows.iter().find(|row| row.id == a).unwrap();
    assert_eq!(a.fold, Some(Fold::Collapsed));
}

#[test]
fn a_changed_text_or_none_is_refused() {
    let mut session = load("<r><a/></r>");
    session.dispatch(Intent::ShowRaw).unwrap();
    session
        .dispatch(Intent::EditBuffer(3..3, "x".into()))
        .unwrap();
    let reason = refused(&mut session, Intent::FormatDocument);
    assert_eq!(reason, Reason::ApplyFirst);
    let mut broken = Session::load("<r></r", "x.xml").unwrap();
    broken.dispatch(Intent::DeclineRepair).unwrap();
    assert_eq!(refused(&mut broken, Intent::FormatDocument), Reason::NoTree);
}

fn styled(text: &str, tabs: Option<bool>, size: Option<u8>, crlf: Option<bool>) -> Session {
    let mut session = load(text);
    session.set_format_style(FormatStyle { tabs, size, crlf });
    session
}

#[test]
fn a_given_style_comes_before_the_files_own() {
    let (none, four, tab) = (
        "<r><a/></r>",
        "<r>\n    <a/><b/>\n</r>",
        "<r>\n\t<a/><b/>\n</r>",
    );
    for (text, tabs, size, unit) in [
        (none, None, None, "  "),
        (none, None, Some(3), "   "),
        (none, Some(true), Some(3), "\t"),
        (four, None, None, "    "),
        (four, Some(false), None, "    "),
        (four, None, Some(2), "  "),
        (four, None, Some(0), "    "),
        (four, Some(true), None, "\t"),
        (tab, None, None, "\t"),
        (tab, None, Some(4), "\t"),
        (tab, Some(false), None, "  "),
        (tab, Some(false), Some(4), "    "),
    ] {
        let mut session = styled(text, tabs, size, None);
        session.dispatch(Intent::FormatDocument).unwrap();
        let after = session.serialize();
        let expected = format!("<r>\n{unit}<a/>");
        assert!(after.starts_with(&expected), "{text:?} -> {after:?}");
    }
}

#[test]
fn a_given_line_ending_is_for_the_whole_document_only() {
    // In Mixed content, CDATA, an Attribute, a tag and a Declaration too.
    let unix = "<?p \n q?>\n<r a=\"1\n2\"\n b=\"\">\n  <!-- \n -->\n  <m>t\n<b/> \n</m>\n  \
                <c><![CDATA[\n\n]]></c>\n  <p xml:space=\"preserve\"> \n </p>\n</r>\n";
    let windows = unix.replace('\n', "\r\n");
    let mixed = unix.replacen('\n', "\r\n", 5);
    let old_mac = unix.replace('\n', "\r");
    for (crlf, expected) in [(false, unix), (true, &windows)] {
        for text in [unix, &windows, &mixed, &old_mac] {
            let mut session = styled(text, None, None, Some(crlf));
            session.dispatch(Intent::ExpandAll).unwrap();
            let before = rows(&session);
            let result = session.dispatch(Intent::FormatDocument);
            assert_eq!(result.is_ok(), text != expected, "{text:?}: {result:?}");
            // A lone CR is no line of its own to **Format**, so the last goes.
            let end = if *text == old_mac {
                expected.trim_end()
            } else {
                expected
            };
            assert_eq!(session.serialize(), end);
            assert_eq!(session.uses_crlf(), crlf);
            let ids = |rows: &[ViewRow]| rows.iter().map(|r| r.id).collect::<Vec<_>>();
            assert_eq!(ids(&rows(&session)), ids(&before), "{text:?}");
            if result.is_ok() {
                session.dispatch(Intent::Undo).unwrap();
                assert_eq!(session.serialize(), text);
            }
        }
    }
    let mut session = styled("<r>\n  <a><b/></a>\n</r>", None, None, Some(true));
    let a = id(&session, "a");
    session.dispatch(Intent::Format(a)).unwrap();
    let expected = "<r>\n  <a>\n    <b/>\n  </a>\n</r>";
    assert_eq!(session.serialize(), expected);
}

/// xorshift: the same sequence on every run and platform.
struct Random(u64);

impl Random {
    fn of<'a>(&mut self, all: &[&'a str]) -> &'a str {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        all[(self.0 % all.len() as u64) as usize]
    }

    fn content(&mut self, depth: usize, out: &mut String) {
        let count = self.of(&["", "1", "12", "123", "1234"]).len();
        for _ in 0..count {
            out.push_str(self.of(&["", "", " ", "\n", "\n  ", "\r\n\t", " \n\n   ", "\n    "]));
            match self.of(&["e", "e", "e", "e", "c", "p", "t", "d"]) {
                "e" if depth < 5 => {
                    let space = self.of(&[
                        "",
                        "",
                        "",
                        "",
                        "",
                        "",
                        " xml:space=\"preserve\"",
                        " xml:space=\"default\"",
                    ]);
                    out.push_str(&format!("<n{space}>"));
                    self.content(depth + 1, out);
                    out.push_str("</n>");
                }
                "c" => out.push_str(self.of(&["<!--c-->", "<!-- c \n  d -->"])),
                "p" => out.push_str("<?p \n q?>"),
                "t" if self.of(&["", "x"]) == "x" => {
                    out.push_str(self.of(&["t", "t  \n u", " t \t\r\n"]))
                }
                "d" if self.of(&["", "", "x"]) == "x" => out.push_str("<![CDATA[ \n ]]>"),
                _ => out.push_str("<e/>"),
            }
        }
        out.push_str(self.of(&["", " ", "\n", "\n  ", " \n\n "]));
    }
}

#[test]
fn generated_documents_and_each_of_their_nodes() {
    let mut random = Random(7);
    for _ in 0..1500 {
        let mut text = String::from("<r>");
        random.content(0, &mut text);
        text.push_str("</r>");
        formatted(&text);

        let mut session = load(&text);
        session.dispatch(Intent::ExpandAll).unwrap();
        for row in rows(&session) {
            if session.dispatch(Intent::Format(row.id)).is_ok() {
                assert_eq!(letters(&session.serialize()), letters(&text));
                let again = refused(&mut session, Intent::Format(row.id));
                assert_eq!(again, Reason::NothingToFormat, "{text:?}");
                session.dispatch(Intent::Undo).unwrap();
                assert_eq!(session.serialize(), text);
            }
        }
    }
}
