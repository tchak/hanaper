use app::http::handlers::{organizations, repositories};
use app::models::schema::{Audience, Children, NodeAttributes, NodeKind, Position};
use app::models::{Application as Submission, Organization, Repository, Team, TeamMembership, User, UserAgent};
use laravel::model::create;
use laravel::testing::prelude::*;
use serde_json::Value;

use crate::support;

/// Publishes the repository, as one who manages it would from their browser.
async fn publish(repository: &mut Repository) -> laravel::Result<()> {
    let manager = User::factory().create().await?;

    repository.publish(&manager, &UserAgent::new("Firefox")).await
}

/// An application to the repository that its form was answered for and submitted to the team,
/// made its default one.
async fn submitted(repository: &Repository, applicant: &User, team: &Team) -> laravel::Result<Submission> {
    let mut application = Submission::start(repository, applicant).await?;

    repository.make_default(team).await?;

    support::answer_name(&application, applicant).await?;
    application.submit(applicant, &UserAgent::new("Firefox")).await?;

    Ok(application)
}

/// Where the organization's members manage the repository.
fn manage(repository: &Repository) -> String {
    format!("/repositories/{}", repository.id)
}

/// Where the members of the repository's teams review its applications.
fn review(repository: &Repository) -> String {
    format!("/repositories/{}/applications", repository.id)
}

#[laravel::test]
async fn users_see_the_repositories_assigned_to_their_teams(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let acme = create!(Organization::factory().with_member(&user) { name: "Acme" }).await?;
    let rockets = create!(Team::factory().with_member(&user) { organization: &acme }).await?;
    let anvils = create!(Team::factory().with_member(&user) { organization: &acme }).await?;
    let magnets = create!(Team::factory() { organization: &acme }).await?;

    let engine = create!(Repository::factory() { organization: &acme, name: "engine" }).await?;
    let catalogue =
        create!(Repository::factory() { organization: &acme, name: "catalogue", description: "Everything we sell." })
            .await?;
    let secret = create!(Repository::factory() { organization: &acme, name: "secret" }).await?;
    // Managing a repository's organization isn't being part of one of its teams.
    create!(Repository::factory() { organization: &acme, name: "unassigned" }).await?;

    // Reaching a repository through two teams lists it once.
    engine.assign(&rockets).await?;
    engine.assign(&anvils).await?;
    catalogue.assign(&anvils).await?;
    secret.assign(&magnets).await?;

    app.get("/repositories")
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Repositories/Index")
        .has_count("repositories", 2)
        .equals("repositories.0.name", "catalogue")
        .equals("repositories.0.description", "Everything we sell.")
        .equals("repositories.0.organization", "Acme")
        .equals("repositories.0.applications_count", 0)
        .equals("repositories.1.name", "engine");

    Ok(())
}

#[laravel::test]
async fn organization_members_create_repositories(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let organization = Organization::factory().with_member(&user).create().await?;
    let path = format!("/organizations/{}/repositories", organization.id);

    app.get(format!("{path}/create"))
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Organizations/Repositories/Create")
        .equals("organization.id", organization.id);

    let response = app
        .post(&path)
        .acting_as(&user)
        .form([("name", "engine"), ("description", "Goes up."), ("path", "engine")])
        .await;

    let repository = Repository::first_where(Repository::name.eq("engine"))
        .await?
        .expect("the repository is created");

    response.assert_redirect_to_route(repositories::show, &repository);

    assert_eq!(repository.organization_id, organization.id);
    assert_eq!(repository.description.as_deref(), Some("Goes up."));

    app.post(&path)
        .acting_as(&user)
        .form([("name", ""), ("path", "")])
        .await
        .assert_invalid(&["name", "path"]);

    app.assert_database_count("repositories", 1).await;

    Ok(())
}

#[laravel::test]
async fn only_organization_members_create_repositories(app: Application) -> laravel::Result<()> {
    let stranger = User::factory().create().await?;
    let organization = Organization::factory().create().await?;
    create!(Team::factory().with_member(&stranger) { organization: &organization }).await?;

    let path = format!("/organizations/{}/repositories", organization.id);

    app.get(format!("{path}/create"))
        .acting_as(&stranger)
        .await
        .assert_not_found();
    app.post(&path)
        .acting_as(&stranger)
        .form([("name", "engine"), ("path", "engine")])
        .await
        .assert_not_found();

    app.assert_database_count("repositories", 0).await;

    Ok(())
}

#[laravel::test]
async fn organization_members_manage_a_repository(app: Application) -> laravel::Result<()> {
    let manager = User::factory().create().await?;
    let organization = create!(Organization::factory().with_member(&manager) { name: "Acme" }).await?;
    let repository = create!(Repository::factory() { organization: &organization, name: "engine" }).await?;

    app.get(manage(&repository))
        .acting_as(&manager)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Repositories/Show")
        .equals("repository.name", "engine")
        .equals("organization.name", "Acme")
        // Nobody is there yet to review its applications, and its form is empty.
        .equals("has_reviewers", false)
        .equals("has_changes", false)
        .equals("can.close", false);

    Ok(())
}

#[laravel::test]
async fn members_of_another_organization_cannot_manage_a_repository(app: Application) -> laravel::Result<()> {
    let manager = User::factory().create().await?;
    let organization = Organization::factory().create().await?;
    Organization::factory().with_member(&manager).create().await?;
    let repository = create!(Repository::factory() { organization: &organization, name: "engine" }).await?;
    let path = manage(&repository);

    app.get(&path).acting_as(&manager).await.assert_not_found();
    app.get(format!("{path}/edit"))
        .acting_as(&manager)
        .await
        .assert_not_found();
    app.patch(&path)
        .acting_as(&manager)
        .form([("name", "motor")])
        .await
        .assert_not_found();
    app.post(format!("{path}/publication"))
        .acting_as(&manager)
        .await
        .assert_not_found();
    app.delete(&path).acting_as(&manager).await.assert_not_found();

    app.assert_database_has(
        "repositories",
        json!({ "id": repository.id, "name": "engine", "state": "draft" }),
    )
    .await;

    Ok(())
}

#[laravel::test]
async fn team_members_review_the_submitted_applications(app: Application) -> laravel::Result<()> {
    let reviewer = User::factory().create().await?;
    let organization = create!(Organization::factory() { name: "Acme" }).await?;
    let team = create!(Team::factory().with_member(&reviewer) { organization: &organization, name: "Rockets" }).await?;
    let repository = create!(Repository::factory().published() { organization: &organization, name: "grant" }).await?;
    repository.assign(&team).await?;

    let taylor = create!(User::factory() { email: "taylor@example.com" }).await?;
    let jordan = create!(User::factory() { email: "jordan@example.com" }).await?;

    let mut first = Submission::start(&repository, &taylor).await?;
    let mut second = Submission::start(&repository, &jordan).await?;
    // A draft isn't the reviewers' business yet.
    Submission::start(&repository, &taylor).await?;
    // Nor is what was submitted to another repository.
    let elsewhere = Repository::factory().published().create().await?;
    Submission::start(&elsewhere, &taylor)
        .await?
        .submit(&taylor, &UserAgent::new("Firefox"))
        .await?;

    // Nor what was submitted to a team of the repository the reviewer isn't in: its default one
    // until then.
    Submission::start(&repository, &jordan)
        .await?
        .submit(&jordan, &UserAgent::new("Firefox"))
        .await?;

    repository.make_default(&team).await?;
    first.submit(&taylor, &UserAgent::new("Firefox")).await?;
    app.travel(1.hour());
    second.submit(&jordan, &UserAgent::new("Firefox")).await?;

    app.get(review(&repository))
        .acting_as(&reviewer)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Repositories/Applications")
        .equals("repository.name", "grant")
        .equals("repository.short_id", repository.short_id.as_str())
        .equals("repository.state", "published")
        .equals("organization.name", "Acme")
        .equals("can.update", false)
        // The latest submission comes first.
        .has_count("applications.data", 2)
        .equals("applications.data.0.id", second.id)
        .equals("applications.data.0.short_id", second.short_id.as_str())
        .equals("applications.data.0.state", "submitted")
        .equals("applications.data.0.submitted_by", "jordan@example.com")
        .equals("applications.data.0.team", "Rockets")
        .equals("applications.data.1.id", first.id)
        .equals("applications.data.1.submitted_by", "taylor@example.com");

    // The list of repositories counts the applications the reviewer finds there.
    app.get("/repositories")
        .acting_as(&reviewer)
        .await
        .assert_inertia()
        .has_count("repositories", 1)
        .equals("repositories.0.short_id", repository.short_id.as_str())
        .equals("repositories.0.applications_count", 2);

    Ok(())
}

#[laravel::test]
async fn applications_to_earlier_revisions_are_reviewed_too(app: Application) -> laravel::Result<()> {
    let reviewer = User::factory().create().await?;
    let applicant = User::factory().create().await?;
    let team = Team::factory().with_member(&reviewer).create().await?;
    let mut repository = create!(Repository::factory().with_form() { organization_id: team.organization_id }).await?;
    repository.assign(&team).await?;

    // Made to the first published revision, before there is a second one.
    publish(&mut repository).await?;
    submitted(&repository, &applicant, &team).await?;
    repository
        .edit_schema(|schema| {
            let name = support::labelled(schema, "Name");
            let mut notes = schema.node(&name).expect("the field").attributes.clone();
            notes.label = "Notes".to_owned();
            notes.kind = NodeKind::Boolean { required: false };

            schema.add_node(notes, support::after(&name))
        })
        .await?;
    publish(&mut repository).await?;
    submitted(&repository, &applicant, &team).await?;

    app.get(review(&repository))
        .acting_as(&reviewer)
        .await
        .assert_ok()
        .assert_inertia()
        .has_count("applications.data", 2);

    Ok(())
}

#[laravel::test]
async fn team_members_read_an_application_submitted_to_them(app: Application) -> laravel::Result<()> {
    let reviewer = User::factory().create().await?;
    let applicant = create!(User::factory() { email: "taylor@example.com" }).await?;
    let organization = create!(Organization::factory() { name: "Acme" }).await?;
    let team = create!(Team::factory().with_member(&reviewer) { organization: &organization, name: "Rockets" }).await?;
    let repository = create!(Repository::factory().with_form() { organization: &organization, name: "grant" }).await?;
    repository.assign(&team).await?;

    let application = submitted(&repository, &applicant, &team).await?;
    let name = support::labelled(&application.schema().await?, "Name");
    let path = format!("{}/{}", review(&repository), application.id);

    app.get(&path)
        .acting_as(&reviewer)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Repositories/Application")
        .equals("repository.name", "grant")
        .equals("organization.name", "Acme")
        .equals("application.id", application.id)
        .equals("application.short_id", application.short_id.as_str())
        .equals("application.state", "submitted")
        .equals("application.submitted_by", "taylor@example.com")
        .equals("application.team", "Rockets")
        .equals(&format!("form.answers.values.{name}.value"), "Ada");

    // From the table, the page of each application is the reviewers' only.
    app.get(&path).acting_as(&applicant).await.assert_not_found();

    // Nor is a draft, nor an application through another repository's path.
    let draft = Submission::start(&repository, &applicant).await?;
    app.get(format!("{}/{}", review(&repository), draft.id))
        .acting_as(&reviewer)
        .await
        .assert_not_found();

    let elsewhere = create!(Repository::factory() { organization: &organization }).await?;
    elsewhere.assign(&team).await?;
    app.get(format!("{}/{}", review(&elsewhere), application.id))
        .acting_as(&reviewer)
        .await
        .assert_not_found();

    Ok(())
}

#[laravel::test]
async fn members_of_another_team_cannot_read_an_application(app: Application) -> laravel::Result<()> {
    let reviewer = User::factory().create().await?;
    let applicant = User::factory().create().await?;
    let repository = Repository::factory().with_form().create().await?;
    let submitted_to = create!(Team::factory() { organization_id: repository.organization_id }).await?;
    let other = create!(Team::factory().with_member(&reviewer) { organization_id: repository.organization_id }).await?;
    repository.assign(&submitted_to).await?;
    repository.assign(&other).await?;

    let application = submitted(&repository, &applicant, &submitted_to).await?;

    app.get(format!("{}/{}", review(&repository), application.id))
        .acting_as(&reviewer)
        .await
        .assert_not_found();

    Ok(())
}

#[laravel::test]
async fn the_applications_table_has_a_column_for_what_the_form_asks(app: Application) -> laravel::Result<()> {
    let reviewer = User::factory().create().await?;
    let team = Team::factory().with_member(&reviewer).create().await?;
    let repository = create!(Repository::factory().with_form() { organization_id: team.organization_id }).await?;
    repository.assign(&team).await?;

    // A draft takes applications to its draft revision.
    app.get(review(&repository))
        .acting_as(&reviewer)
        .await
        .assert_ok()
        .assert_inertia()
        .has_count("columns", 1)
        .equals("columns.0.label", "Name")
        .equals("columns.0.type", "text")
        .equals("columns.0.path", json!(["Page"]))
        .equals("columns.0.repetition", Value::Null)
        .equals("columns.0.removed", false);

    Ok(())
}

#[laravel::test]
async fn what_earlier_revisions_asked_keeps_its_column(app: Application) -> laravel::Result<()> {
    let reviewer = User::factory().create().await?;
    let team = Team::factory().with_member(&reviewer).create().await?;
    let mut repository = create!(Repository::factory().with_form() { organization_id: team.organization_id }).await?;
    repository.assign(&team).await?;
    publish(&mut repository).await?;

    let name = repository.draft_revision().first_or_fail().await?.schema.nodes()[0].children[0]
        .id
        .clone();
    let jobs = NodeAttributes {
        label: "Jobs".to_owned(),
        description: None,
        audience: Audience::Everyone,
        read_only: false,
        condition: None,
        kind: NodeKind::Repetition,
    };
    let title = NodeAttributes {
        label: "Title".to_owned(),
        kind: NodeKind::Boolean { required: false },
        ..jobs.clone()
    };

    let jobs = repository
        .edit_schema(|schema| {
            schema.remove_node(&name, Children::Restrict)?;

            let jobs = schema.add_node(jobs, support::first())?;
            let within = Position {
                parent: Some(jobs.clone()),
                after: None,
            };
            schema.add_node(title.clone(), within)?;

            Ok(jobs)
        })
        .await?;
    app.travel(1.day());
    publish(&mut repository).await?;

    // What is being prepared isn't asked of any application yet.
    repository
        .edit_schema(|schema| schema.add_node(title, support::first()))
        .await?;

    app.get(review(&repository))
        .acting_as(&reviewer)
        .await
        .assert_ok()
        .assert_inertia()
        .has_count("columns", 3)
        .equals("columns.0.label", "Name")
        .equals("columns.0.removed", true)
        .equals("columns.1.id", jobs.as_str())
        .equals("columns.1.type", "repetition")
        .equals("columns.1.removed", false)
        .equals("columns.2.label", "Title")
        .equals("columns.2.path", json!(["Page", "Jobs"]))
        .equals("columns.2.repetition", jobs.as_str());

    Ok(())
}

#[laravel::test]
async fn team_members_cannot_manage_a_repository(app: Application) -> laravel::Result<()> {
    let member = User::factory().create().await?;
    let organization = Organization::factory().create().await?;
    let team = create!(Team::factory().with_member(&member) { organization: &organization }).await?;
    let repository = create!(Repository::factory() { organization: &organization, name: "engine" }).await?;
    repository.assign(&team).await?;

    let path = manage(&repository);

    // They are sent to what they review instead.
    app.get(&path)
        .acting_as(&member)
        .await
        .assert_redirect_to_route(repositories::applications::index, &repository);
    app.get(format!("{path}/edit"))
        .acting_as(&member)
        .await
        .assert_not_found();
    app.patch(&path)
        .acting_as(&member)
        .form([("name", "motor")])
        .await
        .assert_not_found();
    app.delete(&path).acting_as(&member).await.assert_not_found();

    app.assert_database_has("repositories", json!({ "id": repository.id, "name": "engine" }))
        .await;

    Ok(())
}

#[laravel::test]
async fn organization_members_review_only_through_a_team(app: Application) -> laravel::Result<()> {
    let manager = User::factory().create().await?;
    let organization = Organization::factory().with_member(&manager).create().await?;
    let team = create!(Team::factory() { organization: &organization }).await?;
    let repository = create!(Repository::factory() { organization: &organization }).await?;
    repository.assign(&team).await?;

    app.get(review(&repository))
        .acting_as(&manager)
        .await
        .assert_forbidden();

    create!(TeamMembership {
        team: &team,
        user: &manager
    })
    .await?;

    app.get(review(&repository))
        .acting_as(&manager)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("can.update", true);

    Ok(())
}

#[laravel::test]
async fn others_cannot_see_or_change_a_repository(app: Application) -> laravel::Result<()> {
    let stranger = User::factory().create().await?;
    let organization = Organization::factory().create().await?;
    // A team of the organization that the repository isn't assigned to.
    create!(Team::factory().with_member(&stranger) { organization: &organization }).await?;

    let repository = create!(Repository::factory() { organization: &organization, name: "engine" }).await?;
    let path = manage(&repository);

    app.get(review(&repository))
        .acting_as(&stranger)
        .await
        .assert_not_found();
    app.get(&path).acting_as(&stranger).await.assert_not_found();
    app.get(format!("{path}/edit"))
        .acting_as(&stranger)
        .await
        .assert_not_found();
    app.patch(&path)
        .acting_as(&stranger)
        .form([("name", "motor")])
        .await
        .assert_not_found();
    app.delete(&path).acting_as(&stranger).await.assert_not_found();

    app.assert_database_has("repositories", json!({ "id": repository.id, "name": "engine" }))
        .await;

    Ok(())
}

#[laravel::test]
async fn organization_members_can_rename_and_describe_a_repository(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let organization = Organization::factory().with_member(&user).create().await?;
    let repository = create!(Repository::factory() { organization: &organization, name: "engine" }).await?;
    let path = manage(&repository);

    app.get(format!("{path}/edit"))
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Repositories/Edit")
        .equals("repository.name", "engine")
        .equals("organization.id", organization.id);

    app.patch(&path)
        .acting_as(&user)
        .form([("name", "motor"), ("description", "Goes round."), ("path", "motor")])
        .await
        .assert_redirect_to_route(repositories::show, &repository);

    app.assert_database_has(
        "repositories",
        json!({ "id": repository.id, "name": "motor", "description": "Goes round." }),
    )
    .await;

    app.patch(&path)
        .acting_as(&user)
        .form([("name", "")])
        .await
        .assert_invalid(&["name"]);

    Ok(())
}

#[laravel::test]
async fn organization_members_can_delete_a_repository(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let organization = Organization::factory().with_member(&user).create().await?;
    let team = create!(Team::factory() { organization: &organization }).await?;
    let repository = create!(Repository::factory() { organization: &organization }).await?;
    repository.assign(&team).await?;

    app.delete(manage(&repository))
        .acting_as(&user)
        .await
        .assert_redirect_to_route(organizations::show, &organization);

    app.assert_model_missing(&repository).await;
    app.assert_database_count("repository_team", 0).await;
    app.assert_model_exists(&team).await;

    Ok(())
}

#[laravel::test]
async fn an_organization_page_lists_its_repositories(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let organization = Organization::factory().with_member(&user).create().await?;

    create!(Repository::factory() { organization: &organization, name: "engine" }).await?;
    create!(Repository::factory() { organization: &organization, name: "catalogue" }).await?;
    Repository::factory().create().await?;

    app.get(format!("/organizations/{}", organization.id))
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .has_count("repositories", 2)
        .equals("repositories.0.name", "catalogue")
        .equals("repositories.1.name", "engine");

    Ok(())
}
