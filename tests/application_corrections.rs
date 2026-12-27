use std::iter;

use app::http::Notice;
use app::models::schema::{Audience, Condition, NodeAttributes, NodeId, NodeKind, Position, Unit};
use app::models::{
    self, Answer, Answers, ApplicationAtom, ApplicationChangeset, ApplicationDocument, ApplicationOwnership, AtomData,
    AtomKind, ChangesetKind, FieldKey, Form, Merge, Reader, Repository, RowId, RowMarker, RowRef, TeamMembership, User,
    UserAgent,
};
use laravel::model::{create, row};
use laravel::str;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use serde_json::{Value, json};

use crate::support;

use support::labelled;

struct Fields {
    /// Required.
    name: NodeId,
    member: NodeId,
    /// Shown to members only, like the note.
    number: NodeId,
    /// For the reviewers only.
    note: NodeId,
    children: NodeId,
    child: NodeId,
}

/// An application of Ada, a member of number 42 with two children, submitted by the first of its
/// two owners.
struct Fixture {
    application: models::Application,
    owner: User,
    other: User,
    repository: Repository,
    fields: Fields,
    byron: RowId,
    annabella: RowId,
}

async fn fixture() -> laravel::Result<Fixture> {
    let owner = User::factory().create().await?;
    let other = User::factory().create().await?;
    let mut repository = Repository::factory().with_reviewers().with_form().create().await?;

    let fields = repository
        .edit_schema(|schema| {
            let name = labelled(schema, "Name");
            let on_page = |after: &NodeId| Position {
                parent: Some(support::page()),
                after: Some(after.clone()),
            };
            let member = schema.add_node(
                field("Already a member", NodeKind::Boolean { required: false }),
                on_page(&name),
            )?;
            let for_members = Condition::parse(&json!(["=", format!("node:{member}"), true])).ok();
            let number = schema.add_node(
                NodeAttributes {
                    condition: for_members.clone(),
                    ..field("Member number", text())
                },
                on_page(&member),
            )?;
            let note = schema.add_node(
                NodeAttributes {
                    condition: for_members,
                    audience: Audience::Reviewers,
                    ..field("Note", text())
                },
                on_page(&number),
            )?;
            let children = schema.add_node(field("Children", NodeKind::Repetition), on_page(&note))?;
            let child = schema.add_node(
                field("First name", text()),
                Position {
                    parent: Some(children.clone()),
                    after: None,
                },
            )?;

            Ok(Fields {
                name,
                member,
                number,
                note,
                children,
                child,
            })
        })
        .await?;
    repository.publish(&User::factory().create().await?, &browser()).await?;

    let mut application = models::Application::start(&repository, &owner).await?;
    create!(ApplicationOwnership {
        application: &application,
        user: &other
    })
    .await?;

    let draft = ApplicationChangeset::draft_of(&application).await?;
    for (field, value) in [
        (&fields.name, json!("Ada")),
        (&fields.member, json!(true)),
        (&fields.number, json!("42")),
    ] {
        draft.write_answer(&owner, &key(field, None), Some(value), 0).await?;
    }
    let mut rows = Vec::new();
    for (name, position) in [("Byron", "a0"), ("Annabella", "a1")] {
        let row = draft
            .add_row(&owner, &fields.children, str::uuid(), position.to_owned(), 0)
            .await?;
        draft
            .write_answer(&owner, &key(&fields.child, Some(&row)), Some(json!(name)), 0)
            .await?;
        rows.push(row);
    }
    application.submit(&owner, &browser()).await?;

    let annabella = rows.pop().expect("two rows");
    let byron = rows.pop().expect("two rows");

    Ok(Fixture {
        application,
        owner,
        other,
        repository,
        fields,
        byron,
        annabella,
    })
}

fn browser() -> UserAgent {
    UserAgent::new("Firefox")
}

fn field(label: &str, kind: NodeKind) -> NodeAttributes {
    NodeAttributes {
        label: label.to_owned(),
        description: None,
        audience: Audience::Everyone,
        read_only: false,
        condition: None,
        kind,
    }
}

fn text() -> NodeKind {
    NodeKind::Text {
        required: false,
        max_length: None,
    }
}

fn key(field: &NodeId, row: Option<&RowId>) -> FieldKey {
    FieldKey {
        node: field.clone(),
        row: row.cloned().map(RowRef::Id),
    }
}

impl Fixture {
    fn path(&self, rest: &str) -> String {
        format!("/applications/{}{rest}", self.application.id)
    }

    async fn open(&self, app: &Application, owner: &User) {
        app.post(self.path("/correction"))
            .acting_as(owner)
            .await
            .assert_redirect_to(self.path("/correction"));
    }

    /// The page of the owner's correction.
    async fn page(&self, app: &Application, owner: &User) -> TestResponse {
        app.get(self.path("/correction")).acting_as(owner).await
    }

    async fn write(&self, app: &Application, owner: &User, key: &str, value: Value, sequence: i32) -> TestResponse {
        app.put(self.path(&format!("/answers/{key}")))
            .acting_as(owner)
            .header("accept", "application/json")
            .json(json!({ "value": value, "sequence": sequence }))
            .await
    }

    async fn change_row(
        &self,
        app: &Application,
        owner: &User,
        row: &RowId,
        change: Value,
        sequence: i32,
    ) -> TestResponse {
        let mut change = change;
        change["sequence"] = json!(sequence);

        app.put(self.path(&format!("/rows/{row}")))
            .acting_as(owner)
            .header("accept", "application/json")
            .json(change)
            .await
    }

    async fn revert(&self, app: &Application, owner: &User, what: &str) -> TestResponse {
        app.delete(self.path(what))
            .acting_as(owner)
            .header("accept", "application/json")
            .await
    }

    async fn send(&self, app: &Application, owner: &User) -> TestResponse {
        app.post(self.path("/correction/merge"))
            .acting_as(owner)
            .from(&self.path("/correction?page=review-and-submit"))
            .header("user-agent", "Safari")
            .await
    }

    /// Corrects the application from its latest version and sends it, as the owner.
    async fn corrected(&self, app: &Application, owner: &User, key: &str, value: Value) -> laravel::Result<()> {
        let sequence = self.main().await?.sequence();
        self.open(app, owner).await;
        self.write(app, owner, key, value, sequence).await.assert_no_content();
        self.send(app, owner).await.assert_redirect_to(self.path(""));

        Ok(())
    }

    /// Main, on the revision the application answers by now.
    async fn main(&self) -> laravel::Result<Form> {
        let application = self.application.fresh().await?.expect("the application exists");

        Ok(Answers::main(&application).await?.on(&application.schema().await?))
    }

    /// What main answers to the field, as it is written.
    async fn answer(&self, field: &NodeId, row: Option<&RowId>) -> laravel::Result<Option<String>> {
        Ok(self
            .main()
            .await?
            .value(field, row)
            .and_then(|shown| shown.written(None)))
    }

    async fn corrections(&self) -> laravel::Result<Vec<ApplicationChangeset>> {
        ApplicationChangeset::query()
            .filter(ApplicationChangeset::application_id.eq(self.application.id))
            .filter(ApplicationChangeset::kind.ne(ChangesetKind::Draft))
            .order_by(ApplicationChangeset::sequence)
            .get()
            .await
    }
}

impl Fixture {
    /// The address of the application for its reviewers.
    fn reviewed(&self, rest: &str) -> String {
        format!(
            "/repositories/{}/applications/{}{rest}",
            self.repository.id, self.application.id
        )
    }

    /// Adds the user to the team the application was submitted to.
    async fn enrol(&self, user: &User) -> laravel::Result<TeamMembership> {
        let team = self.application.team().first_or_fail().await?;

        create!(TeamMembership { team: &team, user }).await
    }

    async fn reviewer(&self) -> laravel::Result<User> {
        let reviewer = User::factory().create().await?;
        self.enrol(&reviewer).await?;

        Ok(reviewer)
    }

    /// Answers the note, which the owners aren't shown, in a review merged as the sequence 2.
    async fn annotate(&self) -> laravel::Result<ApplicationChangeset> {
        let review = create!(ApplicationChangeset {
            application: &self.application,
            author: &self.other,
            kind: ChangesetKind::Review,
            sequence: 2,
            repository_revision_id: self.application.repository_revision_id,
            merged_at: laravel::now(),
            user_agent: "Tests",
        })
        .await?;
        let data = AtomData::Value(Answer::Text {
            value: Some("Seen".to_owned()),
        });
        create!(ApplicationAtom {
            application_id: self.application.id,
            changeset_id: review.id,
            node_id: self.fields.note.clone(),
            kind: data.kind(),
            data,
            since: 2,
        })
        .await?;

        Ok(review)
    }

    /// The last changeset merged.
    async fn last_merged(&self) -> laravel::Result<ApplicationChangeset> {
        ApplicationChangeset::query()
            .filter(ApplicationChangeset::application_id.eq(self.application.id))
            .filter(ApplicationChangeset::sequence.is_not_null())
            .order_by(ApplicationChangeset::sequence.desc())
            .first_or_fail()
            .await
    }

    /// What the versions of the answer are told as at the address of the application.
    async fn versions(&self, app: &Application, reader: &User, path: String, key: &str) -> laravel::Result<Vec<Value>> {
        let response = app
            .get(format!("{path}/answers/{key}/versions"))
            .acting_as(reader)
            .await;
        response.assert_ok();
        let told: Value = response.json();

        Ok(told["versions"]
            .as_array()
            .expect("the versions")
            .iter()
            .map(|version| {
                json!([
                    version["kind"],
                    version["user"],
                    version["answer"]["value"],
                    version["unit"]
                ])
            })
            .collect())
    }

    async fn open_as_reviewer(&self, app: &Application, reviewer: &User) {
        app.post(self.reviewed("/correction"))
            .acting_as(reviewer)
            .await
            .assert_redirect_to(self.reviewed("/correction"));
    }

    async fn write_as_reviewer(
        &self,
        app: &Application,
        reviewer: &User,
        key: &str,
        value: Value,
        sequence: i32,
    ) -> TestResponse {
        app.put(self.reviewed(&format!("/correction/answers/{key}")))
            .acting_as(reviewer)
            .header("accept", "application/json")
            .json(json!({ "value": value, "sequence": sequence }))
            .await
    }

    async fn send_as_reviewer(&self, app: &Application, reviewer: &User) -> TestResponse {
        app.post(self.reviewed("/correction/merge"))
            .acting_as(reviewer)
            .from(&self.reviewed("/correction?page=review-and-submit"))
            .await
    }
}

/// Asserts that the owner is shown their correction with these conflicts, whatever else they hold.
fn has_conflicts(expected: Value) -> impl FnOnce(Value) -> bool {
    move |conflicts| {
        let bare: Vec<Value> = conflicts
            .as_array()
            .into_iter()
            .flatten()
            .map(|conflict| {
                let mut conflict = conflict.clone();
                if let Some(conflict) = conflict.as_object_mut() {
                    conflict.remove("position");
                    conflict.remove("values");
                }

                conflict
            })
            .collect();

        json!(bare) == expected
    }
}

#[laravel::test]
async fn owners_correct_a_submitted_application(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let (owner, name) = (&fixture.owner, &fixture.fields.name);

    app.get(fixture.path(""))
        .acting_as(owner)
        .await
        .assert_inertia()
        .equals("can.correct", true)
        .equals("has_correction", false);
    // Without a correction open, there is only the application to show.
    fixture.page(&app, owner).await.assert_redirect_to(fixture.path(""));

    fixture.open(&app, owner).await;
    // A second press goes on with the one that is open.
    fixture.open(&app, owner).await;
    assert_eq!(fixture.corrections().await?.len(), 1);

    fixture
        .write(&app, owner, name.as_str(), json!("Ada Lovelace"), 1)
        .await
        .assert_no_content();

    fixture
        .page(&app, owner)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Applications/Correction")
        .equals("form.answers.sequence", 1)
        .equals(&format!("form.answers.values.{name}.value"), "Ada Lovelace")
        .equals(&format!("correction.main.values.{name}.value"), "Ada")
        .has_count("correction.conflicts", 0)
        .satisfies("form", |form: Value| {
            !form.to_string().contains(fixture.fields.note.as_str())
        });

    // Nobody else sees it until it is sent.
    for viewer in [owner, &fixture.other] {
        app.get(fixture.path(""))
            .acting_as(viewer)
            .await
            .assert_inertia()
            .equals(&format!("form.answers.values.{name}.value"), "Ada")
            .equals("has_correction", viewer.id == owner.id);
    }

    let sent = fixture.send(&app, owner).await;
    sent.assert_redirect_to(fixture.path(""));
    app.get(fixture.path(""))
        .acting_as(owner)
        .with_cookies_from(&sent)
        .await
        .assert_inertia()
        .flash("notice", Notice::CorrectionSent)
        .equals("has_correction", false)
        .equals("form.answers.sequence", 2)
        .equals(&format!("form.answers.values.{name}.value"), "Ada Lovelace");

    let [correction] = &fixture.corrections().await?[..] else {
        panic!("one correction");
    };
    assert_eq!(correction.sequence, Some(2));
    assert_eq!(correction.author_id, Some(owner.id));
    assert_eq!(correction.user_agent.as_deref(), Some("Safari"));
    assert_eq!(
        correction.repository_revision_id,
        Some(fixture.application.repository_revision_id)
    );

    // What it replaced stays, as the application was submitted.
    let schema = fixture.application.schema().await?;
    let submitted = Answers::as_of(&fixture.application, 1).await?.on(&schema);
    assert_eq!(
        submitted.value(name, None).and_then(|shown| shown.written(None)),
        Some("Ada".to_owned())
    );

    Ok(())
}

#[laravel::test]
async fn a_write_left_over_from_the_draft_is_not_one_to_a_correction(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let (owner, name) = (&fixture.owner, &fixture.fields.name);
    fixture.open(&app, owner).await;

    fixture
        .write(&app, owner, name.as_str(), json!("Ada King"), 0)
        .await
        .assert_invalid(&["sequence"]);

    Ok(())
}

#[laravel::test]
async fn rows_are_corrected_too(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let owner = &fixture.owner;
    let Fields { children, child, .. } = &fixture.fields;
    fixture.open(&app, owner).await;

    // One is deleted, one changed, one added, and one added then deleted.
    fixture
        .change_row(&app, owner, &fixture.byron, json!({ "deleted": true }), 1)
        .await
        .assert_ok();
    fixture
        .write(&app, owner, &format!("{child}:{}", fixture.annabella), json!("Anne"), 1)
        .await
        .assert_no_content();
    for (name, position) in [("Ralph", "a2"), ("Nobody", "a3")] {
        let lid = str::uuid();
        app.post(fixture.path("/rows"))
            .acting_as(owner)
            .header("accept", "application/json")
            .json(json!({ "repetition": children, "lid": lid, "position": position, "sequence": 1 }))
            .await
            .assert_ok();
        fixture
            .write(&app, owner, &format!("{child}:{lid}"), json!(name), 1)
            .await
            .assert_no_content();
        if name == "Nobody" {
            app.put(fixture.path(&format!("/rows/{lid}")))
                .acting_as(owner)
                .header("accept", "application/json")
                .json(json!({ "deleted": true, "sequence": 1 }))
                .await
                .assert_ok();
        }
    }

    fixture.send(&app, owner).await.assert_redirect_to(fixture.path(""));

    let main = fixture.main().await?;
    let names: Vec<_> = main
        .rows(children)
        .iter()
        .map(|row| main.value(child, Some(row)).and_then(|shown| shown.written(None)))
        .collect();
    assert_eq!(names, [Some("Anne".to_owned()), Some("Ralph".to_owned())]);
    assert!(
        !ApplicationAtom::query()
            .filter(ApplicationAtom::lid.is_not_null() | ApplicationAtom::since.is_null())
            .exists()
            .await?
    );
    // The row added then deleted leaves nothing.
    assert_eq!(
        ApplicationAtom::query()
            .filter(ApplicationAtom::since.eq(2))
            .count()
            .await?,
        4
    );

    Ok(())
}

#[laravel::test]
async fn a_correction_clears_what_it_hides_and_that_only(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let Fields {
        member, number, note, ..
    } = &fixture.fields;
    fixture.annotate().await?;

    let owner = &fixture.owner;
    fixture.open(&app, owner).await;
    // Written while its field was still shown.
    fixture
        .write(&app, owner, number.as_str(), json!("43"), 2)
        .await
        .assert_no_content();
    fixture
        .write(&app, owner, member.as_str(), json!(false), 2)
        .await
        .assert_no_content();
    fixture.send(&app, owner).await.assert_redirect_to(fixture.path(""));

    assert_eq!(fixture.answer(number, None).await?, None);
    assert_eq!(fixture.answer(note, None).await?, None);

    // It doesn't come back with its field.
    fixture.corrected(&app, owner, member.as_str(), json!(true)).await?;
    assert_eq!(fixture.answer(number, None).await?, None);

    Ok(())
}

#[laravel::test]
async fn a_correction_clears_as_many_answers_as_a_repetition_holds(_app: Application) -> laravel::Result<()> {
    let owner = User::factory().create().await?;
    let mut repository = Repository::factory().with_reviewers().with_form().create().await?;
    let (name, member, stays, shown_to_members) = repository
        .edit_schema(|schema| {
            let name = labelled(schema, "Name");
            let member = schema.add_node(
                field("Already a member", NodeKind::Boolean { required: false }),
                support::after(&name),
            )?;
            let for_members = Condition::parse(&json!(["=", format!("node:{member}"), true])).ok();
            let stays = schema.add_node(field("Stays", NodeKind::Repetition), support::after(&member))?;
            let mut shown_to_members: Vec<NodeId> = Vec::new();

            for index in 0..60 {
                let position = Position {
                    parent: Some(stays.clone()),
                    after: shown_to_members.last().cloned(),
                };
                let attributes = NodeAttributes {
                    condition: for_members.clone(),
                    ..field(&format!("Stay {index}"), text())
                };

                shown_to_members.push(schema.add_node(attributes, position)?);
            }

            Ok((name, member, stays, shown_to_members))
        })
        .await?;
    repository.publish(&User::factory().create().await?, &browser()).await?;

    let mut application = models::Application::start(&repository, &owner).await?;
    let draft = ApplicationChangeset::draft_of(&application).await?;
    draft
        .write_answer(&owner, &key(&name, None), Some(json!("Ada")), 0)
        .await?;
    draft
        .write_answer(&owner, &key(&member, None), Some(json!(true)), 0)
        .await?;

    // Written straight to the draft: so many answers would take long to write one at a time.
    let rows: Vec<RowId> = (0..100).filter_map(RowId::nth).collect();
    let written = |node: &NodeId, row: &RowId, data: AtomData| {
        row!(ApplicationAtom {
            application_id: application.id,
            changeset_id: draft.id,
            node_id: node.clone(),
            row_id: row.clone(),
            kind: data.kind(),
            data,
        })
    };
    for row in &rows {
        let marker = AtomData::Row(RowMarker {
            position: "a0".to_owned(),
            deleted: false,
        });
        let answers = shown_to_members.iter().map(|field| {
            let here = Answer::Text {
                value: Some("Here".to_owned()),
            };

            written(field, row, AtomData::Value(here))
        });

        ApplicationAtom::insert(iter::once(written(&stays, row, marker)).chain(answers)).await?;
    }
    application.submit(&owner, &browser()).await?;

    let main = async |application: &models::Application| -> laravel::Result<Form> {
        Ok(Answers::main(application).await?.on(&application.schema().await?))
    };
    let (first, last) = (&shown_to_members[0], &shown_to_members[59]);
    assert!(main(&application).await?.value(last, rows.last()).is_some());

    let correction = ApplicationChangeset::open(&application, ChangesetKind::OwnerCorrection, &owner).await?;
    correction
        .write_answer(&owner, &key(&member, None), Some(json!(false)), 1)
        .await?;
    let merged = ApplicationChangeset::merge(&application, ChangesetKind::OwnerCorrection, &owner, &browser()).await?;
    assert_eq!(merged, Merge::Merged);

    let main = main(&application).await?;
    assert_eq!(main.value(first, rows.first()), None);
    assert_eq!(main.value(last, rows.last()), None);

    Ok(())
}

#[laravel::test]
async fn a_correction_leaves_what_a_publication_hid_as_it_is(app: Application) -> laravel::Result<()> {
    let mut fixture = fixture().await?;
    let Fields {
        name, member, number, ..
    } = &fixture.fields;
    let never = Condition::parse(&json!(["=", format!("node:{member}"), false])).ok();
    fixture
        .repository
        .edit_schema(|schema| {
            let attributes = NodeAttributes {
                condition: never.clone(),
                ..field("Member number", text())
            };
            schema.update_node(number, attributes, None).map(|_| ())
        })
        .await?;
    fixture
        .repository
        .publish(&User::factory().create().await?, &browser())
        .await?;

    fixture
        .corrected(&app, &fixture.owner, name.as_str(), json!("Ada Lovelace"))
        .await?;

    assert_eq!(fixture.answer(number, None).await?, Some("42".to_owned()));

    Ok(())
}

#[laravel::test]
async fn a_correction_hides_nothing_by_an_answer_it_no_longer_gives(app: Application) -> laravel::Result<()> {
    let mut fixture = fixture().await?;
    let reviewer = fixture.reviewer().await?;
    let owner = fixture.owner.clone();
    let Fields {
        name,
        member,
        number,
        note,
        ..
    } = &fixture.fields;

    let review = ApplicationChangeset::open(&fixture.application, ChangesetKind::Review, &reviewer).await?;
    review
        .write_answer(&reviewer, &key(note, None), Some(json!("Seen")), 1)
        .await?;
    ApplicationChangeset::merge(&fixture.application, ChangesetKind::Review, &reviewer, &browser()).await?;

    fixture.open(&app, &owner).await;
    for (field, value) in [(member, json!(false)), (name, json!("Ada King"))] {
        fixture
            .write(&app, &owner, field.as_str(), value, 2)
            .await
            .assert_no_content();
    }

    // The switch the note depends on is kept to the reviewers meanwhile.
    fixture
        .repository
        .edit_schema(|schema| {
            let attributes = NodeAttributes {
                audience: Audience::Reviewers,
                ..field("Already a member", NodeKind::Boolean { required: false })
            };
            // A field for everyone can't depend on it any longer.
            schema.update_node(number, field("Member number", text()), None)?;
            schema.update_node(member, attributes, None).map(|_| ())
        })
        .await?;
    fixture
        .repository
        .publish(&User::factory().create().await?, &browser())
        .await?;
    fixture.send(&app, &owner).await.assert_redirect_to(fixture.path(""));

    assert_eq!(fixture.answer(name, None).await?, Some("Ada King".to_owned()));
    assert_eq!(fixture.answer(note, None).await?, Some("Seen".to_owned()));

    Ok(())
}

#[laravel::test]
async fn a_correction_answers_for_the_whole_form(app: Application) -> laravel::Result<()> {
    let mut fixture = fixture().await?;
    let name = fixture.fields.name.clone();
    fixture.open(&app, &fixture.owner).await;
    fixture
        .write(&app, &fixture.owner, name.as_str(), json!(null), 1)
        .await
        .assert_no_content();

    // Published meanwhile, which asks for more.
    let email = fixture
        .repository
        .edit_schema(|schema| {
            schema.add_node(
                field(
                    "Email",
                    NodeKind::Text {
                        required: true,
                        max_length: None,
                    },
                ),
                support::first(),
            )
        })
        .await?;
    fixture
        .repository
        .publish(&User::factory().create().await?, &browser())
        .await?;

    fixture
        .send(&app, &fixture.owner)
        .await
        .assert_redirect_back_with_errors(&[email.as_str(), name.as_str()]);
    assert_eq!(fixture.main().await?.sequence(), 1);

    // It stays open, to be completed.
    for (field, value) in [(&email, "ada@example.com"), (&name, "Ada King")] {
        fixture
            .write(&app, &fixture.owner, field.as_str(), json!(value), 1)
            .await
            .assert_no_content();
    }
    fixture
        .send(&app, &fixture.owner)
        .await
        .assert_redirect_to(fixture.path(""));
    assert_eq!(fixture.answer(&email, None).await?, Some("ada@example.com".to_owned()));

    Ok(())
}

#[laravel::test]
async fn a_correction_that_changes_nothing_is_not_kept(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let (owner, name) = (&fixture.owner, &fixture.fields.name);
    fixture.open(&app, owner).await;
    for value in ["Ada King", "Ada"] {
        fixture
            .write(&app, owner, name.as_str(), json!(value), 1)
            .await
            .assert_no_content();
    }
    fixture
        .write(&app, owner, name.as_str(), json!("Ada King"), 1)
        .await
        .assert_no_content();
    fixture
        .revert(&app, owner, &format!("/answers/{name}"))
        .await
        .assert_no_content();

    let sent = fixture.send(&app, owner).await;
    app.get(fixture.path(""))
        .acting_as(owner)
        .with_cookies_from(&sent)
        .await
        .assert_inertia()
        .flash("notice", Notice::CorrectionUnchanged)
        .equals("form.answers.sequence", 1);
    assert!(fixture.corrections().await?.is_empty());

    Ok(())
}

#[laravel::test]
async fn an_answer_changed_meanwhile_is_kept_or_given_up(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let Fixture { owner, other, .. } = &fixture;
    let Fields { name, number, .. } = &fixture.fields;

    fixture.open(&app, other).await;
    for (field, value) in [(name, "Ada King"), (number, "43")] {
        fixture
            .write(&app, other, field.as_str(), json!(value), 1)
            .await
            .assert_no_content();
    }
    fixture.open(&app, owner).await;
    for (field, value) in [(name, "Ada Lovelace"), (number, "44")] {
        fixture
            .write(&app, owner, field.as_str(), json!(value), 1)
            .await
            .assert_no_content();
    }
    fixture.send(&app, owner).await.assert_redirect_to(fixture.path(""));

    let refused = fixture.send(&app, other).await;
    refused.assert_redirect_to(fixture.path("/correction?page=review-and-submit"));
    app.get(fixture.path("/correction"))
        .acting_as(other)
        .with_cookies_from(&refused)
        .await
        .assert_inertia()
        .flash("notice", Notice::CorrectionInConflict)
        .equals(
            "correction.conflicts",
            json!([
                { "type": "answer", "field": name, "row": null },
                { "type": "answer", "field": number, "row": null },
            ]),
        )
        .equals(&format!("form.answers.values.{name}.value"), "Ada King")
        .equals(&format!("correction.main.values.{name}.value"), "Ada Lovelace");
    assert_eq!(fixture.main().await?.sequence(), 2);

    // Written again from what main has by now, the one is kept, and the other is given up.
    fixture
        .write(&app, other, name.as_str(), json!("Ada King"), 2)
        .await
        .assert_no_content();
    fixture
        .revert(&app, other, &format!("/answers/{number}"))
        .await
        .assert_no_content();
    fixture.send(&app, other).await.assert_redirect_to(fixture.path(""));

    assert_eq!(fixture.answer(name, None).await?, Some("Ada King".to_owned()));
    assert_eq!(fixture.answer(number, None).await?, Some("44".to_owned()));
    assert_eq!(fixture.main().await?.sequence(), 3);

    Ok(())
}

#[laravel::test]
async fn the_same_change_made_twice_is_no_conflict(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let Fixture { owner, other, .. } = &fixture;
    let Fields { name, member, .. } = &fixture.fields;

    fixture.open(&app, other).await;
    for (field, value) in [(name, json!("Ada King")), (member, json!(false))] {
        fixture
            .write(&app, other, field.as_str(), value, 1)
            .await
            .assert_no_content();
    }
    fixture.corrected(&app, owner, name.as_str(), json!("Ada King")).await?;

    fixture.send(&app, other).await.assert_redirect_to(fixture.path(""));
    let merged = fixture.corrections().await?.pop().expect("the second correction");
    assert!(
        !ApplicationAtom::query()
            .filter(ApplicationAtom::changeset_id.eq(merged.id) & ApplicationAtom::node_id.eq(name))
            .exists()
            .await?
    );

    Ok(())
}

#[laravel::test]
async fn an_answer_in_a_row_deleted_meanwhile_is_restored_or_given_up(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let Fixture { owner, other, .. } = &fixture;
    let Fields { children, child, .. } = &fixture.fields;

    fixture.open(&app, other).await;
    for (row, name) in [(&fixture.byron, "George"), (&fixture.annabella, "Anne")] {
        fixture
            .write(&app, other, &format!("{child}:{row}"), json!(name), 1)
            .await
            .assert_no_content();
    }
    fixture.open(&app, owner).await;
    for row in [&fixture.byron, &fixture.annabella] {
        fixture
            .change_row(&app, owner, row, json!({ "deleted": true }), 1)
            .await
            .assert_ok();
    }
    fixture.send(&app, owner).await.assert_redirect_to(fixture.path(""));

    fixture
        .page(&app, other)
        .await
        .assert_inertia()
        .satisfies(
            "correction.conflicts",
            has_conflicts(json!([
                { "type": "row_deleted", "repetition": children, "row": fixture.byron },
                { "type": "row_deleted", "repetition": children, "row": fixture.annabella },
            ])),
        )
        // With what the row holds once it is restored.
        .equals("correction.conflicts.0.position", "a0")
        .equals(&format!("correction.conflicts.0.values.{child}.value"), "George");
    fixture
        .send(&app, other)
        .await
        .assert_redirect_to(fixture.path("/correction?page=review-and-submit"));

    fixture
        .change_row(&app, other, &fixture.byron, json!({ "deleted": false }), 2)
        .await
        .assert_ok();
    fixture
        .revert(&app, other, &format!("/rows/{}", fixture.annabella))
        .await
        .assert_no_content();
    fixture.send(&app, other).await.assert_redirect_to(fixture.path(""));

    assert_eq!(
        fixture.main().await?.rows(children),
        std::slice::from_ref(&fixture.byron)
    );
    assert_eq!(
        fixture.answer(child, Some(&fixture.byron)).await?,
        Some("George".to_owned())
    );

    Ok(())
}

#[laravel::test]
async fn a_row_changed_meanwhile_is_deleted_again_or_kept(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let Fixture { owner, other, .. } = &fixture;
    let Fields { children, child, .. } = &fixture.fields;

    fixture.open(&app, other).await;
    fixture.open(&app, owner).await;
    for (row, name) in [(&fixture.byron, "George"), (&fixture.annabella, "Anne")] {
        fixture
            .change_row(&app, other, row, json!({ "deleted": true }), 1)
            .await
            .assert_ok();
        fixture
            .write(&app, owner, &format!("{child}:{row}"), json!(name), 1)
            .await
            .assert_no_content();
    }
    fixture.send(&app, owner).await.assert_redirect_to(fixture.path(""));

    fixture.page(&app, other).await.assert_inertia().equals(
        "correction.conflicts",
        json!([
            { "type": "row_changed", "repetition": children, "row": fixture.byron },
            { "type": "row_changed", "repetition": children, "row": fixture.annabella },
        ]),
    );

    fixture
        .change_row(&app, other, &fixture.byron, json!({ "deleted": true }), 2)
        .await
        .assert_ok();
    fixture
        .revert(&app, other, &format!("/rows/{}", fixture.annabella))
        .await
        .assert_no_content();
    // Nothing is left to change but the row deleted.
    fixture.send(&app, other).await.assert_redirect_to(fixture.path(""));

    assert_eq!(
        fixture.main().await?.rows(children),
        std::slice::from_ref(&fixture.annabella)
    );
    assert_eq!(
        fixture.answer(child, Some(&fixture.annabella)).await?,
        Some("Anne".to_owned())
    );

    Ok(())
}

#[laravel::test]
async fn a_row_moved_twice_is_a_conflict(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let Fixture { owner, other, .. } = &fixture;

    for (who, position) in [(other, "a3"), (owner, "a2")] {
        fixture.open(&app, who).await;
        fixture
            .change_row(&app, who, &fixture.byron, json!({ "position": position }), 1)
            .await
            .assert_ok();
    }
    fixture.send(&app, owner).await.assert_redirect_to(fixture.path(""));

    fixture.page(&app, other).await.assert_inertia().equals(
        "correction.conflicts",
        json!([{ "type": "row_moved", "repetition": fixture.fields.children, "row": fixture.byron }]),
    );

    fixture
        .change_row(&app, other, &fixture.byron, json!({ "position": "a3" }), 2)
        .await
        .assert_ok();
    fixture.send(&app, other).await.assert_redirect_to(fixture.path(""));
    assert_eq!(fixture.main().await?.position(&fixture.byron), Some("a3"));

    Ok(())
}

#[laravel::test]
async fn a_row_deleted_meanwhile_is_a_conflict_for_whoever_moves_it(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let Fixture { owner, other, .. } = &fixture;

    fixture.open(&app, owner).await;
    fixture.open(&app, other).await;
    fixture
        .change_row(&app, other, &fixture.byron, json!({ "deleted": true }), 1)
        .await
        .assert_ok();
    fixture.send(&app, other).await.assert_redirect_to(fixture.path(""));

    // From a page that still shows the row.
    fixture
        .change_row(&app, owner, &fixture.byron, json!({ "position": "a5" }), 1)
        .await
        .assert_ok();

    fixture.page(&app, owner).await.assert_inertia().satisfies(
        "correction.conflicts",
        has_conflicts(json!([{
            "type": "row_deleted",
            "repetition": fixture.fields.children,
            "row": fixture.byron,
        }])),
    );

    Ok(())
}

#[laravel::test]
async fn an_answer_shown_in_part_is_confirmed_by_writing_it_again(app: Application) -> laravel::Result<()> {
    let mut fixture = fixture().await?;
    let number = |integer: bool| match integer {
        true => NodeKind::Integer {
            required: false,
            positive: false,
            min: None,
            max: None,
            unit: None,
        },
        false => NodeKind::Float {
            required: false,
            positive: false,
            min: None,
            max: None,
            unit: None,
        },
    };
    let manager = User::factory().create().await?;
    let height = fixture
        .repository
        .edit_schema(|schema| schema.add_node(field("Height", number(false)), support::first()))
        .await?;
    fixture.repository.publish(&manager, &browser()).await?;
    let owner = &fixture.owner;
    fixture.corrected(&app, owner, height.as_str(), json!(12.5)).await?;

    fixture
        .repository
        .edit_schema(|schema| {
            schema
                .update_node(&height, field("Height", number(true)), None)
                .map(|_| ())
        })
        .await?;
    fixture.repository.publish(&manager, &browser()).await?;

    let shown = fixture.main().await?.value(&height, None).cloned();
    assert_eq!(shown, Some(models::Shown::Integer(13)));
    fixture.corrected(&app, owner, height.as_str(), json!(13)).await?;

    // Confirmed, it is what the field shows, and writing it once more changes nothing.
    assert_eq!(fixture.main().await?.sequence(), 3);
    fixture.corrected(&app, owner, height.as_str(), json!(13)).await?;
    assert_eq!(fixture.main().await?.sequence(), 3);

    Ok(())
}

#[laravel::test]
async fn a_correction_is_discarded(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let (owner, name) = (&fixture.owner, &fixture.fields.name);
    fixture.open(&app, owner).await;
    fixture.open(&app, &fixture.other).await;
    fixture
        .write(&app, owner, name.as_str(), json!("Ada King"), 1)
        .await
        .assert_no_content();

    app.delete(fixture.path("/correction"))
        .acting_as(owner)
        .await
        .assert_redirect_to(fixture.path(""));

    let left = fixture.corrections().await?;
    assert_eq!(left.len(), 1);
    assert_eq!(left[0].author_id, Some(fixture.other.id));

    // Another tab still writes to it, and is told once it is loaded again.
    let refused = fixture.write(&app, owner, name.as_str(), json!("Ada"), 1).await;
    refused.assert_status(409);
    app.get(fixture.path(""))
        .acting_as(owner)
        .with_cookies_from(&refused)
        .await
        .assert_inertia()
        .flash("notice", Notice::CorrectionClosedMeanwhile);
    assert_eq!(fixture.main().await?.sequence(), 1);

    Ok(())
}

#[laravel::test]
async fn the_start_of_a_review_ends_the_corrections(app: Application) -> laravel::Result<()> {
    let mut fixture = fixture().await?;
    let reviewer = User::factory().create().await?;
    fixture.open(&app, &fixture.owner).await;
    fixture.open(&app, &fixture.other).await;

    fixture.application.start_review(&reviewer, &browser()).await?;
    assert!(fixture.corrections().await?.is_empty());

    app.get(fixture.path(""))
        .acting_as(&fixture.owner)
        .await
        .assert_inertia()
        .equals("can.correct", false);
    for path in ["/correction", "/correction/merge"] {
        app.post(fixture.path(path))
            .acting_as(&fixture.owner)
            .await
            .assert_redirect_to(fixture.path(""));
    }
    fixture
        .page(&app, &fixture.owner)
        .await
        .assert_redirect_to(fixture.path(""));
    assert!(fixture.corrections().await?.is_empty());

    // Taken back, the application can be corrected again.
    fixture.application.cancel_review(&reviewer, &browser()).await?;
    fixture.open(&app, &fixture.owner).await;

    Ok(())
}

#[laravel::test]
async fn an_owner_removed_loses_their_correction(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    fixture.open(&app, &fixture.owner).await;
    fixture.open(&app, &fixture.other).await;
    let ownership = fixture
        .application
        .ownerships()
        .filter(ApplicationOwnership::user_id.eq(fixture.other.id))
        .first_or_fail()
        .await?;

    fixture.application.remove_owner(ownership).await?;

    let left = fixture.corrections().await?;
    assert_eq!(left.len(), 1);
    assert_eq!(left[0].author_id, Some(fixture.owner.id));

    Ok(())
}

#[laravel::test]
async fn only_owners_correct_and_only_once_submitted(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let stranger = User::factory().create().await?;
    fixture.open(&app, &fixture.owner).await;

    app.get(fixture.path("/correction"))
        .acting_as(&stranger)
        .await
        .assert_not_found();
    for path in ["/correction", "/correction/merge"] {
        app.post(fixture.path(path))
            .acting_as(&stranger)
            .await
            .assert_not_found();
    }
    for path in ["/correction", "/answers/r574", "/rows/r574"] {
        app.delete(fixture.path(path))
            .acting_as(&stranger)
            .await
            .assert_not_found();
    }
    assert_eq!(fixture.corrections().await?.len(), 1);

    let draft = models::Application::start(&fixture.repository, &stranger).await?;
    app.post(format!("/applications/{}/correction", draft.id))
        .acting_as(&stranger)
        .await
        .assert_redirect_to(format!("/applications/{}", draft.id));
    assert!(
        ApplicationChangeset::open_of(&draft, ChangesetKind::OwnerCorrection, &stranger)
            .await?
            .is_none()
    );

    Ok(())
}

#[laravel::test]
async fn the_history_tells_of_the_corrections_that_were_sent(app: Application) -> laravel::Result<()> {
    let mut fixture = fixture().await?;
    let reviewer = User::factory().create().await?;
    let team = fixture.application.team().first_or_fail().await?;
    create!(TeamMembership {
        team: &team,
        user: &reviewer
    })
    .await?;
    let name = fixture.fields.name.clone();

    app.travel(1.minute());
    fixture
        .corrected(&app, &fixture.other, name.as_str(), json!("Ada Lovelace"))
        .await?;
    // One that isn't sent leaves nothing in it.
    fixture.open(&app, &fixture.owner).await;
    app.travel(1.minute());
    fixture.application.start_review(&reviewer, &browser()).await?;

    let (owner, other) = (fixture.owner.email.as_str(), fixture.other.email.as_str());
    let reviewed = format!(
        "/repositories/{}/applications/{}",
        fixture.repository.id, fixture.application.id
    );
    for (page, viewer, submitted_by, reviewed_by) in [
        (fixture.path(""), &fixture.owner, Value::Null, Value::Null),
        (reviewed, &reviewer, json!(owner), json!(reviewer.email)),
    ] {
        app.get(&page)
            .acting_as(viewer)
            .await
            .assert_ok()
            .assert_inertia()
            .satisfies("history", |history: Value| {
                let told: Vec<_> = history
                    .as_array()
                    .into_iter()
                    .flatten()
                    .map(|entry| json!([entry["type"], entry["to_state"], entry["user"]]))
                    .collect();

                json!(told)
                    == json!([
                        ["state_change", "submitted", submitted_by],
                        ["correction", null, other],
                        ["state_change", "under_review", reviewed_by],
                    ])
            });
    }

    let document = ApplicationDocument::of(&fixture.application, Reader::Applicant).await?;
    let data = serde_json::to_value(&document)?;
    assert_eq!(data["history"][1]["type"], "correction");
    assert_eq!(data["history"][1]["by"], other);
    assert!(document.render().await?.starts_with(b"%PDF-"));

    Ok(())
}

#[laravel::test]
async fn reviewers_correct_a_submitted_application_as_its_owners_do(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let reviewer = fixture.reviewer().await?;
    let Fields {
        name, children, child, ..
    } = &fixture.fields;

    // Without a correction open, there is only the application to show.
    app.get(fixture.reviewed("/correction"))
        .acting_as(&reviewer)
        .await
        .assert_redirect_to(fixture.reviewed(""));
    fixture.open_as_reviewer(&app, &reviewer).await;
    // A second press goes on with the one that is open.
    fixture.open_as_reviewer(&app, &reviewer).await;
    assert_eq!(fixture.corrections().await?.len(), 1);

    fixture
        .write_as_reviewer(&app, &reviewer, name.as_str(), json!("Ada Lovelace"), 1)
        .await
        .assert_no_content();
    let added: Value = app
        .post(fixture.reviewed("/correction/rows"))
        .acting_as(&reviewer)
        .header("accept", "application/json")
        .json(json!({ "repetition": children, "lid": str::uuid(), "position": "a2", "sequence": 1 }))
        .await
        .assert_ok()
        .json();
    let ralph: RowId = serde_json::from_value(added["id"].clone())?;
    fixture
        .write_as_reviewer(&app, &reviewer, &format!("{child}:{ralph}"), json!("Ralph"), 1)
        .await
        .assert_no_content();
    app.put(fixture.reviewed(&format!("/correction/rows/{}", fixture.byron)))
        .acting_as(&reviewer)
        .header("accept", "application/json")
        .json(json!({ "deleted": true, "sequence": 1 }))
        .await
        .assert_ok();
    // One change of each kind is taken back.
    fixture
        .write_as_reviewer(&app, &reviewer, fixture.fields.number.as_str(), json!("43"), 1)
        .await
        .assert_no_content();
    for rest in [
        format!("/correction/answers/{}", fixture.fields.number),
        format!("/correction/rows/{}", fixture.byron),
    ] {
        app.delete(fixture.reviewed(&rest))
            .acting_as(&reviewer)
            .header("accept", "application/json")
            .await
            .assert_no_content();
    }

    app.get(fixture.reviewed("/correction"))
        .acting_as(&reviewer)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Repositories/ApplicationCorrection")
        .equals("application.submitted_by", &fixture.owner.email)
        .equals(&format!("form.answers.values.{name}.value"), "Ada Lovelace")
        .equals(&format!("correction.main.values.{name}.value"), "Ada")
        .has_count(&format!("form.answers.rows.{children}"), 3)
        .has_count("correction.conflicts", 0)
        // The fields for the reviewers only aren't part of it.
        .satisfies("form", |form: Value| {
            !form.to_string().contains(fixture.fields.note.as_str())
        });
    // Nor can they be written to.
    fixture
        .write_as_reviewer(&app, &reviewer, fixture.fields.note.as_str(), json!("Late"), 1)
        .await
        .assert_status(410);

    // Nobody else sees it until it is sent.
    let another = fixture.reviewer().await?;
    for viewer in [&reviewer, &another] {
        app.get(fixture.reviewed(""))
            .acting_as(viewer)
            .await
            .assert_inertia()
            .equals("can.correct", true)
            .equals("has_correction", viewer.id == reviewer.id)
            .equals(&format!("form.answers.values.{name}.value"), "Ada");
    }

    let sent = fixture.send_as_reviewer(&app, &reviewer).await;
    sent.assert_redirect_to(fixture.reviewed(""));
    app.get(fixture.reviewed(""))
        .acting_as(&reviewer)
        .with_cookies_from(&sent)
        .await
        .assert_inertia()
        .flash("notice", Notice::CorrectionSent)
        .equals("has_correction", false);
    app.get(fixture.path(""))
        .acting_as(&fixture.owner)
        .await
        .assert_inertia()
        .equals(&format!("form.answers.values.{name}.value"), "Ada Lovelace")
        .has_count(&format!("form.answers.rows.{children}"), 3);

    let [correction] = &fixture.corrections().await?[..] else {
        panic!("one correction");
    };
    assert_eq!(correction.kind, ChangesetKind::ReviewerCorrection);
    assert_eq!(correction.sequence, Some(2));
    assert_eq!(correction.author_id, Some(reviewer.id));

    Ok(())
}

#[laravel::test]
async fn an_owner_and_a_reviewer_settle_what_both_changed(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let reviewer = fixture.reviewer().await?;
    let name = &fixture.fields.name;

    fixture.open_as_reviewer(&app, &reviewer).await;
    fixture
        .write_as_reviewer(&app, &reviewer, name.as_str(), json!("Ada King"), 1)
        .await
        .assert_no_content();
    fixture
        .corrected(&app, &fixture.owner, name.as_str(), json!("Ada Lovelace"))
        .await?;

    fixture
        .send_as_reviewer(&app, &reviewer)
        .await
        .assert_redirect_to(fixture.reviewed("/correction?page=review-and-submit"));
    app.get(fixture.reviewed("/correction"))
        .acting_as(&reviewer)
        .await
        .assert_inertia()
        .satisfies(
            "correction.conflicts",
            has_conflicts(json!([{ "type": "answer", "field": name, "row": null }])),
        );
    fixture
        .write_as_reviewer(&app, &reviewer, name.as_str(), json!("Ada King"), 2)
        .await
        .assert_no_content();
    fixture
        .send_as_reviewer(&app, &reviewer)
        .await
        .assert_redirect_to(fixture.reviewed(""));

    assert_eq!(fixture.answer(name, None).await?, Some("Ada King".to_owned()));

    Ok(())
}

#[laravel::test]
async fn the_start_of_a_review_ends_the_corrections_of_reviewers(app: Application) -> laravel::Result<()> {
    let mut fixture = fixture().await?;
    let (reviewer, another) = (fixture.reviewer().await?, fixture.reviewer().await?);
    fixture.open_as_reviewer(&app, &reviewer).await;
    fixture.open_as_reviewer(&app, &another).await;
    fixture.open(&app, &fixture.owner).await;

    fixture.application.start_review(&another, &browser()).await?;
    assert!(fixture.corrections().await?.is_empty());

    let refused = fixture
        .write_as_reviewer(&app, &reviewer, fixture.fields.name.as_str(), json!("Ada King"), 1)
        .await;
    refused.assert_status(409);
    app.get(fixture.reviewed(""))
        .acting_as(&reviewer)
        .with_cookies_from(&refused)
        .await
        .assert_inertia()
        .flash("notice", Notice::CorrectionClosedMeanwhile)
        .equals("can.correct", false)
        .equals("has_correction", false);
    for path in ["/correction", "/correction/merge"] {
        app.post(fixture.reviewed(path))
            .acting_as(&reviewer)
            .await
            .assert_redirect_to(fixture.reviewed(""));
    }
    assert!(fixture.corrections().await?.is_empty());

    Ok(())
}

#[laravel::test]
async fn a_reviewer_discards_their_own_correction_only(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let (reviewer, another) = (fixture.reviewer().await?, fixture.reviewer().await?);
    fixture.open_as_reviewer(&app, &reviewer).await;
    fixture.open_as_reviewer(&app, &another).await;

    app.delete(fixture.reviewed("/correction"))
        .acting_as(&reviewer)
        .await
        .assert_redirect_to(fixture.reviewed(""));

    let left = fixture.corrections().await?;
    assert_eq!(left.len(), 1);
    assert_eq!(left[0].author_id, Some(another.id));

    Ok(())
}

#[laravel::test]
async fn a_correction_goes_with_the_role_it_was_opened_in(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let team = fixture.application.team().first_or_fail().await?;
    let reviewer = User::factory().create().await?;
    let membership = fixture.enrol(&reviewer).await?;
    let staying = fixture.reviewer().await?;
    fixture.open_as_reviewer(&app, &reviewer).await;
    fixture.open_as_reviewer(&app, &staying).await;
    fixture
        .write_as_reviewer(&app, &reviewer, fixture.fields.name.as_str(), json!("Ada King"), 1)
        .await
        .assert_no_content();
    // An owner who reviews the application too, with a correction as the one, then as the other.
    let owner_membership = fixture.enrol(&fixture.owner).await?;
    fixture.open(&app, &fixture.owner).await;
    fixture.enrol(&fixture.other).await?;
    fixture.open_as_reviewer(&app, &fixture.other).await;
    let ownership = fixture
        .application
        .ownerships()
        .filter(ApplicationOwnership::user_id.eq(fixture.other.id))
        .first_or_fail()
        .await?;

    team.remove_member(membership).await?;
    team.remove_member(owner_membership).await?;
    fixture.application.remove_owner(ownership).await?;

    let mut left: Vec<_> = fixture
        .corrections()
        .await?
        .into_iter()
        .map(|correction| (correction.author_id, correction.kind))
        .collect();
    let mut expected = vec![
        (Some(staying.id), ChangesetKind::ReviewerCorrection),
        (Some(fixture.owner.id), ChangesetKind::OwnerCorrection),
        (Some(fixture.other.id), ChangesetKind::ReviewerCorrection),
    ];
    left.sort_by_key(|(author, _)| *author);
    expected.sort_by_key(|(author, _)| *author);
    assert_eq!(left, expected);
    fixture
        .write_as_reviewer(&app, &reviewer, fixture.fields.name.as_str(), json!("Ada"), 1)
        .await
        .assert_not_found();

    Ok(())
}

#[laravel::test]
async fn an_owner_who_reviews_too_corrects_as_one_at_a_time(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let both = &fixture.owner;
    fixture.enrol(both).await?;

    fixture.open(&app, both).await;
    let refused = app.post(fixture.reviewed("/correction")).acting_as(both).await;
    refused.assert_redirect_to(fixture.reviewed(""));
    app.get(fixture.reviewed(""))
        .acting_as(both)
        .with_cookies_from(&refused)
        .await
        .assert_inertia()
        .flash("notice", Notice::CorrectionOpenAsOwner)
        .equals("has_correction", false);
    assert!(
        ApplicationChangeset::open(&fixture.application, ChangesetKind::ReviewerCorrection, both)
            .await
            .is_err()
    );

    ApplicationChangeset::discard(&fixture.application, ChangesetKind::OwnerCorrection, both).await?;
    fixture.open_as_reviewer(&app, both).await;
    let refused = app.post(fixture.path("/correction")).acting_as(both).await;
    refused.assert_redirect_to(fixture.path(""));
    app.get(fixture.path(""))
        .acting_as(both)
        .with_cookies_from(&refused)
        .await
        .assert_inertia()
        .flash("notice", Notice::CorrectionOpenAsReviewer)
        .equals("has_correction", false);
    // What is written as an owner doesn't go to the correction they have open as a reviewer.
    fixture
        .write(&app, both, fixture.fields.name.as_str(), json!("Ada King"), 1)
        .await
        .assert_status(409);
    assert_eq!(fixture.corrections().await?.len(), 1);

    Ok(())
}

#[laravel::test]
async fn only_the_reviewers_correct_as_reviewers(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let reviewer = fixture.reviewer().await?;
    let stranger = User::factory().create().await?;
    let elsewhere = Repository::factory().published().create().await?;
    fixture.open_as_reviewer(&app, &reviewer).await;

    let name = &fixture.fields.name;
    let addressed_elsewhere = format!(
        "/repositories/{}/applications/{}/correction",
        elsewhere.id, fixture.application.id
    );
    for (user, path) in [
        (&fixture.owner, fixture.reviewed("/correction")),
        (&stranger, fixture.reviewed("/correction")),
        // The reviewer, through a repository the application isn't of.
        (&reviewer, addressed_elsewhere),
    ] {
        let written = json!({ "value": "Eve", "sequence": 1 });
        let row = json!({ "deleted": true, "sequence": 1 });
        let added = json!({
            "repetition": fixture.fields.children,
            "lid": str::uuid(),
            "position": "a5",
            "sequence": 1,
        });
        for request in [
            app.get(&path),
            app.post(&path),
            app.delete(&path),
            app.post(format!("{path}/merge")),
            app.put(format!("{path}/answers/{name}")).json(written),
            app.delete(format!("{path}/answers/{name}")),
            app.post(format!("{path}/rows")).json(added),
            app.put(format!("{path}/rows/{}", fixture.byron)).json(row),
            app.delete(format!("{path}/rows/{}", fixture.byron)),
            app.get(format!("{path}/fields/{name}/options")),
        ] {
            request.acting_as(user).await.assert_not_found();
        }
    }
    assert_eq!(fixture.corrections().await?.len(), 1);

    // Nor do the reviewers write as its owners.
    fixture
        .write(&app, &reviewer, name.as_str(), json!("Eve"), 1)
        .await
        .assert_not_found();
    fixture
        .change_row(&app, &reviewer, &fixture.byron, json!({ "deleted": true }), 1)
        .await
        .assert_not_found();

    Ok(())
}

#[laravel::test]
async fn the_history_tells_the_applicants_of_a_reviewer_but_not_which(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let reviewer = fixture.reviewer().await?;
    fixture.open_as_reviewer(&app, &reviewer).await;
    fixture
        .write_as_reviewer(&app, &reviewer, fixture.fields.name.as_str(), json!("Ada King"), 1)
        .await
        .assert_no_content();
    app.travel(1.minute());
    fixture
        .send_as_reviewer(&app, &reviewer)
        .await
        .assert_redirect_to(fixture.reviewed(""));

    for (page, viewer, by) in [
        (fixture.path(""), &fixture.owner, Value::Null),
        (fixture.reviewed(""), &reviewer, json!(reviewer.email)),
    ] {
        app.get(&page)
            .acting_as(viewer)
            .await
            .assert_inertia()
            .satisfies("history", |history: Value| {
                let told = &history[1];

                json!([told["type"], told["role"], told["user"]]) == json!(["correction", "reviewer", by])
            });
    }

    let application = fixture.application.fresh().await?.expect("the application exists");
    let document = ApplicationDocument::of(&application, Reader::Applicant).await?;
    let data = serde_json::to_value(&document)?;
    assert_eq!(data["history"][1]["role"], "reviewer");
    assert_eq!(data["history"][1]["by"], Value::Null);
    assert!(document.render().await?.starts_with(b"%PDF-"));

    Ok(())
}

#[laravel::test]
async fn two_corrections_dont_both_add_the_last_row(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let Fixture { owner, other, .. } = &fixture;
    let children = &fixture.fields.children;
    let draft = ApplicationChangeset::query()
        .filter(ApplicationChangeset::application_id.eq(fixture.application.id))
        .first_or_fail()
        .await?;

    // Those it has but one, counting the two of the fixture.
    for nth in 0..NodeKind::MAX_ROWS as u64 - 3 {
        create!(ApplicationAtom {
            application_id: fixture.application.id,
            changeset_id: draft.id,
            node_id: children.clone(),
            row_id: RowId::nth(1_000 + nth).expect("a row's id"),
            kind: AtomKind::Row,
            data: AtomData::Row(RowMarker {
                position: "a2".to_owned(),
                deleted: false,
            }),
            since: 1,
        })
        .await?;
    }

    for (editor, position) in [(owner, "a3"), (other, "a4")] {
        let correction =
            ApplicationChangeset::open(&fixture.application, ChangesetKind::OwnerCorrection, editor).await?;
        correction
            .add_row(editor, children, str::uuid(), position.to_owned(), 1)
            .await?;
    }

    fixture.send(&app, owner).await.assert_redirect_to(fixture.path(""));
    fixture
        .send(&app, other)
        .await
        .assert_redirect_to(fixture.path("/correction?page=review-and-submit"));
    assert_eq!(fixture.main().await?.rows(children).len(), NodeKind::MAX_ROWS);

    Ok(())
}

#[laravel::test]
async fn the_history_shows_what_a_correction_changed(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let reviewer = fixture.reviewer().await?;
    let stranger = User::factory().create().await?;
    let Fields {
        member, number, note, ..
    } = &fixture.fields;
    let review = fixture.annotate().await?;
    let draft = ApplicationChangeset::query()
        .filter(ApplicationChangeset::kind.eq(ChangesetKind::Draft))
        .first_or_fail()
        .await?;
    fixture
        .corrected(&app, &fixture.owner, member.as_str(), json!(false))
        .await?;
    let correction = fixture.last_merged().await?;
    // What comes later isn't part of it.
    fixture
        .corrected(&app, &fixture.other, member.as_str(), json!(true))
        .await?;

    let changes = format!("/changesets/{}", correction.id);
    app.get(fixture.path(&changes))
        .acting_as(&fixture.other)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Applications/Changeset")
        .equals("changes.entry.type", "correction")
        .equals("changes.entry.role", "owner")
        .equals("changes.entry.user", &fixture.owner.email)
        .equals(&format!("changes.before.values.{member}.value"), true)
        .equals(&format!("changes.before.values.{number}.value"), "42")
        .equals(&format!("changes.after.values.{member}.value"), false)
        .missing(&format!("changes.after.values.{number}"))
        // The note it hid goes too, which only the reviewers are told.
        .satisfies("changes", |changes: Value| {
            let changes = changes.to_string();

            !changes.contains(&format!("\"{note}\"")) && !changes.contains("Seen")
        });
    app.get(fixture.reviewed(&changes))
        .acting_as(&reviewer)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Repositories/ApplicationChangeset")
        .equals("changes.entry.user", &fixture.owner.email)
        .equals(&format!("changes.before.values.{note}.value"), "Seen")
        .missing(&format!("changes.after.values.{note}"));

    // The owners aren't told of a review, nor anyone of the draft or of what isn't merged.
    app.get(fixture.reviewed(&format!("/changesets/{}", review.id)))
        .acting_as(&reviewer)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("changes.entry.type", "review");
    fixture.open(&app, &fixture.owner).await;
    let open = ApplicationChangeset::open_of(&fixture.application, ChangesetKind::OwnerCorrection, &fixture.owner)
        .await?
        .expect("an open correction");
    for (reader, path) in [
        (&fixture.owner, fixture.path(&format!("/changesets/{}", review.id))),
        (&fixture.owner, fixture.path(&format!("/changesets/{}", draft.id))),
        (&fixture.owner, fixture.path(&format!("/changesets/{}", open.id))),
        (&reviewer, fixture.reviewed(&format!("/changesets/{}", draft.id))),
        (&reviewer, fixture.reviewed(&format!("/changesets/{}", open.id))),
        (&reviewer, fixture.path(&changes)),
        (&fixture.owner, fixture.reviewed(&changes)),
        (&stranger, fixture.path(&changes)),
        (&stranger, fixture.reviewed(&changes)),
    ] {
        app.get(path).acting_as(reader).await.assert_not_found();
    }

    // Nor is it reached through another application of theirs.
    let another = models::Application::start(&fixture.repository, &fixture.owner).await?;
    app.get(format!("/applications/{}{changes}", another.id))
        .acting_as(&fixture.owner)
        .await
        .assert_not_found();

    Ok(())
}

#[laravel::test]
async fn an_answer_has_a_history(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let reviewer = fixture.reviewer().await?;
    let stranger = User::factory().create().await?;
    let Fields { name, note, child, .. } = &fixture.fields;
    let (owner, other) = (&fixture.owner, &fixture.other);
    let byron = format!("{child}:{}", fixture.byron);

    app.get(fixture.path(""))
        .acting_as(owner)
        .await
        .assert_inertia()
        .has_count("changed", 0);

    fixture.annotate().await?;
    fixture.corrected(&app, other, name.as_str(), json!("Ada King")).await?;
    fixture.corrected(&app, owner, &byron, json!("Ralph")).await?;
    let sequence = fixture.main().await?.sequence();
    fixture.open_as_reviewer(&app, &reviewer).await;
    fixture
        .write_as_reviewer(&app, &reviewer, name.as_str(), json!("Ada Lovelace"), sequence)
        .await
        .assert_no_content();
    fixture
        .send_as_reviewer(&app, &reviewer)
        .await
        .assert_redirect_to(fixture.reviewed(""));
    // What isn't sent isn't told.
    fixture.open(&app, owner).await;
    fixture
        .write(&app, owner, name.as_str(), json!("Countess"), sequence + 1)
        .await
        .assert_no_content();

    let mut changed = vec![name.to_string(), byron.clone()];
    changed.sort();
    app.get(fixture.path(""))
        .acting_as(owner)
        .await
        .assert_inertia()
        .equals("changed", json!(changed));
    changed.push(note.to_string());
    changed.sort();
    app.get(fixture.reviewed(""))
        .acting_as(&reviewer)
        .await
        .assert_inertia()
        .equals("changed", json!(changed));

    for (reader, path, corrected_by) in [
        (owner, fixture.path(""), Value::Null),
        (&reviewer, fixture.reviewed(""), json!(reviewer.email)),
    ] {
        assert_eq!(
            fixture.versions(&app, reader, path.clone(), name.as_str()).await?,
            [
                json!(["draft", owner.email, "Ada", null]),
                json!(["owner_correction", other.email, "Ada King", null]),
                json!(["reviewer_correction", corrected_by, "Ada Lovelace", null]),
            ]
        );
        assert_eq!(
            fixture.versions(&app, reader, path, &byron).await?,
            [
                json!(["draft", owner.email, "Byron", null]),
                json!(["owner_correction", owner.email, "Ralph", null]),
            ]
        );
    }
    assert_eq!(
        fixture
            .versions(&app, &reviewer, fixture.reviewed(""), note.as_str())
            .await?,
        [json!(["review", null, "Seen", null])]
    );

    let versions = |key: &str| format!("/answers/{key}/versions");
    for (reader, path) in [
        // The field is for the reviewers only.
        (owner, fixture.path(&versions(note.as_str()))),
        (owner, fixture.path(&versions(fixture.fields.children.as_str()))),
        (owner, fixture.path(&versions("zzzz"))),
        (owner, fixture.path(&versions(&format!("{child}:{}", str::uuid())))),
        (owner, fixture.reviewed(&versions(name.as_str()))),
        (&reviewer, fixture.path(&versions(name.as_str()))),
        (&stranger, fixture.path(&versions(name.as_str()))),
        (&stranger, fixture.reviewed(&versions(name.as_str()))),
    ] {
        app.get(path).acting_as(reader).await.assert_not_found();
    }

    Ok(())
}

#[laravel::test]
async fn the_history_shows_an_answer_on_the_form_as_it_was_then(app: Application) -> laravel::Result<()> {
    let mut fixture = fixture().await?;
    let owner = fixture.owner.clone();
    let publisher = User::factory().create().await?;
    let height = |unit: Unit| {
        field(
            "Height",
            NodeKind::Float {
                required: false,
                positive: false,
                min: None,
                max: None,
                unit: Some(unit),
            },
        )
    };

    let id = fixture
        .repository
        .edit_schema(|schema| schema.add_node(height(Unit::Metre), support::first()))
        .await?;
    fixture.repository.publish(&publisher, &browser()).await?;
    fixture.corrected(&app, &owner, id.as_str(), json!(2)).await?;
    let correction = fixture.last_merged().await?;

    fixture
        .repository
        .edit_schema(|schema| schema.update_node(&id, height(Unit::Centimetre), None).map(|_| ()))
        .await?;
    fixture.repository.publish(&publisher, &browser()).await?;
    fixture.corrected(&app, &owner, id.as_str(), json!(181.5)).await?;

    assert_eq!(
        fixture.versions(&app, &owner, fixture.path(""), id.as_str()).await?,
        [
            json!(["owner_correction", owner.email, 2.0, "m"]),
            json!(["owner_correction", owner.email, 181.5, "cm"]),
        ]
    );
    app.get(fixture.path(&format!("/changesets/{}", correction.id)))
        .acting_as(&owner)
        .await
        .assert_inertia()
        .equals("changes.nodes.0.children.0.unit", "m")
        .missing(&format!("changes.before.values.{id}"))
        .equals(&format!("changes.after.values.{id}.value"), 2.0);

    Ok(())
}
