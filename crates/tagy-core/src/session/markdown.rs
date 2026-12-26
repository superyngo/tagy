//! The edits of a Markdown document. A tag or an **Attribute** is written
//! nowhere as such, so each of them has its own way to write the marks. What
//! comes out is parsed, and refused unless it is what was asked for and
//! nothing else has changed.

use super::markdown_nodes::attribute;
use super::*;
use crate::edit::markdown as edit_markdown;
use crate::syntax::markdown;

type Attributes = [(String, String)];

impl Session {
    pub(super) fn edit_markdown(&mut self, intent: Intent) -> Result<(), Refusal> {
        match intent {
            Intent::EditText(id, text) => self.edit_markdown_text(id, &text),
            Intent::EditComment(id, text) => self.edit_markdown_comment(id, &text),
            Intent::EditDeclaration(id, text) => self.edit_markdown_declaration(id, &text),
            Intent::SetAttribute(id, name, value) => {
                self.set_markdown_attribute(id, &name, Some(&value))
            }
            Intent::RemoveAttribute(id, name) => self.set_markdown_attribute(id, &name, None),
            Intent::RenameAttribute(_, name, _) => Err(refusal(Reason::FixedAttribute(name))),
            Intent::RenameTag(..) => Err(refusal(Reason::FixedTag)),
            Intent::FormatDocument | Intent::Format(_) => Err(refusal(Reason::NoMarkdownFormat)),
            Intent::InsertNode(id, position, text) => self.insert_markdown(id, position, &text),
            Intent::DeleteNode(id) => self.delete_markdown(id),
            Intent::Wrap(id, tag) => self.wrap_markdown(id, &tag),
            Intent::Unwrap(id) => self.unwrap_markdown(id),
            Intent::Remark(ids) => self.remark_markdown(ids),
            Intent::Unremark(id) => self.unremark_markdown(id),
            Intent::Move(..) | Intent::MoveTo(..) if self.filter().is_some() => {
                Err(refusal(Reason::EndFilterFirst))
            }
            Intent::Move(id, direction) => self.move_markdown(id, direction),
            Intent::MoveTo(id, target, position) => self.move_markdown_to(id, target, position),
            _ => unreachable!("no other Intent edits the tree"),
        }
    }

    fn edit_markdown_text(&mut self, id: NodeId, new: &str) -> Result<(), Refusal> {
        let path = self.locate(id)?;
        let node = node_at(&self.nodes, &path);
        let NodeKind::Leaf(LeafKind::Text {
            content, preserved, ..
        }) = &node.kind
        else {
            return Err(refusal(Reason::Internal(
                "EditText targets a Text node".into(),
            )));
        };
        if new.is_empty() {
            return Err(refusal(Reason::EmptyText));
        }
        if new == content {
            return Ok(());
        }
        let text = self.rewritten(node.span.clone(), content, new, &self.line_prefix(&path));
        // The address of `<a:b>` is its text.
        let address = path.split_last().and_then(|(_, parent)| {
            let link = (!parent.is_empty()).then(|| node_at(&self.nodes, parent))?;
            self.text[link.span.clone()]
                .starts_with('<')
                .then_some(link.id)
        });
        let is_exact = *preserved;
        let splices = vec![Splice {
            range: node.span.clone(),
            text,
        }];
        let edit = edit_markdown::apply(doc!(self), splices, |old, now| match &now.kind {
            NodeKind::Leaf(LeafKind::Text { content, .. }) if old.id == id => {
                Some(content == new || !is_exact && same_words(content, new))
            }
            _ if old.id == id => Some(false),
            _ if Some(old.id) == address => Some(is_same_but_link(old, now)),
            _ => None,
        });
        let edit = edit.map_err(|_| refusal(Reason::MoreThanText))?;
        self.commit(edit, self.selected);
        Ok(())
    }

    fn edit_markdown_comment(&mut self, id: NodeId, new: &str) -> Result<(), Refusal> {
        let path = self.locate(id)?;
        let node = node_at(&self.nodes, &path);
        let NodeKind::Leaf(LeafKind::Comment { content, span }) = &node.kind else {
            return Err(refusal(Reason::Internal(
                "EditComment targets a Comment".into(),
            )));
        };
        if !html::is_comment(&format!("<!--{new}-->")) {
            return Err(refusal(Reason::EndsComment));
        }
        if new == content {
            return Ok(());
        }
        let prefix = match self.is_in_line(&path) {
            true => self.line_prefix(&path),
            false => markdown::prefix_at(&self.text, node.span.start),
        };
        let splices = vec![Splice {
            range: span.clone(),
            text: self.rewritten(span.clone(), content, new, &prefix),
        }];
        let edit = edit_markdown::apply(doc!(self), splices, |old, now| {
            (old.id == id).then(|| match &now.kind {
                NodeKind::Leaf(LeafKind::Comment { content, .. }) => same_words(content, new),
                _ => false,
            })
        })?;
        self.commit(edit, self.selected);
        Ok(())
    }

    fn edit_markdown_declaration(&mut self, id: NodeId, new: &str) -> Result<(), Refusal> {
        let path = self.locate(id)?;
        let node = node_at(&self.nodes, &path);
        let NodeKind::Leaf(LeafKind::Declaration {
            kind,
            content,
            span,
        }) = &node.kind
        else {
            return Err(refusal(Reason::Internal(
                "EditDeclaration targets a Declaration".into(),
            )));
        };
        let kind = *kind;
        let is_link = kind == DeclarationKind::LinkDefinition;
        let text = match is_link {
            true => {
                let prefix = markdown::prefix_at(&self.text, node.span.start);
                self.rewritten(span.clone(), content, new, &prefix)
            }
            // Without a line in it, the closing `---` comes right after.
            false if span.is_empty() && !self.text[span.end..].starts_with(['\r', '\n']) => {
                format!("{new}{}", line_ending(&self.text, 0))
            }
            false => new.to_string(),
        };
        let start = span.start;
        let splices = vec![Splice {
            range: span.clone(),
            text: text.clone(),
        }];
        let edit = edit_markdown::apply(doc!(self), splices, |old, now| match &now.kind {
            NodeKind::Leaf(LeafKind::Declaration {
                kind: now,
                content,
                span,
            }) if old.id == id => {
                let is_whole = match is_link {
                    true => same_words(content, new),
                    false => {
                        span.start == start && text.starts_with(new) && span.len() == new.len()
                    }
                };
                Some(*now == kind && is_whole)
            }
            _ if old.id == id => Some(false),
            _ if is_link => is_same_but_link(old, now).then_some(true),
            _ => None,
        });
        let edit = edit.map_err(|refused| match is_link {
            true => refused,
            false => refusal(Reason::OtherDeclaration),
        })?;
        self.commit(edit, self.selected);
        Ok(())
    }

    /// `SetAttribute`, or `RemoveAttribute` without a `value`.
    fn set_markdown_attribute(
        &mut self,
        id: NodeId,
        name: &str,
        value: Option<&str>,
    ) -> Result<(), Refusal> {
        let path = self.locate(id)?;
        let node = node_at(&self.nodes, &path);
        let NodeKind::Element {
            tag, attributes, ..
        } = &node.kind
        else {
            return Err(refusal(Reason::Internal(
                "SetAttribute targets an Element".into(),
            )));
        };
        let mut wanted = attributes.clone();
        let index = match attributes.iter().position(|(n, _)| n == name) {
            Some(index) => index,
            None => {
                if value.is_some() {
                    self.check_new_markdown_attribute(id, name)?;
                }
                if value.is_none_or(str::is_empty) {
                    return Ok(());
                }
                wanted.push((name.to_string(), String::new()));
                attributes.len()
            }
        };
        let old = wanted[index].1.clone();
        if value == Some(&*old) {
            return Ok(());
        }
        let can_go = matches!(name, "info" | "title");
        let value = match value {
            // Without a text, these are not there.
            Some("") if can_go => None,
            None if !can_go => {
                return Err(refusal(Reason::FixedAttribute(name.to_string())));
            }
            value => value,
        };
        match value {
            Some(value) => wanted[index].1 = value.to_string(),
            None => drop(wanted.remove(index)),
        }
        // Ways to write it; the first that is read as meant is taken.
        let value = value.unwrap_or_default();
        let ways = match (&**tag, name) {
            ("heading", "level") => vec![self.heading_level(node, &old, value)?],
            ("code_block", "info") => self.code_info(node, value),
            ("item", "completed") => vec![self.completed(node, value)?],
            ("link" | "image", "destination" | "title") => self.link_part(node, name, value)?,
            _ => return Err(refusal(Reason::FixedAttribute(name.to_string()))),
        };
        let is_address = self.text[node.span.clone()].starts_with('<');
        let text_in_it = node.children.first().map(|child| child.id);
        let mut refused = None;
        for splices in ways {
            let is_meant = |old: &Node, now: &Node| match &now.kind {
                NodeKind::Element {
                    tag: now_tag,
                    attributes,
                    ..
                } if old.id == id => Some(now_tag == tag && *attributes == wanted),
                _ if old.id == id => Some(false),
                NodeKind::Leaf(LeafKind::Text { .. }) if is_address => {
                    (Some(old.id) == text_in_it).then_some(true)
                }
                _ => None,
            };
            match edit_markdown::apply(doc!(self), splices, is_meant) {
                Ok(edit) => {
                    self.commit(edit, self.selected);
                    return Ok(());
                }
                Err(refusal) => refused = Some(refusal),
            }
        }
        Err(refused.unwrap_or_else(|| refusal(Reason::OtherMarkdown)))
    }

    /// Only what Markdown has a place for can be added.
    pub(super) fn check_new_markdown_attribute(
        &self,
        id: NodeId,
        name: &str,
    ) -> Result<(), Refusal> {
        let node = node_at(&self.nodes, &self.locate(id)?);
        if attribute(node, name).is_some() {
            return Err(refusal(Reason::AttributeHere(name.to_string())));
        }
        let text = &self.text[node.span.clone()];
        match (node.tag(), name) {
            ("code_block", "info") if text.starts_with(['`', '~']) => Ok(()),
            ("link", "title") if !text.starts_with('<') => {
                self.link_part(node, name, "").map(|_| ())
            }
            _ => Err(refusal(Reason::NoNewAttribute)),
        }
    }

    fn heading_level(&self, node: &Node, old: &str, new: &str) -> Result<Vec<Splice>, Refusal> {
        let level = new.parse().ok().filter(|level| (1..=6).contains(level));
        let level: usize = level.ok_or_else(|| refusal(Reason::BadLevel))?;
        let text = &self.text[node.span.clone()];
        let start = node.span.start;
        let hashes = text.len() - text.trim_start_matches('#').len();
        let is_marked = hashes.to_string() == old
            && matches!(text[hashes..].chars().next(), None | Some(' ' | '\t'));
        if is_marked {
            return Ok(vec![Splice {
                range: start..start + hashes,
                text: "#".repeat(level),
            }]);
        }
        // Its level is the line below it.
        let end = start + text.trim_end().len();
        let line =
            end - (text.trim_end().len() - text.trim_end().trim_end_matches(['=', '-']).len());
        if level <= 2 {
            let mark = if level == 1 { "=" } else { "-" };
            return Ok(vec![Splice {
                range: line..end,
                text: mark.repeat((end - line).max(3)),
            }]);
        }
        let content = &self.text[start..line];
        if content
            .trim_end_matches(['\n', '\r', ' ', '\t', '>'])
            .contains('\n')
        {
            return Err(refusal(Reason::LongHeading));
        }
        let content_end = start + content.find(['\r', '\n']).unwrap_or(content.len());
        Ok(vec![
            Splice {
                range: start..start,
                text: "#".repeat(level) + " ",
            },
            Splice {
                range: content_end..node.span.end,
                text: String::new(),
            },
        ])
    }

    fn code_info(&self, node: &Node, value: &str) -> Vec<Vec<Splice>> {
        let line = self.text[node.span.clone()].lines().next().unwrap_or("");
        let info = line.trim_start_matches(['`', '~']).trim();
        let start = node.span.start + (info.as_ptr() as usize - line.as_ptr() as usize);
        let ways = [value.to_string(), markdown::escaped(value)];
        ways.map(|text| {
            vec![Splice {
                range: start..start + info.len(),
                text,
            }]
        })
        .into()
    }

    fn completed(&self, node: &Node, value: &str) -> Result<Vec<Splice>, Refusal> {
        let mark = match value {
            "true" => "x",
            "false" => " ",
            _ => return Err(refusal(Reason::TrueOrFalse)),
        };
        let text = &self.text[node.span.clone()];
        let at = node.span.start + text.find('[').expect("a task has its box") + 1;
        let old = self.text[at..].chars().next().map_or(0, char::len_utf8);
        Ok(vec![Splice {
            range: at..at + old,
            text: mark.to_string(),
        }])
    }

    /// Ways to write the address or the title of a link or an image.
    fn link_part(&self, node: &Node, name: &str, value: &str) -> Result<Vec<Vec<Splice>>, Refusal> {
        let text = &self.text[node.span.clone()];
        if text.starts_with('<') {
            let range = node.span.start + 1..node.span.end - 1;
            // The address of `<a@b.c>` is `mailto:a@b.c`.
            let short = value.strip_prefix("mailto:");
            let short = short.filter(|_| !text[1..].starts_with("mailto:"));
            let ways = [short.unwrap_or(value), value];
            return Ok(ways.map(|way| vec![splice(range.clone(), way)]).into());
        }
        let inner = node
            .children
            .last()
            .map_or(0, |last| last.span.end - node.span.start);
        let in_definition = || refusal(Reason::InDefinition);
        let open = inner + text[inner..].find("](").ok_or_else(in_definition)?;
        if !text.ends_with(')')
            || !text[inner..open]
                .trim_matches(['[', '!', ' ', '\n'])
                .is_empty()
        {
            return Err(in_definition());
        }
        // What is between the parentheses.
        let start = node.span.start + open + 2;
        let parts = &self.text[start..node.span.end - 1];
        let address = parts.trim_start();
        let start = start + parts.len() - address.len();
        let address = address.trim_end();
        let length = match address.starts_with('<') {
            true => end_of(address, '>'),
            false => address.find(char::is_whitespace).unwrap_or(address.len()),
        };
        let title = address[length..].trim_start();
        let end = start + address.len();
        let address = start..start + length;
        let title = end - title.len()..end;
        let before = match (title.is_empty(), length) {
            (false, _) => "",
            (true, 0) => "<> ",
            (true, _) => " ",
        };
        let written = markdown::escaped(value);
        Ok(match name {
            "destination" => [value.to_string(), written.clone(), format!("<{written}>")]
                .map(|way| vec![splice(address.clone(), &way)])
                .into(),
            _ if value.is_empty() => vec![vec![splice(address.end..title.end, "")]],
            _ => [
                format!("{before}\"{value}\""),
                format!("{before}'{value}'"),
                format!("{before}\"{written}\""),
            ]
            .map(|way| vec![splice(title.clone(), &way)])
            .into(),
        })
    }

    /// Whether the text at `path` is code or HTML that stands in lines.
    fn is_raw(&self, path: &[usize]) -> bool {
        let parent = (path.len() > 1).then(|| node_at(&self.nodes, &path[..path.len() - 1]));
        parent.is_some_and(|parent| matches!(parent.tag(), "code_block" | "html_block"))
    }

    /// Whether the **Comment** at `path` stands in a line, not on lines of its
    /// own.
    pub(super) fn is_in_line(&self, path: &[usize]) -> bool {
        let (&index, parent) = path.split_last().expect("a path to a Node is never empty");
        if parent.is_empty() {
            return false;
        }
        let parent = node_at(&self.nodes, parent);
        // A text can stand right in an item, and a comment after it.
        !markdown::is_container(parent.tag())
            || index.checked_sub(1).is_some_and(|before| {
                let gap = parent.children[before].span.end..parent.children[index].span.start;
                markdown::is_inline(&parent.children[before]) && !self.text[gap].contains('\n')
            })
    }

    /// What stands before each line but the first of the text at `path`.
    pub(super) fn line_prefix(&self, path: &[usize]) -> String {
        if self.is_raw(path) {
            return markdown::prefix_at(&self.text, node_at(&self.nodes, path).span.start);
        }
        // The block it stands in.
        let mut block = &path[..path.len() - 1];
        while let Some((&index, outer)) = block.split_last() {
            let tag = tag_at(&self.nodes, block);
            let is_first = index == 0;
            return match tag_at(&self.nodes, outer) {
                _ if tag == "item" => self.prefix_in(block),
                "item" | "footnote_definition" if is_first && markdown::is_block(tag) => {
                    self.prefix_in(outer)
                }
                _ if markdown::is_block(tag) => {
                    markdown::prefix_at(&self.text, node_at(&self.nodes, block).span.start)
                }
                _ => {
                    block = outer;
                    continue;
                }
            };
        }
        String::new()
    }

    /// What stands before each line but the first of the children at
    /// `parent`, which has some.
    pub(super) fn prefix_in(&self, parent: &[usize]) -> String {
        let first = &children_at(&self.nodes, parent)[0];
        let of_first = || markdown::prefix_at(&self.text, first.span.start);
        if parent.is_empty() {
            return of_first();
        }
        let node = node_at(&self.nodes, parent);
        let around = markdown::prefix_at(&self.text, node.span.start);
        let raw = &self.text[node.span.clone()];
        match node.tag() {
            "item" => {
                let mark = markdown::mark_of(raw).len();
                let after = &raw[mark..];
                let spaces = after.len() - after.trim_start_matches(' ').len();
                match after[spaces..].chars().next() {
                    Some('\t') => of_first(),
                    // Below the mark, or text that is indented as code.
                    None | Some('\r' | '\n') => around + &" ".repeat(mark + 1),
                    _ if spaces > 4 => around + &" ".repeat(mark + 1),
                    // A box, as in `- [x] a`, belongs to the text.
                    _ => around + &" ".repeat(mark + spaces),
                }
            }
            "footnote_definition" => around + "    ",
            _ => of_first(),
        }
    }

    /// `new` in place of the text `old` at `span`: each line gets what stands
    /// before it in the file. A new one gets `added`.
    fn rewritten(&self, span: Range<usize>, old: &str, new: &str, added: &str) -> String {
        let raw = self.text[span].split('\n');
        let old: Vec<(&str, &str)> = (raw.zip(old.split('\n')))
            .map(|(raw, line)| (raw.strip_suffix(line).unwrap_or_default(), line))
            .collect();
        let new: Vec<&str> = new.split('\n').collect();
        let most = old.len().min(new.len());
        let is_kept = |old_line: usize, new_line: usize| old[old_line].1 == new[new_line];
        let first = (0..most).take_while(|&line| is_kept(line, line)).count();
        let last = (1..=most - first)
            .take_while(|&back| is_kept(old.len() - back, new.len() - back))
            .count();
        let mut out = String::new();
        for (line, text) in new.iter().enumerate() {
            let was = match new.len() - line {
                back if back <= last => Some(old.len() - back),
                _ => Some(line).filter(|&line| line < old.len() - last),
            };
            if line > 0 {
                out.push('\n');
                out.push_str(match was {
                    Some(was) if was > 0 => old[was].0,
                    _ => added,
                });
            }
            out.push_str(text);
        }
        out
    }
}

/// The tag of the Element at `path`; empty for the document.
pub(super) fn tag_at<'a>(nodes: &'a [Node], path: &[usize]) -> &'a str {
    match path {
        [] => "",
        _ => node_at(nodes, path).tag(),
    }
}

pub(super) fn splice(range: Range<usize>, text: &str) -> Splice {
    Splice {
        range,
        text: text.to_string(),
    }
}

/// How long the part of `text` is that ends in the first `close` without a
/// `\` before it.
fn end_of(text: &str, close: char) -> usize {
    let mut is_escaped = false;
    for (at, c) in text.char_indices() {
        if c == close && !is_escaped {
            return at + c.len_utf8();
        }
        is_escaped = c == '\\' && !is_escaped;
    }
    text.len()
}

/// Whether they differ only in white space around lines, which Markdown
/// leaves out in many places.
fn same_words(a: &str, b: &str) -> bool {
    let lines = |text: &str| -> Vec<String> {
        let lines = text.trim().split('\n');
        lines.map(|line| line.trim().to_string()).collect()
    };
    lines(a) == lines(b)
}

/// Whether both are the same link or image, wherever it leads.
fn is_same_but_link(old: &Node, new: &Node) -> bool {
    let others = |attributes: &Attributes| {
        let is_other = |(name, _): &&(String, String)| name != "destination" && name != "title";
        attributes.iter().filter(is_other).count()
    };
    match (&old.kind, &new.kind) {
        (
            NodeKind::Element {
                tag: a,
                attributes: old,
                ..
            },
            NodeKind::Element {
                tag: b,
                attributes: new,
                ..
            },
        ) => a == b && matches!(&**a, "link" | "image") && others(old) == others(new),
        _ => false,
    }
}
