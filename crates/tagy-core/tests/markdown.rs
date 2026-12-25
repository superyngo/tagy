//! Markdown through the Session: an edit changes only what it is meant to. A
//! debug build compares the tree with a new load after each edit.

use tagy_core::{Fold, Intent, NodeId, Session, ViewRow};

fn load(text: &str) -> Session {
    let mut session = Session::load(text, "x.md").unwrap();
    open_all(&mut session);
    session
}

fn open_all(session: &mut Session) {
    session.dispatch(Intent::ExpandAll).unwrap();
}

fn rows(session: &Session) -> Vec<ViewRow> {
    session.snapshot(0..usize::MAX).rows
}

#[track_caller]
fn id(session: &Session, text: &str) -> NodeId {
    let rows = rows(session);
    let row = rows.iter().find(|row| row.text == text);
    row.unwrap_or_else(|| panic!("no row {text:?} in {rows:?}"))
        .id
}

/// Does `intent` for the row `row`: the text after it, or why not. Undo and
/// redo have to lead back and forth.
#[track_caller]
fn edit(text: &str, row: &str, intent: impl Fn(NodeId) -> Intent) -> Result<String, String> {
    let mut session = load(text);
    let id = id(&session, row);
    if let Err(refusal) = session.dispatch(intent(id)) {
        assert_eq!(session.serialize(), text, "a refusal changed the text");
        return Err(refusal.reason.to_string());
    }
    let after = session.serialize();
    if after != text {
        session.dispatch(Intent::Undo).unwrap();
        assert_eq!(session.serialize(), text);
        session.dispatch(Intent::Redo).unwrap();
        assert_eq!(session.serialize(), after);
    }
    Ok(after)
}

fn text(new: &str) -> impl Fn(NodeId) -> Intent + '_ {
    move |id| Intent::EditText(id, new.into())
}

fn set<'a>(name: &'a str, value: &'a str) -> impl Fn(NodeId) -> Intent + 'a {
    move |id| Intent::SetAttribute(id, name.into(), value.into())
}

fn ok(text: &str) -> Result<String, String> {
    Ok(text.into())
}

#[track_caller]
fn refused(result: Result<String, String>, reason: &str) {
    let refused = result.expect_err("it is done");
    assert!(refused.contains(reason), "{refused}");
}

#[test]
fn both_ends_open_in_any_case_and_a_file_can_be_empty() {
    for name in ["a.md", "A.MARKDOWN"] {
        assert_eq!(rows(&Session::load("a", name).unwrap()).len(), 1);
    }
    let mut session = Session::load("", "a.md").unwrap();
    assert!(session.errors().is_empty());
    session
        .dispatch(Intent::EditBuffer(0..0, "# a".into()))
        .unwrap();
    session.dispatch(Intent::Apply).unwrap();
    session.dispatch(Intent::ShowTree).unwrap();
    assert_eq!(rows(&session)[0].text, "heading level=\"1\"");
}

#[test]
fn a_line_of_text_starts_closed() {
    let session = Session::load("- a\n  - b\n\nc *d*\n", "a.md").unwrap();
    let rows: Vec<_> = (rows(&session).into_iter())
        .map(|row| (row.text, row.fold))
        .collect();
    let list = "list type=\"bullet\" tight=\"true\"".to_string();
    let expected = [
        (list.clone(), Some(Fold::Expanded)),
        ("item".into(), Some(Fold::Expanded)),
        ("a".into(), None),
        (list, Some(Fold::Expanded)),
        ("item".into(), Some(Fold::Collapsed)),
        ("paragraph".into(), Some(Fold::Collapsed)),
    ];
    assert_eq!(rows, expected);
}

#[test]
fn a_text_changes_without_its_marks() {
    assert_eq!(edit("# a *b*\n", "b", text("c")), ok("# a *c*\n"));
    assert_eq!(edit("a\nb\n", "a\nb", text("a\nc\nd")), ok("a\nc\nd\n"));
    assert_eq!(
        edit("|a|\n|-|\n|b|\n", "b", text("c")),
        ok("|a|\n|-|\n|c|\n")
    );
    assert_eq!(edit("`a`", "a", text("b c")), ok("`b c`"));
    assert_eq!(
        edit("```\na\n```\n", "a", text("b\n\n# c")),
        ok("```\nb\n\n# c\n```\n")
    );
    assert_eq!(edit("a", "a", text("a ")), ok("a "));
    // The address is the text.
    assert_eq!(edit("<ab:c>", "ab:c", text("ab:d")), ok("<ab:d>"));
}

#[test]
fn lines_keep_what_a_quote_or_an_item_puts_before_them() {
    assert_eq!(
        edit("> a\n> b\nc\n", "a\nb\nc", text("a\nx\nb\nc")),
        ok("> a\n> x\n> b\nc\n")
    );
    assert_eq!(edit("> a\n", "a", text("a\nb")), ok("> a\n> b\n"));
    assert_eq!(
        edit("1. > a\n2. b\n", "a", text("x\ny")),
        ok("1. > x\n   > y\n2. b\n")
    );
    assert_eq!(
        edit("- [ ] a\n", "a", text("b\nc")),
        ok("- [ ] b\n      c\n")
    );
    assert_eq!(
        edit("- a\n\n  ```\n  b\n  ```\n", "b", text("b\n  c\nd")),
        ok("- a\n\n  ```\n  b\n    c\n  d\n  ```\n")
    );
    assert_eq!(edit("> a\n> **b**\n", "a\n", text("c ")), ok("> c **b**\n"));
    assert_eq!(
        edit("> <!-- a\n>   b -->\n", " a\n  b ", |id| {
            Intent::EditComment(id, " a\nc\nd ".into())
        }),
        ok("> <!-- a\n> c\n> d -->\n")
    );
}

#[test]
fn more_than_a_text_is_refused() {
    let more = "more than a text";
    for new in [
        "*b*", "a\n\nb", "- b", "# b", "a\n---", "[b](c)", "a  \nb", "`b`", "<b>",
    ] {
        refused(edit("a\n", "a", text(new)), more);
    }
    refused(edit("|a|\n|-|\n", "a", text("b|c")), more);
    refused(edit("```\na\n```\n", "a", text("```\nb")), more);
    refused(edit("`a`", "a", text("b`")), more);
    refused(edit("[a]\n\n[a]: b\n", "a", text("c")), more);
    refused(edit("a\n", "a", text("")), "delete it");
    assert_eq!(edit("a\n", "a", text("\\*b*")), ok("\\*b*\n"));
}

#[test]
fn attributes_change_the_marks() {
    let heading = "heading level=\"1\"";
    assert_eq!(edit("# a #\n", heading, set("level", "3")), ok("### a #\n"));
    assert_eq!(edit("a\n===\n", heading, set("level", "2")), ok("a\n---\n"));
    assert_eq!(
        edit("> a\n> =\n", heading, set("level", "4")),
        ok("> #### a\n")
    );
    refused(
        edit("a\nb\n=\n", heading, set("level", "3")),
        "several lines",
    );
    refused(edit("# a\n", heading, set("level", "7")), "1 to 6");

    let code = "code_block info=\"js\"";
    assert_eq!(
        edit("```js\na\n```\n", code, set("info", "c d")),
        ok("```c d\na\n```\n")
    );
    assert_eq!(
        edit("``` js\n```\n", code, set("info", "")),
        ok("``` \n```\n")
    );
    refused(
        edit("```js\n```\n", code, set("info", "a`")),
        "change another",
    );

    let task = "item completed=\"false\"";
    assert_eq!(
        edit("- [ ] a\n", task, set("completed", "true")),
        ok("- [x] a\n")
    );
    assert_eq!(
        edit("- [ ] a\n\n- b\n", task, set("completed", "true")),
        ok("- [x] a\n\n- b\n")
    );
    refused(
        edit("- [ ] a\n", task, set("completed", "yes")),
        "true or false",
    );
    refused(
        edit(
            "3. a\n",
            "list type=\"ordered\" start=\"3\" tight=\"true\"",
            set("start", "4"),
        ),
        "cannot be changed",
    );
    refused(edit("# a\n", heading, set("id", "b")), "new Attribute");
    refused(
        edit("# a\n", heading, |id| Intent::RenameTag(id, "b".into())),
        "renamed",
    );
}

#[test]
fn links_lead_elsewhere() {
    let link = "link destination=\"b\"";
    let titled = "link destination=\"b\" title=\"c\"";
    assert_eq!(
        edit("[a](b)", link, set("destination", "x/(y)")),
        ok("[a](x/(y))")
    );
    assert_eq!(
        edit("[a](b)", link, set("destination", "x y")),
        ok("[a](<x y>)")
    );
    assert_eq!(
        edit("[a](b)", link, set("destination", "x)")),
        ok("[a](x\\))")
    );
    assert_eq!(
        edit("[a]( <b> 'c' )", titled, set("destination", "d")),
        ok("[a]( d 'c' )")
    );
    assert_eq!(
        edit("[a](b 'c')", titled, set("title", "it's")),
        ok("[a](b \"it's\")")
    );
    assert_eq!(
        edit("[a](b 'c')", titled, set("title", "'\"")),
        ok("[a](b \"\\'\\\"\")")
    );
    assert_eq!(edit("[a](b 'c')", titled, set("title", "")), ok("[a](b)"));
    assert_eq!(
        edit("![](b)", "image destination=\"b\"", set("destination", "c")),
        ok("![](c)")
    );
    assert_eq!(
        edit(
            "<ab:c>",
            "link destination=\"ab:c\"",
            set("destination", "ab:d")
        ),
        ok("<ab:d>")
    );
    assert_eq!(
        edit(
            "<a@b.c>",
            "link destination=\"mailto:a@b.c\"",
            set("destination", "mailto:d@b.c")
        ),
        ok("<d@b.c>")
    );
    refused(
        edit("[a]\n\n[a]: b\n", link, set("destination", "c")),
        "in the link definition",
    );
    refused(edit("[a](b)", link, set("title", "c")), "new Attribute");
}

#[test]
fn declarations_change_with_what_they_say() {
    let declare = |new: &'static str| move |id| Intent::EditDeclaration(id, new.into());
    let front = "---\na: 1\n---";
    assert_eq!(
        edit("---\na: 1\n---\n\nb\n", front, declare("a: 2\nb: 3")),
        ok("---\na: 2\nb: 3\n---\n\nb\n")
    );
    assert_eq!(
        edit("---\n---\nb\n", "---\n---", declare("a: 2")),
        ok("---\na: 2\n---\nb\n")
    );
    refused(
        edit("---\na: 1\n---\n", front, declare("a\n---\nb")),
        "same kind",
    );
    // Links far away can lead elsewhere, but not go away.
    let far = "[a]\n\nb\n\nc\n\nd\n\n[a]: b\n";
    assert_eq!(
        edit(far, "[a]: b", declare("[a]: c 'd'")),
        ok(&far.replace("[a]: b", "[a]: c 'd'"))
    );
    refused(edit(far, "[a]: b", declare("[x]: c")), "change another");
    refused(edit(far, "[a]: b", declare("x")), "change another");
}

/// An edit parses only what is around it, and has to know the rest.
#[test]
fn a_part_knows_the_definitions_of_the_rest() {
    let src = "[^n]: note\n\n[a]: b\n\nx\n\ny\n\n[a] and [^n]\n\n[c] z\n\ny\n\nx\n\n[c]: d\n";
    assert_eq!(edit(src, " z", text(" q")), ok(&src.replace(" z", " q")));
    assert_eq!(
        edit(src, " and ", text(" or ")),
        ok(&src.replace(" and ", " or "))
    );
}

struct Random(u64);

impl Random {
    fn below(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % n as u64) as usize
    }

    fn of<T: Copy>(&mut self, all: &[T]) -> T {
        all[self.below(all.len())]
    }
}

const PAGE: &str = "---\na: 1\n---\n# One *two* `three`\n\nfour\nfive [six](seven \"eight\")\n\n\
    > nine\n> ten\n>\n> ```js\n> code\n>\n>   more\n> ```\n\n- a\n- [x] b\n  - c\n\n    d\n\n<!-- e\nf -->\n\n\
    1. > g\n   > **h**\n   i\n2. <!-- j --> k <!-- l -->\n\n|m|n|\n|-|-|\n|o|~~p~~|\n\nq[^r] [s] <t:u>  \nv\\\n\
    ![w][s]\n\n[s]: x 'y'\n\n[^r]: z\n    z\n\nA\n===\n\n<div>\nB\n</div>\n\n***\n\n    C\n";

const PIECES: &[&str] = &[
    "x",
    "x y",
    "*x*",
    "**",
    "*",
    "_",
    "`",
    "`x`",
    "```",
    "~~~\n",
    "\n",
    "\n\n",
    "  \n",
    "\\",
    "# ",
    "- ",
    "- x\n",
    "1. ",
    "> ",
    ">",
    "    ",
    "\t",
    "|",
    "|-|",
    "---\n",
    "===",
    "[s]",
    "[s]: q\n",
    "[x](y)",
    "![",
    "](",
    "<b>",
    "<!--",
    "-->",
    "<!-- x -->",
    "[^r]",
    "[^r]: x\n",
    "[ ] ",
    "~~",
    "&amp;",
    "é",
    "範例",
    "\r\n",
    "+++\n",
];

fn page(seed: u64, random: &mut Random) -> String {
    match seed % 2 {
        0 => PAGE.into(),
        _ => (0..25).map(|_| random.of(PIECES)).collect(),
    }
}

fn random_intent(session: &Session, random: &mut Random) -> Intent {
    let rows = rows(session);
    let id = rows[random.below(rows.len())].id;
    let name = random.of(&["level", "info", "completed", "destination", "title"]);
    let value = random.of(&[
        "1", "3", "true", "false", "a b", "(", "\"", "é'", "\\", "<", "", "&amp;",
    ]);
    let text = random.of(PIECES).to_string() + random.of(&["", "a"]) + random.of(PIECES);
    match random.below(8) {
        0..=2 => Intent::EditText(id, text),
        3 => Intent::EditComment(id, text),
        4 => Intent::EditDeclaration(id, text),
        5 | 6 => Intent::SetAttribute(id, name.into(), value.into()),
        _ => Intent::RemoveAttribute(id, name.into()),
    }
}

/// Everything undo must bring back.
fn state(session: &Session) -> (String, Vec<(NodeId, String)>) {
    let rows = rows(session).into_iter().map(|row| (row.id, row.text));
    (session.serialize(), rows.collect())
}

fn undo_and_redo(session: &mut Session, states: &[(String, Vec<(NodeId, String)>)]) {
    for before in states.iter().rev().skip(1) {
        session.dispatch(Intent::Undo).unwrap();
        open_all(session);
        assert_eq!(&state(session), before);
    }
    assert!(!session.snapshot(0..0).can_undo);
    for after in &states[1..] {
        session.dispatch(Intent::Redo).unwrap();
        open_all(session);
        assert_eq!(&state(session), after);
    }
}

fn seeds(count: u64) -> std::ops::RangeInclusive<u64> {
    let seeds = std::env::var("SEEDS")
        .ok()
        .and_then(|seeds| seeds.parse().ok());
    1..=seeds.unwrap_or(count)
}

#[test]
fn random_edits_undo_and_redo() {
    let mut done = 0;
    for seed in seeds(60) {
        let mut random = Random(seed);
        let mut session = load(&page(seed, &mut random));
        if rows(&session).is_empty() {
            continue;
        }
        let mut states = vec![state(&session)];
        for _ in 0..150 {
            let intent = random_intent(&session, &mut random);
            let before = session.serialize();
            if session.dispatch(intent).is_err() {
                assert_eq!(session.serialize(), before, "a refusal changed the text");
                continue;
            }
            open_all(&mut session);
            if state(&session) != states[states.len() - 1] {
                states.push(state(&session));
                done += 1;
            }
        }
        undo_and_redo(&mut session, &states);
    }
    assert!(done > 500, "only {done} edits");
}

#[test]
fn random_typing_applies_undoes_and_redoes() {
    for seed in seeds(60) {
        let mut random = Random(seed);
        let mut session = load(&page(seed, &mut random));
        if rows(&session).is_empty() {
            continue;
        }
        let mut states = vec![state(&session)];
        for _ in 0..60 {
            session.dispatch(Intent::ShowRaw).unwrap();
            for _ in 0..1 + random.below(2) {
                let text = session.raw_text(0..session.snapshot(0..0).raw.unwrap().len);
                let text = text.unwrap().to_string();
                let places: Vec<usize> = (0..=text.len())
                    .filter(|&i| text.is_char_boundary(i))
                    .collect();
                let start = random.below(places.len());
                let end = (start + random.below(6)).min(places.len() - 1);
                let piece = match random.below(3) {
                    0 => "",
                    _ => random.of(PIECES),
                };
                let range = places[start]..places[end];
                session
                    .dispatch(Intent::EditBuffer(range, piece.into()))
                    .unwrap();
            }
            session.dispatch(Intent::Apply).unwrap();
            if session.dispatch(Intent::ShowTree).is_err() {
                // Nothing is left.
                session.dispatch(Intent::Undo).unwrap();
                session.dispatch(Intent::ShowTree).unwrap();
                break;
            }
            open_all(&mut session);
            if state(&session) != states[states.len() - 1] {
                states.push(state(&session));
            }
        }
        undo_and_redo(&mut session, &states);
    }
}
