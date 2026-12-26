use app::models::schema::condition::Condition;
use app::models::schema::{Audience, NodeAttributes, NodeId, NodeKind, Position, SchemaError};
use app::models::{
    self, Answer, Answers, ApplicationAtom, ApplicationChangeset, AtomData, ChangesetKind, Overlay, Repository, RowId,
    RowMarker, Schema, Shown, User,
};
use laravel::model::{create, update};
use laravel::testing::prelude::*;
use serde_json::json;

use crate::support;

use support::{after, blank, first};

/// An application started by its owner.
async fn started() -> laravel::Result<(models::Application, User)> {
    let owner = User::factory().create().await?;
    let repository = Repository::factory().published().create().await?;
    let application = models::Application::start(&repository, &owner).await?;

    Ok((application, owner))
}

/// A changeset of the user's, merged as the sequence.
async fn merged(
    application: &models::Application,
    user: &User,
    sequence: i32,
) -> laravel::Result<ApplicationChangeset> {
    create!(ApplicationChangeset {
        application,
        author: user,
        kind: ChangesetKind::OwnerCorrection,
        sequence,
        repository_revision_id: application.repository_revision_id,
        merged_at: laravel::now(),
        user_agent: "Tests",
    })
    .await
}

/// A buffer of the user's.
async fn open(
    application: &models::Application,
    user: &User,
    kind: ChangesetKind,
) -> laravel::Result<ApplicationChangeset> {
    create!(ApplicationChangeset {
        application,
        author: user,
        kind
    })
    .await
}

/// Writes to the changeset: an atom on main from its sequence if it is merged.
async fn write(
    changeset: &ApplicationChangeset,
    node: &NodeId,
    row: Option<&RowId>,
    data: AtomData,
) -> laravel::Result<ApplicationAtom> {
    create!(ApplicationAtom {
        application_id: changeset.application_id,
        changeset_id: changeset.id,
        node_id: node.clone(),
        row_id: row.cloned(),
        kind: data.kind(),
        data,
        since: changeset.sequence,
    })
    .await
}

/// Takes the atom off main from the sequence.
async fn retire(mut atom: ApplicationAtom, sequence: i32) -> laravel::Result<()> {
    update!(atom { until: sequence }).await
}

fn text(value: &str) -> AtomData {
    AtomData::Value(Answer::Text {
        value: Some(value.to_owned()),
    })
}

fn integer(value: Option<i64>) -> AtomData {
    AtomData::Value(Answer::Integer { unit: None, value })
}

fn row(position: &str, deleted: bool) -> AtomData {
    AtomData::Row(RowMarker {
        position: position.to_owned(),
        deleted,
    })
}

fn row_id(id: &str) -> RowId {
    RowId::from(id.to_owned())
}

fn shown_text(value: &str) -> Shown {
    Shown::Text(value.to_owned())
}

fn labelled(label: &str, kind: NodeKind) -> NodeAttributes {
    NodeAttributes {
        label: label.to_owned(),
        description: None,
        audience: Audience::Everyone,
        read_only: false,
        condition: None,
        kind,
    }
}

fn text_field(label: &str) -> NodeAttributes {
    labelled(
        label,
        NodeKind::Text {
            required: false,
            max_length: None,
        },
    )
}

fn integer_field(label: &str) -> NodeAttributes {
    labelled(
        label,
        NodeKind::Integer {
            required: false,
            positive: false,
            min: None,
            max: None,
            unit: None,
        },
    )
}

fn shown_when(condition: serde_json::Value, attributes: NodeAttributes) -> NodeAttributes {
    NodeAttributes {
        condition: Some(serde_json::from_value::<Condition>(condition).expect("a condition")),
        ..attributes
    }
}

fn source(id: &NodeId) -> String {
    format!("node:{id}")
}

fn inside(parent: &NodeId, after: Option<&NodeId>) -> Position {
    Position {
        parent: Some(parent.clone()),
        after: after.cloned(),
    }
}

/// A form with a name and an age.
fn identity() -> Result<(Schema, NodeId, NodeId), SchemaError> {
    let mut schema = blank();
    let name = schema.add_node(text_field("Name"), first())?;
    let age = schema.add_node(integer_field("Age"), after(&name))?;

    Ok((schema, name, age))
}

/// A form with a repetition of children, each with a name.
fn children() -> Result<(Schema, NodeId, NodeId), SchemaError> {
    let mut schema = blank();
    let children = schema.add_node(labelled("Children", NodeKind::Repetition), first())?;
    let name = schema.add_node(text_field("Name"), inside(&children, None))?;

    Ok((schema, children, name))
}

#[laravel::test]
async fn main_is_read_as_it_is_now_or_as_it_was(_app: Application) -> laravel::Result<()> {
    let (application, owner) = started().await?;
    let (schema, name, _) = identity()?;

    let answers = Answers::main(&application).await?;
    assert_eq!(answers.sequence(), 0);
    assert_eq!(answers.on(&schema).value(&name, None), None);

    let first = merged(&application, &owner, 1).await?;
    let ada = write(&first, &name, None, text("Ada")).await?;
    // A node the revision doesn't have is left out, and kept.
    write(&first, &NodeId::from("gone".to_owned()), None, text("Kept")).await?;

    let second = merged(&application, &owner, 2).await?;
    retire(ada, 2).await?;
    write(&second, &name, None, text("Ada Lovelace")).await?;

    let now = Answers::main(&application).await?;
    assert_eq!(now.sequence(), 2);
    assert_eq!(now.on(&schema).value(&name, None), Some(&shown_text("Ada Lovelace")));

    let then = Answers::as_of(&application, 1).await?;
    assert_eq!(then.sequence(), 1);
    assert_eq!(then.on(&schema).value(&name, None), Some(&shown_text("Ada")));

    Ok(())
}

#[laravel::test]
async fn an_editor_is_shown_main_with_their_buffers_over_it(_app: Application) -> laravel::Result<()> {
    let (application, owner) = started().await?;
    let reviewer = User::factory().create().await?;
    let (schema, name, age) = identity()?;

    let first = merged(&application, &owner, 1).await?;
    write(&first, &name, None, text("Ada")).await?;
    write(&first, &age, None, integer(Some(36))).await?;

    let mine = open(&application, &owner, ChangesetKind::OwnerCorrection).await?;
    write(&mine, &name, None, text("Ada Lovelace")).await?;
    // A field cleared in a buffer is cleared in its editor's view.
    write(&mine, &age, None, integer(None)).await?;

    let theirs = open(&application, &reviewer, ChangesetKind::ReviewerCorrection).await?;
    write(&theirs, &name, None, text("Augusta Ada King")).await?;

    let view = Overlay::of(&application, &mine, &schema).await?.answers();
    assert_eq!(view.sequence(), 1);

    let form = view.on(&schema);
    assert_eq!(form.value(&name, None), Some(&shown_text("Ada Lovelace")));
    assert_eq!(form.value(&age, None), None);

    // Main is as it was.
    let main = Answers::main(&application).await?.on(&schema);
    assert_eq!(main.value(&name, None), Some(&shown_text("Ada")));
    assert_eq!(main.value(&age, None), Some(&Shown::Integer(36)));

    Ok(())
}

#[laravel::test]
async fn rows_go_in_their_order_and_take_their_values_with_them(_app: Application) -> laravel::Result<()> {
    let (application, owner) = started().await?;
    let (schema, children, name) = children()?;
    let [ada, byron, clara, orphan] = ["rbbb", "rccc", "rddd", "rfff"].map(row_id);

    let first = merged(&application, &owner, 1).await?;
    write(&first, &children, Some(&ada), row("a1", false)).await?;
    write(&first, &children, Some(&byron), row("a0", false)).await?;
    // Rows of the same position go by their ids.
    write(&first, &children, Some(&clara), row("a1", false)).await?;
    for (row, value) in [(&ada, "Ada"), (&byron, "Byron"), (&clara, "Clara")] {
        write(&first, &name, Some(row), text(value)).await?;
    }
    // A value of a row that has no marker can't be reached.
    write(&first, &name, Some(&orphan), text("Nobody")).await?;

    let main = Answers::main(&application).await?.on(&schema);
    assert_eq!(main.rows(&children), [byron.clone(), ada.clone(), clara.clone()]);
    assert_eq!(main.value(&name, Some(&ada)), Some(&shown_text("Ada")));
    assert_eq!(main.value(&name, Some(&orphan)), None);

    // Deleted in a buffer, a row is gone with its values from its editor's view, and only there.
    let mine = open(&application, &owner, ChangesetKind::OwnerCorrection).await?;
    write(&mine, &children, Some(&ada), row("a1", true)).await?;

    let view = Overlay::of(&application, &mine, &schema).await?.answers().on(&schema);
    assert_eq!(view.rows(&children), [byron.clone(), clara.clone()]);
    assert_eq!(view.value(&name, Some(&ada)), None);

    let main = Answers::main(&application).await?.on(&schema);
    assert_eq!(main.value(&name, Some(&ada)), Some(&shown_text("Ada")));

    Ok(())
}

#[laravel::test]
async fn conditions_hide_what_the_answers_call_for(_app: Application) -> laravel::Result<()> {
    let (application, owner) = started().await?;

    let mut schema = blank();
    let age = schema.add_node(integer_field("Age"), first())?;
    let guardian = schema.add_node(
        shown_when(json!(["<", source(&age), 18]), text_field("Guardian")),
        after(&age),
    )?;
    let phone = schema.add_node(
        shown_when(json!(["present?", source(&guardian)]), text_field("Guardian's phone")),
        after(&guardian),
    )?;
    let notes = schema.add_node(
        shown_when(json!([">=", source(&age), 18]), labelled("Notes", NodeKind::Section)),
        after(&phone),
    )?;
    let note = schema.add_node(text_field("Note"), inside(&notes, None))?;
    let children = schema.add_node(labelled("Children", NodeKind::Repetition), after(&notes))?;
    let child_age = schema.add_node(integer_field("Age"), inside(&children, None))?;
    let school = schema.add_node(
        shown_when(json!([">=", source(&child_age), 3]), text_field("School")),
        inside(&children, Some(&child_age)),
    )?;
    let [baby, pupil] = ["rbbb", "rccc"].map(row_id);

    let first = merged(&application, &owner, 1).await?;
    write(&first, &age, None, integer(Some(40))).await?;
    write(&first, &guardian, None, text("Bob")).await?;
    write(&first, &note, None, text("A note")).await?;
    for (row, position, years) in [(&baby, "a0", 2), (&pupil, "a1", 5)] {
        write(&first, &children, Some(row), self::row(position, false)).await?;
        write(&first, &child_age, Some(row), integer(Some(years))).await?;
        write(&first, &school, Some(row), text("Elm Street")).await?;
    }

    let main = Answers::main(&application).await?.on(&schema);
    // Hidden, the guardian keeps its answer, which the conditions that follow don't see.
    assert!(!main.is_shown(&guardian, None));
    assert_eq!(main.value(&guardian, None), Some(&shown_text("Bob")));
    assert!(!main.is_shown(&phone, None));
    assert!(main.is_shown(&notes, None));
    assert!(main.is_shown(&note, None));
    // A field of a repetition is shown or hidden in each row by the answers of that row.
    assert!(!main.is_shown(&school, Some(&baby)));
    assert!(main.is_shown(&school, Some(&pupil)));

    let mine = open(&application, &owner, ChangesetKind::OwnerCorrection).await?;
    write(&mine, &age, None, integer(Some(12))).await?;

    let view = Overlay::of(&application, &mine, &schema).await?.answers().on(&schema);
    assert!(view.is_shown(&guardian, None));
    assert!(view.is_shown(&phone, None));
    // What a hidden node holds is hidden with it.
    assert!(!view.is_shown(&notes, None));
    assert!(!view.is_shown(&note, None));

    Ok(())
}

#[laravel::test]
async fn main_holds_one_live_atom_per_key(_app: Application) -> laravel::Result<()> {
    let (application, owner) = started().await?;
    let (_, name, _) = identity()?;

    let first = merged(&application, &owner, 1).await?;
    let ada = write(&first, &name, None, text("Ada")).await?;

    // Outside any repetition, the key has no row, and is the same key all the same.
    let second = merged(&application, &owner, 2).await?;
    assert!(write(&second, &name, None, text("Ada Lovelace")).await.is_err());

    retire(ada, 2).await?;
    write(&second, &name, None, text("Ada Lovelace")).await?;

    Ok(())
}

#[laravel::test]
async fn a_boolean_is_false_until_it_is_switched_on(_app: Application) -> laravel::Result<()> {
    let (application, owner) = started().await?;
    let switch = |label: &str| labelled(label, NodeKind::Boolean { required: false });

    let mut schema = blank();
    let consents = schema.add_node(switch("Consents"), first())?;
    let reason = schema.add_node(
        shown_when(json!(["=", source(&consents), false]), text_field("Why not?")),
        after(&consents),
    )?;
    let children = schema.add_node(labelled("Children", NodeKind::Repetition), after(&reason))?;
    let vaccinated = schema.add_node(switch("Vaccinated"), inside(&children, None))?;
    let ada = row_id("rbbb");

    let first = merged(&application, &owner, 1).await?;
    write(&first, &children, Some(&ada), row("a0", false)).await?;

    let form = Answers::main(&application).await?.on(&schema);
    assert_eq!(form.value(&consents, None), Some(&Shown::Boolean(false)));
    assert_eq!(form.value(&vaccinated, Some(&ada)), Some(&Shown::Boolean(false)));
    assert!(form.is_shown(&reason, None));

    // Cleared, it is off again.
    let mine = open(&application, &owner, ChangesetKind::OwnerCorrection).await?;
    write(&mine, &consents, None, AtomData::Value(Answer::Boolean { value: None })).await?;
    let view = Overlay::of(&application, &mine, &schema).await?.answers().on(&schema);
    assert_eq!(view.value(&consents, None), Some(&Shown::Boolean(false)));

    Ok(())
}
