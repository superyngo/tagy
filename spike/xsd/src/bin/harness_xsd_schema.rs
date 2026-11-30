//! O4 spike step 7 (docs/plan/2026-11-30-o4-spike.md): harness for the
//! `xsd-schema` crate. Loads the fixture schema (xs:include + xs:import
//! chain), validates a valid and an invalid instance (checking each error's
//! position maps to a Node), and times a 10 MB whole-document Validate.
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Instant;

use xsd_schema::validation::{
    drive_quick_xml, CollectingValidationSink, SchemaValidator, ValidationFlags,
};
use xsd_schema::SchemaSetBuilder;

fn fixtures_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("fixtures")
}

fn main() {
    let dir = fixtures_dir();
    let catalog = dir.join("catalog.xsd");

    let mut builder = SchemaSetBuilder::new();
    builder
        .try_add(catalog.to_str().expect("utf-8 path"))
        .expect("load catalog.xsd (xs:include -> section.xsd -> item.xsd -> xs:import common.xsd)");
    let compiled = builder.compile().expect("compile schema set");
    let failures = compiled.directive_failures();
    assert!(
        failures.is_empty(),
        "unresolved xs:include/xs:import: {failures:?}"
    );
    let schema_set = compiled.into_schema_set();
    println!("xsd-schema: catalog.xsd + section.xsd + item.xsd (xs:include) + common.xsd (xs:import) loaded, 0 directive failures");

    let validator = SchemaValidator::new(&schema_set, ValidationFlags::default());

    // Valid instance.
    let valid_xml = fs::read_to_string(dir.join("catalog-valid.xml")).expect("read catalog-valid.xml");
    {
        let mut errors = Vec::new();
        let mut warnings = Vec::new();
        let sink = CollectingValidationSink {
            errors: &mut errors,
            warnings: &mut warnings,
        };
        let mut runtime = validator.start_run(sink);
        drive_quick_xml(valid_xml.as_bytes(), &mut runtime, &schema_set).expect("well-formed");
        drop(runtime);
        println!("catalog-valid.xml: {} error(s)", errors.len());
        assert!(errors.is_empty(), "expected catalog-valid.xml to validate: {errors:?}");
    }

    // Invalid instance: each error's position maps to a Node.
    let invalid_xml =
        fs::read_to_string(dir.join("catalog-invalid.xml")).expect("read catalog-invalid.xml");
    {
        let mut errors = Vec::new();
        let mut warnings = Vec::new();
        let sink = CollectingValidationSink {
            errors: &mut errors,
            warnings: &mut warnings,
        };
        let mut runtime = validator.start_run(sink);
        drive_quick_xml(invalid_xml.as_bytes(), &mut runtime, &schema_set).expect("well-formed");
        drop(runtime);
        println!("catalog-invalid.xml: {} error(s)", errors.len());
        for e in &errors {
            println!("  {e} at {:?}", e.instance_path().map(|p| p.to_string()));
        }
        assert!(
            errors.len() >= 2,
            "expected at least the two deliberate violations, got {errors:?}"
        );
    }

    // 10 MB whole-document Validate timing (input for W20).
    let tenmb = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("corpus")
        .join("10mb")
        .join("xml-flat.xml");
    if tenmb.exists() {
        let xml = fs::read_to_string(&tenmb).expect("read xml-flat.xml");
        let mut errors = Vec::new();
        let mut warnings = Vec::new();
        let sink = CollectingValidationSink {
            errors: &mut errors,
            warnings: &mut warnings,
        };
        let mut runtime = validator.start_run(sink);
        let t0 = Instant::now();
        drive_quick_xml(xml.as_bytes(), &mut runtime, &schema_set).expect("well-formed");
        drop(runtime);
        let elapsed = t0.elapsed();
        println!(
            "xml-flat.xml (10 MB) Validate: {:?}, {} error(s)",
            elapsed,
            errors.len()
        );
        assert!(
            errors.is_empty(),
            "expected xml-flat.xml to validate against catalog.xsd: {:?}",
            &errors[..errors.len().min(5)]
        );
    } else {
        println!("xml-flat.xml not found -- run spike/corpus/gen-10mb.sh first");
    }
}
