//! O4 spike step 8 (docs/plan/2026-11-30-o4-spike.md): drives
//! `spike_xsd::dtd2xsd::translate` over the fetched XHTML 1.0 Strict and
//! DocBook 4.5 DTDs, loads each generated XSD into `xsd-schema` (the crate
//! chosen in step 7), and checks it gives the expected accept/reject result
//! on sample documents -- including one case where an internal subset
//! (passed as a plain string, not embedded in a DOCTYPE: the chosen XSD
//! crate never sees DTD syntax, only the translated schema) is merged with
//! the external DTD before translation.
use std::fs;
use std::path::{Path, PathBuf};

use xsd_schema::validation::{drive_quick_xml, CollectingValidationSink, SchemaValidator, ValidationFlags};
use xsd_schema::SchemaSetBuilder;

use spike_xsd::dtd2xsd;

fn schema_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("corpus").join("schema")
}

/// Loads `xsd` as a schema (from a temp file, since `SchemaSetBuilder` reads
/// by path) and returns the number of errors validating `xml` against it,
/// printing each error's instance path.
fn validate(label: &str, xsd: &str, xml: &str) -> usize {
    let tmp = std::env::temp_dir().join(format!("tagy-dtd2xsd-{}.xsd", label.replace([' ', '/'], "_")));
    fs::write(&tmp, xsd).expect("write generated xsd to temp file");

    let mut builder = SchemaSetBuilder::new();
    builder
        .try_add(tmp.to_str().expect("utf-8 path"))
        .unwrap_or_else(|e| panic!("{label}: load generated xsd: {e}"));
    let compiled = builder.compile().unwrap_or_else(|e| panic!("{label}: compile generated xsd: {e}"));
    let failures = compiled.directive_failures();
    assert!(failures.is_empty(), "{label}: unresolved directives in generated xsd: {failures:?}");
    let schema_set = compiled.into_schema_set();
    let validator = SchemaValidator::new(&schema_set, ValidationFlags::default());

    let mut errors = Vec::new();
    let mut warnings = Vec::new();
    let sink = CollectingValidationSink { errors: &mut errors, warnings: &mut warnings };
    let mut runtime = validator.start_run(sink);
    drive_quick_xml(xml.as_bytes(), &mut runtime, &schema_set).expect("well-formed sample document");
    drop(runtime);
    println!("{label}: {} error(s)", errors.len());
    for e in &errors {
        println!("  {e} at {:?}", e.instance_path().map(|p| p.to_string()));
    }
    let _ = fs::remove_file(&tmp);
    errors.len()
}

fn report_notes(label: &str, notes: &[String]) {
    if notes.is_empty() {
        println!("{label}: no untranslatable constructs encountered");
        return;
    }
    println!("{label}: {} note(s) on untranslatable/approximated constructs:", notes.len());
    for n in notes {
        println!("  - {n}");
    }
}

fn main() {
    let schema = schema_dir();

    // ---- XHTML 1.0 Strict ----
    let xhtml_dtd = schema.join("xhtml1-strict.dtd");
    let xhtml = dtd2xsd::translate(&xhtml_dtd, None);
    println!(
        "XHTML 1.0 Strict: translated ({} bytes XSD)",
        xhtml.xsd.len()
    );
    report_notes("XHTML 1.0 Strict", &xhtml.notes);

    let xhtml_valid = r#"<html id="x"><head><title>Test</title></head><body><p>Hello, world.</p></body></html>"#;
    let xhtml_invalid = r#"<html id="x"><body><p>Missing head.</p></body></html>"#;
    assert_eq!(validate("xhtml valid", &xhtml.xsd, xhtml_valid), 0, "expected the minimal XHTML sample to validate");
    assert!(validate("xhtml invalid (missing head)", &xhtml.xsd, xhtml_invalid) >= 1, "expected a missing <head> to be rejected");

    // Internal subset merge: an attribute added only via the internal
    // subset must (a) be rejected without it, (b) be accepted with it.
    let xhtml_with_custom_attr =
        r#"<html id="x" data-tagy="demo"><head><title>Test</title></head><body><p>Hello.</p></body></html>"#;
    assert!(
        validate("xhtml + data-tagy, no internal subset", &xhtml.xsd, xhtml_with_custom_attr) >= 1,
        "expected data-tagy to be rejected without the internal subset declaring it"
    );
    let xhtml_merged = dtd2xsd::translate(&xhtml_dtd, Some("<!ATTLIST html data-tagy CDATA #IMPLIED>"));
    report_notes("XHTML 1.0 Strict + internal subset", &xhtml_merged.notes);
    assert_eq!(
        validate("xhtml + data-tagy, merged internal subset", &xhtml_merged.xsd, xhtml_with_custom_attr),
        0,
        "expected data-tagy to be accepted once the internal subset adds it to html's ATTLIST"
    );
    println!("XHTML internal-subset merge: confirmed (rejected without it, accepted with it)");

    // ---- DocBook 4.5 ----
    let docbook_dtd = schema.join("docbook-4.5").join("docbookx.dtd");
    let docbook = dtd2xsd::translate(&docbook_dtd, None);
    println!("DocBook 4.5: translated ({} bytes XSD)", docbook.xsd.len());
    report_notes("DocBook 4.5", &docbook.notes);

    let docbook_valid = fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("fixtures").join("docbook-sample.xml"),
    )
    .expect("read fixtures/docbook-sample.xml");
    let docbook_invalid = docbook_valid.replace("</article>", "<bogus>extra</bogus></article>");
    assert_eq!(validate("docbook valid", &docbook.xsd, &docbook_valid), 0, "expected the sample DocBook article to validate");
    assert!(
        validate("docbook invalid (unexpected trailing element)", &docbook.xsd, &docbook_invalid) >= 1,
        "expected an unexpected trailing element to be rejected"
    );
}
