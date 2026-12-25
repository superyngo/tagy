//! HTML through the Session: what a page looks like, and that an edit changes
//! only what it is meant to. A debug build compares the tree with a new load
//! after each edit.

use tagy_core::{
    Fold, InsertPosition, Intent, MoveDirection, NodeId, Problem, Reason, Session, Severity,
    ViewRow,
};
use InsertPosition::{After, Before, Inside};

fn load(text: &str) -> Session {
    let mut session = Session::load(text, "x.html").unwrap();
    open_all(&mut session);
    session
}

fn open_all(session: &mut Session) {
    session.dispatch(Intent::ExpandAll).unwrap();
}

fn rows(session: &Session) -> Vec<ViewRow> {
    session.snapshot(0..usize::MAX).rows
}

/// The rows, each after two spaces per level.
fn tree(text: &str) -> String {
    let rows = rows(&load(text));
    let rows = rows
        .iter()
        .map(|row| format!("{}{}\n", "  ".repeat(row.depth as usize), row.text));
    rows.collect()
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

fn insert(position: InsertPosition, text: &'static str) -> impl Fn(NodeId) -> Intent {
    move |id| Intent::InsertNode(id, position, text.into())
}

const AROUND: &str = "in HTML this would end or change an Element around it or beside it";

#[test]
fn the_tree_has_the_tags_of_the_file() {
    let page = "<!DOCTYPE html>\n<html>\n<head><title>A <b></title></head>\n<body>\n\
                <p>one<p>two<br>\n<img src=a.png alt>\n</body>\n</html>\n";
    assert_eq!(
        tree(page),
        "<!DOCTYPE html>\nhtml\n  head\n    title\n      A <b>\n  body\n    p\n      one\n    \
         p\n      two\n      br\n      img src=\"a.png\" alt=\"\"\n"
    );
}

#[test]
fn both_ends_open_in_any_case_and_a_file_can_be_empty() {
    for name in ["a.html", "a.HTM"] {
        assert_eq!(
            Session::load("<br>", name)
                .unwrap()
                .snapshot(0..9)
                .total_rows,
            1
        );
    }
    let mut session = load(" \n");
    assert!(session.snapshot(0..9).raw.is_some());
    assert!(session.errors().is_empty());
    session
        .dispatch(Intent::EditBuffer(0..0, "<p>a".into()))
        .unwrap();
    session.dispatch(Intent::Apply).unwrap();
    session.dispatch(Intent::ShowTree).unwrap();
    assert_eq!(rows(&session).len(), 2);
}

#[test]
fn an_edit_that_would_change_other_nodes_is_refused() {
    for (text, row, intent) in [
        ("<p>a</p>", "a", insert(Before, "<div></div>")),
        ("<div><b>a</b></div>", "b", insert(Before, "<i>")),
        ("<ul><li>a<li>b</ul>", "li", insert(After, "<b>c</b>")),
        ("<b>a</b><i>c</i>", "a", insert(After, "<!--")),
        ("<b>a</b><i>c</i>", "b", insert(After, "</")),
    ] {
        assert_eq!(edit(text, row, intent), Err(AROUND.into()), "{text}");
    }
    let rename = |tag: &'static str| move |id| Intent::RenameTag(id, tag.into());
    assert_eq!(edit("<p>a<p>b", "p", rename("b")), Err(AROUND.into()));
    assert_eq!(edit("<div><p>a</p></div>", "div", rename("p")).ok(), None);
    assert_eq!(
        edit("<div><i></i></div>", "i", rename("br")),
        Err(AROUND.into())
    );
    assert_eq!(
        edit("<div><p>a</p></div>", "div", rename("main")).unwrap(),
        "<main><p>a</p></main>"
    );
    let wrap = |tag: &'static str| move |id| Intent::Wrap(id, tag.into());
    assert_eq!(
        edit("<div><p>a</p></div>", "p", wrap("p")),
        Err(AROUND.into())
    );
    assert_eq!(
        edit("<div><p>a</p></div>", "p", wrap("br")),
        Err(AROUND.into())
    );
    assert_eq!(
        edit("<ul><li>a<li>b</ul>", "li", Intent::DeleteNode).unwrap(),
        "<ul><li>b</ul>"
    );
    assert_eq!(
        edit("<ul><li>a<li><b>b</b></ul>", "b", Intent::Unwrap).unwrap(),
        "<ul><li>a<li>b</ul>"
    );
}

#[test]
fn what_goes_inside() {
    let b = "<b></b>";
    for (text, row, expected) in [
        ("<p>a", "p", Ok("<p>a<b></b>")),
        (
            "<ul><li>a<li>b</ul>",
            "li",
            Ok("<ul><li>a<b></b><li>b</ul>"),
        ),
        ("<svg><g/></svg>", "g", Err(AROUND)),
        (
            "<div>\n  <br>\n</div>",
            "br",
            Err("nothing can go inside <br>"),
        ),
        ("<div></div>", "div", Ok("<div>\n  <b></b>\n</div>")),
    ] {
        let done = edit(text, row, insert(Inside, b));
        assert_eq!(
            done,
            expected.map(String::from).map_err(String::from),
            "{text}"
        );
    }
    let done = edit("<svg><g/></svg>", "g", insert(Inside, "<path/>"));
    assert_eq!(done.unwrap(), "<svg><g><path/></g></svg>");
    let stray = edit("<p>a</p>", "p", insert(After, "</b>"));
    assert_eq!(stray, Err("</b> closes nothing here".into()));
}

#[test]
fn text_can_hold_what_is_no_markup() {
    let text = |new: &'static str| move |id| Intent::EditText(id, new.into());
    assert_eq!(
        edit("<p>a</p>", "a", text("a < b & c")).unwrap(),
        "<p>a < b & c</p>"
    );
    assert_eq!(
        edit("<p>a</p>", "a", text("a <b")),
        Err("write < as &lt;".into())
    );
    let script = "<script>a</script>";
    assert_eq!(
        edit(script, "a", text("a<b>")).unwrap(),
        "<script>a<b></script>"
    );
    let ends = edit(script, "a", text("</script>"));
    assert_eq!(ends, Err("this would end <script> too early".into()));
    assert_eq!(edit("<title>a", "a", text("<b>")).unwrap(), "<title><b>");
}

#[test]
fn a_comment_can_hold_two_hyphens() {
    let comment = |new: &'static str| move |id| Intent::EditComment(id, new.into());
    let ends = Err("this would end the comment too early".to_string());
    assert_eq!(
        edit("<!--a-->", "a", comment("a--b")).unwrap(),
        "<!--a--b-->"
    );
    for new in ["a-->b", ">", "->", "a--!>"] {
        assert_eq!(edit("<!--a-->", "a", comment(new)), ends, "{new}");
    }
    let remark = |id| Intent::Remark(vec![id]);
    let card = "<p><b class=\"a--b\"></b></p>";
    let remarked = "<p><!--<b class=\"a--b\"></b>--></p>";
    assert_eq!(edit(card, "b class=\"a--b\"", remark).unwrap(), remarked);
    assert_eq!(
        edit(remarked, "<b class=\"a--b\"></b>", Intent::Unremark).unwrap(),
        card
    );
    assert_eq!(edit("<div><p><!--a--></p></div>", "p", remark), ends);
}

#[test]
fn attributes_stay_as_written_until_edited() {
    let set = |name: &'static str, value: &'static str| {
        move |id| Intent::SetAttribute(id, name.into(), value.into())
    };
    let row = "input disabled=\"\" value=\"a\" k=\"\"";
    let text = "<input disabled value=a k=>";
    for (intent, expected) in [
        (set("disabled", ""), text),
        (set("disabled", "x"), "<input disabled=\"x\" value=a k=>"),
        (set("VALUE", "b"), "<input disabled value=\"b\" k=>"),
        (set("k", "it's"), "<input disabled value=a k=\"it's\">"),
        (
            set("@click", "a()"),
            "<input disabled value=a k=\"\" @click=\"a()\">",
        ),
    ] {
        assert_eq!(edit(text, row, intent).unwrap(), expected);
    }
    let remove = |name: &'static str| move |id| Intent::RemoveAttribute(id, name.into());
    assert_eq!(
        edit(text, row, remove("disabled")).unwrap(),
        "<input value=a k=>"
    );
    assert_eq!(
        edit(text, row, remove("k")).unwrap(),
        "<input disabled value=a>"
    );
    let rename = |a: &'static str, b: &'static str| {
        move |id| Intent::RenameAttribute(id, a.into(), b.into())
    };
    assert_eq!(
        edit(text, row, rename("disabled", "hidden")).unwrap(),
        "<input hidden value=a k=>"
    );
    let twice = Err("Attribute 'Value' already exists on this Element".to_string());
    assert_eq!(edit(text, row, rename("k", "Value")), twice);
    assert_eq!(
        edit(text, row, set("a b", "")),
        Err("not a valid name: 'a b'".into())
    );
    assert_eq!(
        edit("<a x/y=1>", "a x=\"\" y=\"1\"", set("z", "2")).unwrap(),
        "<a x/y=1 z=\"2\">"
    );
}

#[test]
fn spaces_are_content_in_pre() {
    let text = "<div>\n  <pre>\n  a\n    <b>x</b>\n</pre>\n</div>";
    let wrapped = edit(text, "pre", |id| Intent::Wrap(id, "div".into())).unwrap();
    assert_eq!(
        wrapped,
        "<div>\n  <div>\n    <pre>\n  a\n    <b>x</b>\n</pre>\n  </div>\n</div>"
    );
}

#[test]
fn format_adds_no_space_a_reader_sees() {
    let format = |text: &str| edit(text, &rows(&load(text))[0].text, |_| Intent::FormatDocument);
    for (text, expected) in [
        (
            "<div><p>a</p><ul><li>b</li><li><b>c</b></li></ul></div>",
            "<div>\n  <p>a</p>\n  <ul>\n    <li>b</li>\n    <li>\n      <b>c</b>\n    </li>\n  </ul>\n</div>",
        ),
        // Inline tags that touch, also through a comment or a script.
        ("<p><b>a</b><i>b</i> <u>c</u></p>", "<p>\n  <b>a</b><i>b</i>\n  <u>c</u>\n</p>"),
        ("<p>\n<b>a</b><!--x--><i>b</i>\n</p>", "<p>\n  <b>a</b><!--x--><i>b</i>\n</p>"),
        ("<p>\n<b>a</b><script></script><i>b</i>\n</p>", "<p>\n  <b>a</b><script></script><i>b</i>\n</p>"),
        ("<p>\n<a><img></a><my-tag><b>x</b></my-tag>\n</p>", "<p>\n  <a><img></a><my-tag><b>x</b></my-tag>\n</p>"),
        ("<button><i></i><br><b>x</b></button>", "<button>\n  <i></i>\n  <br>\n  <b>x</b>\n</button>"),
        // Nobody reads between these.
        ("<select><option>a<option>b</select>", "<select>\n  <option>a\n  <option>b\n</select>"),
        (
            "<svg><g><path/><text><tspan>a</tspan><tspan>b</tspan></text></g></svg>",
            "<svg>\n  <g>\n    <path/>\n    <text><tspan>a</tspan><tspan>b</tspan></text>\n  </g>\n</svg>",
        ),
        // Without an end tag, the lines up to the next tag are those around.
        (
            "<ul>\n<li>a\n<li><b>b</b>\n\n<li>c <i>d</i>\n      </ul>",
            "<ul>\n  <li>a\n  <li>\n    <b>b</b>\n\n  <li>c <i>d</i>\n</ul>",
        ),
        ("<html><head><title>a</title><body><p>b", "<html>\n  <head>\n    <title>a</title>\n  <body>\n    <p>b"),
        // These stay, and so does an end tag that closes nothing.
        ("<div><pre> a \n b</pre><p>c</p></div>", "<div>\n  <pre> a \n b</pre>\n  <p>c</p>\n</div>"),
        ("<div><script>a  \n</script></div>", "<div>\n  <script>a  \n</script>\n</div>"),
        ("<div><p>a</p></b><p>c</b> d  \n</p></div>", "<div>\n  <p>a</p></b><p>c</b> d\n</p>\n</div>"),
    ] {
        assert_eq!(format(text).as_deref(), Ok(expected), "{text}");
        assert_eq!(format(expected), Err("nothing to format".into()), "{expected}");
    }
}

#[test]
fn lint_finds_what_a_page_has_wrong() {
    let check = |text: &str| -> Vec<String> {
        let mut session = load(text);
        session.dispatch(Intent::Lint).unwrap();
        let problems = session.problems(0..99);
        let sign = |severity| match severity {
            Severity::Info => "●",
            Severity::Warning => "▲",
            Severity::Error => "✖",
        };
        let told = |problem: Problem| {
            let fix = if problem.has_fix { " (fix)" } else { "" };
            format!("{} {}{fix}", sign(problem.severity), problem.message)
        };
        problems.into_iter().map(told).collect()
    };
    for (text, expected) in [
        ("<div><b>a</div>", vec!["▲ <b> has no end tag"]),
        (
            "<div>a</b></i ></div>",
            vec!["▲ </b> closes nothing", "▲ </i> closes nothing"],
        ),
        ("a</b>c", vec!["▲ </b> closes nothing"]),
        ("<p>a</p></b>", vec!["▲ </b> closes nothing"]),
        ("<svg><g></svg>", vec!["▲ <g> has no end tag"]),
        (
            "<a b c B=1 b></a>",
            vec!["▲ attribute 'B' appears more than once"],
        ),
        (
            "<a id=x></a><b ID='x'></b>",
            vec![
                "▲ the ID 'x' is not unique (1 of 2)",
                "▲ the ID 'x' is not unique (2 of 2)",
            ],
        ),
        (
            "<a href='#x'></a>",
            vec!["▲ this links to '#x', but nothing has that ID"],
        ),
        (
            "<DIV>a</div>",
            vec!["● <DIV> and </div> differ in upper and lower case (fix)"],
        ),
        (
            "<center>a</center>",
            vec!["● <center> is no longer part of HTML"],
        ),
        // In the order of the document.
        (
            "<a href='#y'><i id=z></i></a><tt id=z></tt>",
            vec![
                "▲ this links to '#y', but nothing has that ID",
                "▲ the ID 'z' is not unique (1 of 2)",
                "● <tt> is no longer part of HTML",
                "▲ the ID 'z' is not unique (2 of 2)",
            ],
        ),
        // What is fine.
        (
            "<!doctype html><ul><li>a<li>b</ul><p>c<table><tr><td>d</table>",
            vec![],
        ),
        ("<P>a</P><br><IMG><svg><font></font><path/></svg>", vec![]),
        ("<b id=''></b><b id=''></b><b id=a></b><b id=A></b>", vec![]),
        (
            "<a href='#'></a><a href=#Top></a><a href=x#y></a><a href=#n></a><a name=n></a>",
            vec![],
        ),
        ("<a href='#a%20%C3%A9&amp;'></a><b id='a é&'></b>", vec![]),
        ("<a href='#a%3C'></a><b id='a%3C'></b>", vec![]),
        ("", vec![]),
    ] {
        assert_eq!(check(text), expected, "{text}");
    }
}

#[test]
fn a_lint_fix_is_one_step() {
    let text = "<div><DIV>a</div><Svg></svg></div>";
    let mut session = load(text);
    assert_eq!(
        session.dispatch(Intent::FixProblem(0)).unwrap_err().reason,
        Reason::NoFix
    );
    session.dispatch(Intent::Lint).unwrap();
    assert_eq!(session.snapshot(0..0).problems.total, 2);
    session.dispatch(Intent::FixProblem(1)).unwrap();
    session.dispatch(Intent::FixProblem(0)).unwrap();
    assert_eq!(session.serialize(), "<div><div>a</div><svg></svg></div>");
    session.dispatch(Intent::Lint).unwrap();
    assert_eq!(session.snapshot(0..0).problems.total, 0);
    session.dispatch(Intent::Undo).unwrap();
    session.dispatch(Intent::Undo).unwrap();
    assert_eq!(session.serialize(), text);

    // One whose Node has gone, and one without a fix.
    let mut session = load("<b></B><tt></tt>");
    session.dispatch(Intent::Lint).unwrap();
    assert_eq!(
        session.dispatch(Intent::FixProblem(1)).unwrap_err().reason,
        Reason::NoFix
    );
    let b = id(&session, "b");
    session.dispatch(Intent::DeleteNode(b)).unwrap();
    assert_eq!(
        session.dispatch(Intent::FixProblem(0)).unwrap_err().reason,
        Reason::NoSuchNode
    );
}

/// xorshift: the same sequence on every run and platform.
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

const PAGE: &str = "<!DOCTYPE html>\n<html lang=en>\n<head>\n  <title>A</title>\n  <meta charset=utf-8>\n\
    <style>a > b {}</style>\n<body>\n  <p>one <b>two</b></i> three\n  <p>four\n  <ul>\n    <li>a\n    \
    <li><a href=x>b</a>\n    <li>\n  </ul>\n  <!-- c--d --> <table><tr><td>1<td>2<tr><td><p>3</table>\n  \
    <svg><g/><title>t</title><path d=''/></svg>\n  <select><option>x<option selected>y</select>\n  \
    <pre>\n a\n</pre><br><input disabled>\n  <script>if (a < b) {}</script></body>\n</html>\n";

const TAGS: &[&str] = &[
    "p", "div", "b", "li", "ul", "td", "tr", "table", "tbody", "svg", "g", "br", "a", "script",
    "title", "option", "h1", "h2", "head", "body", "pre", "dd", "button", "template",
];

const PIECES: &[&str] = &[
    "<p>x",
    "<p>x</p>",
    "<div>",
    "</div>",
    "<div>\n  <p>\n</div>",
    "<b>x</b>",
    "<b>",
    "</b>",
    "<li>n",
    "<td>n",
    "<tr><td>n",
    "<br>",
    "<br/>",
    "<svg><g/></svg>",
    "<svg>",
    "</svg>",
    "<g/>",
    "<!--c-->",
    "<!--",
    "-->",
    "x",
    " ",
    "\n",
    "<",
    "</",
    "&",
    ">",
    "\"",
    "<script>",
    "</script>",
    "<title>",
    "<table>",
    "</table>",
    "<h1>x",
    "<option>o",
    "<![CDATA[x]]>",
    "</p>",
    "</ul>",
    "</body>",
    "é",
    "<pre>\n x</pre>",
    "<template>",
    "<!x>",
    "<?x?>",
    "<select>",
    "<textarea>",
];

/// `PAGE`, or pieces that hardly fit together.
fn page(seed: u64, random: &mut Random) -> String {
    match seed % 2 {
        0 => PAGE.into(),
        _ => (0..20).map(|_| random.of(PIECES)).collect(),
    }
}

/// A text of only blanks, or all that is deleted, has none.
fn has_rows(session: &Session) -> bool {
    !rows(session).is_empty()
}

fn random_intent(session: &Session, random: &mut Random) -> Intent {
    let rows = rows(session);
    let id = rows[random.below(rows.len())].id;
    let other = rows[random.below(rows.len())].id;
    let position = random.of(&[Before, After, Inside]);
    let name = random.of(&["k", "href", "disabled", "K"]).to_string();
    match random.below(19) {
        0 => Intent::EditText(id, random.of(PIECES).to_string() + random.of(PIECES)),
        1 => Intent::RenameTag(id, random.of(TAGS).into()),
        2 => Intent::SetAttribute(id, name, random.of(&["1", "it's", ">", ""]).into()),
        3 => Intent::RemoveAttribute(id, name),
        4 => Intent::RenameAttribute(id, name, "z".into()),
        5 => Intent::EditComment(id, random.of(PIECES).into()),
        6 | 7 => Intent::InsertNode(id, position, random.of(PIECES).into()),
        8 => Intent::DeleteNode(id),
        9 => Intent::Wrap(id, random.of(TAGS).into()),
        10 => Intent::Unwrap(id),
        11 => Intent::Remark(vec![id]),
        12 => Intent::Unremark(id),
        14 => Intent::Format(id),
        15 => Intent::FormatDocument,
        16 => Intent::Lint,
        17 => Intent::FixProblem(random.below(3)),
        13 => Intent::Move(id, random.of(&[MoveDirection::Up, MoveDirection::Down])),
        _ => Intent::MoveTo(id, other, position),
    }
}

/// Everything undo must bring back.
fn state(session: &Session) -> (String, Vec<(NodeId, String)>) {
    let rows = rows(session).into_iter().map(|row| (row.id, row.text));
    (session.serialize(), rows.collect())
}

fn undo_and_redo(session: &mut Session, states: &[(String, Vec<(NodeId, String)>)]) {
    for state_before in states.iter().rev().skip(1) {
        session.dispatch(Intent::Undo).unwrap();
        open_all(session);
        assert_eq!(&state(session), state_before);
    }
    assert!(!session.snapshot(0..0).can_undo);
    for state_after in &states[1..] {
        session.dispatch(Intent::Redo).unwrap();
        open_all(session);
        assert_eq!(&state(session), state_after);
    }
}

#[test]
fn random_edits_undo_and_redo() {
    let mut done = 0;
    for seed in 1..=60 {
        let mut random = Random(seed);
        let mut session = load(&page(seed, &mut random));
        if !has_rows(&session) {
            continue;
        }
        let mut states = vec![state(&session)];
        for _ in 0..150 {
            let intent = random_intent(&session, &mut random);
            let before = session.serialize();
            if session.dispatch(intent.clone()).is_err() {
                assert_eq!(session.serialize(), before, "a refusal changed the text");
                continue;
            }
            if let Intent::FormatDocument | Intent::Format(_) = intent {
                let letters = |text: &str| text.split_whitespace().collect::<String>();
                assert_eq!(letters(&session.serialize()), letters(&before));
            }
            if let Intent::FormatDocument = intent {
                let again = session.dispatch(intent).is_err();
                assert!(again, "a second time changes more: {before:?}");
            }
            open_all(&mut session);
            assert!(rows(&session)
                .iter()
                .all(|row| row.fold != Some(Fold::Collapsed)));
            if state(&session) != states[states.len() - 1] {
                states.push(state(&session));
                done += 1;
            }
            if !has_rows(&session) {
                break;
            }
        }
        undo_and_redo(&mut session, &states);
    }
    assert!(done > 1500, "only {done} edits");
}

#[test]
fn random_typing_applies_undoes_and_redoes() {
    for seed in 1..=60 {
        let mut random = Random(seed);
        let mut session = load(&page(seed, &mut random));
        if !has_rows(&session) {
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
                break; // nothing is left
            }
            open_all(&mut session);
            if session.serialize() != states[states.len() - 1].0 {
                states.push(state(&session));
            }
        }
        if session.dispatch(Intent::ShowTree).is_ok() {
            undo_and_redo(&mut session, &states);
        }
    }
}
