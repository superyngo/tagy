//! Every reason a user can cause is told in both languages.

use tagy_core::{
    Fold, InsertPosition::*, Intent, Language, MoveDirection, NodeId, Reason, Session,
};

/// The reasons `text` gives when it is opened.
fn broken(text: &str) -> Vec<Reason> {
    let session = Session::load(text, "a.xml").expect("opens");
    let errors = session.errors();
    assert!(!errors.is_empty(), "{text}");
    errors.into_iter().map(|error| error.reason).collect()
}

/// Why the core refuses `intent`, made for the row `row` of `text`.
#[track_caller]
fn refused(text: &str, row: usize, intent: impl FnOnce(NodeId) -> Intent) -> Reason {
    refused_in("a.xml", text, row, intent)
}

#[track_caller]
fn refused_in(name: &str, text: &str, row: usize, intent: impl FnOnce(NodeId) -> Intent) -> Reason {
    let mut session = Session::load(text, name).expect("opens");
    // An Element with text beside others starts closed.
    let rows = session.snapshot(0..99).rows;
    for closed in rows.iter().filter(|row| row.fold == Some(Fold::Collapsed)) {
        let open = Intent::ToggleCollapse(closed.id);
        session.dispatch(open).expect("opens");
    }
    let rows = session.snapshot(0..99).rows;
    let id = rows.get(row).expect(text).id;
    match session.dispatch(intent(id)) {
        Ok(()) => panic!("done: {text}"),
        Err(refusal) => refusal.reason,
    }
}

fn after(text: &str, first: &[Intent], then: Intent) -> Reason {
    let mut session = Session::load(text, "a.xml").expect("opens");
    for intent in first {
        session.dispatch(intent.clone()).expect("does the first");
    }
    session.dispatch(then).expect_err("refuses").reason
}

fn all() -> Vec<Reason> {
    let s = str::to_string;
    let mut all: Vec<Reason> = [
        "",
        "zz",
        "<",
        " <?xml version='1.0'?><r/>",
        "<!doctype r><r/>",
        "<r/>zz",
        "<r/></zz>",
        "<?xml version='1.0'",
        "<r a='1'b='2'/>",
        "<r zz='1' zz='2'/>",
        "<r zz/>",
        "<r a='1",
        "<r a=1/>",
        "<r a='<'/>",
        "<r>\u{1}</r>",
        "<r>&#0;</r>",
        "<r>&</r>",
        "<r>]]></r>",
        "<r><!-- -- --></r>",
        "<r><!--",
        "<r><?XML a?></r>",
        "<r><?p",
        "<!DOCTYPE r [",
        "<!DOCTYPE r",
        "<r><a</r>",
        "<r><zz></r>",
        "<r></zz></r>",
        "<r></r",
        "<r></r zz>",
        "<r><![CDATA[",
        "<r a",
    ]
    .iter()
    .flat_map(|text| broken(text))
    .collect();
    all.extend(broken(&"<a>".repeat(1001)));

    let xml = "<r><a zz='1' b='2'/><!--c--><b>one<i/>two</b></r>";
    let two = "<r>one<i/>two</r>";
    let paste = |text: &'static str| move |id| Intent::InsertNode(id, After, text.into());
    let typed = |text: &str| Intent::EditBuffer(4..4, text.into());
    let filter = [Intent::Search(s("i")), Intent::ToggleFilter];
    let last = Session::load(two, "a.xml").expect("opens");
    let root = last.snapshot(0..99).rows[0].id;
    let empty = Session::load(xml, "a.xml").expect("opens");
    let ids: Vec<_> = (empty.snapshot(0..99).rows.iter())
        .map(|row| row.id)
        .collect();
    let (outer, empty, middle) = (ids[0], ids[1], ids[2]);
    let pair = [
        Intent::SelectNode(empty),
        Intent::ExtendSelection(MoveDirection::Down),
    ];
    let beside = Session::load("<r/>\n<!--c-->", "a.xml").expect("opens");
    let comment = beside.snapshot(0..99).rows.last().expect("a row").id;
    all.extend([
        refused("<r> </r>", 1, |id| Intent::MoveTo(id, root, After)),
        refused("<r/>\n<!--c-->", 0, |id| Intent::MoveTo(id, comment, After)),
        refused("<r><?p x?></r>", 1, |id| {
            Intent::EditDeclaration(id, s("p?><z/>"))
        }),
        after(two, &filter, Intent::Move(root, MoveDirection::Up)),
        after(xml, &pair[..1], Intent::SelectTo(outer)),
        after(xml, &pair, Intent::Unwrap(middle)),
        refused(xml, 0, |_| Intent::Undo),
        refused(xml, 0, |_| Intent::Redo),
        refused("<r/>", 0, |_| Intent::FormatDocument),
        refused(xml, 0, |_| Intent::NextMatch),
        refused(xml, 0, |_| Intent::AcceptRepair),
        refused(xml, 0, |_| Intent::Apply),
        refused(xml, 0, Intent::DeleteNode),
        refused(xml, 0, Intent::Unwrap),
        refused(xml, 0, |id| Intent::Remark(vec![id])),
        refused(xml, 0, |id| Intent::Move(id, MoveDirection::Up)),
        refused(xml, 0, |id| Intent::Move(id, MoveDirection::Down)),
        refused(xml, 0, paste("zz")),
        refused(xml, 1, paste("</zz>")),
        refused(xml, 1, paste("<zz>")),
        refused(xml, 1, paste("<zz><b></zz>")),
        refused(xml, 0, |id| Intent::MoveTo(id, root, After)),
        refused(xml, 2, |id| Intent::MoveTo(id, empty, Inside)),
        refused(xml, 1, |id| Intent::RenameTag(id, String::new())),
        refused(xml, 1, |id| Intent::RenameTag(id, s("z z"))),
        refused(xml, 1, |id| Intent::SetAttribute(id, s("b"), s("'\""))),
        refused(xml, 1, |id| Intent::SetAttribute(id, s("b"), s("<"))),
        refused(xml, 1, |id| Intent::RenameAttribute(id, s("b"), s("zz"))),
        refused(xml, 1, |id| Intent::RenameAttribute(id, s("zzz"), s("c"))),
        refused(xml, 1, |id| Intent::MoveTo(id, id, After)),
        refused(two, 0, |id| Intent::MoveTo(id, id, Inside)),
        refused(two, 1, |id| Intent::EditText(id, s("<"))),
        refused(two, 1, |id| Intent::EditText(id, String::new())),
        refused(two, 1, |id| Intent::InsertNode(id, Inside, s("<n/>"))),
        refused(two, 1, Intent::Unwrap),
        refused(two, 1, paste("zz")),
        refused("<r> <!--c-->\n  <b/>\n</r>", 2, |id| {
            Intent::Move(id, MoveDirection::Up)
        }),
        refused("<!--c--><r/>", 0, |id| Intent::EditComment(id, s("--"))),
        refused("<!--c--><r/>", 0, Intent::Unremark),
        refused("<r><a><!--c--></a></r>", 1, |id| Intent::Remark(vec![id])),
        refused("<r><![CDATA[c]]></r>", 1, |id| {
            Intent::EditText(id, s("]]>"))
        }),
        refused("<?p a?><r/>", 0, |id| {
            Intent::EditDeclaration(id, s("?><?p"))
        }),
        after(
            "<r/>",
            &[Intent::ShowRaw],
            Intent::EditBuffer(99..99, s("a")),
        ),
        after("<r></r", &[Intent::DeclineRepair], Intent::ShowTree),
        after("<r></r", &[], Intent::Undo),
        after("<r/>", &[Intent::ShowRaw, typed("a")], Intent::ShowTree),
        after("<r/>", &[Intent::ShowRaw, typed("\n<")], Intent::Apply),
    ]);
    let page = "<p></p>one<script>two</script><br>\n<!--c-->";
    let html = |row, intent: &dyn Fn(NodeId) -> Intent| refused_in("a.html", page, row, intent);
    all.extend([
        html(0, &|id| Intent::Wrap(id, s("br"))),
        html(1, &|id| Intent::EditText(id, s("<b>"))),
        html(2, &|id| Intent::RenameTag(id, s("1"))),
        html(3, &|id| Intent::EditText(id, s("</script>"))),
        html(4, &|id| Intent::InsertNode(id, Inside, s("a"))),
        html(5, &|id| Intent::EditComment(id, s("-->"))),
        html(0, &|_| Intent::FixProblem(9)),
    ]);
    let set = |name, value| move |id| Intent::SetAttribute(id, s(name), s(value));
    let task = "- [ ] zz\n";
    let text = |text| move |id| Intent::EditText(id, s(text));
    all.extend([
        refused_in("a.md", "one\n\n[a]: b\n", 2, |id| {
            Intent::EditDeclaration(id, s("[a"))
        }),
        refused_in("a.md", "one\n", 1, text("*a*")),
        refused_in("a.md", "one\n", 0, |id| Intent::RenameTag(id, s("a"))),
        refused_in("a.md", task, 0, set("tight", "false")),
        refused_in("a.md", task, 0, set("a", "b")),
        refused_in("a.md", task, 1, set("completed", "b")),
        refused_in("a.md", "# one\n", 0, set("level", "9")),
        refused_in("a.md", "a\nb\n===\n", 0, set("level", "3")),
        refused_in("a.md", "[a]\n\n[a]: b\n", 1, set("destination", "c")),
        refused_in("a.md", "one\n", 0, |_| Intent::FormatDocument),
        refused_in("a.md", "one\n", 0, |id| Intent::Wrap(id, s("a"))),
        refused_in("a.md", "# one\n", 0, Intent::Unwrap),
        refused_in("a.md", "- one\n", 1, paste("two")),
        refused_in("a.md", "|a|\n|-|\n|b|\n", 1, Intent::DeleteNode),
    ]);
    let mut page = Session::load("<A href='#zz'>a</a><tt></tt>", "a.html").expect("opens");
    page.dispatch(Intent::Lint).expect("checks");
    all.extend(
        page.problems(0..9)
            .into_iter()
            .map(|problem| problem.message),
    );
    let mut page = Session::load("# a\n\n### [b](#zz)\n", "a.md").expect("opens");
    page.dispatch(Intent::Lint).expect("checks");
    all.extend(page.problems(0..9).into_iter().map(|p| p.message));
    let mut session = Session::load(xml, "a.xml").expect("opens");
    let ids: Vec<_> = (session.snapshot(0..99).rows.iter())
        .map(|row| row.id)
        .collect();
    let has = session.check_new_attribute(ids[1], "zz");
    all.push(has.expect_err("it is there").reason);
    let within = session.dispatch(Intent::MoveTo(ids[0], ids[1], After));
    all.push(within.expect_err("into itself").reason);
    session
        .dispatch(Intent::DeleteNode(ids[1]))
        .expect("deletes");
    let mut twice = Session::load("<r><a id='zz'/><a id='zz'/></r>", "a.xml").expect("opens");
    twice.dispatch(Intent::Lint).expect("checks");
    all.push(twice.problems(0..1).remove(0).message);
    let gone = session.copy(ids[1]);
    all.push(gone.expect_err("it is gone").reason);
    all
}

#[test]
fn every_reason_is_told_in_both_languages() {
    for reason in all() {
        let english = reason.text(Language::English);
        let chinese = reason.text(Language::TraditionalChinese);
        assert_eq!(reason.to_string(), english);
        assert!(!matches!(reason, Reason::Internal(_)), "{english}");
        assert!(chinese.chars().any(|c| c > '\u{4e00}'), "{chinese}");
        // The names come from the document.
        assert_eq!(english.contains("zz"), chinese.contains("zz"), "{chinese}");
    }
}

#[test]
fn a_language_by_its_name() {
    for (name, language) in [
        ("zh-TW", Some(Language::TraditionalChinese)),
        ("zh_TW.UTF-8", Some(Language::TraditionalChinese)),
        ("ZH", Some(Language::TraditionalChinese)),
        ("en-US", Some(Language::English)),
        ("en", Some(Language::English)),
        ("C.UTF-8", None),
        ("zha", None),
        ("fr", None),
        ("", None),
    ] {
        assert_eq!(Language::of(name), language, "{name}");
    }
}
