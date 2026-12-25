use app::http::Notice;
use app::models::{Application as Submission, ApplicationState, Organization, Repository, User, UserAgent};
use laravel::model::{create, update};
use laravel::testing::prelude::*;
use serde_json::json;

async fn organization_and_manager() -> laravel::Result<(Organization, User)> {
    let manager = User::factory().create().await?;
    let organization = Organization::factory().with_member(&manager).create().await?;

    Ok((organization, manager))
}

async fn fresh(repository: &Repository) -> laravel::Result<Repository> {
    Ok(repository.fresh().await?.expect("the repository exists"))
}

fn browser() -> UserAgent {
    UserAgent::new("Firefox")
}

fn closing(repository: &Repository) -> String {
    format!("/repositories/{}/closing", repository.id)
}

fn submission(application: &Submission) -> String {
    format!("/applications/{}/submission", application.id)
}

#[laravel::test]
async fn managers_choose_whether_drafts_are_accepted_once_closed(app: Application) -> laravel::Result<()> {
    let (organization, manager) = organization_and_manager().await?;
    let published = create!(Repository::factory().published() { organization: &organization }).await?;
    let closed = create!(Repository::factory().closed() { organization: &organization }).await?;

    for repository in [&published, &closed] {
        app.get(format!("{}/edit", closing(repository)))
            .acting_as(&manager)
            .await
            .assert_ok()
            .assert_inertia()
            .component("Repositories/Closing")
            .equals("repository.accepts_drafts_once_closed", false);

        app.patch(closing(repository))
            .acting_as(&manager)
            .json(json!({ "accepts_drafts_once_closed": true }))
            .follow_redirects()
            .await
            .assert_ok()
            .assert_inertia()
            .component("Repositories/Show")
            .equals("repository.accepts_drafts_once_closed", true)
            .flash("notice", Notice::ClosingUpdated);

        let changed = fresh(repository).await?;

        assert!(changed.accepts_drafts_once_closed);
        assert_eq!(changed.state, repository.state);
    }

    Ok(())
}

#[laravel::test]
async fn only_managers_change_how_a_repository_closes(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let repository = Repository::factory().published().create().await?;

    app.get(format!("{}/edit", closing(&repository)))
        .acting_as(&user)
        .await
        .assert_not_found();
    app.patch(closing(&repository))
        .acting_as(&user)
        .json(json!({ "accepts_drafts_once_closed": true }))
        .await
        .assert_not_found();

    assert!(!fresh(&repository).await?.accepts_drafts_once_closed);

    Ok(())
}

#[laravel::test]
async fn a_closed_repository_takes_the_drafts_it_has_when_it_is_set_to(app: Application) -> laravel::Result<()> {
    let (organization, manager) = organization_and_manager().await?;
    let user = User::factory().create().await?;
    let mut repository = create!(Repository::factory().published() { organization: &organization }).await?;
    let draft = Submission::start(&repository, &user).await?;

    update!(repository {
        accepts_drafts_once_closed: true
    })
    .await?;
    repository.close(&manager, &browser()).await?;

    app.get(format!("/applications/{}", draft.id))
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("repository.accepts_applications", false)
        .equals("repository.accepts_submissions", true)
        .equals("can.submit", true);

    // No other can be started.
    assert!(Submission::start(&repository, &user).await.is_err());

    app.post(submission(&draft)).acting_as(&user).await.assert_redirect();

    let submitted = draft.fresh().await?.expect("the application exists");

    assert_eq!(submitted.state, ApplicationState::Submitted);
    assert_eq!(submitted.team_id, fresh(&repository).await?.default_team_id);

    Ok(())
}
