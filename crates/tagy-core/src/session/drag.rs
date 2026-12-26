//! Where Nodes that are dragged over the tree would go (M36). A host says
//! which row the pointer is over and where on it; what that means, and whether
//! it can be, is decided here.

use super::*;
use crate::snapshot::{DropPlace, DropZone};

/// One place the pointer can mean.
#[derive(Clone, Copy)]
struct Place {
    target: NodeId,
    position: InsertPosition,
    line_row: usize,
    line_depth: usize,
}

impl Session {
    /// The View rows that `MoveTo` takes along with `moved`: those of the
    /// other selected **Nodes** when it is one of them, of what is inside,
    /// and of the comments that belong to them. Refused when nothing can be
    /// moved now.
    pub fn dragged(&self, moved: NodeId) -> Result<Range<usize>, Refusal> {
        if self.filter().is_some() {
            return Err(refusal(Reason::EndFilterFirst));
        }
        let (parent, range) = self.targets(moved)?;
        let gone = match self.format {
            SourceFormat::Markdown => range,
            SourceFormat::Xml | SourceFormat::Html => self.extent(&parent, range).gone,
        };
        let siblings = &children_at(&self.nodes, &parent)[gone];
        let mut kept = self.rows.borrow_mut();
        let rows = kept.get_or_insert_with(|| view::rows(&self.nodes, &self.view()));
        let row = |node: &Node| rows.iter().position(|row| row.id == node.id);
        // A blank at either end has no row.
        let start = siblings.iter().find_map(row);
        let last = siblings.iter().rev().find_map(row);
        let (Some(start), Some(last)) = (start, last) else {
            return Err(refusal(Reason::NoSuchNode));
        };
        let depth = rows[last].depth;
        let inside = rows[last + 1..].iter().take_while(|row| row.depth > depth);
        Ok(start..last + 1 + inside.count())
    }

    /// What `MoveTo` to send when `moved`, and with it the other selected
    /// Nodes when it is one of them, are dropped on `zone` of the View row
    /// `row`; a `row` after the last one is the space below the tree. `depth`
    /// says how far in the pointer is, which counts below the last row of a
    /// subtree, where the Nodes can go after it or after an Element around.
    ///
    /// `Ok(None)` where nothing would happen: on the moved Nodes themselves,
    /// or where they are. Refused where they cannot be, as far as that shows
    /// without making the move; `MoveTo` may still refuse.
    pub fn drop_at(
        &self,
        moved: NodeId,
        row: usize,
        zone: DropZone,
        depth: usize,
    ) -> Result<Option<DropPlace>, Refusal> {
        if self.raw.is_some() || self.repair.is_some() {
            return Ok(None);
        }
        if self.filter().is_some() {
            return Err(refusal(Reason::EndFilterFirst));
        }
        let (parent, range) = self.targets(moved)?;
        self.check_root_stays(&parent, range.clone(), Reason::MoveRoot)?;
        let mut kept = self.rows.borrow_mut();
        let rows = kept.get_or_insert_with(|| view::rows(&self.nodes, &self.view()));
        let places = self.places(rows, row, zone, depth);
        // The nearest one where the Nodes can be; else why not the nearest.
        let mut refused = None;
        for place in places {
            match self.dropped(&parent, &range, place) {
                Ok(found) => return Ok(found),
                Err(refusal) => {
                    refused.get_or_insert(refusal);
                }
            }
        }
        refused.map_or(Ok(None), Err)
    }

    /// The places the pointer can mean, the one it means most first.
    fn places(&self, rows: &[view::Row], row: usize, zone: DropZone, depth: usize) -> Vec<Place> {
        let place = |at: usize, position, line_row, line_depth| Place {
            target: rows[at].id,
            position,
            line_row,
            line_depth,
        };
        let Some(over) = rows.get(row) else {
            // Below the tree. XML has one Element at the top, which holds the
            // rest.
            let is_element = |at: &usize| {
                let node = view::node_of(&self.nodes, rows, &rows[*at]);
                matches!(node.kind, NodeKind::Element { .. })
            };
            let mut top = (0..rows.len()).filter(|&at| rows[at].depth == 0);
            if self.format == SourceFormat::Xml {
                let root = top.find(is_element);
                return root
                    .map(|at| place(at, InsertPosition::Inside, at, 0))
                    .into_iter()
                    .collect();
            }
            return top
                .next_back()
                .map(|at| place(at, InsertPosition::After, rows.len(), 0))
                .into_iter()
                .collect();
        };
        let over_depth = over.depth as usize;
        match zone {
            DropZone::Top => vec![place(row, InsertPosition::Before, row, over_depth)],
            DropZone::Middle => vec![place(row, InsertPosition::Inside, row, over_depth)],
            DropZone::Bottom => {
                let next = rows.get(row + 1).map_or(0, |next| next.depth as usize);
                // An open Element: the line below it is above its first child.
                if next > over_depth {
                    return vec![place(row + 1, InsertPosition::Before, row + 1, next)];
                }
                // After the row, or after an Element that ends there too.
                let mut at = row;
                let mut places = vec![place(row, InsertPosition::After, row + 1, over_depth)];
                while rows[at].depth as usize > next {
                    at = rows[at].parent();
                    let depth = rows[at].depth as usize;
                    places.push(place(at, InsertPosition::After, row + 1, depth));
                }
                // The deeper one of two that are as near comes first.
                places
                    .sort_by_key(|place| place.line_depth.abs_diff(depth.clamp(next, over_depth)));
                places
            }
        }
    }

    /// What dropping the siblings `range` at `parent` on `place` does.
    fn dropped(
        &self,
        parent: &[usize],
        range: &Range<usize>,
        place: Place,
    ) -> Result<Option<DropPlace>, Refusal> {
        let Place {
            target, position, ..
        } = place;
        let path = self.locate(target)?;
        if path.starts_with(parent) && path.get(parent.len()).is_some_and(|i| range.contains(i)) {
            return Ok(None);
        }
        let is_there = match self.format {
            SourceFormat::Markdown => {
                let (to, index, _) = self.markdown_destination(parent, range, target, position)?;
                to == parent && range.start <= index && index <= range.end
            }
            SourceFormat::Xml | SourceFormat::Html => {
                self.check_drop(parent, range, &path, position)?;
                let gone = self.extent(parent, range.clone()).gone;
                self.is_there(&path, position, parent, &gone)?
            }
        };
        Ok((!is_there).then_some(DropPlace {
            target,
            position,
            line_row: place.line_row,
            line_depth: place.line_depth,
        }))
    }

    /// Why the siblings `range` at `parent` cannot be at `position` of the
    /// Node at `path`, as far as their kinds tell.
    fn check_drop(
        &self,
        parent: &[usize],
        range: &Range<usize>,
        path: &[usize],
        position: InsertPosition,
    ) -> Result<(), Refusal> {
        let node = node_at(&self.nodes, path);
        if position == InsertPosition::Inside {
            if !matches!(node.kind, NodeKind::Element { .. }) {
                return Err(refusal(Reason::InsideLeaf));
            }
            return self.check_can_hold(node.id);
        }
        if path.len() > 1 {
            return Ok(());
        }
        // Beside the root: XML has comments and instructions there, and no
        // format keeps spaces there as a Node.
        for node in &children_at(&self.nodes, parent)[range.clone()] {
            match &node.kind {
                NodeKind::Leaf(LeafKind::Text {
                    content,
                    cdata: false,
                    ..
                }) if content.trim().is_empty() => {
                    return Err(refusal(Reason::TextBesideRoot));
                }
                NodeKind::Element { .. } | NodeKind::Leaf(LeafKind::Text { .. })
                    if self.format == SourceFormat::Xml =>
                {
                    return Err(refusal(Reason::OnlyMiscBesideRoot));
                }
                _ => {}
            }
        }
        Ok(())
    }
}
