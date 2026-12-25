//! **Validate** (M32) through the `Session`: the files of a DTD are asked for
//! one after the other, each once, and each kind of mistake has its place.

use std::time::Instant;
use tagy_core::{Intent, Language, ResourceError, Session, Severity};

#[track_caller]
fn send(session: &mut Session, intent: Intent) {
    session.dispatch(intent).expect("does it");
}

fn request(session: &Session) -> Option<String> {
    session.snapshot(0..0).resource_request
}

#[test]
fn each_file_is_asked_for_once() {
    let xml = "<!DOCTYPE r SYSTEM 'a.dtd'>\n<r><b/></r>";
    let mut session = Session::load(xml, "/docs/d.xml").expect("opens");
    assert_eq!(request(&session), None, "not before the check");
    send(&mut session, Intent::Lint);
    assert_eq!(request(&session).as_deref(), Some("/docs/a.dtd"));

    let other = Intent::ResourceLoaded("/docs/x.dtd".into(), Ok(Vec::new()));
    send(&mut session, other);
    assert_eq!(request(&session).as_deref(), Some("/docs/a.dtd"));

    let first = b"<!ENTITY % b SYSTEM 'b.dtd'> %b;".to_vec();
    send(
        &mut session,
        Intent::ResourceLoaded("/docs/a.dtd".into(), Ok(first)),
    );
    assert_eq!(request(&session).as_deref(), Some("/docs/b.dtd"));
    let missing = Err(ResourceError::NotFound);
    send(
        &mut session,
        Intent::ResourceLoaded("/docs/b.dtd".into(), missing),
    );
    assert_eq!(request(&session), None);

    // An edit asks for nothing again, but for another file.
    let doctype = session.snapshot(0..1).rows[0].id;
    for (written, asked) in [
        (" r SYSTEM 'c.dtd'", Some("/docs/c.dtd")),
        (" r SYSTEM 'a.dtd'", None),
        (" r", None),
    ] {
        send(
            &mut session,
            Intent::EditDeclaration(doctype, written.into()),
        );
        send(&mut session, Intent::Lint);
        assert_eq!(request(&session).as_deref(), asked, "{written}");
    }
    assert!(session.serialize().ends_with("<!DOCTYPE r>\n<r><b/></r>"));
}

/// Checks it with the files on the disk.
fn checked(xml: &str, path: &str) -> Session {
    let mut session = Session::load(xml, path).expect("opens");
    send(&mut session, Intent::Lint);
    while let Some(path) = request(&session) {
        let answer = std::fs::read(&path).map_err(|_| ResourceError::NotFound);
        send(&mut session, Intent::ResourceLoaded(path, answer));
    }
    session
}

/// Also those that are closed.
fn all_rows(session: &Session) -> Vec<tagy_core::ViewRow> {
    let mut open = Session::load(&session.serialize(), "a.xml").expect("opens");
    send(&mut open, Intent::ExpandAll);
    open.snapshot(0..usize::MAX).rows
}

/// Each **Problem** as its severity, the start of its row, and the message.
fn problems(session: &Session) -> Vec<String> {
    let rows = all_rows(session);
    let list = session.problems(0..usize::MAX).into_iter();
    list.map(|problem| {
        let row = rows.iter().find(|row| row.id == problem.node);
        let row = row.map_or("?", |row| row.text.split(' ').next().unwrap_or_default());
        let sign = match problem.severity {
            Severity::Info => "●",
            Severity::Warning => "▲",
            Severity::Error => "✖",
        };
        format!("{sign} {row}: {}", problem.message)
    })
    .collect()
}

const DTD: &str = r#"<!DOCTYPE r [
    <!ELEMENT r (a, (b | c)*, d?)>
    <!ELEMENT a EMPTY>
    <!ELEMENT b (#PCDATA | c)*>
    <!ELEMENT c (#PCDATA)>
    <!ELEMENT d ANY>
    <!ATTLIST a id ID #IMPLIED>
    <!ATTLIST c to IDREF #IMPLIED all IDREFS #IMPLIED>
    <!ATTLIST d need CDATA #REQUIRED one (x | y) "x" fix CDATA #FIXED "1 2"
        word NMTOKEN #IMPLIED words NMTOKENS #FIXED "p q">
    <!ENTITY text "t"> <!ENTITY kids "<a/><b/>">
]>"#;

#[track_caller]
fn finds(xml: &str, expected: &[&str]) {
    let session = checked(&format!("{DTD}\n{xml}"), "a.xml");
    assert_eq!(problems(&session), expected, "{xml}");
}

#[test]
fn what_fits() {
    for xml in [
        "<r><a/></r>",
        "<r>\n <!--x--> <a/> <?p?>\n <b>x<c>&text;&#33;</c><![CDATA[y]]></b><c/><b/>\n</r>",
        "<r><a id='i'/><c to=' i ' all='i  i'/><d need='' one=' y ' fix='1 2' word='1a' words=' p  q'>x<a/></d></r>",
        "<r xmlns='u' xmlns:n='v'><a/></r>",
        // What is in an entity is not known.
        "<r>&kids;</r>",
        "<r><a/>&kids;<a/></r>",
        "<r><a id='&text;'/><c to='&text;'/></r>",
    ] {
        finds(xml, &[]);
    }
}

#[test]
fn children_that_do_not_fit() {
    finds("<r/>", &["✖ r: <r> is not complete: <a> is missing"]);
    finds(
        "<r><b/><a/><a/></r>",
        &["✖ b: <b> is not allowed here in <r>; expected <a>"],
    );
    finds(
        "<r><a/><a/></r>",
        &["✖ a: <a> is not allowed here in <r>; expected <b>, <c> or <d>"],
    );
    finds(
        "<r><a/><d need=''/><b/></r>",
        &["✖ b: <b> is not allowed here in <r>"],
    );
    finds(
        "<r><a/><n:x><y/></n:x></r>",
        &[
            "✖ n:x: <n:x> is not declared in the DTD",
            "✖ y: <y> is not declared in the DTD",
        ],
    );
    finds(
        "<r><a/><b><b/><a/></b></r>",
        &["✖ b: <b> is not allowed here in <b>"],
    );
    finds(
        "<r><a/><c><c/></c></r>",
        &["✖ c: <c> is not allowed here in <c>"],
    );
    finds("<r>x<a/>y</r>", &["✖ x: text is not allowed in <r>"]);
    finds(
        "<r><a/>&text;</r>",
        &["✖ &text;: text is not allowed in <r>"],
    );
    finds(
        "<r><a/><![CDATA[ ]]></r>",
        &["✖ : text is not allowed in <r>"],
    );
    finds("<r><a>x</a></r>", &["✖ x: <a> must be empty"]);
    finds("<r><a><!--x--></a></r>", &["✖ x: <a> must be empty"]);
    finds("<c/>", &["✖ c: the DOCTYPE says the root is <r>, not <c>"]);
}

#[test]
fn attributes_that_do_not_fit() {
    finds(
        "<r x='1'><a/></r>",
        &["✖ r: the Attribute 'x' is not declared for <r>"],
    );
    finds(
        "<r><a/><d one='z' fix='1  2' word='a b' words='p'/></r>",
        &[
            "✖ d: 'one' cannot be 'z'; it can be x or y",
            "✖ d: 'fix' must be '1 2'",
            "✖ d: 'word' cannot be 'a b': it has to be a name",
            "✖ d: 'words' must be 'p q'",
            "✖ d: <d> needs the Attribute 'need'",
        ],
    );
    finds(
        "<r><a id='1'/></r>",
        &["✖ a: 'id' cannot be '1': it has to be a name"],
    );
    finds(
        "<r><a id='i'/><c to='j' all='i k'/></r>",
        &[
            "✖ c: no Element has the ID 'j'",
            "✖ c: no Element has the ID 'k'",
        ],
    );
}

#[test]
fn an_id_twice_is_told_once() {
    // In document order, among the others.
    finds(
        "<r><a id='i'/><d need=''><a id='i'/></d><x/></r>",
        &[
            "✖ a: the ID 'i' is not unique (1 of 2)",
            "✖ a: the ID 'i' is not unique (2 of 2)",
            "✖ x: <x> is not declared in the DTD",
        ],
    );
    // Without a DTD it is Lint that finds them, after why there is none.
    let xml = "<!DOCTYPE r SYSTEM 'none.dtd'><r><a id='i'/><b id='i'/></r>";
    let expected = [
        "▲ r: not validated: the DTD was not found: none.dtd",
        "▲ a: the ID 'i' is not unique (1 of 2)",
        "▲ b: the ID 'i' is not unique (2 of 2)",
    ];
    assert_eq!(problems(&checked(xml, "a.xml")), expected);
}

#[test]
fn nothing_is_declared() {
    for xml in [
        "<r><a/></r>",
        "<!DOCTYPE r><r><a/></r>",
        "<!DOCTYPE r [<!ENTITY e 'x'> <!ATTLIST r a CDATA #REQUIRED>]><r>&e;</r>",
    ] {
        assert_eq!(problems(&checked(xml, "a.xml")), [""; 0], "{xml}");
    }
}

#[test]
fn it_follows_every_change() {
    let mut session = checked(&format!("{DTD}<r><a/><x/></r>"), "a.xml");
    let before = session.serialize();
    assert_eq!(problems(&session).len(), 1);
    let row = |session: &Session, of: &str| {
        let rows = session.snapshot(0..usize::MAX).rows;
        let row = rows.iter().find(|row| row.text == of);
        row.expect("there").clone()
    };
    assert_eq!(row(&session, "x").problem, Some(Severity::Error));
    let root = row(&session, "r").id;
    send(&mut session, Intent::ToggleCollapse(root));
    assert_eq!(row(&session, "r").problem, Some(Severity::Error));
    send(&mut session, Intent::SelectProblem(0));
    assert_eq!(session.serialize(), before);

    let x = row(&session, "x").id;
    send(&mut session, Intent::RenameTag(x, "b".into()));
    send(&mut session, Intent::Lint);
    assert_eq!(problems(&session), [""; 0]);
    let doctype = session.snapshot(0..1).rows[0].id;
    send(
        &mut session,
        Intent::EditDeclaration(doctype, " r [<!ELEMENT r (b)>]".into()),
    );
    send(&mut session, Intent::Lint);
    assert_eq!(problems(&session).len(), 2);
}

/// The answer to the last request brings the result, without a new check.
#[test]
fn it_runs_when_the_last_file_is_there() {
    let mut session = Session::load("<!DOCTYPE r SYSTEM 'a.dtd'><r/>", "x.xml").expect("opens");
    send(&mut session, Intent::Lint);
    assert_eq!(problems(&session), [""; 0]);
    let answer = Ok(b"<!ELEMENT q EMPTY>".to_vec());
    send(&mut session, Intent::ResourceLoaded("a.dtd".into(), answer));
    assert_eq!(problems(&session), ["✖ r: <r> is not declared in the DTD"]);
    let message = &session.problems(0..1)[0].message;
    assert_eq!(
        message.text(Language::TraditionalChinese),
        "DTD 沒有宣告 <r>"
    );
}

/// The W3C XML Conformance Test Suite. Needs `spike/corpus/xml/`.
#[test]
#[ignore]
fn conformance() {
    let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../../spike/corpus/xml");
    let manifest = std::fs::read_to_string(format!("{root}/manifest.json")).expect("there");
    let manifest: Vec<serde_json::Value> = serde_json::from_str(&manifest).expect("parses");
    let (mut valid, mut invalid) = (0, 0);
    let mut wrong = Vec::new();
    for entry in &manifest {
        let text = |key: &str| entry[key].as_str().expect("a text");
        let (kind, name) = (text("type"), text("path"));
        let path = format!("{root}/xmlconf/xmlconf/{name}");
        let Ok(xml) = std::fs::read_to_string(&path) else {
            continue;
        };
        if !xml.contains("<!DOCTYPE") || !matches!(kind, "valid" | "invalid") {
            continue;
        }
        let session = checked(xml.trim_start_matches('\u{feff}'), &path);
        let found = problems(&session);
        match kind {
            "valid" => valid += 1,
            _ => invalid += 1,
        }
        if found.is_empty() != (kind == "valid") {
            assert_eq!(kind, "invalid", "{name}: {found:?}");
            wrong.push(name.to_string());
        }
    }
    println!("{valid} valid, {invalid} invalid");
    let files = |(folder, names): &(&str, &str)| -> Vec<String> {
        let names = names.split(' ');
        names.map(|name| format!("{folder}/{name}.xml")).collect()
    };
    let mut known: Vec<String> = NOT_FOUND.iter().flat_map(files).collect();
    known.sort();
    wrong.sort();
    assert_eq!(wrong, known);
}

/// The invalid files in which nothing is found, by why.
const NOT_FOUND: [(&str, &str); 17] = [
    // The mistake is in the DTD, and the document fits all the same.
    (
        "sun/invalid",
        "dtd01 el04 el05 id03 id05 attr11 attr12 attr13 attr14 attr15 attr16",
    ),
    ("xmltest/invalid", "002"),
    ("ibm/invalid/P45", "ibm45i01"),
    ("ibm/invalid/P49", "ibm49i01"),
    ("ibm/invalid/P50", "ibm50i01"),
    ("ibm/invalid/P51", "ibm51i01 ibm51i03"),
    ("ibm/invalid/P56", "ibm56i03 ibm56i05 ibm56i06"),
    ("ibm/invalid/P60", "ibm60i03 ibm60i04"),
    // It says that it needs no other file (`standalone`), and does.
    (
        "sun/invalid",
        "not-sa01 not-sa02 not-sa04 not-sa05 not-sa06 not-sa07 not-sa08",
    ),
    (
        "sun/invalid",
        "not-sa09 not-sa10 not-sa11 not-sa12 not-sa13",
    ),
    ("ibm/invalid/P32", "ibm32i01 ibm32i03 ibm32i04"),
    // An unparsed entity or a notation is not declared.
    ("sun/invalid", "dtd02 attr01 attr02 attr04"),
    ("ibm/invalid/P56", "ibm56i12 ibm56i13 ibm56i15 ibm56i16"),
    ("ibm/invalid/P58", "ibm58i02"),
    ("ibm/invalid/P76", "ibm76i01"),
    // No Element is declared.
    ("sun/invalid", "id04"),
    ("oasis", "p15pass1 p16pass1 p18pass1 p74pass1 p75pass1"),
];

/// `cargo test --release -p tagy-core --test validate -- --ignored --nocapture`
#[test]
#[ignore = "slow; for its times"]
fn a_check_of_10_mb() {
    let plist = "<!DOCTYPE plist SYSTEM 'http://www.apple.com/DTDs/PropertyList-1.0.dtd'>";
    let svg = "<!DOCTYPE svg SYSTEM 'http://www.w3.org/Graphics/SVG/1.1/DTD/svg11.dtd'>";
    let entry =
        "<dict><key>name</key><string>text</string><key>n</key><integer>1</integer></dict>\n";
    let shape = "<g><rect x='1' y='2' width='3' height='4' fill='red'/><path d='M0 0L1 1'/></g>\n";
    for (kind, doctype, root, part) in [
        ("plist", plist, "plist", entry.to_string()),
        (
            "plist, mistakes",
            plist,
            "plist",
            entry.replace("integer>", "integrer>"),
        ),
        ("svg", svg, "svg", shape.to_string()),
        ("svg, mistakes", svg, "svg", shape.replace("fill", "full")),
    ] {
        let (open, close) = match root {
            "plist" => ("<array>", "</array>"),
            _ => ("", ""),
        };
        let parts = part.repeat(10_000_000 / part.len());
        let xml = format!("{doctype}\n<{root}>{open}\n{parts}{close}</{root}>\n");
        let mut session = Session::load(&xml, "a.xml").expect("opens");
        let start = Instant::now();
        send(&mut session, Intent::Lint);
        let first = start.elapsed();
        let mut times: Vec<_> = (0..15)
            .map(|_| {
                let start = Instant::now();
                send(&mut session, Intent::Lint);
                start.elapsed()
            })
            .collect();
        times.sort();
        let total = session.snapshot(0..0).problems.total;
        println!(
            "{kind}: {total} found, first {first:?}, median {:?}, worst {:?}",
            times[7], times[14]
        );
    }
}
