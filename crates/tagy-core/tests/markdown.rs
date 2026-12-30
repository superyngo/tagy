//! Markdown through the Session: an edit changes only what it is meant to. A
//! debug build compares the tree with a new load after each edit.

use tagy_core::{
    Fold, InsertPosition, Intent, MoveDirection, NodeId, Problem, Reason, Session, Severity,
    ViewRow,
};
use InsertPosition::{After, Before, Inside};
use MoveDirection::{Down, Up};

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
fn a_closed_row_shows_the_beginning_of_its_text() {
    let page = "# *a* `b`<i>c</i>\n\nd\n  e  \nf<!-- g -->\n\n- h\n- i\n\n```\nj\n  k\n```\n\n![l](m)\n\n***\n";
    let mut session = Session::load(page, "x.md").unwrap();
    let list = id(&session, "list type=\"bullet\" tight=\"true\"");
    session.dispatch(Intent::ToggleCollapse(list)).unwrap();
    let previews = |session: &Session| -> Vec<String> {
        rows(session).into_iter().map(|row| row.preview).collect()
    };
    assert_eq!(previews(&session), ["a bc", "d e f", "h i", "j k", "l", ""]);
    // An open one has its text in the rows below.
    open_all(&mut session);
    assert!(previews(&session).iter().all(String::is_empty));

    let long = Session::load(&"é ".repeat(5000), "x.md").unwrap();
    assert_eq!(previews(&long)[0].chars().count(), 199);
    let mut html = Session::load("<p>a</p>", "x.html").unwrap();
    html.dispatch(Intent::CollapseAll).unwrap();
    assert_eq!(previews(&html), [""]);
}

#[test]
fn all_closes_to_the_outermost_blocks() {
    let mut session = Session::load("# a\n\n- b\n  - c\n\nd *e*\n", "x.md").unwrap();
    open_all(&mut session);
    let last = rows(&session).last().unwrap().id;
    session.dispatch(Intent::SelectNode(last)).unwrap();
    session.dispatch(Intent::CollapseAll).unwrap();
    let closed = rows(&session);
    let texts: Vec<_> = closed
        .iter()
        .map(|row| row.text.split(' ').next().unwrap())
        .collect();
    assert_eq!(texts, ["heading", "list", "paragraph"]);
    let selection = session.snapshot(0..usize::MAX).selection.unwrap();
    assert_eq!(selection.row, Some(2));

    let page = "<!doctype html><html><body><p>a</p></body></html>";
    let mut html = Session::load(page, "x.html").unwrap();
    html.dispatch(Intent::CollapseAll).unwrap();
    assert_eq!(rows(&html).len(), 2);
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
    assert_eq!(edit("- [ ] a\n", "a", text("b\nc")), ok("- [ ] b\n  c\n"));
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

    assert_eq!(
        edit("> ~~~\n> a\n> ~~~\n", "code_block", set("info", "js")),
        ok("> ~~~js\n> a\n> ~~~\n")
    );
    refused(
        edit("    a\n", "code_block", set("info", "js")),
        "new Attribute",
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
    assert_eq!(edit("[a](b)", link, set("title", "c")), ok("[a](b \"c\")"));
    assert_eq!(
        edit("[a]( b )", link, set("title", "\"c\"")),
        ok("[a]( b '\"c\"' )")
    );
    assert_eq!(
        edit("[a]()", "link destination=\"\"", set("title", "c")),
        ok("[a](<> \"c\")")
    );
    assert_eq!(edit("[a](b)", link, set("title", "")), ok("[a](b)"));
    refused(
        edit("[a]\n\n[a]: b\n", link, set("title", "c")),
        "in the link definition",
    );
    refused(edit("[a](b)", link, set("id", "c")), "new Attribute");
    refused(
        edit("<ab:c>", "link destination=\"ab:c\"", set("title", "c")),
        "new Attribute",
    );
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

fn insert(position: InsertPosition, text: &str) -> impl Fn(NodeId) -> Intent + '_ {
    move |id| Intent::InsertNode(id, position, text.into())
}

fn step(direction: MoveDirection) -> impl Fn(NodeId) -> Intent {
    move |id| Intent::Move(id, direction)
}

fn wrap(tag: &str) -> impl Fn(NodeId) -> Intent + '_ {
    move |id| Intent::Wrap(id, tag.into())
}

fn remark(id: NodeId) -> Intent {
    Intent::Remark(vec![id])
}

const LEVEL: &str = "heading level=\"1\"";

#[test]
fn blocks_that_come_have_blank_lines_around() {
    assert_eq!(
        edit("# a\nb\n", LEVEL, insert(After, "c")),
        ok("# a\n\nc\n\nb\n")
    );
    assert_eq!(
        edit("# a\nb\n", LEVEL, insert(Before, "c\n")),
        ok("c\n\n# a\nb\n")
    );
    assert_eq!(
        edit("a", "paragraph", insert(After, "- b\n- c")),
        ok("a\n\n- b\n- c")
    );
    assert_eq!(
        edit("[a]: b\n", "[a]: b", insert(After, "[c]: d")),
        ok("[a]: b\n[c]: d\n")
    );
    assert_eq!(
        edit("# a\nb\n\nc\n", LEVEL, step(Down)),
        ok("b\n\n# a\n\nc\n")
    );
    assert_eq!(
        edit("a\r\n\r\nb\r\n", "paragraph", insert(After, "c\nd")),
        ok("a\r\n\r\nc\r\nd\r\n\r\nb\r\n")
    );
}

#[test]
fn what_goes_in_gets_the_marks_of_its_place() {
    assert_eq!(
        edit("> a\n", "block_quote", insert(Inside, "b\nc\n\nd")),
        ok("> a\n>\n> b\n> c\n>\n> d\n")
    );
    assert_eq!(
        edit(">\n", "block_quote", insert(Inside, "a\n\nb")),
        ok("> a\n>\n> b\n")
    );
    assert_eq!(
        edit("- a\n", "item", insert(Inside, "- b\n- c")),
        ok("- a\n  - b\n  - c\n")
    );
    assert_eq!(
        edit("- a\n", "item", insert(Inside, "b")),
        ok("- a\n\n  b\n")
    );
    assert_eq!(
        edit("-\n- a\n", "item", insert(Inside, "b\nc")),
        ok("- b\n  c\n- a\n")
    );
    assert_eq!(
        edit("```\n```\n", "code_block", insert(Inside, "a\n\nb")),
        ok("```\na\n\nb\n```\n")
    );
    assert_eq!(edit("#\n", LEVEL, insert(Inside, "a")), ok("# a\n"));
    // A copy has none of them.
    let src = "1. > a\n   > b\n   >\n   > c\n";
    let mut session = load(src);
    let quote = id(&session, "block_quote");
    assert_eq!(session.copy(quote).unwrap(), "> a\n> b\n>\n> c");
    let text = id(&session, "a\nb");
    assert_eq!(session.copy(text).unwrap(), "a\nb");
    let paragraph = id(&session, "paragraph");
    assert_eq!(session.cut(paragraph).unwrap(), "a\nb");
    assert_eq!(session.serialize(), "1. > c\n");
}

#[test]
fn items_stay_together() {
    let list = "- a\n- b\n";
    assert_eq!(
        edit(list, "item", insert(After, "- c")),
        ok("- a\n- c\n- b\n")
    );
    assert_eq!(
        edit(list, "item", insert(Before, "* c\n* d")),
        ok("- c\n- d\n- a\n- b\n")
    );
    assert_eq!(
        edit("- a\n\n- b\n", "item", insert(After, "- c")),
        ok("- a\n\n- c\n\n- b\n")
    );
    assert_eq!(
        edit(
            list,
            "list type=\"bullet\" tight=\"true\"",
            insert(Inside, "- c")
        ),
        ok("- a\n- b\n- c\n")
    );
    refused(edit(list, "item", insert(After, "c")), "only items");
    assert_eq!(
        edit("3. a\n4. b\n", "item", insert(After, "- c\n\n  d")),
        ok("3. a\n4. c\n\n   d\n4. b\n")
    );
    assert_eq!(edit(list, "item", Intent::DeleteNode), ok("- b\n"));
    // The first number is that of the list.
    assert_eq!(
        edit("3. a\n4. b\n", "item", Intent::DeleteNode),
        ok("3. b\n")
    );
    assert_eq!(edit("3. a\n4. b\n", "item", step(Down)), ok("3. b\n4. a\n"));
    // One item is left, so its text needs no paragraph.
    assert_eq!(
        edit("- a\n\n- b\n", "item", Intent::DeleteNode),
        ok("- b\n")
    );
}

#[test]
fn what_is_deleted_leaves_no_trace() {
    assert_eq!(
        edit("a\n\n# b\n\nc\n", LEVEL, Intent::DeleteNode),
        ok("a\n\nc\n")
    );
    assert_eq!(
        edit("a\n# b\nc\n", LEVEL, Intent::DeleteNode),
        ok("a\n\nc\n")
    );
    assert_eq!(edit("a\n\n# b\n", LEVEL, Intent::DeleteNode), ok("a\n"));
    assert_eq!(
        edit("> a\n>\n> # b\n", LEVEL, Intent::DeleteNode),
        ok("> a\n")
    );
    assert_eq!(edit("a *b* c\n", "emph", Intent::DeleteNode), ok("a  c\n"));
    assert_eq!(
        edit("a  \nb\n", "linebreak", Intent::DeleteNode),
        ok("a\nb\n")
    );
    // Without its text there is no such Element.
    assert_eq!(
        edit("a\n\nb **c**\n", "a", Intent::DeleteNode),
        ok("b **c**\n")
    );
    assert_eq!(edit("b **c**\n", "c", Intent::DeleteNode), ok("b \n"));
    assert_eq!(
        edit("```\na\n```\n", "a", Intent::DeleteNode),
        ok("```\n```\n")
    );
    assert_eq!(edit("# a\n", "a", Intent::DeleteNode), ok("# \n"));
    refused(
        edit("- a\n\nb\n\n- c\n", "paragraph", Intent::DeleteNode),
        "change another",
    );
    refused(
        edit("[a]\n\n[a]: b\n", "[a]: b", Intent::DeleteNode),
        "change another",
    );
    refused(
        edit(
            "a[^b]\n\n[^b]: c\n",
            "footnote_definition label=\"b\"",
            Intent::DeleteNode,
        ),
        "change another",
    );
}

#[test]
fn without_any_block_the_text_is_shown() {
    let mut session = load("a\n");
    let paragraph = id(&session, "paragraph");
    session.dispatch(Intent::DeleteNode(paragraph)).unwrap();
    assert!(session.snapshot(0..9).raw.is_some());
    session.dispatch(Intent::Undo).unwrap();
    session.dispatch(Intent::ShowTree).unwrap();
    assert_eq!(rows(&session)[0].id, paragraph);
}

#[test]
fn only_whole_rows_of_a_table_change() {
    let table = "|a|\n|-|\n|b|\n|c|\n";
    assert_eq!(
        edit(table, "table_row", Intent::DeleteNode),
        ok("|a|\n|-|\n|c|\n")
    );
    assert_eq!(
        edit(table, "table_row", step(Down)),
        ok("|a|\n|-|\n|c|\n|b|\n")
    );
    assert_eq!(
        edit(table, "table_header", insert(After, "|d|")),
        ok("|a|\n|-|\n|d|\n|b|\n|c|\n")
    );
    assert_eq!(
        edit("|a|\n|-|\n", "table", insert(Inside, "|d|")),
        ok("|a|\n|-|\n|d|\n")
    );
    let rows = "whole rows";
    refused(edit(table, "table_header", Intent::DeleteNode), rows);
    refused(edit(table, "table_row", step(Up)), rows);
    refused(edit(table, "table_cell", Intent::DeleteNode), rows);
    refused(edit(table, "table_cell", insert(After, "d")), rows);
}

#[test]
fn lines_take_only_what_fits_in_them() {
    assert_eq!(edit("a\n", "a", insert(After, " *b*")), ok("a *b*\n"));
    assert_eq!(
        edit("> a\n", "a", insert(After, "\n*b*")),
        ok("> a\n> *b*\n")
    );
    assert_eq!(edit("*a* b\n", "emph", step(Down)), ok(" b*a*\n"));
    refused(edit("a\n", "a", insert(After, "b")), "join the text beside");
    refused(
        edit("***\n", "thematic_break", insert(Inside, "a")),
        "nothing can go inside",
    );
    refused(edit("a\n", "a", insert(Inside, "b")), "only an Element");
}

#[test]
fn marks_go_around_and_away() {
    assert_eq!(edit("a *b*\n", "a ", wrap("strong")), ok("**a** *b*\n"));
    assert_eq!(edit("- a\n", "a", wrap("strikethrough")), ok("- ~~a~~\n"));
    assert_eq!(
        edit("a\nb\n\nc\n", "paragraph", wrap("block_quote")),
        ok("> a\n> b\n\nc\n")
    );
    assert_eq!(
        edit("- a\n\n  b\n", "paragraph", wrap("block_quote")),
        ok("- > a\n\n  b\n")
    );
    let only = "in Markdown";
    refused(edit("a\n", "a", wrap("heading")), only);
    refused(edit("a\n", "a", wrap("block_quote")), only);
    refused(edit("a\n", "paragraph", wrap("emph")), only);
    refused(edit("- a\n", "item", wrap("block_quote")), only);

    assert_eq!(edit("a *b* c\n", "emph", Intent::Unwrap), ok("a b c\n"));
    assert_eq!(
        edit("[a](b)\n", "link destination=\"b\"", Intent::Unwrap),
        ok("a\n")
    );
    assert_eq!(
        edit("> a\n> b\n>\n> - c\n", "block_quote", Intent::Unwrap),
        ok("a\nb\n\n- c\n")
    );
    assert_eq!(
        edit("- > a\n  > b\n- c\n", "block_quote", Intent::Unwrap),
        ok("- a\n  b\n- c\n")
    );
    refused(edit("# a\n", LEVEL, Intent::Unwrap), "can be unwrapped");
    refused(edit("a\n", "a", Intent::Unwrap), "only an Element");
}

#[test]
fn a_comment_hides_and_gives_back() {
    assert_eq!(
        edit("a\n\nb\n", "paragraph", remark),
        ok("<!--\na\n-->\n\nb\n")
    );
    assert_eq!(
        edit("> a\n>\n> b\n", "paragraph", remark),
        ok("> <!--\n> a\n> -->\n>\n> b\n")
    );
    assert_eq!(edit("a *b*\n", "emph", remark), ok("a <!--*b*-->\n"));
    refused(edit("a <!--b-->\n", "paragraph", remark), "end the comment");
    assert_eq!(
        edit(
            "<!--\na\n\n- b\n-->\n\nc\n",
            "\na\n\n- b\n",
            Intent::Unremark
        ),
        ok("a\n\n- b\n\nc\n")
    );
    assert_eq!(edit("<!-- a -->\n", " a ", Intent::Unremark), ok("a\n"));
    refused(edit("<!-- -->\n", " ", Intent::Unremark), "no markup");
}

/// An item stands in a list: the one beside its new place, else a new one.
#[test]
fn a_moved_item_brings_its_list() {
    // The row `nth` of those with `tag`, to the row `target_nth` of `target`.
    let to = |text: &str, (tag, nth): (&str, usize), (target, at): (&str, usize), position| {
        let session = load(text);
        let row = |tag: &str, nth: usize| {
            let rows = rows(&session);
            let mut found = rows.iter().filter(|row| row.text.starts_with(tag));
            found.nth(nth).unwrap().id
        };
        let (moved, target) = (row(tag, nth), row(target, at));
        let mut session = load(text);
        let done = session.dispatch(Intent::MoveTo(moved, target, position));
        done.map_err(|refused| refused.reason.to_string())?;
        let after = session.serialize();
        assert!(
            rows(&session).iter().any(|row| row.id == moved),
            "{after:?}"
        );
        session.dispatch(Intent::Undo).unwrap();
        assert_eq!(session.serialize(), text);
        Ok::<_, String>(after)
    };
    let item = |nth| ("item", nth);
    let list = "- a\n- b\n- c\n";
    assert_eq!(to(list, item(2), item(1), Inside), ok("- a\n- b\n  - c\n"));
    assert_eq!(to(list, item(0), item(1), Inside), ok("- b\n  - a\n- c\n"));
    // Into the list that is there already.
    assert_eq!(
        to("- a\n- b\n  - x\n- c\n", item(3), item(1), Inside),
        ok("- a\n- b\n  - x\n  - c\n")
    );
    // A list under a text is read as one only from 1.
    assert_eq!(
        to("1. a\n2. b\n3. c\n", item(2), item(1), Inside),
        ok("1. a\n2. b\n   1. c\n")
    );
    // Out of its list, to before a heading.
    let page = "# A\n\none\n\n## B\n\n- x\n- y\n";
    assert_eq!(
        to(page, item(0), ("heading level=\"2\"", 0), Before),
        ok("# A\n\none\n\n- x\n\n## B\n\n- y\n")
    );
}

#[test]
fn a_node_goes_to_another_place() {
    let to = |text: &str, moved: &str, target: &str, position| {
        let session = load(text);
        let target = id(&session, target);
        edit(text, moved, |id| Intent::MoveTo(id, target, position))
    };
    assert_eq!(
        to("# a\n\n> b\n", LEVEL, "block_quote", Inside),
        ok("> b\n>\n> # a\n")
    );
    assert_eq!(
        to("> # a\n>\n> b\n\nc\n", LEVEL, "block_quote", After),
        ok("> b\n\n# a\n\nc\n")
    );
    assert_eq!(
        to("# a\n\nb\n\n***\n", LEVEL, "thematic_break", After),
        ok("b\n\n***\n\n# a\n")
    );
    assert_eq!(
        to("***\n\nb\n\n# a\n", LEVEL, "thematic_break", Before),
        ok("# a\n\n***\n\nb\n")
    );
    refused(
        to("a *b*\n\n***\n", "emph", "thematic_break", After),
        "change another",
    );
    refused(to("> a\n", "block_quote", "a", After), "into itself");
    // The end of the code is where the text would go.
    refused(
        to(
            "> - x\n>   ~~~\n>   b\n>\n> ~~~\n",
            "b\n",
            "list type=\"bullet\" tight=\"true\"",
            After,
        ),
        "change another",
    );
}

fn problems(text: &str) -> Vec<String> {
    let mut session = load(text);
    session.dispatch(Intent::Lint).unwrap();
    let told = |problem: Problem| {
        let sign = match problem.severity {
            Severity::Info => "●",
            _ => "▲",
        };
        let fix = if problem.has_fix { " (fix)" } else { "" };
        format!("{sign} {}{fix}", problem.message)
    };
    session.problems(0..99).into_iter().map(told).collect()
}

#[test]
fn a_heading_skips_a_level() {
    let skips = |level, before| {
        format!("● this heading of level {level} comes after one of level {before} (fix)")
    };
    assert_eq!(problems("# a\n\n### b\n\n#### c\n"), [skips(3, 1)]);
    // In the order of the document, also inside others.
    assert_eq!(
        problems("a\n=\n\n> #### b\n\n- # c\n\n### d\n"),
        [skips(4, 1), skips(3, 1)]
    );
    for fine in [
        "### a\n",
        "# a\n\n## b\n\n### c\n\n# d\n",
        "# a\n\n<!--\n### b\n-->\n",
        "",
    ] {
        assert_eq!(problems(fine), [""; 0], "{fine}");
    }
}

#[test]
fn a_link_to_a_missing_anchor() {
    let missing =
        |name: &str| format!("▲ this links to '#{name}', but no heading or ID has that name");
    assert_eq!(problems("# a\n\n[b](#c)\n"), [missing("c")]);
    assert_eq!(problems("[b]\n\n# a\n\n[b]: #c\n"), [missing("c")]);
    assert_eq!(problems("# a\n\n[b](#a-1)\n"), [missing("a-1")]);
    assert_eq!(problems("# a.b\n\n[b](#a.b)\n"), [missing("a.b")]);
    for fine in [
        "[b](#a-b)\n\n# A *b*!\n",
        "# a\n\n# a\n\n[b](#a) [c](#a-1)\n",
        "# `a_b` c.d & [e](f) &amp; g\n\n[b](#a_b-cd--e--g)\n",
        "a b\n===\n\n[b](#A-B)\n",
        "# 範例 一\n\n[b](#範例-一) [c](#%E7%AF%84%E4%BE%8B-%E4%B8%80)\n",
        "# ⚙\u{fe0f} a\n\n[b](#-a) [c](#\u{fe0f}-a)\n",
        "<a name=\"B\"></a>\n\n<div>\n<p ID=c>\n</div>\n\n[b](#b) [c](#c)\n",
        "[b](#) [c](#top) [d](e#f) `[b](#c)`\n",
    ] {
        assert_eq!(problems(fine), [""; 0], "{fine}");
    }
}

#[test]
fn a_lint_fix_sets_the_level() {
    let text = "# a\n\n> #### b\n\n[c](#d)\n";
    let mut session = load(text);
    session.dispatch(Intent::Lint).unwrap();
    session.dispatch(Intent::FixProblem(0)).unwrap();
    assert_eq!(session.serialize(), text.replace("####", "##"));
    let no_fix = session.dispatch(Intent::FixProblem(1)).unwrap_err();
    assert_eq!(no_fix.reason, Reason::NoFix);
    session.dispatch(Intent::Undo).unwrap();
    assert_eq!(session.serialize(), text);
    let heading = id(&session, "heading level=\"4\"");
    session.dispatch(Intent::DeleteNode(heading)).unwrap();
    let gone = session.dispatch(Intent::FixProblem(0)).unwrap_err();
    assert_eq!(gone.reason, Reason::NoSuchNode);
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
    let position = random.of(&[Before, After, Inside]);
    let other = rows[random.below(rows.len())].id;
    match random.below(22) {
        0..=2 => Intent::EditText(id, text),
        3 => Intent::EditComment(id, text),
        4 => Intent::EditDeclaration(id, text),
        5 | 6 => Intent::SetAttribute(id, name.into(), value.into()),
        7 => Intent::RemoveAttribute(id, name.into()),
        8..=10 => Intent::InsertNode(id, position, text),
        11 | 12 => Intent::DeleteNode(id),
        13 | 14 => Intent::Wrap(
            id,
            random
                .of(&["emph", "strong", "strikethrough", "block_quote"])
                .into(),
        ),
        15 | 16 => Intent::Unwrap(id),
        17 => remark(id),
        18 => Intent::Unremark(id),
        19 | 20 => Intent::Move(id, random.of(&[Up, Down])),
        _ => Intent::MoveTo(id, other, position),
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
            if session.snapshot(0..0).raw.is_some() {
                // Nothing is left.
                session.dispatch(Intent::Undo).unwrap();
                session.dispatch(Intent::ShowTree).unwrap();
                break;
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
