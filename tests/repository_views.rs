use app::http::Notice;
use app::http::handlers::repositories;
use app::models::{Repository, RepositoryView, Team, User};
use laravel::model::create;
use laravel::testing::prelude::*;

/// A repository with a form that asks for a name, and a member of the team that reviews it.
async fn repository_and_reviewer() -> laravel::Result<(Repository, User)> {
    let reviewer = User::factory().create().await?;
    let team = Team::factory().with_member(&reviewer).create().await?;
    let repository = create!(Repository::factory().with_form() { organization_id: team.organization_id }).await?;
    repository.assign(&team).await?;

    Ok((repository, reviewer))
}

/// Another member of a team that reviews the repository.
async fn another_reviewer(repository: &Repository) -> laravel::Result<User> {
    let reviewer = User::factory().create().await?;
    let team = create!(Team::factory().with_member(&reviewer) { organization_id: repository.organization_id }).await?;
    repository.assign(&team).await?;

    Ok(reviewer)
}

fn review(repository: &Repository) -> String {
    format!("/repositories/{}/applications", repository.id)
}

fn views(repository: &Repository) -> String {
    format!("/repositories/{}/views", repository.id)
}

fn view(view: &RepositoryView) -> String {
    format!("/repositories/{}/views/{}", view.repository_id, view.id)
}

/// The repository's applications, in the view.
fn shown(view: &RepositoryView) -> laravel::Result<String> {
    Ok(format!(
        "{}?view={}",
        route!(repositories::applications::index, view.repository_id)?,
        view.id
    ))
}

/// The column of what the repository's form asks for: a name.
async fn name_column(repository: &Repository) -> laravel::Result<String> {
    let schema = repository.draft_revision().first_or_fail().await?.schema;

    Ok(format!("node:{}", schema.nodes()[0].children[0].id))
}

#[laravel::test]
async fn a_reviewer_starts_from_one_view_of_a_repository(app: Application) -> laravel::Result<()> {
    let (repository, reviewer) = repository_and_reviewer().await?;

    app.get(review(&repository))
        .acting_as(&reviewer)
        .await
        .assert_ok()
        .assert_inertia()
        .has_count("views", 1)
        .equals("views.0.name", "Submitted")
        .equals("view.name", "Submitted")
        .equals(
            "view.columns",
            json!(["id", "state", "submitted_at", "submitted_by", "labels"]),
        );

    // They are given it once.
    app.get(review(&repository))
        .acting_as(&reviewer)
        .await
        .assert_ok()
        .assert_inertia()
        .has_count("views", 1);

    app.assert_database_count("repository_views", 1).await;

    Ok(())
}

#[laravel::test]
async fn reviewers_add_views_of_a_repository(app: Application) -> laravel::Result<()> {
    let (repository, reviewer) = repository_and_reviewer().await?;

    app.post(views(&repository))
        .acting_as(&reviewer)
        .form([("name", "To approve")])
        .follow_redirects()
        .await
        .assert_ok()
        .assert_inertia()
        .component("Repositories/Applications")
        // The view they start from comes first, even when they never saw it.
        .has_count("views", 2)
        .equals("views.0.name", "Submitted")
        .equals("views.1.name", "To approve")
        .equals("view.name", "To approve")
        .equals(
            "view.columns",
            json!(["id", "state", "submitted_at", "submitted_by", "labels"]),
        )
        .flash("notice", Notice::ViewAdded);

    let added = RepositoryView::query()
        .filter(RepositoryView::name.eq("To approve"))
        .first_or_fail()
        .await?;

    app.get(shown(&added)?)
        .acting_as(&reviewer)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("view.id", added.id);

    // Without a view to show, or with one that isn't theirs, the page shows their first.
    app.get(format!("{}?view={}", review(&repository), repository.id))
        .acting_as(&reviewer)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("view.name", "Submitted");

    Ok(())
}

#[laravel::test]
async fn a_view_needs_a_name(app: Application) -> laravel::Result<()> {
    let (repository, reviewer) = repository_and_reviewer().await?;

    app.post(views(&repository))
        .acting_as(&reviewer)
        .form([("name", "")])
        .await
        .assert_invalid(&["name"]);

    app.post(views(&repository))
        .acting_as(&reviewer)
        .form([("name", "a".repeat(51))])
        .await
        .assert_invalid(&["name"]);

    Ok(())
}

#[laravel::test]
async fn a_reviewer_has_only_so_many_views_of_a_repository(app: Application) -> laravel::Result<()> {
    let (repository, reviewer) = repository_and_reviewer().await?;

    for _ in 0..RepositoryView::LIMIT {
        RepositoryView::add(&repository, &reviewer, "Another").await?;
    }

    app.post(views(&repository))
        .acting_as(&reviewer)
        .form([("name", "One too many")])
        .await
        .assert_invalid(&["name"]);

    Ok(())
}

#[laravel::test]
async fn reviewers_choose_the_columns_a_view_shows(app: Application) -> laravel::Result<()> {
    let (repository, reviewer) = repository_and_reviewer().await?;
    let view = RepositoryView::add(&repository, &reviewer, "Names").await?;
    let name = name_column(&repository).await?;

    // The table keeps its order whatever the one the columns are asked in.
    app.put(self::view(&view))
        .acting_as(&reviewer)
        .from(&shown(&view)?)
        .json(json!({ "columns": [name, "team", "id"] }))
        .await
        .assert_redirect_to(shown(&view)?);

    app.get(shown(&view)?)
        .acting_as(&reviewer)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("view.name", "Names")
        .equals("view.columns", json!(["id", "team", name]));

    // The identifier names the rows, so a view shows it whether it is asked to or not.
    app.put(self::view(&view))
        .acting_as(&reviewer)
        .from(&shown(&view)?)
        .json(json!({ "columns": ["state"] }))
        .follow_redirects()
        .await
        .assert_ok()
        .assert_inertia()
        .equals("view.columns", json!(["id", "state"]));

    // The table stays on the page it is on.
    let second_page = format!("{}&page=2", shown(&view)?);
    app.put(self::view(&view))
        .acting_as(&reviewer)
        .from(&second_page)
        .json(json!({ "columns": ["id"] }))
        .await
        .assert_redirect_to(&second_page);

    Ok(())
}

#[laravel::test]
async fn a_view_only_shows_columns_the_table_has(app: Application) -> laravel::Result<()> {
    let (repository, reviewer) = repository_and_reviewer().await?;
    let view = RepositoryView::add(&repository, &reviewer, "Names").await?;

    for unknown in ["password", "node:nowhere"] {
        app.put(self::view(&view))
            .acting_as(&reviewer)
            .json(json!({ "columns": ["id", unknown] }))
            .await
            .assert_invalid(&["columns"]);
    }

    let endless: Vec<_> = (0..1_001).map(|number| format!("node:{number}")).collect();

    app.put(self::view(&view))
        .acting_as(&reviewer)
        .json(json!({ "columns": endless }))
        .await
        .assert_invalid(&["columns"]);

    Ok(())
}

#[laravel::test]
async fn a_view_leaves_out_the_columns_the_table_lost(app: Application) -> laravel::Result<()> {
    let (repository, reviewer) = repository_and_reviewer().await?;
    let view = RepositoryView::add(&repository, &reviewer, "Names").await?;
    let name = name_column(&repository).await?;

    app.put(self::view(&view))
        .acting_as(&reviewer)
        .json(json!({ "columns": ["id", name] }))
        .await
        .assert_redirect();

    // A draft that was never published forgets the nodes it removes.
    let node = repository.draft_revision().first_or_fail().await?.schema.nodes()[0].children[0]
        .id
        .clone();
    repository
        .edit_schema(|schema| schema.remove_node(&node, Default::default()))
        .await?;

    app.get(shown(&view)?)
        .acting_as(&reviewer)
        .await
        .assert_ok()
        .assert_inertia()
        .has_count("columns", 0)
        .equals("view.columns", json!(["id"]));

    Ok(())
}

#[laravel::test]
async fn reviewers_rename_their_views(app: Application) -> laravel::Result<()> {
    let (repository, reviewer) = repository_and_reviewer().await?;
    let view = RepositoryView::add(&repository, &reviewer, "Names").await?;

    app.put(self::view(&view))
        .acting_as(&reviewer)
        .from(&shown(&view)?)
        .form([("name", "To approve")])
        .follow_redirects()
        .await
        .assert_ok()
        .assert_inertia()
        .equals("view.id", view.id)
        .equals("view.name", "To approve")
        // Its columns stay as they were.
        .equals(
            "view.columns",
            json!(["id", "state", "submitted_at", "submitted_by", "labels"]),
        )
        .flash("notice", Notice::ViewRenamed);

    app.put(self::view(&view))
        .acting_as(&reviewer)
        .form([("name", "")])
        .await
        .assert_invalid(&["name"]);

    Ok(())
}

#[laravel::test]
async fn reviewers_delete_their_views_but_the_last(app: Application) -> laravel::Result<()> {
    let (repository, reviewer) = repository_and_reviewer().await?;
    let first = RepositoryView::add(&repository, &reviewer, "Submitted").await?;
    let second = RepositoryView::add(&repository, &reviewer, "To approve").await?;

    app.delete(view(&first))
        .acting_as(&reviewer)
        .follow_redirects()
        .await
        .assert_ok()
        .assert_inertia()
        .has_count("views", 1)
        .equals("view.id", second.id)
        .flash("notice", Notice::ViewDeleted);

    app.delete(view(&second)).acting_as(&reviewer).await.assert_conflict();
    app.assert_model_exists(&second).await;

    Ok(())
}

#[laravel::test]
async fn views_are_their_reviewers_own(app: Application) -> laravel::Result<()> {
    let (repository, reviewer) = repository_and_reviewer().await?;
    let colleague = another_reviewer(&repository).await?;
    let view = RepositoryView::add(&repository, &reviewer, "Mine").await?;
    RepositoryView::add(&repository, &reviewer, "Mine too").await?;

    // A colleague has their own views of the repository, and sees none of the reviewer's.
    app.get(shown(&view)?)
        .acting_as(&colleague)
        .await
        .assert_ok()
        .assert_inertia()
        .has_count("views", 1)
        .equals("view.name", "Submitted");

    app.put(self::view(&view))
        .acting_as(&colleague)
        .form([("name", "Theirs")])
        .await
        .assert_not_found();
    app.delete(self::view(&view))
        .acting_as(&colleague)
        .await
        .assert_not_found();

    assert_eq!(view.fresh().await?.unwrap().name, "Mine");

    Ok(())
}

#[laravel::test]
async fn a_view_is_of_its_own_repository(app: Application) -> laravel::Result<()> {
    let (repository, reviewer) = repository_and_reviewer().await?;
    let view = RepositoryView::add(&repository, &reviewer, "Mine").await?;
    RepositoryView::add(&repository, &reviewer, "Mine too").await?;

    let other = create!(Repository::factory() { organization_id: repository.organization_id }).await?;
    other.assign(&repository.teams().first_or_fail().await?).await?;

    let elsewhere = format!("/repositories/{}/views/{}", other.id, view.id);

    app.put(&elsewhere)
        .acting_as(&reviewer)
        .form([("name", "Moved")])
        .await
        .assert_not_found();
    app.delete(&elsewhere).acting_as(&reviewer).await.assert_not_found();

    // The other repository has the views the reviewer starts from, and no more.
    app.get(review(&other))
        .acting_as(&reviewer)
        .await
        .assert_ok()
        .assert_inertia()
        .has_count("views", 1)
        .equals("view.name", "Submitted");

    Ok(())
}

#[laravel::test]
async fn only_reviewers_have_views_of_a_repository(app: Application) -> laravel::Result<()> {
    let (repository, reviewer) = repository_and_reviewer().await?;
    let view = RepositoryView::add(&repository, &reviewer, "Mine").await?;
    RepositoryView::add(&repository, &reviewer, "Mine too").await?;
    let stranger = User::factory().create().await?;

    app.post(views(&repository))
        .form([("name", "Mine")])
        .await
        .assert_redirect_to("/signin");

    app.post(views(&repository))
        .acting_as(&stranger)
        .form([("name", "Mine")])
        .await
        .assert_not_found();

    // A reviewer who leaves the repository's teams keeps their views, out of reach.
    for team in repository.teams().get().await? {
        team.memberships().delete().await?;
    }

    app.post(views(&repository))
        .acting_as(&reviewer)
        .form([("name", "Another")])
        .await
        .assert_not_found();
    app.put(self::view(&view))
        .acting_as(&reviewer)
        .form([("name", "Renamed")])
        .await
        .assert_not_found();
    app.delete(self::view(&view))
        .acting_as(&reviewer)
        .await
        .assert_not_found();

    app.assert_database_count("repository_views", 2).await;

    Ok(())
}
