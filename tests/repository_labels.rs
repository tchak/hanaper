use app::http::Notice;
use app::http::handlers::repositories;
use app::models::{LabelColor, Organization, Repository, RepositoryLabel, Team, User, UserAgent};
use laravel::model::create;
use laravel::testing::prelude::*;

use crate::support;

/// A repository and one of its organization's members, who manages it.
async fn repository_and_manager() -> laravel::Result<(Repository, User)> {
    let manager = User::factory().create().await?;
    let organization = Organization::factory().with_member(&manager).create().await?;
    let repository = create!(Repository::factory().with_form() { organization: &organization }).await?;

    Ok((repository, manager))
}

fn labels(repository: &Repository) -> String {
    format!("/repositories/{}/labels", repository.id)
}

fn label(label: &RepositoryLabel) -> String {
    format!("/repositories/{}/labels/{}", label.repository_id, label.id)
}

async fn label_of(repository: &Repository, name: &str, color: LabelColor) -> laravel::Result<RepositoryLabel> {
    create!(RepositoryLabel::factory() { repository, name, color }).await
}

#[laravel::test]
async fn managers_add_labels_to_a_repository(app: Application) -> laravel::Result<()> {
    let (repository, manager) = repository_and_manager().await?;

    app.post(labels(&repository))
        .acting_as(&manager)
        .form([("name", "Urgent"), ("color", "red")])
        .await
        .assert_redirect_to_route(repositories::labels::index, &repository);

    app.travel(1.minute());

    // Shown in the order they were added, not by name.
    app.post(labels(&repository))
        .acting_as(&manager)
        .form([("name", "Archive"), ("color", "gray")])
        .follow_redirects()
        .await
        .assert_ok()
        .assert_inertia()
        .component("Repositories/Labels")
        .has_count("labels", 2)
        .equals("labels.0.name", "Urgent")
        .equals("labels.0.color", "red")
        .equals("labels.0.applications_count", 0)
        .equals("labels.1.name", "Archive")
        .equals("labels.1.color", "gray")
        .flash("notice", Notice::LabelAdded);

    Ok(())
}

#[laravel::test]
async fn a_label_needs_a_name_and_a_colour_of_the_palette(app: Application) -> laravel::Result<()> {
    let (repository, manager) = repository_and_manager().await?;

    for (name, color, invalid) in [
        ("", "red", "name"),
        (&"a".repeat(51), "red", "name"),
        ("Two\nlines", "red", "name"),
        ("Urgent", "", "color"),
        ("Urgent", "magenta", "color"),
    ] {
        app.post(labels(&repository))
            .acting_as(&manager)
            .form([("name", name), ("color", color)])
            .await
            .assert_invalid(&[invalid]);
    }

    app.assert_database_count("repository_labels", 0).await;

    Ok(())
}

#[laravel::test]
async fn two_labels_of_a_repository_have_different_names(app: Application) -> laravel::Result<()> {
    let (repository, manager) = repository_and_manager().await?;
    label_of(&repository, "Urgent", LabelColor::Red).await?;

    app.post(labels(&repository))
        .acting_as(&manager)
        .form([("name", "urgent"), ("color", "blue")])
        .await
        .assert_invalid(&["name"]);

    // Another repository's labels are its own.
    let (other, other_manager) = repository_and_manager().await?;

    app.post(labels(&other))
        .acting_as(&other_manager)
        .form([("name", "Urgent"), ("color", "blue")])
        .await
        .assert_valid(&["name"]);

    Ok(())
}

#[laravel::test]
async fn a_repository_has_only_so_many_labels(app: Application) -> laravel::Result<()> {
    let (repository, manager) = repository_and_manager().await?;

    for number in 0..RepositoryLabel::LIMIT {
        label_of(&repository, &format!("Label {number}"), LabelColor::Blue).await?;
    }

    app.post(labels(&repository))
        .acting_as(&manager)
        .form([("name", "One too many"), ("color", "red")])
        .await
        .assert_invalid(&["name"]);

    Ok(())
}

#[laravel::test]
async fn managers_rename_and_recolour_a_label(app: Application) -> laravel::Result<()> {
    let (repository, manager) = repository_and_manager().await?;
    let urgent = label_of(&repository, "Urgent", LabelColor::Red).await?;
    label_of(&repository, "Archive", LabelColor::Gray).await?;

    // A label keeps its own name, in another case if need be.
    app.put(label(&urgent))
        .acting_as(&manager)
        .form([("name", "URGENT"), ("color", "orange")])
        .follow_redirects()
        .await
        .assert_ok()
        .assert_inertia()
        .equals("labels.0.name", "URGENT")
        .equals("labels.0.color", "orange")
        .flash("notice", Notice::LabelUpdated);

    app.put(label(&urgent))
        .acting_as(&manager)
        .form([("name", "archive"), ("color", "orange")])
        .await
        .assert_invalid(&["name"]);

    Ok(())
}

#[laravel::test]
async fn deleting_a_label_takes_it_off_the_applications(app: Application) -> laravel::Result<()> {
    let (repository, manager) = repository_and_manager().await?;
    let urgent = label_of(&repository, "Urgent", LabelColor::Red).await?;
    let applicant = User::factory().create().await?;
    let team = create!(Team::factory() { organization_id: repository.organization_id }).await?;
    repository.assign(&team).await?;

    let mut application = app::models::Application::start(&repository, &applicant).await?;
    support::answer_name(&application, &applicant).await?;
    application.submit(&applicant, &UserAgent::new("Firefox")).await?;
    application.labels().attach(&urgent).await?;

    app.get(labels(&repository))
        .acting_as(&manager)
        .await
        .assert_inertia()
        .equals("labels.0.applications_count", 1);

    app.delete(label(&urgent))
        .acting_as(&manager)
        .follow_redirects()
        .await
        .assert_ok()
        .assert_inertia()
        .has_count("labels", 0)
        .flash("notice", Notice::LabelDeleted);

    app.assert_model_missing(&urgent).await;
    assert_eq!(application.labels().count().await?, 0);

    Ok(())
}

#[laravel::test]
async fn only_the_organizations_members_manage_labels(app: Application) -> laravel::Result<()> {
    let (repository, _) = repository_and_manager().await?;
    let urgent = label_of(&repository, "Urgent", LabelColor::Red).await?;
    // A reviewer of the repository, who isn't a member of its organization.
    let reviewer = User::factory().create().await?;
    let team = create!(Team::factory().with_member(&reviewer) { organization_id: repository.organization_id }).await?;
    repository.assign(&team).await?;

    for user in [&reviewer, &User::factory().create().await?] {
        app.get(labels(&repository)).acting_as(user).await.assert_not_found();
        app.post(labels(&repository))
            .acting_as(user)
            .form([("name", "Mine"), ("color", "red")])
            .await
            .assert_not_found();
        app.put(label(&urgent))
            .acting_as(user)
            .form([("name", "Mine"), ("color", "red")])
            .await
            .assert_not_found();
        app.delete(label(&urgent)).acting_as(user).await.assert_not_found();
    }

    app.get(labels(&repository)).await.assert_redirect_to("/signin");

    // A label is managed from its own repository only.
    let (other, other_manager) = repository_and_manager().await?;

    app.delete(format!("{}/{}", labels(&other), urgent.id))
        .acting_as(&other_manager)
        .await
        .assert_not_found();

    app.assert_model_exists(&urgent).await;

    Ok(())
}
