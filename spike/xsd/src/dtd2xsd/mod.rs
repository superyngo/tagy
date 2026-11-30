//! O4 spike step 8: a hand-written DTD-to-XSD translator (decision,
//! 2026-11-27 brainstorm: DTD support is not a hand-written validator, it is
//! parsed and translated to an equivalent XSD, handed to the XSD crate
//! chosen in step 7). Throwaway code; see docs/plan/2026-11-30-o4-spike.md.
//!
//! `expand.rs` resolves parameter-entity-driven modularity (`xs:include`
//! /`xs:import`'s DTD equivalent) into one flat declaration stream;
//! `parse.rs` turns that into a `Dtd` (model.rs); `xsd_gen.rs` emits XSD.

mod expand;
mod model;
mod parse;
mod util;
mod xsd_gen;

pub use model::{AttDefault, AttType, Content};

use std::path::Path;

pub struct Translation {
    pub xsd: String,
    /// Anything skipped or approximated, collected as it was actually
    /// encountered while translating -- not a hypothetical list.
    pub notes: Vec<String>,
}

/// Translates the DTD rooted at `entry_path` (its external subset), merged
/// with `internal_subset` if given (processed first, so an internal
/// declaration wins over an external one of the same name -- the same
/// first-wins rule the XML spec gives internal/external subset merging).
pub fn translate(entry_path: &Path, internal_subset: Option<&str>) -> Translation {
    let (flat, notes) = expand::expand_dtd(entry_path, internal_subset);
    let mut dtd = parse::parse_dtd(&flat);
    dtd.notes = notes;
    let (xsd, notes) = xsd_gen::generate(&dtd);
    Translation { xsd, notes }
}
