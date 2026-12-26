//! What the tests share: building a form, passkeys, and a session that confirmed it is its user.
//! Each of them takes what it needs of it.
#![allow(dead_code)]

pub mod passkeys;

use app::http::handlers::profile::confirmation;
use app::models::schema::{Audience, Node, NodeAttributes, NodeId, NodeKind, Position};
use app::models::{Application, ApplicationChangeset, FieldKey, Schema, User};
use serde_json::{Value, json};

/// What a session holds once its user has just confirmed it is them, as `with_session` takes it.
pub fn confirmed() -> Value {
    json!({ confirmation::CONFIRMED_AT: laravel::now().timestamp().as_second() })
}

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
        read_only: false,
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

/// The first field of the schema with the label, such as the `Name` of a repository factory's
/// `with_form()`.
pub fn labelled(schema: &Schema, label: &str) -> NodeId {
    schema
        .placed()
        .into_iter()
        .find(|place| place.node.attributes.label == label)
        .map(|place| place.node.id.clone())
        .expect("the schema has a field with the label")
}

/// Answers the field outside any repetition in the draft of the application, in the name of its
/// owner, as the form does: from a view of the draft, whose sequence is 0.
pub async fn write_answer(
    application: &Application,
    owner: &User,
    field: &NodeId,
    value: Value,
) -> laravel::Result<()> {
    let key = FieldKey {
        node: field.clone(),
        row: None,
    };

    ApplicationChangeset::draft_of(application)
        .await?
        .write_answer(owner, &key, Some(value), 0)
        .await?;

    Ok(())
}

/// Answers the `Name` that a repository factory's `with_form()` asks for, so that the application
/// can be submitted.
pub async fn answer_name(application: &Application, owner: &User) -> laravel::Result<()> {
    let name = labelled(&application.schema().await?, "Name");

    write_answer(application, owner, &name, json!("Ada")).await
}
