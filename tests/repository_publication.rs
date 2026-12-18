use app::models::schema::{Audience, Condition, NodeAttributes, NodeKind, Position, Unit};
use app::models::{self, ApplicationState, Decision, Organization, Repository, RepositoryState, Team, User, UserAgent};
use laravel::model::{create, update};
use laravel::testing::prelude::*;
use serde_json::json;

mod support;

/// An organization and one of its members, who gets to manage its repositories.
async fn organization_and_manager() -> laravel::Result<(Organization, User)> {
    let manager = User::factory().create().await?;
    let organization = Organization::factory().with_member(&manager).create().await?;

    Ok((organization, manager))
}

async fn fresh(repository: &Repository) -> laravel::Result<Repository> {
    Ok(repository.fresh().await?.expect("the repository exists"))
}

/// Where the organization's members manage the repository.
fn manage(repository: &Repository) -> String {
    format!("/repositories/{}", repository.id)
}

fn publication(repository: &Repository) -> String {
    format!("{}/publication", manage(repository))
}

/// The publication, sent as the page that confirms it does: with the version it showed.
async fn confirmed(repository: &Repository) -> laravel::Result<String> {
    let version = fresh(repository).await?.publication().await?.version;

    Ok(format!("{}?version={version}", publication(repository)))
}

/// Where a publication is confirmed.
fn confirmation(repository: &Repository) -> String {
    format!("{}/create", publication(repository))
}

fn labelled(label: &str, kind: NodeKind) -> NodeAttributes {
    NodeAttributes {
        label: label.to_owned(),
        description: None,
        audience: Audience::Everyone,
        condition: None,
        kind,
    }
}

fn text(label: &str) -> NodeAttributes {
    labelled(
        label,
        NodeKind::Text {
            required: false,
            max_length: None,
        },
    )
}

#[laravel::test]
async fn publishing_a_draft_is_confirmed_in_view_of_its_whole_form(app: Application) -> laravel::Result<()> {
    let (organization, manager) = organization_and_manager().await?;
    let repository =
        create!(Repository::factory().with_reviewers().with_page() { organization: &organization }).await?;

    repository
        .edit_schema(|schema| {
            let identity = schema.add_node(labelled("Identity", NodeKind::Section), support::first())?;
            let inside = Position {
                parent: Some(identity),
                after: None,
            };

            schema.add_node(text("Name"), inside)
        })
        .await?;

    app.get(manage(&repository))
        .acting_as(&manager)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("has_changes", true);

    app.get(confirmation(&repository))
        .acting_as(&manager)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Repositories/Publication")
        .equals("repository.state", "draft")
        .equals("organization.id", repository.organization_id)
        .has_count("changes", 3)
        .equals("changes.0.change", "added")
        .equals("changes.0.type", "page")
        .has_count("changes.0.path", 0)
        .equals("changes.1.change", "added")
        .equals("changes.1.type", "section")
        .equals("changes.1.label", "Identity")
        .equals("changes.1.path", json!(["Page"]))
        .equals("changes.2.change", "added")
        .equals("changes.2.label", "Name")
        .equals("changes.2.path", json!(["Page", "Identity"]))
        .has_count("issues", 0)
        .equals("has_reviewers", true)
        .equals("can.publish", true);

    // Seeing what a publication would do isn't publishing.
    assert_eq!(fresh(&repository).await?.state, RepositoryState::Draft);

    Ok(())
}

#[laravel::test]
async fn a_form_that_is_not_complete_is_not_published(app: Application) -> laravel::Result<()> {
    let (organization, manager) = organization_and_manager().await?;
    let repository = create!(Repository::factory().with_reviewers() { organization: &organization }).await?;

    app.get(confirmation(&repository))
        .acting_as(&manager)
        .await
        .assert_ok()
        .assert_inertia()
        .has_count("changes", 0)
        .has_count("issues", 1)
        .equals("issues.0.issue", "no_fields")
        .equals("can.publish", false);

    app.post(confirmed(&repository).await?)
        .acting_as(&manager)
        .await
        .assert_conflict();

    let identity = repository
        .edit_schema(|schema| {
            schema.add_node(labelled("Page", NodeKind::Page), Position::default())?;
            schema.add_node(text("Name"), support::first())?;
            schema.add_node(labelled("Identity", NodeKind::Section), support::first())
        })
        .await?;

    app.get(confirmation(&repository))
        .acting_as(&manager)
        .await
        .assert_ok()
        .assert_inertia()
        .has_count("changes", 3)
        .has_count("issues", 1)
        .equals("issues.0.issue", "empty_container")
        .equals("issues.0.id", identity.as_str())
        .equals("issues.0.label", "Identity")
        .equals("can.publish", false);

    app.post(confirmed(&repository).await?)
        .acting_as(&manager)
        .await
        .assert_conflict();

    assert_eq!(fresh(&repository).await?.state, RepositoryState::Draft);

    repository
        .edit_schema(|schema| {
            let inside = Position {
                parent: Some(identity),
                after: None,
            };

            schema.add_node(text("Age"), inside)
        })
        .await?;

    app.post(confirmed(&repository).await?)
        .acting_as(&manager)
        .await
        .assert_redirect();

    assert_eq!(fresh(&repository).await?.state, RepositoryState::Published);

    Ok(())
}

#[laravel::test]
async fn a_form_with_a_condition_to_complete_is_not_published(app: Application) -> laravel::Result<()> {
    let (organization, manager) = organization_and_manager().await?;
    let mut repository =
        create!(Repository::factory().with_reviewers().with_page() { organization: &organization }).await?;

    let notes = repository
        .edit_schema(|schema| {
            let age = schema.add_node(text("Age"), support::first())?;
            let after_age = support::after(&age);
            let on_age = Condition::parse(&json!(["present?", format!("node:{age}")])).ok();
            let notes = NodeAttributes {
                condition: on_age,
                ..text("Notes")
            };

            let notes = schema.add_node(notes, after_age)?;
            schema.move_node(&age, support::after(&notes))?;

            Ok(notes)
        })
        .await?;

    app.get(confirmation(&repository))
        .acting_as(&manager)
        .await
        .assert_ok()
        .assert_inertia()
        .has_count("issues", 1)
        .equals("issues.0.issue", "incomplete_condition")
        .equals("issues.0.id", notes.as_str())
        .equals("issues.0.label", "Notes")
        .equals("can.publish", false);

    let refused = repository
        .publish(&manager, &UserAgent::new("Firefox"))
        .await
        .expect_err("a condition lacks its source");

    assert_eq!(refused.status().as_u16(), 409);
    assert_eq!(fresh(&repository).await?.state, RepositoryState::Draft);

    Ok(())
}

#[laravel::test]
async fn a_form_with_a_condition_that_never_holds_is_not_published(app: Application) -> laravel::Result<()> {
    let (organization, manager) = organization_and_manager().await?;
    let mut repository =
        create!(Repository::factory().with_reviewers().with_page() { organization: &organization }).await?;
    let shown_when = |condition: serde_json::Value| NodeAttributes {
        condition: Condition::parse(&condition).ok(),
        ..text("Notes")
    };

    let (age, notes) = repository
        .edit_schema(|schema| {
            let positive = NodeKind::Integer {
                required: false,
                positive: true,
                min: None,
                max: None,
                unit: None,
            };
            let age = schema.add_node(labelled("Age", positive), support::first())?;
            let column = format!("node:{age}");
            let after_age = support::after(&age);
            let never = shown_when(json!(["and", [">=", column, 65], ["<", column, 18]]));
            let notes = schema.add_node(never, after_age)?;

            Ok((age, notes))
        })
        .await?;
    let column = format!("node:{age}");

    app.get(confirmation(&repository))
        .acting_as(&manager)
        .await
        .assert_ok()
        .assert_inertia()
        .has_count("issues", 1)
        .equals("issues.0.issue", "never_shown")
        .equals("issues.0.id", notes.as_str())
        .equals("issues.0.label", "Notes")
        .equals("issues.0.contradictions.0.column", column.as_str())
        .equals("can.publish", false);

    let refused = repository
        .publish(&manager, &UserAgent::new("Firefox"))
        .await
        .expect_err("no answers get an element of the form shown");

    assert_eq!(refused.status().as_u16(), 409);
    assert_eq!(fresh(&repository).await?.state, RepositoryState::Draft);

    // The element can be shown, yet never for the first of its rules: an age is not negative.
    repository
        .edit_schema(|schema| {
            let either = shown_when(json!(["or", ["<", column, 0], [">=", column, 18]]));

            schema.update_node(&notes, either, None)
        })
        .await?;

    app.get(confirmation(&repository))
        .acting_as(&manager)
        .await
        .assert_ok()
        .assert_inertia()
        .has_count("issues", 1)
        .equals("issues.0.issue", "rules_never_hold")
        .equals("issues.0.id", notes.as_str())
        .has_count("issues.0.rules", 1)
        .equals("issues.0.rules.0.place.0", 0)
        .equals("issues.0.rules.0.contradictions.0.limited", true)
        .equals("can.publish", false);

    repository
        .edit_schema(|schema| schema.update_node(&notes, shown_when(json!([">=", column, 18])), None))
        .await?;

    app.post(confirmed(&repository).await?)
        .acting_as(&manager)
        .await
        .assert_redirect();

    assert_eq!(fresh(&repository).await?.state, RepositoryState::Published);

    Ok(())
}

#[laravel::test]
async fn a_published_repository_publishes_the_changes_to_its_form(app: Application) -> laravel::Result<()> {
    let (organization, manager) = organization_and_manager().await?;
    let repository = create!(Repository::factory().with_form().published() { organization: &organization }).await?;
    let first = repository
        .published_revision()
        .first()
        .await?
        .expect("a published repository has a published revision");
    let name = first.schema.nodes()[0].children[0].id.clone();

    // Its draft starts from what was published: there is nothing to publish yet.
    app.get(manage(&repository))
        .acting_as(&manager)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("has_changes", false);
    app.get(confirmation(&repository))
        .acting_as(&manager)
        .await
        .assert_ok()
        .assert_inertia()
        .has_count("changes", 0)
        .has_count("issues", 0)
        .equals("can.publish", false);
    app.post(confirmed(&repository).await?)
        .acting_as(&manager)
        .await
        .assert_conflict();

    assert_eq!(repository.revisions().count().await?, 2);

    repository
        .edit_schema_against_published(|schema, published| {
            schema.update_node(&name, text("Full name"), published)?;
            schema.add_node(text("Email"), support::first())
        })
        .await?;
    let second = repository.draft_revision().first_or_fail().await?;

    app.get(manage(&repository))
        .acting_as(&manager)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("has_changes", true);
    app.get(confirmation(&repository))
        .acting_as(&manager)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("repository.state", "published")
        .has_count("changes", 2)
        .equals("changes.0.change", "added")
        .equals("changes.0.label", "Email")
        .equals("changes.1.change", "changed")
        .equals("changes.1.id", name.as_str())
        .equals("changes.1.label", "Full name")
        .equals("changes.1.moved", false)
        .has_count("changes.1.properties", 2)
        .equals("changes.1.properties.0.property", "label")
        .equals("changes.1.properties.0.before", "Name")
        .equals("changes.1.properties.0.after", "Full name")
        .equals("changes.1.properties.1.property", "required")
        .equals("changes.1.properties.1.after", false)
        .equals("can.publish", true);

    app.travel(1.day());

    app.post(confirmed(&repository).await?)
        .acting_as(&manager)
        .follow_redirects()
        .await
        .assert_ok()
        .assert_inertia()
        .url(&manage(&repository))
        .equals("repository.state", "published")
        .equals("has_changes", false)
        .equals("can.close", true)
        .flash("notice", "form_published");

    let repository = fresh(&repository).await?;
    let published = repository
        .published_revision()
        .first()
        .await?
        .expect("the repository keeps a published revision");

    // The draft became the revision applications are made to, and left the earlier one as it was.
    assert_eq!(repository.state, RepositoryState::Published);
    assert_eq!(published.id, second.id);
    assert_eq!(published.schema, second.schema);
    assert_eq!(repository.active_revision_id().await?, second.id);
    // The revision is dated, and the repository stays published since when it was.
    assert!(published.published_at > first.published_at);
    assert_eq!(repository.published_at, first.published_at);
    assert_eq!(first.fresh().await?.expect("the revision exists").schema, first.schema);
    assert_eq!(repository.revisions().count().await?, 3);
    assert_eq!(repository.draft_revision().first_or_fail().await?.schema, second.schema);

    Ok(())
}

#[laravel::test]
async fn a_publication_keeps_the_unit_a_number_is_first_counted_in(app: Application) -> laravel::Result<()> {
    let (organization, manager) = organization_and_manager().await?;
    let repository = create!(Repository::factory().with_form().published() { organization: &organization }).await?;
    let height = labelled(
        "Height",
        NodeKind::Integer {
            required: false,
            positive: false,
            min: None,
            max: None,
            unit: Some(Unit::Centimetre),
        },
    );
    let height = repository
        .edit_schema(|schema| schema.add_node(height, support::first()))
        .await?;

    app.post(confirmed(&repository).await?)
        .acting_as(&manager)
        .follow_redirects()
        .await
        .assert_ok();

    let published = repository
        .published_revision()
        .first()
        .await?
        .expect("the repository keeps a published revision");
    let draft = repository.draft_revision().first_or_fail().await?;

    // The draft that follows starts from it too.
    for schema in [&published.schema, &draft.schema] {
        assert_eq!(
            schema.node(&height).and_then(|node| node.first_unit),
            Some(Unit::Centimetre)
        );
    }

    Ok(())
}

#[laravel::test]
async fn a_closed_repository_reopens_with_or_without_changes_to_its_form(app: Application) -> laravel::Result<()> {
    let (organization, manager) = organization_and_manager().await?;
    let repository = create!(Repository::factory().with_form().closed() { organization: &organization }).await?;

    app.get(confirmation(&repository))
        .acting_as(&manager)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("repository.state", "closed")
        .has_count("changes", 0)
        .equals("can.publish", true);

    repository
        .edit_schema(|schema| schema.add_node(text("Email"), support::first()))
        .await?;

    app.get(confirmation(&repository))
        .acting_as(&manager)
        .await
        .assert_ok()
        .assert_inertia()
        .has_count("changes", 1)
        .equals("changes.0.label", "Email")
        .equals("can.publish", true);

    app.post(confirmed(&repository).await?)
        .acting_as(&manager)
        .follow_redirects()
        .await
        .assert_ok()
        .assert_inertia()
        .equals("repository.state", "published")
        .flash("notice", "repository_reopened");

    Ok(())
}

/// An application to the repository, brought to the state the way applications are.
async fn application_in(repository: &Repository, state: ApplicationState) -> laravel::Result<models::Application> {
    let applicant = User::factory().create().await?;
    let reviewer = User::factory().create().await?;
    let browser = UserAgent::new("Firefox");
    let mut application = models::Application::start(repository, &applicant).await?;

    if state == ApplicationState::Draft {
        return Ok(application);
    }

    let team = repository.teams().query().first_or_fail().await?;
    support::answer_name(&application, &applicant).await?;
    application.submit(&applicant, &browser, &team).await?;

    if state == ApplicationState::Submitted {
        return Ok(application);
    }

    application.start_review(&reviewer, &browser).await?;

    let decision = match state {
        ApplicationState::Approved => Decision::Approved,
        ApplicationState::Rejected => Decision::Rejected,
        ApplicationState::Dismissed => Decision::Dismissed,
        _ => return Ok(application),
    };

    application.decide(decision, &reviewer, &browser).await?;

    Ok(application)
}

async fn revision_of(application: &models::Application) -> laravel::Result<laravel::str::Uuid> {
    Ok(application
        .fresh()
        .await?
        .expect("the application exists")
        .repository_revision_id)
}

#[laravel::test]
async fn publishing_changes_moves_the_pending_applications_to_the_new_revision(
    app: Application,
) -> laravel::Result<()> {
    let (organization, manager) = organization_and_manager().await?;
    let repository = create!(Repository::factory().with_form().published() { organization: &organization }).await?;
    let first = repository.active_revision_id().await?;

    let draft = application_in(&repository, ApplicationState::Draft).await?;
    let submitted = application_in(&repository, ApplicationState::Submitted).await?;
    let under_review = application_in(&repository, ApplicationState::UnderReview).await?;
    let approved = application_in(&repository, ApplicationState::Approved).await?;
    let rejected = application_in(&repository, ApplicationState::Rejected).await?;
    let dismissed = application_in(&repository, ApplicationState::Dismissed).await?;

    let elsewhere = create!(Repository::factory().with_form().published() { organization: &organization }).await?;
    let unrelated = application_in(&elsewhere, ApplicationState::Draft).await?;

    repository
        .edit_schema(|schema| schema.add_node(text("Email"), support::first()))
        .await?;
    let second = repository.draft_revision().first_or_fail().await?.id;

    // Changes that are only being prepared move nothing.
    assert_eq!(revision_of(&draft).await?, first);

    app.post(confirmed(&repository).await?)
        .acting_as(&manager)
        .await
        .assert_redirect();

    assert_eq!(fresh(&repository).await?.active_revision_id().await?, second);

    for pending in [&draft, &submitted, &under_review] {
        assert_eq!(revision_of(pending).await?, second);
    }

    // An application that was decided on keeps the form it answered.
    for decided in [&approved, &rejected, &dismissed] {
        assert_eq!(revision_of(decided).await?, first);
    }

    // Another repository's applications follow its own publications.
    assert_eq!(revision_of(&unrelated).await?, elsewhere.active_revision_id().await?);

    Ok(())
}

#[laravel::test]
async fn a_reopened_application_moves_to_the_revision_published_since_its_decision(
    app: Application,
) -> laravel::Result<()> {
    let (organization, manager) = organization_and_manager().await?;
    let repository = create!(Repository::factory().with_form().published() { organization: &organization }).await?;
    let first = repository.active_revision_id().await?;
    let mut application = application_in(&repository, ApplicationState::Rejected).await?;

    repository
        .edit_schema(|schema| schema.add_node(text("Email"), support::first()))
        .await?;
    app.post(confirmed(&repository).await?)
        .acting_as(&manager)
        .await
        .assert_redirect();

    let second = fresh(&repository).await?.active_revision_id().await?;
    assert_ne!(second, first);
    assert_eq!(revision_of(&application).await?, first);

    app.travel(1.day());
    application.reopen_review(&manager, &UserAgent::new("Firefox")).await?;

    let reopened = application.fresh().await?.expect("the application exists");
    assert_eq!(reopened.repository_revision_id, second);
    assert_eq!(reopened.submitted_repository_revision_id, Some(first));

    let transition = application
        .transitions()
        .order_by(models::ApplicationTransition::created_at.desc())
        .first_or_fail()
        .await?;
    assert_eq!(transition.repository_revision_id, second);

    Ok(())
}

#[laravel::test]
async fn a_submitted_application_keeps_the_revision_it_was_submitted_on(app: Application) -> laravel::Result<()> {
    let (organization, manager) = organization_and_manager().await?;
    let repository = create!(Repository::factory().with_form().published() { organization: &organization }).await?;
    let team = repository.teams().query().first_or_fail().await?;
    let first = repository.active_revision_id().await?;

    let applicant = User::factory().create().await?;
    let mut before = models::Application::start(&repository, &applicant).await?;
    support::answer_name(&before, &applicant).await?;
    before.submit(&applicant, &UserAgent::new("Firefox"), &team).await?;
    // Read before the publication, and submitted after it.
    let mut after = models::Application::start(&repository, &applicant).await?;
    support::answer_name(&after, &applicant).await?;

    repository
        .edit_schema(|schema| schema.add_node(text("Email"), support::first()))
        .await?;

    app.post(confirmed(&repository).await?)
        .acting_as(&manager)
        .await
        .assert_redirect();

    let second = fresh(&repository).await?.active_revision_id().await?;
    after.submit(&applicant, &UserAgent::new("Firefox"), &team).await?;

    let before = before.fresh().await?.expect("the application exists");

    assert_ne!(second, first);
    assert_eq!(before.repository_revision_id, second);
    assert_eq!(before.submitted_repository_revision_id, Some(first));

    for application in [after.fresh().await?.expect("the application exists"), after] {
        assert_eq!(application.repository_revision_id, second);
        assert_eq!(application.submitted_repository_revision_id, Some(second));
    }

    Ok(())
}

#[laravel::test]
async fn reopening_a_repository_with_changes_moves_the_pending_applications_to_the_new_revision(
    app: Application,
) -> laravel::Result<()> {
    let (organization, manager) = organization_and_manager().await?;
    let mut repository = create!(Repository::factory().with_form().published() { organization: &organization }).await?;
    let first = repository.active_revision_id().await?;

    let submitted = application_in(&repository, ApplicationState::Submitted).await?;
    let approved = application_in(&repository, ApplicationState::Approved).await?;

    update!(repository {
        state: RepositoryState::Closed,
        closed_at: laravel::now(),
    })
    .await?;

    // Reopened as it was closed, the repository keeps its revision, and so do its applications.
    app.post(confirmed(&repository).await?)
        .acting_as(&manager)
        .await
        .assert_redirect();

    assert_eq!(fresh(&repository).await?.active_revision_id().await?, first);
    assert_eq!(revision_of(&submitted).await?, first);

    let mut repository = fresh(&repository).await?;

    update!(repository {
        state: RepositoryState::Closed,
        closed_at: laravel::now(),
    })
    .await?;
    repository
        .edit_schema(|schema| schema.add_node(text("Email"), support::first()))
        .await?;

    app.post(confirmed(&repository).await?)
        .acting_as(&manager)
        .await
        .assert_redirect();

    let reopened = fresh(&repository).await?.active_revision_id().await?;

    assert_ne!(reopened, first);
    assert_eq!(revision_of(&submitted).await?, reopened);
    assert_eq!(revision_of(&approved).await?, first);

    Ok(())
}

#[laravel::test]
async fn a_publication_is_made_as_it_was_confirmed(app: Application) -> laravel::Result<()> {
    let (organization, manager) = organization_and_manager().await?;
    let repository = create!(Repository::factory().with_form().published() { organization: &organization }).await?;

    repository
        .edit_schema(|schema| schema.add_node(text("Email"), support::first()))
        .await?;
    let seen = confirmed(&repository).await?;

    // The form changes while the publication of what it was is being confirmed.
    repository
        .edit_schema(|schema| schema.add_node(text("Phone"), support::first()))
        .await?;

    app.post(seen)
        .acting_as(&manager)
        .await
        .assert_invalid_messages(&[("version", "has changed")]);
    // Nor is anything published that was not confirmed at all.
    app.post(publication(&repository))
        .acting_as(&manager)
        .await
        .assert_invalid(&["version"]);

    assert_eq!(repository.revisions().count().await?, 2);

    app.get(confirmation(&repository))
        .acting_as(&manager)
        .await
        .assert_ok()
        .assert_inertia()
        .has_count("changes", 2);
    app.post(confirmed(&repository).await?)
        .acting_as(&manager)
        .await
        .assert_redirect_to(manage(&repository));

    assert_eq!(repository.revisions().count().await?, 3);

    Ok(())
}

#[laravel::test]
async fn changes_confirmed_before_a_repository_was_closed_do_not_reopen_it(app: Application) -> laravel::Result<()> {
    let (organization, manager) = organization_and_manager().await?;
    let repository = create!(Repository::factory().with_form().published() { organization: &organization }).await?;

    repository
        .edit_schema(|schema| schema.add_node(text("Email"), support::first()))
        .await?;
    let seen = confirmed(&repository).await?;

    app.post(format!("{}/closure", manage(&repository)))
        .acting_as(&manager)
        .await
        .assert_redirect();
    app.post(seen).acting_as(&manager).await.assert_invalid(&["version"]);

    assert_eq!(fresh(&repository).await?.state, RepositoryState::Closed);

    Ok(())
}

#[laravel::test]
async fn only_organization_members_confirm_a_publication(app: Application) -> laravel::Result<()> {
    let organization = Organization::factory().create().await?;
    let reviewer = User::factory().create().await?;
    let stranger = User::factory().create().await?;
    let team = create!(Team::factory().with_member(&reviewer) { organization: &organization }).await?;
    let repository = create!(Repository::factory().with_form() { organization: &organization }).await?;
    repository.teams().attach(&team).await?;

    // Reviewing a repository's applications isn't managing it.
    for user in [&reviewer, &stranger] {
        app.get(confirmation(&repository))
            .acting_as(user)
            .await
            .assert_not_found();
    }

    Ok(())
}
