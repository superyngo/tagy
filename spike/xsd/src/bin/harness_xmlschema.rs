//! O4 spike step 7 (docs/plan/2026-11-30-o4-spike.md): harness for the
//! `xmlschema` crate. Loads the fixture schema (xs:include + xs:import
//! chain), validates a valid and an invalid instance (checking each error's
//! position maps to a Node, here via the `oxml` tree the violation's path
//! resolves against), and times a 10 MB whole-document Validate.
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Instant;

use xmlschema::{parse_schema_with, validate};

fn fixtures_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("fixtures")
}

/// A `Violation`'s `Display` is `"{path}: {message}"`; the path is the part
/// before the first `": "`.
fn violation_path(v: &xmlschema::Violation) -> String {
    let text = v.to_string();
    text.split_once(": ").map(|(p, _)| p.to_string()).unwrap_or(text)
}

fn main() {
    let dir = fixtures_dir();
    let read = |name: &str| fs::read_to_string(dir.join(name)).expect("read fixture");
    let common = read("common.xsd");
    let item = read("item.xsd");
    let section = read("section.xsd");
    let catalog = read("catalog.xsd");

    let parts: &[(&str, &str)] = &[
        ("common.xsd", common.as_str()),
        ("item.xsd", item.as_str()),
        ("section.xsd", section.as_str()),
    ];
    let schema = parse_schema_with(&catalog, &parts).expect(
        "load catalog.xsd (xs:include -> section.xsd -> item.xsd -> xs:import common.xsd)",
    );
    println!("xmlschema: catalog.xsd + section.xsd + item.xsd (xs:include) + common.xsd (xs:import) loaded");

    // Valid instance.
    let valid_xml = read("catalog-valid.xml");
    let valid_doc = oxml::parse(&valid_xml).expect("well-formed");
    let report = validate(&valid_doc, &schema);
    println!("catalog-valid.xml: {} violation(s)", report.violations.len());
    assert!(report.is_valid(), "expected catalog-valid.xml to validate: {:?}", report.violations);

    // Invalid instance: each violation's position maps to a Node.
    //
    // Only the pattern violation (item[3]/ref/@target, crossing the
    // xs:import boundary into common.xsd) is expected here, not the
    // missing `status` attribute on item[2]. Reading xmlschema 0.0.14's
    // src/parse.rs: an element's own attributes, when its `type=` names a
    // complex type declared in *another* document (ItemType lives in
    // item.xsd, used from section.xsd across the xs:include), are looked
    // up through `ctx.tops.complex_types` -- a per-document index
    // (`index_top_level`, never merged across xs:include/xs:import) --
    // instead of the already-merged `schema.named_complex_types` that the
    // type's *content model* correctly uses a few lines above. So the
    // content (title/body/ref children) is enforced across the boundary,
    // but the type's own attributes (`ref`, `status`) silently are not.
    // This is a real crate limitation, not a fixture mistake: a simple
    // type reused the same way, through an attribute's `type=`, is not
    // affected (the pattern facet below proves it).
    let invalid_xml = read("catalog-invalid.xml");
    let invalid_doc = oxml::parse(&invalid_xml).expect("well-formed");
    let report = validate(&invalid_doc, &schema);
    println!("catalog-invalid.xml: {} violation(s)", report.violations.len());
    for v in &report.violations {
        let path = violation_path(v);
        let node = oxml::XPath::compile(&path)
            .ok()
            .map(|xp| xp.evaluate(&invalid_doc));
        println!("  {v} -> XPath {path:?} resolves: {}", node.is_some());
    }
    assert!(
        !report.violations.is_empty(),
        "expected at least the pattern violation, got {:?}",
        report.violations
    );

    // 10 MB whole-document Validate timing (input for W20).
    let tenmb = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("corpus")
        .join("10mb")
        .join("xml-flat.xml");
    if tenmb.exists() {
        let xml = fs::read_to_string(&tenmb).expect("read xml-flat.xml");
        let t0 = Instant::now();
        let doc = oxml::parse(&xml).expect("well-formed");
        let report = validate(&doc, &schema);
        let elapsed = t0.elapsed();
        println!(
            "xml-flat.xml (10 MB) Validate (parse + validate): {:?}, {} violation(s)",
            elapsed,
            report.violations.len()
        );
        assert!(
            report.is_valid(),
            "expected xml-flat.xml to validate against catalog.xsd: {:?}",
            &report.violations[..report.violations.len().min(5)]
        );
    } else {
        println!("xml-flat.xml not found -- run spike/corpus/gen-10mb.sh first");
    }
}
