//! O4 spike: XSD crate comparison and DTD-to-XSD translation.
//! Throwaway code; see docs/plan/2026-11-30-o4-spike.md.
//!
//! Step 7: `src/bin/harness_xsd_schema.rs` and `src/bin/harness_xmlschema.rs`,
//! one per candidate crate (feature-gated: `engine-xsd-schema`,
//! `engine-xmlschema`), against the schema + instance fixtures in
//! `fixtures/` (hand-written, small, tracked in git -- unlike
//! `spike/corpus/`, these are authored, not fetched or generated).
//!
//! Step 8: `dtd2xsd/` (a hand-written DTD parser and XSD translator,
//! `pub fn dtd2xsd::translate`), driven by `src/bin/dtd2xsd.rs` against the
//! fetched XHTML 1.0 Strict and DocBook 4.5 DTDs (`spike/corpus/schema/`).

pub mod dtd2xsd;
