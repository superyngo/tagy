//! The **Syntax colors** of the **Raw pane**. Drives the Session only.

use tagy_core::{Intent, RawLine, Session};

fn shown(text: &str, name: &str) -> Session {
    let mut session = Session::load(text, name).unwrap();
    if session.snapshot(0..0).repair.is_some() {
        session.dispatch(Intent::DeclineRepair).unwrap();
    }
    session.dispatch(Intent::ShowRaw).unwrap();
    session
}

fn lines(session: &Session) -> Vec<RawLine> {
    session
        .snapshot(0..usize::MAX)
        .raw
        .expect("the Raw pane")
        .lines
}

/// The text with a letter before each colored part, `{` and `}` around it.
fn marked(line: &RawLine) -> String {
    let mut marked = String::new();
    let mut at = 0;
    for color in &line.colors {
        let kind = &format!("{:?}", color.kind)[..1];
        let kind = kind.to_lowercase();
        marked += &line.text[at..color.start];
        marked += &format!("{kind}{{{}}}", &line.text[color.start..color.end]);
        at = color.end;
    }
    marked + &line.text[at..]
}

fn check(name: &str, text: &str, expected: &[&str]) {
    let found: Vec<String> = lines(&shown(text, name)).iter().map(marked).collect();
    assert_eq!(found, expected, "{text}");
}

#[test]
fn xml() {
    check(
        "x.xml",
        "<?xml version=\"1.0\"?>\n<!-- a -->\n<a b='1' 名 = \"2>\">t<c/></a>",
        &[
            "d{<?xml version=\"1.0\"?>}",
            "c{<!-- a -->}",
            "m{<}t{a} n{b}m{=}v{'1'} n{名} m{=} v{\"2>\"}m{>}tm{<}t{c}m{/></}t{a}m{>}",
        ],
    );
}

#[test]
fn what_goes_on_in_the_next_line() {
    check(
        "x.xml",
        "<a b='1\n<2' c\n='3'><!-- <d>\n<e> --><![CDATA[<f>\n]]>g<?h\ni?></a>",
        &[
            "m{<}t{a} n{b}m{=}v{'1}",
            "v{<2'} n{c}",
            "m{=}v{'3'}m{>}c{<!-- <d>}",
            "c{<e> -->}d{<![CDATA[}<f>",
            "d{]]>}gd{<?h}",
            "d{i?>}m{</}t{a}m{>}",
        ],
    );
}

#[test]
fn a_doctype_with_declarations_inside() {
    check(
        "x.xml",
        "<!DOCTYPE a [\n<!ENTITY b \"]><c>\">\n<!-- ' ]> -->\n<?d ' ]>?>\n]>\n<a>'</a>",
        &[
            "d{<!DOCTYPE a [}",
            "d{<!ENTITY b \"]><c>\">}",
            "c{<!-- ' ]> -->}",
            "d{<?d ' ]>?>}",
            "d{]>}",
            "m{<}t{a}m{>}'m{</}t{a}m{>}",
        ],
    );
}

#[test]
fn html() {
    check(
        "x.html",
        "<!doctype html>\n<p class=a/b hidden>1 < 2<br/>\n<script>if (a<b) '</p>'\n</script><STYLE>\n<i></style><i>\n\
         <svg><title/><g/></svg><!--><b><!-- --!><b>",
        &[
            "d{<!doctype html>}",
            "m{<}t{p} n{class}m{=}v{a/b} n{hidden}m{>}1 < 2m{<}t{br}m{/>}",
            "m{<}t{script}m{>}if (a<b) '</p>'",
            "m{</}t{script}m{><}t{STYLE}m{>}",
            "<i>m{</}t{style}m{><}t{i}m{>}",
            "m{<}t{svg}m{><}t{title}m{/><}t{g}m{/></}t{svg}m{>}c{<!-->}m{<}t{b}m{>}c{<!-- --!>}m{<}t{b}m{>}",
        ],
    );
}

#[test]
fn a_text_that_does_not_parse() {
    check(
        "x.xml",
        "<a>\n<b c=\"1>\n<d>\"\n<e <f>\n< g & <\n</",
        &[
            "m{<}t{a}m{>}",
            "m{<}t{b} n{c}m{=}v{\"1>}",
            "v{<d>\"}",
            "m{<}t{e} m{<}t{f}m{>}",
            "< g & <",
            "</",
        ],
    );
}

#[test]
fn markdown_blocks() {
    check(
        "x.md",
        "---\na: 1\n---\n# A *b* `c`\n#d\n\n- [x] e\n  1. f\n> > g\n\n***\n\n~~~sh x\n# h\n```\n\n~~~\n\
         <!-- *i*\n\n*j* --> *k*\n\n[l]: http://m \"n\"\n",
        &[
            "d{---}",
            "d{a: 1}",
            "d{---}",
            "m{#} h{A }m{*}h{b}m{*}h{ }v{`c`}",
            "#d",
            "",
            "m{-} m{[x]} e",
            "  m{1.} f",
            "m{>} m{>} g",
            "",
            "m{***}",
            "",
            "m{~~~}n{sh} x",
            "v{# h}",
            "v{```}",
            "",
            "m{~~~}",
            "c{<!-- *i*}",
            "",
            "c{*j* -->} m{*}km{*}",
            "",
            "m{[}lm{]:} v{http://m \"n\"}",
            "",
        ],
    );
}

#[test]
fn a_code_block_ends_with_what_is_around_it() {
    check(
        "x.md",
        "> ```\n> a\nb *c*\n\n- ```\n  d\n\n  e\n\n*f*\n\n    ```\n*g*\n\n- h\n\n      ```\n*i*",
        &[
            "m{>} m{```}",
            "m{>}v{ a}",
            "b m{*}cm{*}",
            "",
            "m{-} m{```}",
            "v{  d}",
            "",
            "v{  e}",
            "",
            "m{*}fm{*}",
            "",
            "    ```",
            "m{*}gm{*}",
            "",
            "m{-} h",
            "",
            "      ```",
            "m{*}im{*}",
        ],
    );
}

#[test]
fn markdown_inside_a_line() {
    for (text, expected) in [
        ("a_b_c 2 * 3 * 4", "a_b_c 2 * 3 * 4"),
        ("**a** _b_ \\*c\\* *d", "m{**}am{**} m{_}bm{_} \\*c\\* *d"),
        ("`` a`b `` `c *d*", "v{`` a`b ``} `c m{*}dm{*}"),
        (
            "![a](b(c) \"d\") [e][f] [g]",
            "m{![}am{](}v{b(c) \"d\"}m{)} m{[}em{][}v{f}m{]} [g]",
        ),
        (
            "<https://a.b> <b> <!-- c --> d",
            "m{<}v{https://a.b}m{>} <b> c{<!-- c -->} d",
        ),
        ("**[a](b)**", "m{**[}am{](}v{b}m{)**}"),
        ("---", "m{---}"),
    ] {
        check("x.md", text, &[expected]);
    }
}

#[test]
fn a_very_long_line_has_colors_at_its_start_only() {
    let text = format!("<r>{}\n<a/></r>", "<書/>".repeat(100_000));
    let lines = lines(&shown(&text, "x.xml"));
    let last = lines[0].colors.last().unwrap().end;
    assert!((9_990..=10_000).contains(&last), "{last}");
    assert_eq!(marked(&lines[1]), "m{<}t{a}m{/></}t{r}m{>}");
}

/// After each change a debug build compares with a new pass over all lines.
#[test]
fn colors_follow_random_changes() {
    const PIECES: [&str; 24] = [
        "<!--",
        "-->",
        "<a",
        ">",
        "\"",
        "'",
        "=",
        "<![CDATA[",
        "]]>",
        "<?",
        "?>",
        "<!DOCTYPE",
        "[",
        "]",
        "<script>",
        "</script>",
        "```",
        "---",
        "\n",
        "\r\n",
        "- ",
        "> ",
        "    ",
        "書*_`",
    ];
    for (name, start) in [("x.xml", "<r/>"), ("x.html", "<p>"), ("x.md", "---\na")] {
        let mut session = shown(start, name);
        let mut seed: usize = 7;
        let mut random = |below: usize| {
            seed = seed
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            (seed >> 33) % below
        };
        for _ in 0..3000 {
            let len = session.snapshot(0..0).raw.unwrap().len;
            let text = session.raw_text(0..len).unwrap().to_string();
            let mut place = |most: usize| {
                let mut at = random(most + 1);
                while !text.is_char_boundary(at) {
                    at -= 1;
                }
                at
            };
            let from = place(len);
            let to = if len > 400 { len } else { place(len) };
            let new = PIECES[random(PIECES.len())];
            let intent = match random(5) {
                0 => Intent::Undo,
                1 => Intent::EditBuffer(from.min(to)..from.max(to), new.into()),
                _ => Intent::EditBuffer(from..from, new.into()),
            };
            let _ = session.dispatch(intent);
            let lines = lines(&session);
            for line in &lines {
                let in_order = line.colors.windows(2).all(|two| two[0].end <= two[1].start);
                assert!(
                    in_order && line.colors.iter().all(|c| c.start < c.end),
                    "{line:?}"
                );
            }
        }
    }
}

/// `cargo test --release -p tagy-core --test colors -- --ignored --nocapture`
#[test]
#[ignore = "takes a while"]
fn ten_megabytes() {
    let xml = format!(
        "<r>\n{}</r>\n",
        "  <a b=\"1\" c='2'>text</a><d/>\n".repeat(300_000)
    );
    let markdown = "# a\n\n- *b* `c` [d](e)\n\n".repeat(400_000);
    let line = format!("<r>{}</r>", "<a b=\"1\">text</a>".repeat(580_000));
    for (name, text, open) in [
        ("x.xml", xml, "<!--"),
        ("x.md", markdown, "```\n"),
        ("y.xml", line, "<!--"),
    ] {
        let mut session = Session::load(&text, name).unwrap();
        let time = |what: &str, session: &mut Session, intent: Intent| {
            let start = std::time::Instant::now();
            session.dispatch(intent).unwrap();
            session.snapshot(0..60);
            println!("{name} {what}: {:?}", start.elapsed());
        };
        time("show", &mut session, Intent::ShowRaw);
        time(
            "a letter",
            &mut session,
            Intent::EditBuffer(0..0, " ".into()),
        );
        time(
            "open all",
            &mut session,
            Intent::EditBuffer(0..0, open.into()),
        );
        time("and back", &mut session, Intent::Undo);
    }
}
