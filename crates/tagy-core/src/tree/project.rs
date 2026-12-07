//! Projects a parsed rowan `DOCUMENT` syntax node into the Document tree.

use super::node::{DeclarationKind, LeafKind, Node, NodeId, NodeKind};
use crate::syntax::{SyntaxKind::*, SyntaxNode};
use rowan::NodeOrToken;

/// Projects `root` (a `SyntaxKind::DOCUMENT` node) into the ordered list of
/// top-level Nodes: the XML declaration, DOCTYPE, leading/trailing comments
/// and processing instructions, and the root Element — there is no
/// synthetic wrapper Node for the document itself.
pub fn project(root: &SyntaxNode) -> Vec<Node> {
    let mut next_id = 0u32;
    root.children()
        .filter_map(|child| top_level(&mut next_id, &child))
        .collect()
}

fn next(next_id: &mut u32) -> NodeId {
    let id = NodeId::new(*next_id);
    *next_id += 1;
    id
}

fn top_level(next_id: &mut u32, node: &SyntaxNode) -> Option<Node> {
    match node.kind() {
        ELEMENT => Some(element(next_id, node)),
        COMMENT => Some(comment(next_id, node)),
        XML_DECL | DOCTYPE_DECL | PI => Some(declaration(next_id, node)),
        _ => None,
    }
}

fn element(next_id: &mut u32, node: &SyntaxNode) -> Node {
    let id = next(next_id);
    let tag_node = node
        .children()
        .find(|c| matches!(c.kind(), START_TAG | EMPTY_TAG));
    let (tag, attributes) = tag_node
        .as_ref()
        .map(tag_and_attributes)
        .unwrap_or_default();

    let mut children = Vec::new();
    for child in node.children_with_tokens() {
        match child {
            NodeOrToken::Token(t) if t.kind() == TEXT => {
                children.push(text(next_id, t.text().to_string()));
            }
            NodeOrToken::Node(n) => match n.kind() {
                ELEMENT => children.push(element(next_id, &n)),
                COMMENT => children.push(comment(next_id, &n)),
                PI => children.push(declaration(next_id, &n)),
                CDATA => children.push(cdata(next_id, &n)),
                // START_TAG / END_TAG / EMPTY_TAG: the tag shell, not content.
                _ => {}
            },
            _ => {}
        }
    }
    Node {
        id,
        kind: NodeKind::Element { tag, attributes },
        children,
    }
}

fn comment(next_id: &mut u32, node: &SyntaxNode) -> Node {
    let id = next(next_id);
    let content = token_text(node, COMMENT_TEXT);
    Node {
        id,
        kind: NodeKind::Leaf(LeafKind::Comment { content }),
        children: Vec::new(),
    }
}

fn declaration(next_id: &mut u32, node: &SyntaxNode) -> Node {
    let id = next(next_id);
    let content = node.text().to_string();
    Node {
        id,
        kind: NodeKind::Leaf(LeafKind::Declaration {
            kind: DeclarationKind::Generic,
            content,
        }),
        children: Vec::new(),
    }
}

fn cdata(next_id: &mut u32, node: &SyntaxNode) -> Node {
    let id = next(next_id);
    let content = token_text(node, CDATA_TEXT);
    Node {
        id,
        kind: NodeKind::Leaf(LeafKind::Text {
            content,
            cdata: true,
        }),
        children: Vec::new(),
    }
}

fn text(next_id: &mut u32, content: String) -> Node {
    let id = next(next_id);
    Node {
        id,
        kind: NodeKind::Leaf(LeafKind::Text {
            content,
            cdata: false,
        }),
        children: Vec::new(),
    }
}

fn tag_and_attributes(tag_node: &SyntaxNode) -> (String, Vec<(String, String)>) {
    let mut tag = String::new();
    let mut attributes = Vec::new();
    for child in tag_node.children_with_tokens() {
        match child {
            NodeOrToken::Token(t) if t.kind() == NAME && tag.is_empty() => {
                tag = t.text().to_string();
            }
            NodeOrToken::Node(n) if n.kind() == ATTRIBUTE => {
                attributes.push(attribute(&n));
            }
            _ => {}
        }
    }
    (tag, attributes)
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
                    // Quoted value: strip the surrounding quote characters.
                    value = raw
                        .get(1..raw.len().saturating_sub(1))
                        .unwrap_or("")
                        .to_string();
                }
                _ => {}
            }
        }
    }
    (name, value)
}

fn token_text(node: &SyntaxNode, kind: crate::syntax::SyntaxKind) -> String {
    node.children_with_tokens()
        .find_map(|c| c.into_token().filter(|t| t.kind() == kind))
        .map(|t| t.text().to_string())
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::syntax::xml;

    fn project_str(src: &str) -> Vec<Node> {
        let result = xml::parse(src);
        assert!(
            result.error.is_none(),
            "unexpected parse error: {:?}",
            result.error.map(|e| e.message)
        );
        project(&xml::syntax_node(result.green))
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
            NodeKind::Leaf(LeafKind::Text { content, cdata }) => {
                assert!(*cdata);
                assert!(content.contains("<ok/>"), "content: {content:?}");
            }
            _ => unreachable!(),
        }
    }
}
