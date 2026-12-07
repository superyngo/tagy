//! The public `Snapshot` shape handed back by `Session::snapshot`.
//!
//! This is a strict subset of the spec's full Snapshot (§The Session seam):
//! windowed View rows plus a total count only. Detail panel, Breadcrumb,
//! Problems, and Resource-request fields are later work — see
//! `docs/plan/2026-12-07-tagy-core-m1-plan.md`, "Not in M1".

pub use crate::tree::node::{DeclarationKind, NodeId};
pub use crate::tree::view::ViewRowKind;

/// A window of the current View rows, plus how many rows there are in total
/// (for host-side scrollbar sizing).
#[derive(Debug, Clone)]
pub struct Snapshot {
    pub rows: Vec<ViewRow>,
    pub total_rows: usize,
}

/// One row of the flattened Document tree. See `crate::tree::view::ViewRow`
/// for field meaning; this is its public-facing copy.
#[derive(Debug, Clone)]
pub struct ViewRow {
    pub id: NodeId,
    pub depth: u32,
    pub kind: ViewRowKind,
    pub text: String,
}

impl From<&crate::tree::view::ViewRow> for ViewRow {
    fn from(row: &crate::tree::view::ViewRow) -> Self {
        Self {
            id: row.id,
            depth: row.depth,
            kind: row.kind,
            text: row.text.clone(),
        }
    }
}
