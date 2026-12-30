//! The edits of a Markdown document that change which Nodes there are.
//!
//! What stands on lines of its own is taken out and put in by
//! [`Session::replace_blocks`], which knows about blank lines and about what
//! quotes and items put before each line. What stands in a line is replaced
//! as it is. Both say what they want the tree to be, and
//! `edit::markdown::restructure` refuses all else.

use super::markdown::{splice, tag_at};
use super::*;
use crate::edit::markdown::{self as edit_markdown, Change, Want};
use crate::syntax::markdown;

/// Something to put on lines of its own.
struct Piece<'a> {
    /// All but its first line start as the lines beside it.
    text: String,
    /// What its first and its last Node are: [`Session::kind`].
    ends: (String, String),
    want: Vec<Want<'a>>,
}

/// An edit worked out but not made.
struct Restructured {
    edit: Edit,
    /// The first new Node.
    first: Option<NodeId>,
    selected: Option<NodeId>,
    next_id: u32,
}

/// An edit that is not made: the text and the Nodes it changes.
type Draft<'a> = (Splice, Change<'a>);

impl Session {
    pub(super) fn insert_markdown(
        &mut self,
        target: NodeId,
        position: InsertPosition,
        text: &str,
    ) -> Result<(), Refusal> {
        let (parent, index) = self.markdown_place(target, position)?;
        let draft = self.drafted_insert(&parent, index, position, text, vec![Want::Fresh])?;
        let is_text = |index: Option<usize>| {
            let siblings = children_at(&self.nodes, &parent);
            index
                .and_then(|index| siblings.get(index))
                .is_some_and(|node| matches!(node.kind, NodeKind::Leaf(LeafKind::Text { .. })))
        };
        let beside_text = is_text(index.checked_sub(1)) || is_text(Some(index));
        let done = self.restructured(vec![draft]);
        let done = done.map_err(|refused| match beside_text && is_plain(text) {
            true => refusal(Reason::TextBesideText),
            false => refused,
        })?;
        self.commit_markdown(done, None);
        Ok(())
    }

    /// Where a Node goes, as a path of the parent and an index.
    fn markdown_place(
        &self,
        target: NodeId,
        position: InsertPosition,
    ) -> Result<(Vec<usize>, usize), Refusal> {
        if position != InsertPosition::Inside {
            let (parent, range) = self.targets(target)?;
            let siblings = children_at(&self.nodes, &parent);
            let after = edit::trailing_comment_of(siblings, range.end - 1, &self.text);
            let index = match position {
                InsertPosition::Before => range.start,
                _ => after.map_or(range.end, |comment| comment + 1),
            };
            return Ok((parent, index));
        }
        let path = self.locate(target)?;
        let node = node_at(&self.nodes, &path);
        match node.tag() {
            "" => Err(refusal(Reason::InsideLeaf)),
            tag @ ("thematic_break" | "linebreak" | "footnote_reference") => {
                Err(refusal(Reason::AlwaysEmpty(tag.to_string())))
            }
            "code_block" | "html_block" | "code" | "html_inline" if !node.children.is_empty() => {
                Err(refusal(Reason::TextBesideText))
            }
            _ => Ok((path, node.children.len())),
        }
    }

    /// `text` as the new child `index` of the Node at `parent`.
    fn drafted_insert<'a>(
        &'a self,
        parent: &[usize],
        index: usize,
        position: InsertPosition,
        text: &str,
        want: Vec<Want<'a>>,
    ) -> Result<Draft<'a>, Refusal> {
        let siblings = children_at(&self.nodes, parent);
        let container = (!parent.is_empty()).then(|| node_at(&self.nodes, parent));
        let tag = container.map_or("", Node::tag);
        let eol = line_ending(&self.text, 0);
        let block = format::with_line_ends(trimmed_lines(text), eol);
        if matches!(tag, "table_row" | "table_header") || tag == "table" && index == 0 {
            return Err(refusal(Reason::TableShape));
        }
        let in_line =
            self.goes_in_line(parent, index, position) && (tag != "item" || is_plain(text));
        if in_line {
            let place = match (
                index.checked_sub(1).and_then(|i| siblings.get(i)),
                container,
            ) {
                (Some(before), _) => before.span.end,
                (None, _) if index < siblings.len() => siblings[index].span.start,
                (None, Some(container)) => self.start_inside(container),
                (None, None) => unreachable!("beside the blocks at the top is no line"),
            };
            // A heading needs a space after its mark.
            let needs_space = siblings.is_empty()
                && tag == "heading"
                && !self.text[..place].ends_with([' ', '\t']);
            let text = markdown::indented(
                &format::with_line_ends(text, eol),
                &self.line_prefix(&[parent, &[0]].concat()),
            );
            let text = if needs_space {
                format!(" {text}")
            } else {
                text
            };
            let change = Change {
                parent: parent.to_vec(),
                range: index..index,
                want,
            };
            return Ok((splice(place..place, &text), change));
        }
        if block.is_empty() {
            return Err(refusal(Reason::EmptyText));
        }
        if let (Some(container), true) = (container, siblings.is_empty()) {
            return Ok(self.fill_markdown(parent, container, &block, want));
        }
        let piece = self.piece(parent, index, block, want)?;
        Ok(self.replace_blocks(parent, index..index, vec![piece]))
    }

    /// `block` for the place `index` among the children at `parent`, which
    /// has some.
    fn piece<'a>(
        &self,
        parent: &[usize],
        index: usize,
        block: String,
        want: Vec<Want<'a>>,
    ) -> Result<Piece<'a>, Refusal> {
        let siblings = children_at(&self.nodes, parent);
        let tag = tag_at(&self.nodes, parent);
        let block = match tag {
            "list" => {
                let beside = match index.checked_sub(1) {
                    Some(before) => (&siblings[before], 1),
                    None => (&siblings[0], 0),
                };
                self.as_items(&block, beside)
                    .ok_or_else(|| refusal(Reason::NeedsItem))?
            }
            _ => block,
        };
        let ends = match tag {
            "table" => ("table_row".to_string(), "table_row".to_string()),
            "list" => ("item".to_string(), "item".to_string()),
            _ => ends_of(&block),
        };
        Ok(Piece {
            text: markdown::indented(&block, &self.prefix_in(parent)),
            ends,
            want,
        })
    }

    /// `block` in a container, a code block or a list without anything in it.
    fn fill_markdown<'a>(
        &self,
        path: &[usize],
        container: &Node,
        block: &str,
        want: Vec<Want<'a>>,
    ) -> Draft<'a> {
        let raw = &self.text[container.span.clone()];
        let mut prefix = markdown::prefix_at(&self.text, container.span.start);
        let (place, before, after) = if container.tag() == "code_block" {
            // Between the lines of the fence.
            let line = raw.find('\n').map_or(raw.len(), |at| at + 1);
            let place = container.span.start + line;
            let eol = line_ending(&self.text, container.span.start);
            match line == raw.len() {
                true => (container.span.end, format!("{eol}{prefix}"), String::new()),
                false => (place, prefix.clone(), eol.to_string()),
            }
        } else {
            match container.tag() {
                "block_quote" => prefix.push_str("> "),
                "footnote_definition" => prefix.push_str("    "),
                _ => prefix.push_str(&" ".repeat(raw.trim_end().chars().count() + 1)),
            }
            let end = container.span.end;
            match raw.ends_with([' ', '\t']) {
                true => (end, String::new(), String::new()),
                false if self.text[end..].starts_with(' ') => {
                    (end + 1, String::new(), String::new())
                }
                false => (end, " ".to_string(), String::new()),
            }
        };
        let text = format!("{before}{}{after}", markdown::indented(block, &prefix));
        let change = Change {
            parent: path.to_vec(),
            range: 0..0,
            want,
        };
        (splice(place..place, &text), change)
    }

    /// Where the text would start in an Element without anything in it.
    fn start_inside(&self, node: &Node) -> usize {
        let raw = &self.text[node.span.clone()];
        node.span.start
            + match node.tag() {
                "link" => 1,
                "image" => 2,
                "heading" => raw.trim_end().len(),
                _ => 0,
            }
    }

    /// `block` as items like `beside`, which comes `by` numbers earlier.
    /// `None` when it is no list.
    fn as_items(&self, block: &str, (beside, by): (&Node, u64)) -> Option<String> {
        let model = markdown::mark_of(&self.text[beside.span.clone()]);
        self.with_marks(block, model, by)
    }

    /// The list `block` with the marks of one that goes on as `model` does:
    /// its numbers count from that of `model` and `by` more.
    fn with_marks(&self, block: &str, model: &str, by: u64) -> Option<String> {
        let nodes = markdown::parse(block).0;
        let [list] = &nodes[..] else { return None };
        if list.tag() != "list" {
            return None;
        }
        let number = model.trim_end_matches(['.', ')']).parse::<u64>().ok();
        let mut out = String::new();
        let mut at = list.span.start;
        for (index, item) in list.children.iter().enumerate() {
            out.push_str(&block[at..item.span.start]);
            let raw = &block[item.span.clone()];
            let old = markdown::mark_of(raw);
            let mark = match number {
                Some(number) => {
                    let end = &model[model.len() - 1..];
                    format!("{}{end}", number + by + index as u64)
                }
                None => model.to_string(),
            };
            match old != mark {
                true => {
                    let body = markdown::dedented(raw, &" ".repeat(old.len()));
                    let body = body[old.len()..].to_string();
                    out.push_str(&mark);
                    out.push_str(&markdown::indented(&body, &" ".repeat(mark.len())));
                }
                false => out.push_str(raw),
            }
            at = item.span.end;
        }
        Some(out)
    }

    pub(super) fn delete_markdown(&mut self, target: NodeId) -> Result<(), Refusal> {
        let (parent, range) = self.targets(target)?;
        let draft = self.drafted_delete(parent, range)?;
        let done = self.restructured(vec![draft])?;
        self.commit_markdown(done, None);
        Ok(())
    }

    /// What goes when the siblings `range` at `parent` do: also an Element
    /// that cannot be without them, but not the one at `kept`.
    fn vanishing(
        &self,
        mut parent: Vec<usize>,
        mut range: Range<usize>,
        kept: Option<&[usize]>,
    ) -> (Vec<usize>, Range<usize>) {
        while let Some((&index, outer)) = parent.split_last() {
            let node = node_at(&self.nodes, &parent);
            let is_all = range == (0..node.children.len());
            let is_fenced = self.text[node.span.clone()].starts_with(['`', '~']);
            let needs_some = match node.tag() {
                "paragraph" | "emph" | "strong" | "strikethrough" | "code" | "html_block"
                | "html_inline" | "list" => true,
                "code_block" => !is_fenced,
                "link" => self.text[node.span.clone()].starts_with('<'),
                _ => false,
            };
            let is_kept = kept.is_some_and(|kept| kept.starts_with(&parent));
            if !is_all || !needs_some || is_kept {
                break;
            }
            range = index..index + 1;
            parent = outer.to_vec();
        }
        (parent, range)
    }

    fn drafted_delete(
        &self,
        parent: Vec<usize>,
        range: Range<usize>,
    ) -> Result<Draft<'_>, Refusal> {
        let (parent, range) = self.vanishing(parent, range, None);
        self.drafted_removal(parent, range)
    }

    fn drafted_removal(
        &self,
        parent: Vec<usize>,
        range: Range<usize>,
    ) -> Result<Draft<'_>, Refusal> {
        let siblings = children_at(&self.nodes, &parent);
        let tag = tag_at(&self.nodes, &parent);
        if matches!(tag, "table_row" | "table_header") || tag == "table" && range.start == 0 {
            return Err(refusal(Reason::TableShape));
        }
        let span = siblings[range.start].span.start..siblings[range.end - 1].span.end;
        if tag == "code_block" {
            let after = &self.text[span.end..];
            let fence = after.len() - after.trim_start_matches(['\r', '\n', ' ', '\t', '>']).len();
            let end = match after[fence..].starts_with(['`', '~']) {
                true => span.end + fence,
                false => span.end,
            };
            let change = Change {
                parent,
                range,
                want: Vec::new(),
            };
            return Ok((splice(span.start..end, ""), change));
        }
        if self.is_part_of_line(&parent, &range) {
            let comment = edit::trailing_comment_of(siblings, range.end - 1, &self.text);
            let range = range.start..comment.map_or(range.end, |comment| comment + 1);
            let end = siblings[range.end - 1].span.end;
            // The words on both sides stay apart.
            let is_break = |node: &Node| node.tag() == "linebreak";
            let text = match siblings[range.clone()].iter().any(is_break) {
                true => {
                    let eol = line_ending(&self.text, span.start);
                    let path = [&parent[..], &[range.start]].concat();
                    format!("{eol}{}", self.line_prefix(&path))
                }
                false => String::new(),
            };
            let change = Change {
                parent,
                range,
                want: Vec::new(),
            };
            return Ok((splice(span.start..end, &text), change));
        }
        Ok(self.replace_blocks(&parent, range, Vec::new()))
    }

    pub(super) fn move_markdown(
        &mut self,
        target: NodeId,
        direction: MoveDirection,
    ) -> Result<(), Refusal> {
        let mut parent = self.locate(target)?;
        let index = parent.pop().expect("path to a Node is never empty");
        let siblings = children_at(&self.nodes, &parent);
        let is_place = |&i: &usize| !edit::is_line_space(&siblings[i]);
        let other = match direction {
            MoveDirection::Up => (0..index).rev().find(is_place),
            MoveDirection::Down => (index + 1..siblings.len()).find(is_place),
        };
        let other = other.ok_or_else(|| {
            refusal(match direction {
                MoveDirection::Up => Reason::AlreadyFirst,
                MoveDirection::Down => Reason::AlreadyLast,
            })
        })?;
        let (low, high) = (index.min(other), index.max(other));
        let mut order: Vec<usize> = (low..=high).collect();
        order.swap(0, high - low);
        let draft = self.drafted_order(&parent, low..high + 1, &order)?;
        let done = self.restructured(vec![draft])?;
        self.commit_markdown(done, Some(target));
        Ok(())
    }

    /// `node` for another place among its siblings, whose lines start with
    /// `prefix`.
    fn kept_piece<'a>(&self, node: &'a Node, prefix: &str) -> Piece<'a> {
        let raw = &self.text[node.span.clone()];
        let own = markdown::prefix_at(&self.text, node.span.start);
        Piece {
            text: match own == prefix {
                true => raw.to_string(),
                false => markdown::indented(&markdown::dedented(raw, &own), prefix),
            },
            ends: (self.kind(node), self.kind(node)),
            want: vec![Want::Same(node)],
        }
    }

    /// The siblings `range` in this `order`.
    fn drafted_order(
        &self,
        parent: &[usize],
        range: Range<usize>,
        order: &[usize],
    ) -> Result<Draft<'_>, Refusal> {
        let siblings = children_at(&self.nodes, parent);
        let tag = tag_at(&self.nodes, parent);
        if matches!(tag, "table_row" | "table_header") || tag == "table" && range.start == 0 {
            return Err(refusal(Reason::TableShape));
        }
        let raw = |index: usize| self.text[siblings[index].span.clone()].to_string();
        if range
            .clone()
            .all(|index| self.stands_in_line(parent, index))
        {
            let span = siblings[range.start].span.start..siblings[range.end - 1].span.end;
            let text: String = order.iter().map(|&index| raw(index)).collect();
            let change = Change {
                parent: parent.to_vec(),
                range,
                want: order.iter().map(|&i| Want::Same(&siblings[i])).collect(),
            };
            return Ok((splice(span, &text), change));
        }
        let prefix = self.prefix_in(parent);
        // The numbers of a list stay where they are.
        let is_ordered = tag == "list" && start_of(node_at(&self.nodes, parent)).is_some();
        let pieces = order.iter().enumerate().map(|(place, &index)| {
            let mut piece = self.kept_piece(&siblings[index], &prefix);
            let here = raw(range.start + place);
            let (old, new) = (digits(&piece.text), digits(&here));
            if is_ordered && old == new {
                piece.text.replace_range(..old, &here[..new]);
            }
            piece
        });
        let pieces = pieces.collect();
        Ok(self.replace_blocks(parent, range, pieces))
    }

    /// Whether the siblings `moving` at `from`, when they are list items,
    /// would stand at `parent` where no list is.
    fn needs_list(&self, from: &[usize], moving: &Range<usize>, parent: &[usize]) -> bool {
        let siblings = &children_at(&self.nodes, from)[moving.clone()];
        siblings.iter().all(|node| node.tag() == "item") && tag_at(&self.nodes, parent) != "list"
    }

    /// Where `MoveTo` puts the siblings `moving` at `from`. Items stand in a
    /// list: in the one beside the place, else in a new one that they bring.
    pub(super) fn markdown_destination(
        &self,
        from: &[usize],
        moving: &Range<usize>,
        target: NodeId,
        position: InsertPosition,
    ) -> Result<(Vec<usize>, usize, InsertPosition), Refusal> {
        let (mut parent, place) = self.markdown_place(target, position)?;
        if self.needs_list(from, moving, &parent) {
            let siblings = children_at(&self.nodes, &parent);
            let is_list =
                |&index: &usize| siblings.get(index).is_some_and(|node| node.tag() == "list");
            let before = place.checked_sub(1).filter(is_list);
            if let Some(list) = before.or(Some(place).filter(is_list)) {
                let end = siblings[list].children.len();
                parent.push(list);
                let place = if before.is_some() { end } else { 0 };
                return Ok((parent, place, InsertPosition::Inside));
            }
        }
        Ok((parent, place, position))
    }

    pub(super) fn move_markdown_to(
        &mut self,
        moved: NodeId,
        target: NodeId,
        position: InsertPosition,
    ) -> Result<(), Refusal> {
        if moved == target {
            return Err(refusal(Reason::MoveToItself));
        }
        let (from, moving) = self.targets(moved)?;
        let target_path = self.locate(target)?;
        if target_path.starts_with(&from)
            && target_path
                .get(from.len())
                .is_some_and(|i| moving.contains(i))
        {
            return Err(refusal(match target_path.len() == from.len() + 1 {
                true => Reason::MoveToItself,
                false => Reason::MoveIntoItself,
            }));
        }
        let all_selected = self.selected == Some(moved) && self.several().is_some();
        let (parent, place, position) =
            self.markdown_destination(&from, &moving, target, position)?;
        let needs_list = |parent: &[usize]| self.needs_list(&from, &moving, parent);
        if parent == from {
            if moving.start <= place && place <= moving.end {
                if !all_selected {
                    self.anchor = None;
                }
                return Ok(());
            }
            let range = place.min(moving.start)..place.max(moving.end);
            let rest = range.clone().filter(|i| !moving.contains(i));
            let order: Vec<usize> = match place < moving.start {
                true => moving.clone().chain(rest).collect(),
                false => rest.chain(moving.clone()).collect(),
            };
            let draft = self.drafted_order(&from, range, &order)?;
            let done = self.restructured(vec![draft])?;
            self.commit_moved(done, moved, all_selected);
            return Ok(());
        }
        // What stands in a line cannot stand between blocks, or the other way.
        let goes_in_line = self.goes_in_line(&parent, place, position);
        let is_line = self.stands_in_line(&from, moving.start);
        if moving
            .clone()
            .any(|index| self.stands_in_line(&from, index) != goes_in_line)
        {
            return Err(refusal(Reason::OtherMarkdown));
        }
        let mut text = self.markdown_fragment(&from, moving.clone());
        // Under a text, a list of numbers is read as one only from 1.
        if needs_list(&parent) && tag_at(&self.nodes, &parent) == "item" {
            let mark = markdown::mark_of(&text);
            if let Some(end) = mark.strip_prefix(|c: char| c.is_ascii_digit()) {
                let end = end.trim_start_matches(|c: char| c.is_ascii_digit());
                text = self
                    .with_marks(&text, &format!("1{end}"), 0)
                    .unwrap_or(text);
            }
        }
        let moved_nodes = &children_at(&self.nodes, &from)[moving.clone()];
        let mut want: Vec<Want> = moved_nodes.iter().map(Want::Same).collect();
        if needs_list(&parent) {
            want = vec![Want::New("list", want)];
        }
        let (left, gone) = self.vanishing(from.clone(), moving, Some(&parent));
        if left == parent && !is_line {
            // Both places are in one row of blocks.
            let block = format::with_line_ends(trimmed_lines(&text), line_ending(&self.text, 0));
            let mut moved_piece = Some(self.piece(&parent, place, block, want)?);
            let range = place.min(gone.start)..place.max(gone.end);
            let siblings = children_at(&self.nodes, &parent);
            let prefix = self.prefix_in(&parent);
            let mut pieces = Vec::new();
            for index in range.clone() {
                if index == place {
                    pieces.extend(moved_piece.take());
                }
                if !gone.contains(&index) {
                    pieces.push(self.kept_piece(&siblings[index], &prefix));
                }
            }
            pieces.extend(moved_piece);
            let draft = self.replace_blocks(&parent, range, pieces);
            let done = self.restructured(vec![draft])?;
            self.commit_moved(done, moved, all_selected);
            return Ok(());
        }
        let into = self.drafted_insert(&parent, place, position, &text, want)?;
        let out = self.drafted_removal(left, gone)?;
        let done = self.restructured(vec![into, out])?;
        self.commit_moved(done, moved, all_selected);
        Ok(())
    }

    /// As [`Self::commit_markdown`], for `MoveTo`: several stay selected when
    /// they were moved together.
    fn commit_moved(&mut self, done: Restructured, moved: NodeId, all_selected: bool) {
        self.commit_markdown(done, Some(moved));
        if !all_selected {
            self.anchor = None;
        }
    }

    pub(super) fn wrap_markdown(&mut self, target: NodeId, tag: &str) -> Result<(), Refusal> {
        let (parent, range) = self.targets(target)?;
        let siblings = children_at(&self.nodes, &parent);
        let targets = || siblings[range.clone()].iter().map(Want::Same).collect();
        let in_line = range
            .clone()
            .all(|index| self.stands_in_line(&parent, index));
        let mark = match tag {
            "emph" => "*",
            "strong" => "**",
            "strikethrough" => "~~",
            "block_quote" => ">",
            _ => return Err(refusal(Reason::MarkdownWrap)),
        };
        let around = tag_at(&self.nodes, &parent);
        if mark != ">" {
            if !in_line {
                return Err(refusal(Reason::MarkdownWrap));
            }
            let span = siblings[range.start].span.start..siblings[range.end - 1].span.end;
            let raw = &self.text[span.clone()];
            let words = raw.trim();
            if words.is_empty() {
                return Err(refusal(Reason::EmptyText));
            }
            // A mark beside a space is none.
            let (before, after) = raw.split_at(raw.len() - raw.trim_start().len());
            let after = &after[words.len()..];
            let change = Change {
                parent: parent.clone(),
                range: range.clone(),
                want: vec![Want::Blank, Want::New(tag, targets()), Want::Blank],
            };
            let text = format!("{before}{mark}{words}{mark}{after}");
            let done = self.restructured(vec![(splice(span, &text), change)])?;
            self.commit_markdown(done, None);
            return Ok(());
        }
        let is_part = self.is_part_of_line(&parent, &range);
        if is_part || matches!(around, "list" | "table" | "table_header" | "table_row") {
            return Err(refusal(Reason::MarkdownWrap));
        }
        let eol = line_ending(&self.text, 0);
        let text = markdown::quoted(&self.markdown_fragment(&parent, range.clone()));
        let inside = match in_line {
            true => vec![Want::New("paragraph", targets())],
            false => targets(),
        };
        let quote = "block_quote".to_string();
        let piece = Piece {
            text: markdown::indented(
                &format::with_line_ends(&text, eol),
                &self.prefix_in(&parent),
            ),
            ends: (quote.clone(), quote),
            want: vec![Want::New("block_quote", inside)],
        };
        let draft = self.replace_blocks(&parent, range.clone(), vec![piece]);
        let done = self.restructured(vec![draft])?;
        self.commit_markdown(done, None);
        Ok(())
    }

    pub(super) fn unwrap_markdown(&mut self, target: NodeId) -> Result<(), Refusal> {
        let mut parent = self.locate(target)?;
        let node = node_at(&self.nodes, &parent);
        let index = parent.pop().expect("path to a Node is never empty");
        let (first, last) = match (node.tag(), &node.children[..]) {
            ("", _) => return Err(refusal(Reason::UnwrapLeaf)),
            ("emph" | "strong" | "strikethrough" | "link" | "block_quote", []) => {
                return self.delete_markdown(target);
            }
            (
                "emph" | "strong" | "strikethrough" | "link" | "block_quote",
                [first, .., last] | [first @ last],
            ) => (first, last),
            _ => return Err(refusal(Reason::MarkdownUnwrap)),
        };
        let selected = Some(first.id);
        let want = node.children.iter().map(Want::Same).collect();
        let draft = if node.tag() == "block_quote" {
            let text = self.markdown_fragment(&parent, index..index + 1);
            let piece = Piece {
                text: markdown::indented(&markdown::unquoted(&text), &self.prefix_in(&parent)),
                ends: (self.kind(first), self.kind(last)),
                want,
            };
            self.replace_blocks(&parent, index..index + 1, vec![piece])
        } else {
            let text = &self.text[first.span.start..last.span.end];
            let change = Change {
                parent,
                range: index..index + 1,
                want,
            };
            (splice(node.span.clone(), text), change)
        };
        let done = self.restructured(vec![draft])?;
        self.commit_markdown(done, selected);
        Ok(())
    }

    pub(super) fn remark_markdown(&mut self, targets: Vec<NodeId>) -> Result<(), Refusal> {
        let (mut parent, mut range) = match targets[..] {
            [target] => self.targets(target)?,
            _ => self.adjacent(targets)?,
        };
        if matches!(
            tag_at(&self.nodes, &parent),
            "code" | "code_block" | "html_block" | "html_inline"
        ) {
            // It would only be more of that text.
            return Err(refusal(Reason::OtherMarkdown));
        }
        // A line that is only a comment is no paragraph.
        while let Some((&index, outer)) = parent.split_last() {
            let node = node_at(&self.nodes, &parent);
            if node.tag() != "paragraph" || range != (0..node.children.len()) {
                break;
            }
            range = index..index + 1;
            parent = outer.to_vec();
        }
        let text = self.markdown_fragment(&parent, range.clone());
        if !html::is_comment(&format!("<!--{text}-->")) {
            return Err(refusal(Reason::EndsComment));
        }
        let siblings = children_at(&self.nodes, &parent);
        let draft = if self.is_part_of_line(&parent, &range) {
            let span = siblings[range.start].span.start..siblings[range.end - 1].span.end;
            let text = format!("<!--{}-->", &self.text[span.clone()]);
            let change = Change {
                parent,
                range,
                want: vec![Want::Fresh],
            };
            (splice(span, &text), change)
        } else {
            let eol = line_ending(&self.text, 0);
            let text = format!("<!--{eol}{text}{eol}-->");
            let piece = Piece {
                text: markdown::indented(&text, &self.prefix_in(&parent)),
                ends: ("comment".into(), "comment".into()),
                want: vec![Want::Fresh],
            };
            self.replace_blocks(&parent, range, vec![piece])
        };
        let done = self.restructured(vec![draft])?;
        self.commit_markdown(done, None);
        Ok(())
    }

    pub(super) fn unremark_markdown(&mut self, target: NodeId) -> Result<(), Refusal> {
        let path = self.locate(target)?;
        let node = node_at(&self.nodes, &path);
        let NodeKind::Leaf(LeafKind::Comment { content, span }) = &node.kind else {
            return Err(refusal(Reason::Internal(
                "Unremark targets a Comment".into(),
            )));
        };
        let (&index, parent) = path.split_last().expect("path to a Node is never empty");
        let range = index..index + 1;
        let text = trimmed_lines(content);
        if text.trim().is_empty() {
            return Err(refusal(Reason::NoMarkup));
        }
        let draft = if self.stands_in_line(parent, index) {
            let change = Change {
                parent: parent.to_vec(),
                range,
                want: vec![Want::Fresh],
            };
            let text = &self.text[span.clone()];
            (splice(node.span.clone(), text), change)
        } else {
            let text = match content.starts_with(['\r', '\n']) {
                true => text,
                // `<!-- a -->` is no indented text.
                false => text.trim_start(),
            };
            let piece = Piece {
                text: markdown::indented(text, &self.prefix_in(parent)),
                ends: ends_of(text),
                want: vec![Want::Fresh],
            };
            self.replace_blocks(parent, range, vec![piece])
        };
        let done = self.restructured(vec![draft])?;
        self.commit_markdown(done, None);
        Ok(())
    }

    /// The text of the siblings `range` at `parent`, without what stands
    /// before their lines: as it would be at the top of a file.
    pub(super) fn markdown_fragment(&self, parent: &[usize], range: Range<usize>) -> String {
        let siblings = children_at(&self.nodes, parent);
        let span = siblings[range.start].span.start..siblings[range.end - 1].span.end;
        let prefix = match self.stands_in_line(parent, range.start) {
            true => self.line_prefix(&[parent, &[range.start]].concat()),
            false => markdown::prefix_at(&self.text, span.start),
        };
        markdown::dedented(&self.text[span], &prefix)
    }

    /// Works out the edit of these drafts.
    fn restructured(&self, drafts: Vec<Draft>) -> Result<Restructured, Refusal> {
        let (splices, changes): (Vec<_>, Vec<_>) = drafts.into_iter().unzip();
        let gone = changes
            .iter()
            .find(|change| change.want.is_empty())
            .map(|change| (change.parent.clone(), change.range.clone()));
        let mut next_id = self.next_id;
        let (edit, first) = edit_markdown::restructure(doc!(self), splices, changes, &mut next_id)?;
        let old = &self.nodes[edit.run.range.clone()];
        let stays = |id: NodeId| find(&edit.nodes, id).is_some() || find(old, id).is_none();
        let beside = gone.and_then(|(parent, range)| {
            let siblings = children_at(&self.nodes, &parent);
            (range.end..siblings.len())
                .chain((0..range.start).rev())
                .filter(|&index| self.has_row(siblings, index))
                .map(|index| siblings[index].id)
                .chain((!parent.is_empty()).then(|| node_at(&self.nodes, &parent).id))
                .find(|&id| stays(id))
        });
        let kept = self.selected.filter(|&id| stays(id));
        Ok(Restructured {
            selected: first.or(kept).or(beside),
            edit,
            first,
            next_id,
        })
    }

    /// Makes it, and selects `selected`, or else what is new, or what is
    /// beside something that is gone.
    fn commit_markdown(&mut self, done: Restructured, selected: Option<NodeId>) {
        self.next_id = done.next_id;
        if self.filter().is_some() {
            self.search.kept.extend(done.first);
        }
        self.commit(done.edit, selected.or(done.selected));
        if !self.has_tree() {
            // As a file that is opened without anything in it.
            self.raw = Some(Buffer::new(&self.text, self.format));
        }
    }

    /// Whether what comes to `index` at `parent` stands in a line. Inside a
    /// quote or an item it is a block.
    fn goes_in_line(&self, parent: &[usize], index: usize, position: InsertPosition) -> bool {
        let is_block = || markdown::is_container(tag_at(&self.nodes, parent));
        match position {
            InsertPosition::Before => self.stands_in_line(parent, index),
            InsertPosition::After => self.stands_in_line(parent, index - 1),
            InsertPosition::Inside => !is_block() && self.stands_in_line(parent, index),
        }
    }

    /// Whether the child `index` at `parent` stands in a line.
    fn stands_in_line(&self, parent: &[usize], index: usize) -> bool {
        if parent.is_empty() {
            return false;
        }
        let node = node_at(&self.nodes, parent);
        match node.tag() {
            "table" | "list" | "table_row" | "table_header" => false,
            tag if !markdown::is_container(tag) => tag != "code_block",
            // A text can stand right in an item.
            _ => node.children.get(index).is_some_and(|child| {
                let path = [parent, &[index]].concat();
                markdown::is_inline(child) && (!edit::is_comment(child) || self.is_in_line(&path))
            }),
        }
    }

    /// Whether the siblings `range` stand in a line, and are not all that
    /// does: not a whole text right in an item.
    fn is_part_of_line(&self, parent: &[usize], range: &Range<usize>) -> bool {
        let count = children_at(&self.nodes, parent).len();
        let is_line = |index: usize| index < count && self.stands_in_line(parent, index);
        let is_item = markdown::is_container(tag_at(&self.nodes, parent));
        range.clone().all(is_line)
            && (!is_item || range.start.checked_sub(1).is_some_and(is_line) || is_line(range.end))
    }

    /// What `node` is for the lines beside it.
    fn kind(&self, node: &Node) -> String {
        kind_in(&self.text, node)
    }

    /// Puts `pieces` in place of the siblings `range` at `parent`, on lines
    /// of their own. White space that is there stays, unless a blank line is
    /// missing.
    fn replace_blocks<'a>(
        &'a self,
        parent: &[usize],
        range: Range<usize>,
        pieces: Vec<Piece<'a>>,
    ) -> Draft<'a> {
        let siblings = children_at(&self.nodes, parent);
        let container = (!parent.is_empty()).then(|| node_at(&self.nodes, parent));
        let prefix = self.prefix_in(parent);
        let eol = line_ending(&self.text, siblings[0].span.start);
        let is_tight = self.is_tight(parent);
        let join = |left: &str, right: &str, gap: Option<&str>| {
            let is_needed = needs_blank(left, right, is_tight);
            match gap {
                Some(gap) if !is_needed || has_blank(gap) => gap.to_string(),
                _ if is_needed => format!("{eol}{}{eol}{prefix}", prefix.trim_end()),
                _ => format!("{eol}{prefix}"),
            }
        };
        let end_of = |index: usize| {
            let end = siblings[index].span.end;
            match siblings[index].tag() {
                // The line below the header belongs to it.
                "table_header" => {
                    let line = self.text[end..].find('\n').map_or(end, |at| end + at + 1);
                    let rest = &self.text[line..];
                    line + rest.find(['\r', '\n']).unwrap_or(rest.len())
                }
                _ => end,
            }
        };
        // What is between the sibling `index` and the next.
        let gap_after = |index: usize| {
            let next = siblings.get(index + 1)?;
            Some(&self.text[end_of(index)..next.span.start])
        };
        let before = range.start.checked_sub(1);
        let after = Some(range.end).filter(|&index| index < siblings.len());
        let start = before.map_or_else(|| siblings[range.start].span.start, end_of);
        let mut end = after.map_or_else(
            || start.max(end_of(range.end - 1)),
            |i| siblings[i].span.start,
        );
        let mut text = String::new();
        let mut last = before.map(|index| self.kind(&siblings[index]));
        let mut want = Vec::new();
        for (index, mut piece) in pieces.into_iter().enumerate() {
            let gap = match index {
                0 => before.and_then(gap_after),
                _ => gap_after(range.start + index - 1).filter(|_| range.len() > 1),
            };
            if let Some(last) = &last {
                text.push_str(&join(last, &piece.ends.0, gap));
            }
            text.push_str(&piece.text);
            want.append(&mut piece.want);
            last = Some(piece.ends.1);
        }
        if let (Some(last), Some(after)) = (last, after) {
            let next = self.kind(&siblings[after]);
            let around = [
                before.and_then(gap_after),
                (after > 0).then(|| gap_after(after - 1)).flatten(),
            ];
            // One with a blank line, if there is one.
            let gap = match want.is_empty() {
                true => around
                    .into_iter()
                    .flatten()
                    .max_by_key(|gap| has_blank(gap)),
                false => around[1],
            };
            text.push_str(&join(&last, &next, gap));
        }
        // An ordered list goes on starting with its number.
        let number = container.filter(|_| before.is_none()).and_then(start_of);
        if let Some(number) = number {
            if want.is_empty() {
                end += digits(&self.text[end..]);
                text.push_str(number);
            } else {
                text.replace_range(..digits(&text), number);
            }
        }
        let change = Change {
            parent: parent.to_vec(),
            range,
            want,
        };
        (splice(start..end, &text), change)
    }

    /// Whether what is at `parent` stands in a list without blank lines, or
    /// is such a list.
    fn is_tight(&self, parent: &[usize]) -> bool {
        let list = match parent {
            [] => return false,
            _ if node_at(&self.nodes, parent).tag() == "list" => parent,
            [list @ .., _] if node_at(&self.nodes, parent).tag() == "item" => list,
            _ => return false,
        };
        attribute(node_at(&self.nodes, list), "tight") == Some("true")
    }
}

pub(super) fn attribute<'a>(node: &'a Node, name: &str) -> Option<&'a str> {
    match &node.kind {
        NodeKind::Element { attributes, .. } => {
            let found = attributes.iter().find(|(n, _)| n == name);
            found.map(|(_, value)| &**value)
        }
        NodeKind::Leaf(_) => None,
    }
}

/// The number an ordered list starts with.
fn start_of(node: &Node) -> Option<&str> {
    (node.tag() == "list").then(|| attribute(node, "start"))?
}

/// How many digits `text` starts with.
fn digits(text: &str) -> usize {
    text.len() - text.trim_start_matches(|c: char| c.is_ascii_digit()).len()
}

fn kind_in(text: &str, node: &Node) -> String {
    let kind = match &node.kind {
        NodeKind::Leaf(LeafKind::Comment { .. }) => "comment",
        NodeKind::Leaf(LeafKind::Declaration { .. }) => "definition",
        NodeKind::Element { tag, .. } if tag == "code_block" => {
            match text[node.span.clone()].starts_with(['`', '~']) {
                true => "code_block",
                false => "indented",
            }
        }
        NodeKind::Element { tag, .. } if markdown::is_block(tag) => tag,
        _ => "paragraph",
    };
    kind.to_string()
}

/// What the first and the last Node of `block` are.
fn ends_of(block: &str) -> (String, String) {
    let nodes = markdown::parse(block).0;
    let kind = |node: Option<&Node>| node.map_or("paragraph".into(), |node| kind_in(block, node));
    (kind(nodes.first()), kind(nodes.last()))
}

/// Whether `text` is one paragraph, so that it can go into a line.
fn is_plain(text: &str) -> bool {
    match &markdown::parse(text.trim()).0[..] {
        [] => true,
        [node] => node.tag() == "paragraph",
        _ => false,
    }
}

/// `text` without blank lines before it and white space after it.
fn trimmed_lines(text: &str) -> &str {
    let text = text.trim_end();
    let blank = text.len() - text.trim_start().len();
    let start = text[..blank].rfind(['\n', '\r']).map_or(0, |at| at + 1);
    &text[start..]
}

fn has_blank(gap: &str) -> bool {
    gap.matches('\n').count() > 1
}

/// Whether there has to be a blank line between two blocks of these kinds.
/// In a list without blank lines there is one only where they would be read
/// in another way.
fn needs_blank(left: &str, right: &str, is_tight: bool) -> bool {
    match (left, right) {
        ("table_header" | "table_row", _) | ("definition", "definition") => false,
        _ if !is_tight => true,
        ("heading" | "thematic_break" | "code_block" | "comment", "paragraph") => false,
        (_, "paragraph") => true,
        ("paragraph", _) => matches!(
            right,
            "thematic_break" | "html_block" | "table" | "indented" | "definition"
        ),
        _ => false,
    }
}
