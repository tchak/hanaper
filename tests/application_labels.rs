use app::models::{
    Application as Submission, Decision, LabelColor, Organization, OrganizationMembership, Repository, RepositoryLabel,
    Team, User, UserAgent,
};
use laravel::model::create;
use laravel::testing::prelude::*;
use serde_json::Value;

use crate::support;

/// A repository with an application submitted to the team the reviewer is a member of.
async fn submitted_application() -> laravel::Result<(Repository, Submission, User)> {
    let reviewer = User::factory().create().await?;
    let team = Team::factory().with_member(&reviewer).create().await?;
    let repository = create!(Repository::factory().with_form() { organization_id: team.organization_id }).await?;
    repository.assign(&team).await?;

    let applicant = User::factory().create().await?;
    let mut application = Submission::start(&repository, &applicant).await?;
    support::answer_name(&application, &applicant).await?;
    application.submit(&applicant, &UserAgent::new("Firefox")).await?;

    Ok((repository, application, reviewer))
}

/// The labels of the repository, in the order they are added.
async fn labels_of(
    app: &Application,
    repository: &Repository,
    names: &[&str],
) -> laravel::Result<Vec<RepositoryLabel>> {
    let mut labels = Vec::new();

    for name in names {
        labels.push(create!(RepositoryLabel::factory() { repository, name: *name, color: LabelColor::Teal }).await?);
        app.travel(1.minute());
    }

    Ok(labels)
}

fn reviewed(repository: &Repository, application: &Submission) -> String {
    format!("/repositories/{}/applications/{}", repository.id, application.id)
}

fn labelling(repository: &Repository, application: &Submission) -> String {
    format!("{}/labels", reviewed(repository, application))
}

fn unlabelling(repository: &Repository, application: &Submission, label: &RepositoryLabel) -> String {
    format!("{}/{}", labelling(repository, application), label.id)
}

fn put(label: &RepositoryLabel) -> Value {
    json!({ "label_id": label.id })
}

#[laravel::test]
async fn reviewers_put_labels_on_an_application_and_take_them_off(app: Application) -> laravel::Result<()> {
    let (repository, application, reviewer) = submitted_application().await?;
    let labels = labels_of(&app, &repository, &["Urgent", "Complete", "Archive"]).await?;
    let (urgent, archive) = (&labels[0], &labels[2]);
    let page = reviewed(&repository, &application);

    app.get(&page)
        .acting_as(&reviewer)
        .await
        .assert_ok()
        .assert_inertia()
        .has_count("application.labels", 0)
        .has_count("labels", 3)
        .equals("labels.0.name", "Urgent")
        .equals("labels.0.color", "teal")
        .equals("labels.2.name", "Archive");

    app.post(labelling(&repository, &application))
        .acting_as(&reviewer)
        .from(&page)
        .json(put(archive))
        .await
        .assert_redirect_to(&page);

    app.travel(1.minute());

    app.post(labelling(&repository, &application))
        .acting_as(&reviewer)
        .json(put(urgent))
        .await
        .assert_redirect();

    // They are shown in the order they were put on the application, not the one of the repository.
    app.get(&page)
        .acting_as(&reviewer)
        .await
        .assert_inertia()
        .has_count("application.labels", 2)
        .equals("application.labels.0.name", "Archive")
        .equals("application.labels.1.name", "Urgent");

    app.get(format!("/repositories/{}/applications", repository.id))
        .acting_as(&reviewer)
        .await
        .assert_inertia()
        .has_count("applications.data.0.labels", 2)
        .equals("applications.data.0.labels.0.name", "Archive")
        .equals("applications.data.0.labels.1.name", "Urgent")
        .equals("applications.data.0.labels.1.color", "teal");

    app.travel(1.minute());

    // Put on again, as by another reviewer at the same time, it keeps its place.
    app.post(labelling(&repository, &application))
        .acting_as(&reviewer)
        .json(put(archive))
        .await
        .assert_redirect();

    app.get(&page)
        .acting_as(&reviewer)
        .await
        .assert_inertia()
        .has_count("application.labels", 2)
        .equals("application.labels.0.name", "Archive");

    app.delete(unlabelling(&repository, &application, archive))
        .acting_as(&reviewer)
        .from(&page)
        .await
        .assert_redirect_to(&page);

    // Taken off again, it stays off.
    app.delete(unlabelling(&repository, &application, archive))
        .acting_as(&reviewer)
        .await
        .assert_redirect();

    app.get(&page)
        .acting_as(&reviewer)
        .await
        .assert_inertia()
        .has_count("application.labels", 1)
        .equals("application.labels.0.name", "Urgent");

    // Put back on, it comes last.
    app.post(labelling(&repository, &application))
        .acting_as(&reviewer)
        .json(put(archive))
        .await
        .assert_redirect();

    app.get(&page)
        .acting_as(&reviewer)
        .await
        .assert_inertia()
        .equals("application.labels.0.name", "Urgent")
        .equals("application.labels.1.name", "Archive");

    Ok(())
}

#[laravel::test]
async fn an_application_is_labelled_whatever_its_state(app: Application) -> laravel::Result<()> {
    let (repository, mut application, reviewer) = submitted_application().await?;
    let labels = labels_of(&app, &repository, &["Done"]).await?;

    application.start_review(&reviewer, &UserAgent::new("Firefox")).await?;
    application
        .decide(
            Decision::Rejected,
            Some("Incomplete."),
            &reviewer,
            &UserAgent::new("Firefox"),
        )
        .await?;

    app.post(labelling(&repository, &application))
        .acting_as(&reviewer)
        .json(put(&labels[0]))
        .await
        .assert_redirect();

    assert_eq!(application.labels().count().await?, 1);

    Ok(())
}

#[laravel::test]
async fn an_application_is_labelled_with_its_repositorys_labels_only(app: Application) -> laravel::Result<()> {
    let (repository, application, reviewer) = submitted_application().await?;
    let (other, _, _) = submitted_application().await?;
    let elsewhere = labels_of(&app, &other, &["Elsewhere"]).await?;

    app.post(labelling(&repository, &application))
        .acting_as(&reviewer)
        .json(put(&elsewhere[0]))
        .await
        .assert_invalid(&["label_id"]);

    app.post(labelling(&repository, &application))
        .acting_as(&reviewer)
        .json(json!({ "label_id": "not-an-id" }))
        .await
        .assert_invalid(&["label_id"]);

    app.delete(unlabelling(&repository, &application, &elsewhere[0]))
        .acting_as(&reviewer)
        .await
        .assert_not_found();

    assert_eq!(application.labels().count().await?, 0);

    Ok(())
}

#[laravel::test]
async fn only_the_reviewers_label_an_application(app: Application) -> laravel::Result<()> {
    let (repository, application, reviewer) = submitted_application().await?;
    let labels = labels_of(&app, &repository, &["Urgent", "Archive"]).await?;
    application.labels().attach(&labels[1]).await?;
    let organization = Organization::find_or_fail(repository.organization_id).await?;
    let manager = User::factory().create().await?;
    create!(OrganizationMembership::factory() { organization: &organization, user: &manager }).await?;
    let owner = application.ownerships().first_or_fail().await?.user_id;
    let owner = User::find_or_fail(owner).await?;

    // Neither those who manage the repository, nor those who applied.
    for user in [&manager, &owner, &User::factory().create().await?] {
        app.post(labelling(&repository, &application))
            .acting_as(user)
            .json(put(&labels[0]))
            .await
            .assert_not_found();

        app.delete(unlabelling(&repository, &application, &labels[1]))
            .acting_as(user)
            .await
            .assert_not_found();
    }

    // An application is labelled from its own repository only, and with none of the labels of another.
    let (other, _, _) = submitted_application().await?;
    let elsewhere = labels_of(&app, &other, &["Elsewhere"]).await?;

    app.post(labelling(&other, &application))
        .acting_as(&reviewer)
        .json(put(&elsewhere[0]))
        .await
        .assert_not_found();

    app.delete(unlabelling(&other, &application, &labels[1]))
        .acting_as(&reviewer)
        .await
        .assert_not_found();

    let marked = application.labels().get().await?;
    assert_eq!(marked.len(), 1);
    assert_eq!(marked[0].id, labels[1].id);

    Ok(())
}

#[laravel::test]
async fn applicants_never_see_the_labels_of_their_application(app: Application) -> laravel::Result<()> {
    let (repository, application, _) = submitted_application().await?;
    let labels = labels_of(&app, &repository, &["Suspicious"]).await?;
    application.labels().attach(&labels[0]).await?;
    let owner = application.ownerships().first_or_fail().await?.user_id;
    let owner = User::find_or_fail(owner).await?;

    for page in ["", "/as-submitted"] {
        app.get(format!("/applications/{}{page}", application.id))
            .acting_as(&owner)
            .await
            .assert_ok()
            .assert_dont_see("Suspicious");
    }

    Ok(())
}
