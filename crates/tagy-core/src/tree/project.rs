//! Projects a parsed rowan `DOCUMENT` syntax node into the Document tree.

use super::node::{DeclarationKind, LeafKind, Node, NodeId, NodeKind};
use crate::syntax::{html, markdown, xml, SourceFormat, SyntaxKind::*, SyntaxNode};
use rowan::{NodeOrToken, TextRange};
use std::ops::Range;

/// The Nodes of `text`, and the next never-yet-used id. Any HTML parses.
pub fn read(text: &str, format: SourceFormat) -> Result<(Vec<Node>, u32), xml::XmlError> {
    let green = match format {
        SourceFormat::Markdown => return Ok(markdown::parse(text)),
        SourceFormat::Html => html::parse(text),
        SourceFormat::Xml => {
            let result = xml::parse(text);
            if let Some(error) = result.error {
                return Err(error);
            }
            result.green
        }
    };
    Ok(project(&SyntaxNode::new_root(green), format))
}

/// Projects `root` (a `SyntaxKind::DOCUMENT` node) into the ordered list of
/// top-level Nodes: the XML declaration, DOCTYPE, leading/trailing comments
/// and processing instructions, and the root Element — there is no
/// synthetic wrapper Node for the document itself. Also returns the next
/// never-yet-used id (the total Node count), so `Session::load` can seed
/// its own id allocator (§Node identity) without walking the tree again.
pub fn project(root: &SyntaxNode, format: SourceFormat) -> (Vec<Node>, u32) {
    let mut next_id = 0u32;
    let mut nodes = content(&mut next_id, root, format);
    mark_space(&mut nodes, false);
    (nodes, next_id)
}

/// Tells every text in `nodes` whether white space is content there.
/// `preserved`: whether it is where `nodes` are.
pub(crate) fn mark_space(nodes: &mut [Node], preserved: bool) {
    for node in nodes {
        let inside = preserves_space(node, preserved);
        match &mut node.kind {
            NodeKind::Leaf(LeafKind::Text {
                preserved: mark, ..
            }) => *mark = preserved,
            _ => mark_space(&mut node.children, inside),
        }
    }
}

/// Whether white space is content inside `node`: what it says itself, else
/// as `around` it.
pub(crate) fn preserves_space(node: &Node, around: bool) -> bool {
    match node.kind {
        NodeKind::Element { preserves, .. } => preserves.unwrap_or(around),
        NodeKind::Leaf(_) => around,
    }
}

/// HTML Elements in which white space is content. The style of a page can
/// say so of any other, which tagy does not see.
const PRESERVES: &[&str] = &[
    "listing",
    "plaintext",
    "pre",
    "script",
    "style",
    "textarea",
    "xmp",
];

/// What an Element says about the white space inside it.
fn says_of_space(tag: &str, attributes: &[(String, String)], format: SourceFormat) -> Option<bool> {
    if format == SourceFormat::Html && PRESERVES.iter().any(|p| p.eq_ignore_ascii_case(tag)) {
        return Some(true);
    }
    let space = attributes.iter().find(|(name, _)| name == "xml:space");
    match space?.1.as_str() {
        "preserve" => Some(true),
        "default" => Some(false),
        _ => None,
    }
}

fn next(next_id: &mut u32) -> NodeId {
    let id = NodeId::new(*next_id);
    *next_id += 1;
    id
}

/// Converts a rowan token/node range into a byte range in the source text.
/// Every byte of the source lands in exactly one token (§syntax module doc
/// comment), so this is exact, not an approximation.
fn span(range: TextRange) -> Range<usize> {
    let start: usize = range.start().into();
    let end: usize = range.end().into();
    start..end
}

/// The Nodes directly inside `node`. Beside the root of an XML document is no
/// TEXT, only WHITESPACE, which is no Node.
fn content(next_id: &mut u32, node: &SyntaxNode, format: SourceFormat) -> Vec<Node> {
    let mut nodes = Vec::new();
    for child in node.children_with_tokens() {
        match child {
            NodeOrToken::Token(t) if t.kind() == TEXT => {
                nodes.push(text(next_id, t.text().to_string(), span(t.text_range())));
            }
            NodeOrToken::Node(n) => match n.kind() {
                ELEMENT => nodes.push(element(next_id, &n, format)),
                COMMENT => nodes.push(comment(next_id, &n)),
                XML_DECL | DOCTYPE_DECL | PI => nodes.push(declaration(next_id, &n)),
                CDATA => nodes.push(cdata(next_id, &n)),
                // START_TAG / END_TAG / EMPTY_TAG: the tag shell, not content.
                _ => {}
            },
            _ => {}
        }
    }
    nodes
}

fn element(next_id: &mut u32, node: &SyntaxNode, format: SourceFormat) -> Node {
    let id = next(next_id);
    let whole = span(node.text_range());
    let tag_node = node
        .children()
        .find(|c| matches!(c.kind(), START_TAG | EMPTY_TAG));
    let open_tag_span = tag_node
        .as_ref()
        .map(|t| span(t.text_range()))
        .unwrap_or(0..0);
    let (tag, attributes, open_tag_name_span) = tag_node
        .as_ref()
        .map(tag_and_attributes)
        .unwrap_or_else(|| (String::new(), Vec::new(), 0..0));
    let close_tag_name_span = node
        .children()
        .find(|c| c.kind() == END_TAG)
        .and_then(|end| {
            end.children_with_tokens()
                .find_map(|c| c.into_token().filter(|t| t.kind() == NAME))
                .map(|t| span(t.text_range()))
        });

    let children = content(next_id, node, format);
    let preserves = says_of_space(&tag, &attributes, format);
    Node {
        found: Default::default(),
        id,
        kind: NodeKind::Element {
            tag,
            attributes,
            open_tag_name_span,
            close_tag_name_span,
            empty: tag_node.is_some_and(|tag| tag.kind() == EMPTY_TAG),
            preserves,
            open_tag_span,
        },
        children,
        span: whole,
    }
}

fn comment(next_id: &mut u32, node: &SyntaxNode) -> Node {
    let id = next(next_id);
    let whole = span(node.text_range());
    let (content, content_span) = token_text_and_span(node, COMMENT_TEXT);
    Node {
        found: Default::default(),
        id,
        kind: NodeKind::Leaf(LeafKind::Comment {
            content,
            span: content_span,
        }),
        children: Vec::new(),
        span: whole,
    }
}

/// Computes a Declaration's body span: everything between its opening
/// delimiter token and its closing delimiter token, both emitted as direct
/// tokens of `node` by the parser (§syntax module). A document that reached
/// `project` parsed successfully, so both delimiters are always present.
fn declaration(next_id: &mut u32, node: &SyntaxNode) -> Node {
    let id = next(next_id);
    let content = node.text().to_string();
    let (open, close) = if node.kind() == DOCTYPE_DECL {
        (L_ANGLE_BANG_DOCTYPE, R_ANGLE)
    } else {
        (L_ANGLE_QUESTION, QUESTION_R_ANGLE)
    };
    let whole = span(node.text_range());
    let body_start = node
        .children_with_tokens()
        .find_map(|c| c.into_token().filter(|t| t.kind() == open))
        .map(|t| span(t.text_range()).end)
        .unwrap_or(whole.start);
    let body_end = node
        .children_with_tokens()
        .find_map(|c| c.into_token().filter(|t| t.kind() == close))
        .map(|t| span(t.text_range()).start)
        .unwrap_or(whole.end);
    Node {
        found: Default::default(),
        id,
        kind: NodeKind::Leaf(LeafKind::Declaration {
            kind: DeclarationKind::Generic,
            content,
            span: body_start..body_end,
        }),
        children: Vec::new(),
        span: whole,
    }
}

fn cdata(next_id: &mut u32, node: &SyntaxNode) -> Node {
    let id = next(next_id);
    let whole = span(node.text_range());
    let (content, content_span) = token_text_and_span(node, CDATA_TEXT);
    Node {
        found: Default::default(),
        id,
        kind: NodeKind::Leaf(LeafKind::Text {
            content,
            cdata: true,
            preserved: false,
            span: content_span,
        }),
        children: Vec::new(),
        span: whole,
    }
}

fn text(next_id: &mut u32, content: String, content_span: Range<usize>) -> Node {
    let id = next(next_id);
    Node {
        found: Default::default(),
        id,
        kind: NodeKind::Leaf(LeafKind::Text {
            content,
            cdata: false,
            preserved: false,
            span: content_span.clone(),
        }),
        children: Vec::new(),
        span: content_span,
    }
}

fn tag_and_attributes(tag_node: &SyntaxNode) -> (String, Vec<(String, String)>, Range<usize>) {
    let mut tag = String::new();
    let mut name_span = 0..0;
    let mut attributes = Vec::new();
    for child in tag_node.children_with_tokens() {
        match child {
            NodeOrToken::Token(t) if t.kind() == NAME && tag.is_empty() => {
                tag = t.text().to_string();
                name_span = span(t.text_range());
            }
            NodeOrToken::Node(n) if n.kind() == ATTRIBUTE => {
                attributes.push(attribute(&n));
            }
            _ => {}
        }
    }
    (tag, attributes, name_span)
}

/// Where one Attribute is in the source; `value` includes its quotes. Only
/// HTML has some without a value: then that is empty, at the end.
pub struct AttributeSpans {
    pub name: Range<usize>,
    pub value: Range<usize>,
    pub has_equals: bool,
}

/// Where the Attributes of the open tag at `open_tag` in `text` are, in
/// source order. Parsed on demand instead of kept on every Node.
pub fn attribute_spans(
    text: &str,
    open_tag: Range<usize>,
    format: SourceFormat,
) -> Vec<AttributeSpans> {
    let tag = &text[open_tag.clone()];
    let root = SyntaxNode::new_root(match format {
        // It reports the missing close tag, after the tag itself.
        SourceFormat::Xml => xml::parse(tag).green,
        SourceFormat::Html => html::parse(tag),
        SourceFormat::Markdown => return Vec::new(),
    });
    let at = |range| {
        let range = span(range);
        range.start + open_tag.start..range.end + open_tag.start
    };
    root.descendants()
        .filter(|n| n.kind() == ATTRIBUTE)
        .filter_map(|n| {
            let token = |kind| {
                n.children_with_tokens()
                    .find_map(|c| c.into_token().filter(|t| t.kind() == kind))
                    .map(|t| at(t.text_range()))
            };
            Some(AttributeSpans {
                name: token(NAME)?,
                value: token(STRING).unwrap_or_else(|| {
                    let end = at(n.text_range()).end;
                    end..end
                }),
                has_equals: token(EQ).is_some(),
            })
        })
        .collect()
}

fn attribute(attr_node: &SyntaxNode) -> (String, String) {
    let mut name = String::new();
    let mut value = String::new();
    for child in attr_node.children_with_tokens() {
        if let NodeOrToken::Token(t) = child {
            match t.kind() {
                NAME if name.is_empty() => name = t.text().to_string(),
                STRING => {
                    let raw = t.text();
                    // In HTML the quotes can be left out.
                    value = match raw.starts_with(['"', '\'']) {
                        true => raw.get(1..raw.len() - 1).unwrap_or("").to_string(),
                        false => raw.to_string(),
                    };
                }
                _ => {}
            }
        }
    }
    (name, value)
}

fn token_text_and_span(
    node: &SyntaxNode,
    kind: crate::syntax::SyntaxKind,
) -> (String, Range<usize>) {
    node.children_with_tokens()
        .find_map(|c| c.into_token().filter(|t| t.kind() == kind))
        .map(|t| (t.text().to_string(), span(t.text_range())))
        .unwrap_or_else(|| {
            // Empty: the content would stand right after the opening delimiter.
            let open = node.first_token().expect("a node has its delimiters");
            let at = span(open.text_range()).end;
            (String::new(), at..at)
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn project_str(src: &str) -> Vec<Node> {
        let result = xml::parse(src);
        assert!(
            result.error.is_none(),
            "unexpected parse error: {:?}",
            result.error.map(|e| e.reason)
        );
        project(&xml::syntax_node(result.green), SourceFormat::Xml).0
    }

    fn ids(nodes: &[Node]) -> Vec<NodeId> {
        fn walk(n: &Node, out: &mut Vec<NodeId>) {
            out.push(n.id);
            for c in &n.children {
                walk(c, out);
            }
        }
        let mut out = Vec::new();
        for n in nodes {
            walk(n, &mut out);
        }
        out
    }

    #[test]
    fn ids_are_deterministic_across_loads() {
        let src = include_str!("../../tests/fixtures/basic.xml");
        assert_eq!(ids(&project_str(src)), ids(&project_str(src)));
    }

    #[test]
    fn cdata_projects_as_text_node_with_flag() {
        let nodes = project_str(include_str!("../../tests/fixtures/cdata.xml"));
        let root = nodes
            .iter()
            .find(|n| matches!(&n.kind, NodeKind::Element { tag, .. } if tag == "root"))
            .expect("root element");
        let script = root
            .children
            .iter()
            .find(|n| matches!(&n.kind, NodeKind::Element { tag, .. } if tag == "script"))
            .expect("script element");
        let cdata_child = script
            .children
            .iter()
            .find(|n| matches!(&n.kind, NodeKind::Leaf(LeafKind::Text { cdata: true, .. })))
            .expect("a CDATA text child");
        match &cdata_child.kind {
            NodeKind::Leaf(LeafKind::Text { content, cdata, .. }) => {
                assert!(*cdata);
                assert!(content.contains("<ok/>"), "content: {content:?}");
            }
            _ => unreachable!(),
        }
    }

    /// What only HTML has: text beside the root, a DOCTYPE inside an Element,
    /// and values without quotes.
    #[test]
    fn html_projects() {
        let src = "a<p b c=d e='f'><!DOCTYPE x></p>";
        let nodes = read(src, SourceFormat::Html).unwrap().0;
        assert_eq!(nodes.len(), 2);
        assert_eq!(&src[nodes[0].span.clone()], "a");
        let NodeKind::Element { attributes, .. } = &nodes[1].kind else {
            panic!("no Element: {:?}", nodes[1]);
        };
        let shown: Vec<_> = attributes.iter().map(|(n, v)| (&**n, &**v)).collect();
        assert_eq!(shown, [("b", ""), ("c", "d"), ("e", "f")]);
        assert_eq!(&src[nodes[1].children[0].span.clone()], "<!DOCTYPE x>");
    }

    /// Task 1 acceptance: a Leaf's span slices the original source text to
    /// exactly that Node's own text.
    #[test]
    fn text_span_slices_source_to_its_own_content() {
        let src = include_str!("../../tests/fixtures/basic.xml");
        let nodes = project_str(src);
        let catalog = nodes
            .iter()
            .find(|n| matches!(&n.kind, NodeKind::Element { tag, .. } if tag == "catalog"))
            .expect("catalog element");
        let book = catalog
            .children
            .iter()
            .find(|n| matches!(&n.kind, NodeKind::Element { tag, .. } if tag == "book"))
            .expect("book element");
        let title = book
            .children
            .iter()
            .find(|n| matches!(&n.kind, NodeKind::Element { tag, .. } if tag == "title"))
            .expect("title element");
        let text_node = title
            .children
            .iter()
            .find(|n| matches!(&n.kind, NodeKind::Leaf(LeafKind::Text { .. })))
            .expect("a Text child");
        match &text_node.kind {
            NodeKind::Leaf(LeafKind::Text { content, span, .. }) => {
                assert_eq!(&src[span.clone()], content);
            }
            _ => unreachable!(),
        }
    }

    /// Task 1 acceptance: an Element's open-tag spans point at the tag's own
    /// bytes, not its children's.
    #[test]
    fn element_open_tag_spans_point_at_the_tag() {
        let src = include_str!("../../tests/fixtures/basic.xml");
        let nodes = project_str(src);
        let catalog = nodes
            .iter()
            .find(|n| matches!(&n.kind, NodeKind::Element { tag, .. } if tag == "catalog"))
            .expect("catalog element");
        let book = catalog
            .children
            .iter()
            .find(|n| matches!(&n.kind, NodeKind::Element { tag, .. } if tag == "book"))
            .expect("book element");
        match &book.kind {
            NodeKind::Element {
                open_tag_name_span,
                close_tag_name_span,
                open_tag_span,
                ..
            } => {
                assert_eq!(&src[open_tag_name_span.clone()], "book");
                let close = close_tag_name_span
                    .clone()
                    .expect("book has a close tag, not self-closing");
                assert_eq!(&src[close], "book");
                assert!(src[open_tag_span.clone()].starts_with("<book"));
                assert!(src[open_tag_span.clone()].ends_with('>'));
                assert!(!src[open_tag_span.clone()].contains("</book>"));
            }
            _ => unreachable!(),
        }
    }

    /// M4 Task 1 acceptance: a Node's whole `span` slices the source to
    /// exactly that Node's own serialized form, delimiters included —
    /// distinct from a Leaf's content-only span above.
    #[test]
    fn whole_span_includes_delimiters() {
        let src = include_str!("../../tests/fixtures/basic.xml");
        let nodes = project_str(src);
        let comment = nodes
            .iter()
            .find(|n| matches!(&n.kind, NodeKind::Leaf(LeafKind::Comment { .. })))
            .expect("a top-level Comment");
        assert_eq!(&src[comment.span.clone()], "<!-- a basic document -->");

        let declaration = nodes
            .iter()
            .find(|n| matches!(&n.kind, NodeKind::Leaf(LeafKind::Declaration { .. })))
            .expect("the XML declaration");
        assert_eq!(
            &src[declaration.span.clone()],
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>"
        );

        let catalog = nodes
            .iter()
            .find(|n| matches!(&n.kind, NodeKind::Element { tag, .. } if tag == "catalog"))
            .expect("catalog element");
        let book = catalog
            .children
            .iter()
            .find(|n| matches!(&n.kind, NodeKind::Element { tag, .. } if tag == "book"))
            .expect("book element");
        assert!(src[book.span.clone()].starts_with("<book"));
        assert!(src[book.span.clone()].ends_with("</book>"));

        let cdata_src = include_str!("../../tests/fixtures/cdata.xml");
        let cdata_nodes = project_str(cdata_src);
        let root = cdata_nodes
            .iter()
            .find(|n| matches!(&n.kind, NodeKind::Element { tag, .. } if tag == "root"))
            .expect("root element");
        let script = root
            .children
            .iter()
            .find(|n| matches!(&n.kind, NodeKind::Element { tag, .. } if tag == "script"))
            .expect("script element");
        let cdata_child = script
            .children
            .iter()
            .find(|n| matches!(&n.kind, NodeKind::Leaf(LeafKind::Text { cdata: true, .. })))
            .expect("a CDATA text child");
        assert!(cdata_src[cdata_child.span.clone()].starts_with("<![CDATA["));
        assert!(cdata_src[cdata_child.span.clone()].ends_with("]]>"));
    }
}
