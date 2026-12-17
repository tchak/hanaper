//! What the tests that build a form share. Each of them takes what it needs of it.
#![allow(dead_code)]

use app::models::Schema;
use app::models::schema::{Audience, Node, NodeAttributes, NodeId, NodeKind, Position};

/// The id of the first page of a form, which is the first that its schema hands out.
pub const PAGE: &str = "cbms";

pub fn page() -> NodeId {
    NodeId::from(PAGE.to_owned())
}

/// A form of a single page, which holds nothing yet.
pub fn blank() -> Schema {
    let mut schema = Schema::default();
    let page = NodeAttributes {
        label: "Page".to_owned(),
        description: None,
        audience: Audience::Everyone,
        condition: None,
        kind: NodeKind::Page,
    };
    schema
        .add_node(page, Position::default())
        .expect("a schema takes a page");

    schema
}

/// What the first page of the form holds.
pub fn on_page(schema: &Schema) -> &[Node] {
    &schema.nodes()[0].children
}

/// First on the first page of a form.
pub fn first() -> Position {
    Position {
        parent: Some(page()),
        after: None,
    }
}

/// After another node of the first page of a form.
pub fn after(sibling: &NodeId) -> Position {
    Position {
        parent: Some(page()),
        after: Some(sibling.clone()),
    }
}
