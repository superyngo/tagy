use super::model::*;
use super::*;

/// Reads the DTD of a document at `/docs/a.xml` with these files.
fn state(doctype: &str, files: &[(&str, &str)]) -> State {
    let mut schema = Schema::default();
    schema.update(Some(doctype), "/docs/a.xml");
    let mut asked = Vec::new();
    while let Some(path) = schema.request().map(String::from) {
        assert!(!asked.contains(&path), "asked twice for {path}");
        asked.push(path.clone());
        let found = files.iter().find(|(name, _)| *name == path);
        let answer = found.map(|(_, text)| text.as_bytes().to_vec());
        schema.loaded(path, answer.ok_or(ResourceError::NotFound), "/docs/a.xml");
    }
    schema.state
}

#[track_caller]
fn read(doctype: &str, files: &[(&str, &str)]) -> Dtd {
    match state(doctype, files) {
        State::Read(dtd) => dtd,
        other => panic!("{other:?}"),
    }
}

#[track_caller]
fn failed(doctype: &str, files: &[(&str, &str)]) -> Reason {
    match state(doctype, files) {
        State::Failed(reason) => reason,
        other => panic!("{other:?}"),
    }
}

/// The content of an Element, written as in a DTD.
fn content(dtd: &mut Dtd, name: &str) -> String {
    let number = dtd.number(name) as usize;
    let content = match dtd.elements[number].content.take() {
        None => return "not declared".into(),
        Some(content) => content,
    };
    let names: Vec<String> = dtd.names().into_iter().map(String::from).collect();
    match content {
        Content::Empty => "EMPTY".into(),
        Content::Any => "ANY".into(),
        Content::Mixed(of) => of
            .iter()
            .fold("#PCDATA".into(), |all, &n| all + "|" + &names[n as usize]),
        Content::Children(particle) => written(&particle, &names),
    }
}

fn written(particle: &Particle, names: &[String]) -> String {
    let group = |parts: &[Particle], separator| {
        let parts: Vec<_> = parts.iter().map(|part| written(part, names)).collect();
        format!("({})", parts.join(separator))
    };
    let kind = match &particle.kind {
        ParticleKind::Name(name) => names[*name as usize].clone(),
        ParticleKind::Sequence(parts) => group(parts, ","),
        ParticleKind::Choice(parts) => group(parts, "|"),
    };
    let occurs = match particle.occurs {
        Occurs::Once => "",
        Occurs::Optional => "?",
        Occurs::Any => "*",
        Occurs::Some => "+",
    };
    kind + occurs
}

#[test]
fn each_kind_of_declaration() {
    let mut dtd = read(
        r#"r [
        <!-- <!ELEMENT no EMPTY> -->
        <?pi > ?>
        <!ELEMENT r ( a , (b|c)* , d? )+>
        <!ELEMENT a EMPTY>
        <!ELEMENT b ANY>
        <!ELEMENT c (#PCDATA)>
        <!ELEMENT d ( #PCDATA | a | b )*>
        <!NOTATION n SYSTEM "x>y">
        <!ATTLIST a one CDATA #IMPLIED two ID #REQUIRED
            three (x | y) 'x' four NMTOKENS #FIXED "p q">
        <!ATTLIST a one ID #REQUIRED five NOTATION (n) #IMPLIED>
        ]"#,
        &[],
    );
    assert_eq!(content(&mut dtd, "r"), "(a,(b|c)*,d?)+");
    assert_eq!(content(&mut dtd, "a"), "EMPTY");
    assert_eq!(content(&mut dtd, "b"), "ANY");
    assert_eq!(content(&mut dtd, "c"), "#PCDATA");
    assert_eq!(content(&mut dtd, "d"), "#PCDATA|a|b");
    assert_eq!(content(&mut dtd, "no"), "not declared");
    let a = dtd.number("a") as usize;
    let attributes = &dtd.elements[a].attributes;
    let names = dtd.names();
    let names: Vec<&str> = attributes.iter().map(|a| names[a.name as usize]).collect();
    assert_eq!(names, ["one", "two", "three", "four", "five"]);
    assert_eq!(
        attributes[0].kind,
        AttributeKind::Text,
        "the first one wins"
    );
    assert_eq!(attributes[1].kind, AttributeKind::Id);
    assert_eq!(attributes[1].default, AttributeDefault::Required);
    let values = AttributeKind::OneOf(vec!["x".into(), "y".into()]);
    assert_eq!(attributes[2].kind, values);
    assert_eq!(attributes[2].default, AttributeDefault::Value);
    assert_eq!(attributes[3].default, AttributeDefault::Fixed("p q".into()));
    assert_eq!(dtd.elements[a].required, [1]);
}

#[test]
fn entities_and_sections() {
    let files = [
        (
            "/docs/dtd/main.dtd",
            r#"<?xml version="1.0"
            encoding="UTF-8"?>
            <!ENTITY % kids "a">
            <!ENTITY % more SYSTEM "more/m.dtd">
            <!ENTITY % yes "INCLUDE">
            %more;
            <![%yes;[ <!ELEMENT r (%kids;)> <![IGNORE[ <![INCLUDE[ ]]> <!ELEMENT q EMPTY> ]]> ]]>
            <!ATTLIST r v CDATA "100%;" w CDATA '%kids;'>
            <!ENTITY nbsp "&#160;"> <!ENTITY lt "&#38;#60;"> <!ENTITY both "&nbsp;&lt;">
            <!ENTITY tag "&#60;a/>"> <!ENTITY uses "&tag;"> <!ENTITY far SYSTEM "far.xml">"#,
        ),
        (
            "/docs/dtd/more/m.dtd",
            r#"<!ENTITY % x '&#37;y;'> <!ENTITY % y "<!ELEMENT made EMPTY>"> %x;
            <!ENTITY % next SYSTEM "next.dtd"> %next;"#,
        ),
        ("/docs/dtd/more/next.dtd", "<!ELEMENT next EMPTY>"),
    ];
    let mut dtd = read(
        r#"r SYSTEM "dtd/main.dtd" [<!ENTITY % kids "b,c">]"#,
        &files,
    );
    assert_eq!(content(&mut dtd, "r"), "(b,c)", "the inner one wins");
    assert_eq!(content(&mut dtd, "q"), "not declared");
    assert_eq!(content(&mut dtd, "made"), "EMPTY");
    assert_eq!(content(&mut dtd, "next"), "EMPTY");
    let mut texts: Vec<&str> = dtd.texts.iter().map(|text| &**text).collect();
    texts.sort();
    assert_eq!(texts, ["both", "lt", "nbsp"]);
}

#[test]
fn the_large_ones() {
    let svg = r#"svg PUBLIC "-//W3C//DTD SVG 1.1//EN" "http://www.w3.org/Graphics/SVG/1.1/DTD/svg11.dtd""#;
    let mut svg = read(svg, &[]);
    assert_eq!(content(&mut svg, "title"), "#PCDATA");
    assert!(content(&mut svg, "svg").contains("|linearGradient|"));
    let link = svg.number("use") as usize;
    let href = svg.number_of("xlink:href").expect("declared");
    assert!(svg.elements[link].attribute(href).is_some());

    let plist = r#"plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "https://www.apple.com/DTDs/PropertyList-1.0.dtd""#;
    let mut plist = read(plist, &[]);
    assert_eq!(
        content(&mut plist, "dict"),
        "(key,(array|data|date|dict|real|integer|string|true|false))*"
    );
}

#[test]
fn where_a_file_is() {
    for (written, base, place) in [
        ("a.dtd", "/x/d.xml", "/x/a.dtd"),
        ("./a.dtd", "/x/d.xml", "/x/a.dtd"),
        ("../a.dtd", "/x/d.xml", "/x/../a.dtd"),
        ("/a.dtd", "/x/d.xml", "/a.dtd"),
        ("a.dtd", "d.xml", "a.dtd"),
        ("a.dtd", r"C:\x\d.xml", r"C:\x\a.dtd"),
        (r"D:\a.dtd", r"C:\x\d.xml", r"D:\a.dtd"),
        ("file:///a.dtd", "/x/d.xml", "/a.dtd"),
        ("file://localhost/a.dtd", "/x/d.xml", "/a.dtd"),
        ("é.dtd", "d.xml", "é.dtd"),
        ("", "/x/d.xml", "/x/"),
    ] {
        assert_eq!(Place::of(written, base), Place::Path(place.into()));
    }
    for far in [
        "http://x.y/a.dtd",
        "HTTPS://x.y/a.dtd",
        "ftp://x.y/a.dtd",
        "//server/a.dtd",
        r"\\server\a.dtd",
        "file://server/a.dtd",
        "file:////server/a.dtd",
    ] {
        assert_eq!(Place::of(far, "/x/d.xml"), Place::Address(far.into()));
    }
}

#[test]
fn why_there_is_none() {
    let cases: [(&str, Reason); 9] = [
        (
            "r SYSTEM 'no.dtd'",
            Reason::DtdNotFound("/docs/no.dtd".into()),
        ),
        (
            "r SYSTEM 'http://x.y/a.dtd'",
            Reason::DtdNotFetched("http://x.y/a.dtd".into()),
        ),
        (
            "r SYSTEM 'bad.dtd'",
            Reason::DtdBroken("/docs/bad.dtd".into(), 3),
        ),
        (
            "r SYSTEM 'uses.dtd'",
            Reason::DtdBroken("/docs/bad.dtd".into(), 3),
        ),
        ("r SYSTEM 'loop.dtd'", Reason::DtdTooLarge),
        ("r [\n<!ELEMENT r (a,b|c)>]", Reason::SubsetBroken(2)),
        ("r [%none;]", Reason::SubsetBroken(1)),
        ("r [<![INCLUDE[]", Reason::SubsetBroken(1)),
        ("r PUBLIC 'x'", Reason::DoctypeBroken),
    ];
    let files = [
        ("/docs/bad.dtd", "<!ELEMENT a EMPTY>\n\n<!ELEMENT b>"),
        ("/docs/uses.dtd", "<!ENTITY % b SYSTEM 'bad.dtd'>\n%b;"),
        ("/docs/loop.dtd", "<!ENTITY % l SYSTEM 'loop.dtd'>%l;"),
    ];
    for (doctype, reason) in cases {
        assert_eq!(failed(doctype, &files), reason, "{doctype}");
    }
    for none in ["r", "html"] {
        assert!(matches!(state(none, &[]), State::None));
    }
}

/// Entities that grow with every step, and groups without end.
#[test]
fn harmful_ones() {
    let mut subset = "<!ENTITY % e0 'aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa'>".to_string();
    for n in 1..30 {
        let before = format!("%e{};", n - 1).repeat(10);
        subset += &format!("<!ENTITY % e{n} '{before}'>");
    }
    assert_eq!(failed(&format!("r [{subset}]"), &[]), Reason::DtdTooLarge);
    let itself = "r [<!ENTITY % a '&#37;a;'> %a;]";
    assert_eq!(failed(itself, &[]), Reason::DtdTooLarge);
    let groups = format!("r [<!ELEMENT r {}", "(".repeat(100_000));
    assert_eq!(failed(&(groups + ">]"), &[]), Reason::DtdTooLarge);
}

#[test]
fn how_a_file_is_written() {
    assert_eq!(decode("é".as_bytes()).as_deref(), Some("é"));
    assert_eq!(decode(b"\xef\xbb\xbfa").as_deref(), Some("a"));
    assert_eq!(decode(&[0xff, 0xfe, b'a', 0]).as_deref(), Some("a"));
    assert_eq!(decode(&[0xfe, 0xff, 0, b'a']).as_deref(), Some("a"));
    assert_eq!(decode(b"\xe9"), None);
    let latin = b"<?xml encoding='ISO-8859-1'?>\xe9";
    assert!(decode(latin).is_some_and(|text| text.ends_with('é')));
}

/// Each content against every list of up to five children, and what it says
/// with a plain search for a way through.
#[test]
fn which_children_may_follow() {
    fn ends(particle: &Particle, children: &[Name], from: usize) -> Vec<usize> {
        let once = |from: usize| -> Vec<usize> {
            match &particle.kind {
                ParticleKind::Name(name) if children.get(from) == Some(name) => vec![from + 1],
                ParticleKind::Name(_) => Vec::new(),
                ParticleKind::Choice(parts) => parts
                    .iter()
                    .flat_map(|part| ends(part, children, from))
                    .collect(),
                ParticleKind::Sequence(parts) => parts.iter().fold(vec![from], |all, part| {
                    all.iter()
                        .flat_map(|&at| ends(part, children, at))
                        .collect()
                }),
            }
        };
        let mut found = once(from);
        if matches!(particle.occurs, Occurs::Any | Occurs::Some) {
            let mut at = 0;
            while at < found.len() {
                for next in once(found[at]) {
                    if !found.contains(&next) {
                        found.push(next);
                    }
                }
                at += 1;
            }
        }
        if matches!(particle.occurs, Occurs::Any | Occurs::Optional) {
            found.push(from);
        }
        found.sort();
        found.dedup();
        found
    }
    for content in [
        "(a)",
        "(a,b,c)",
        "(a|b|c)*",
        "(a?,b*,c+)",
        "((a,b)|(a,c))",
        "((a,b)*,a)",
        "(a+)?",
        "((a?,b?)+,c)",
        "((a|b)*,(b|c)+)",
        "((a*)*,b)",
        "(a,(b|(c,a)?)*)",
        "(a,a?,a?)",
    ] {
        let dtd = read(
            &format!("r [<!ELEMENT a (b|c)> <!ELEMENT r {content}>]"),
            &[],
        );
        let element = &dtd.elements[dtd.number_of("r").expect("declared") as usize];
        let (Some(Content::Children(particle)), Some(order)) = (&element.content, &element.order)
        else {
            panic!("no children");
        };
        let names = ["a", "b", "c"].map(|name| dtd.number_of(name).expect("named"));
        for length in 0..=5 {
            for number in 0..3usize.pow(length) {
                let child = |at| names[number / 3usize.pow(at) % 3];
                let children: Vec<Name> = (0..length).map(child).collect();
                let step = |state, &child: &Name| order.after(state, child);
                let state = children.iter().try_fold(START, step);
                let fits = state.is_some_and(|state| order.is_done(state));
                let expected = ends(particle, &children, 0).contains(&children.len());
                assert_eq!(fits, expected, "{content} {children:?}");
            }
        }
    }
}
