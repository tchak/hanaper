use app::models::{Application as Submission, Organization, Repository, Team, User, UserAgent};
use laravel::model::create;
use laravel::testing::prelude::*;

/// The page has the title in its document, and in the prop it is named and headed by.
async fn assert_title(app: &Application, user: &User, url: String, title: &str) {
    let name = &laravel::config().app.name;
    let page = app.get(&url).acting_as(user).await;

    page.assert_ok().assert_head().title(&format!("{title} · {name}"));
    page.assert_inertia().equals("title", title);
}

#[laravel::test]
async fn the_home_page_goes_by_the_name_of_the_application(app: Application) {
    let name = &laravel::config().app.name;
    let page = app.get("/").await;

    page.assert_ok().assert_head().title(name);
    page.assert_inertia().equals("title", name);
}

#[laravel::test]
async fn the_title_is_in_the_html_of_the_page(app: Application) {
    let name = &laravel::config().app.name;

    app.get("/signin")
        .await
        .assert_ok()
        .assert_see(&format!("Sign in · {name}"));
}

#[laravel::test]
async fn an_error_page_goes_by_its_error(app: Application) {
    let name = &laravel::config().app.name;

    app.get("/nowhere")
        .await
        .assert_not_found()
        .assert_head()
        .title(&format!("Not Found · {name}"));
}

#[laravel::test]
async fn a_page_tells_what_it_is_about(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let organization = create!(Organization::factory().with_member(&user) { name: "Fish & <Chips>" }).await?;
    let draft = create!(Repository::factory() { organization: &organization, name: "Grants" }).await?;
    let closed = create!(Repository::factory().closed() { organization: &organization, name: "Permits" }).await?;

    for (url, title) in [
        (format!("/organizations/{}", organization.id), "Fish & <Chips>"),
        (
            format!("/organizations/{}/members", organization.id),
            "Members of Fish & <Chips>",
        ),
        (format!("/repositories/{}/schema", draft.id), "Form of Grants"),
        (
            format!("/repositories/{}/publication/create", draft.id),
            "Publish Grants",
        ),
        (
            format!("/repositories/{}/publication/create", closed.id),
            "Reopen Permits",
        ),
        (
            format!("/repositories/{}/submission/edit", draft.id),
            "Submission to Grants",
        ),
        (
            format!("/repositories/{}/duplicate/create", closed.id),
            "Duplicate Permits",
        ),
    ] {
        assert_title(&app, &user, url, title).await;
    }

    Ok(())
}

#[laravel::test]
async fn reviewers_are_told_who_an_application_is_from(app: Application) -> laravel::Result<()> {
    let applicant = create!(User::factory() { email: "ada@example.com" }).await?;
    let reviewer = User::factory().create().await?;
    let repository = Repository::factory().published().create().await?;
    let team = create!(Team::factory().with_member(&reviewer) { organization_id: repository.organization_id }).await?;
    repository.assign(&team).await?;
    repository.make_default(&team).await?;
    let mut application = Submission::start(&repository, &applicant).await?;
    application.submit(&applicant, &UserAgent::new("Firefox")).await?;
    let url = format!("/repositories/{}/applications/{}", repository.id, application.id);

    assert_title(&app, &reviewer, url, "Application from ada@example.com").await;
    let url = format!("/applications/{}/duplicate/create", application.id);
    let title = format!("Duplicate the application to {}", repository.name);
    assert_title(&app, &applicant, url, &title).await;

    Ok(())
}

#[laravel::test]
async fn the_pages_of_a_repository_are_told_apart(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let team = Team::factory().with_member(&user).create().await?;
    let repository =
        create!(Repository::factory().published() { organization_id: team.organization_id, name: "Grants" }).await?;
    repository.assign(&team).await?;
    repository.make_default(&team).await?;
    let mut application = Submission::start(&repository, &user).await?;
    let draft = format!("/applications/{}", application.id);
    let start = format!("/start/{}", repository.path().await?.slug);
    let review = format!("/repositories/{}/applications", repository.id);

    assert_title(&app, &user, start, "Apply to Grants").await;
    assert_title(&app, &user, draft.clone(), "Grants").await;
    application.submit(&user, &UserAgent::new("Firefox")).await?;
    assert_title(
        &app,
        &user,
        format!("{draft}/submission"),
        "Application to Grants submitted",
    )
    .await;
    assert_title(&app, &user, review, "Applications to Grants").await;

    Ok(())
}
