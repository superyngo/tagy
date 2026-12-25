//! **Validate** (M32) through the `Session`: the files of a DTD are asked for
//! one after the other, each once.

use tagy_core::{Intent, ResourceError, Session};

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
