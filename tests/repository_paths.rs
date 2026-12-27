use app::http::handlers::{applications, organizations, repositories};
use app::models::{Invites, Organization, Repository, RepositoryPath, RepositoryPathState, User};
use laravel::model::create;
use laravel::testing::TestRequest;
use laravel::testing::prelude::*;
use serde_json::json;

struct Fixture {
    manager: User,
    organization: Organization,
}

/// An organization that `manager` belongs to.
async fn fixture() -> laravel::Result<Fixture> {
    let manager = User::factory().create().await?;
    let organization = Organization::factory().with_member(&manager).create().await?;

    Ok(Fixture { manager, organization })
}

fn manage(repository: &Repository) -> String {
    format!("/repositories/{}", repository.id)
}

fn paths(repository: &Repository) -> String {
    format!("/repositories/{}/paths", repository.id)
}

async fn path(slug: &str) -> laravel::Result<RepositoryPath> {
    RepositoryPath::query()
        .filter(RepositoryPath::slug.eq(slug))
        .first_or_fail()
        .await
}

/// The repository's paths as `(slug, state)`, in the order of their slugs.
async fn paths_of(repository: &Repository) -> laravel::Result<Vec<(String, RepositoryPathState)>> {
    Ok(repository
        .paths()
        .order_by(RepositoryPath::slug)
        .get()
        .await?
        .into_iter()
        .map(|path| (path.slug, path.state))
        .collect())
}

#[laravel::test]
async fn a_repository_is_created_with_its_path(app: Application) -> laravel::Result<()> {
    let Fixture { manager, organization } = fixture().await?;
    let repositories = format!("/organizations/{}/repositories", organization.id);

    app.post(&repositories)
        .acting_as(&manager)
        .form([("name", "Research grant"), ("path", "research-grant")])
        .await
        .assert_redirect();

    let repository = Repository::first_where(Repository::name.eq("Research grant"))
        .await?
        .expect("the repository is created");

    assert_eq!(
        paths_of(&repository).await?,
        [("research-grant".to_owned(), RepositoryPathState::Draft)]
    );

    app.get("/start/research-grant")
        .acting_as(&manager)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Applications/Create")
        .equals("repository.name", "Research grant");

    // The id of a repository isn't a path to it.
    app.get(format!("/start/{}", repository.id))
        .acting_as(&manager)
        .await
        .assert_not_found();

    Ok(())
}

#[laravel::test]
async fn a_path_is_a_slug_nobody_else_has(app: Application) -> laravel::Result<()> {
    let Fixture { manager, organization } = fixture().await?;
    let repositories = format!("/organizations/{}/repositories", organization.id);

    let taken = Repository::factory().create().await?;
    taken.change_draft_path("research-grant").await?;

    for path in [
        "",
        "Research-Grant",
        "research grant",
        "research--grant",
        "-research",
        "bourse-été",
    ] {
        app.post(&repositories)
            .acting_as(&manager)
            .form([("name", "Research grant"), ("path", path)])
            .await
            .assert_invalid(&["path"]);
    }

    // It is told how long a path can be.
    let long = "a".repeat(RepositoryPath::MAX_LENGTH + 1);
    let at_most = format!("at most {} characters", RepositoryPath::MAX_LENGTH);
    app.post(&repositories)
        .acting_as(&manager)
        .form([("name", "Research grant"), ("path", long.as_str())])
        .await
        .assert_invalid_messages(&[("path", at_most.as_str())]);

    app.post(&repositories)
        .acting_as(&manager)
        .form([("name", "Research grant"), ("path", "research-grant")])
        .await
        .assert_invalid(&["path"]);

    app.assert_database_count("repositories", 1).await;

    Ok(())
}

#[laravel::test]
async fn a_path_is_checked_as_it_is_typed(app: Application) -> laravel::Result<()> {
    let Fixture { manager, organization } = fixture().await?;
    let repositories = format!("/organizations/{}/repositories", organization.id);

    let draft = create!(Repository::factory() { organization: &organization }).await?;
    draft.change_draft_path("research-grant").await?;
    let published = create!(Repository::factory().published() { organization: &organization }).await?;

    let check = |request: TestRequest, user: &User, path: &str| {
        request
            .precognitive()
            .header("Precognition-Validate-Only", "path")
            .acting_as(user)
            .json(json!({ "name": "", "path": path }))
    };

    for url in [&repositories, &paths(&published)] {
        check(app.post(url), &manager, "travel-grant")
            .await
            .assert_successful_precognition();

        for refused in ["research-grant", "Not a slug", ""] {
            check(app.post(url), &manager, refused)
                .await
                .assert_status(422)
                .assert_invalid(&["path"])
                .assert_valid(&["name"]);
        }
    }

    // A draft may keep the path it has.
    check(app.patch(manage(&draft)), &manager, "research-grant")
        .await
        .assert_successful_precognition();
    check(app.patch(manage(&draft)), &manager, &published.path().await?.slug)
        .await
        .assert_invalid(&["path"]);

    let stranger = User::factory().create().await?;

    check(app.post(&repositories), &stranger, "travel-grant")
        .await
        .assert_not_found();

    // Nothing that was only checked is kept.
    app.assert_database_count("repositories", 2).await;
    app.assert_database_count("repository_paths", 2).await;

    Ok(())
}

#[laravel::test]
async fn checking_a_path_does_not_count_as_adding_one(app: Application) -> laravel::Result<()> {
    let Fixture { manager, organization } = fixture().await?;
    let repositories = format!("/organizations/{}/repositories", organization.id);

    // Adding one is limited to 20 a minute, and checking to 60.
    for _ in 0..60 {
        app.post(&repositories)
            .precognitive()
            .header("Precognition-Validate-Only", "path")
            .acting_as(&manager)
            .json(json!({ "path": "research-grant" }))
            .await
            .assert_successful_precognition();
    }

    app.post(&repositories)
        .precognitive()
        .acting_as(&manager)
        .json(json!({ "path": "research-grant" }))
        .await
        .assert_too_many_requests();

    app.post(&repositories)
        .acting_as(&manager)
        .form([("name", "Research grant"), ("path", "research-grant")])
        .await
        .assert_redirect()
        .assert_valid(&["path"]);

    Ok(())
}

#[laravel::test]
async fn a_path_is_suggested_from_the_name(app: Application) -> laravel::Result<()> {
    let Fixture { manager, organization } = fixture().await?;
    let suggestion = |name: &str| format!("/organizations/{}/path-suggestion?name={name}", organization.id);

    app.get(suggestion("Research%20Grant%202027"))
        .acting_as(&manager)
        .await
        .assert_ok()
        .assert_json(json!({ "slug": "research-grant-2027" }));

    Repository::factory()
        .create()
        .await?
        .change_draft_path("research-grant")
        .await?;
    Repository::factory()
        .create()
        .await?
        .change_draft_path("research-grant-2")
        .await?;

    // The first number that gives an available path is added to a name that is taken.
    app.get(suggestion("Research%20grant"))
        .acting_as(&manager)
        .await
        .assert_json(json!({ "slug": "research-grant-3" }));

    // A name with nothing to make a slug from still gets a path.
    app.get(suggestion("%21%3F"))
        .acting_as(&manager)
        .await
        .assert_json(json!({ "slug": "repository" }));

    Ok(())
}

#[laravel::test]
async fn path_suggestions_are_throttled(app: Application) -> laravel::Result<()> {
    let Fixture { manager, organization } = fixture().await?;
    let suggestion = format!("/organizations/{}/path-suggestion?name=Grant", organization.id);

    for _ in 0..60 {
        app.get(&suggestion).acting_as(&manager).await.assert_ok();
    }

    app.get(&suggestion)
        .acting_as(&manager)
        .await
        .assert_too_many_requests();

    Ok(())
}

#[laravel::test]
async fn a_suggestion_is_the_first_path_the_organization_can_take(app: Application) -> laravel::Result<()> {
    let Fixture { manager, organization } = fixture().await?;
    let suggestion = format!("/organizations/{}/path-suggestion?name=Grant", organization.id);

    // However many numbers are taken, by repositories of any organization.
    for number in 1..=25 {
        let slug = match number {
            1 => "grant".to_owned(),
            _ => format!("grant-{number}"),
        };

        Repository::factory().create().await?.change_draft_path(&slug).await?;
    }

    app.get(&suggestion)
        .acting_as(&manager)
        .await
        .assert_json(json!({ "slug": "grant-26" }));

    // A path the organization released is one it can take back.
    let published = create!(Repository::factory().published() { organization: &organization }).await?;
    let alternative = published.add_path("grant-26").await?;
    published.release(&alternative).await?;

    app.get(&suggestion)
        .acting_as(&manager)
        .await
        .assert_json(json!({ "slug": "grant-26" }));

    // One another organization released isn't.
    let elsewhere = Repository::factory().published().create().await?;
    let alternative = elsewhere.add_path("grant-27").await?;
    published.add_path("grant-26").await?;
    elsewhere.release(&alternative).await?;

    app.get(&suggestion)
        .acting_as(&manager)
        .await
        .assert_json(json!({ "slug": "grant-28" }));

    Ok(())
}

#[laravel::test]
async fn the_path_of_a_draft_is_changed_with_its_details(app: Application) -> laravel::Result<()> {
    let Fixture { manager, organization } = fixture().await?;
    let repository = create!(Repository::factory() { organization: &organization, name: "Grant" }).await?;
    repository.change_draft_path("research-grant").await?;

    app.get(format!("{}/edit", manage(&repository)))
        .acting_as(&manager)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Repositories/Edit")
        .equals("path", "research-grant");

    // Saving the form without changing the path keeps it.
    app.patch(manage(&repository))
        .acting_as(&manager)
        .form([("name", "Grant"), ("path", "research-grant")])
        .await
        .assert_redirect_to(manage(&repository));

    app.patch(manage(&repository))
        .acting_as(&manager)
        .form([("name", "Grant"), ("path", "travel-grant")])
        .await
        .assert_redirect_to(manage(&repository));

    assert_eq!(
        paths_of(&repository).await?,
        [("travel-grant".to_owned(), RepositoryPathState::Draft)]
    );

    // The path it had is free again, for anyone.
    let other = Repository::factory().create().await?;
    other.change_draft_path("research-grant").await?;

    app.patch(manage(&repository))
        .acting_as(&manager)
        .form([("name", "Grant"), ("path", "research-grant")])
        .await
        .assert_invalid(&["path"]);

    // A draft can't be left without a path.
    for form in [vec![("name", "Grant")], vec![("name", "Grant"), ("path", "")]] {
        app.patch(manage(&repository))
            .acting_as(&manager)
            .form(form)
            .await
            .assert_invalid(&["path"]);
    }

    app.get("/start/travel-grant").acting_as(&manager).await.assert_ok();

    Ok(())
}

#[laravel::test]
async fn publishing_freezes_the_path_as_the_canonical_one(app: Application) -> laravel::Result<()> {
    let Fixture { manager, organization } = fixture().await?;
    let repository =
        create!(Repository::factory().with_reviewers().with_form() { organization: &organization, name: "Grant" })
            .await?;
    repository.change_draft_path("research-grant").await?;

    let version = repository.publication().await?.version;

    app.post(format!("{}/publication?version={version}", manage(&repository)))
        .acting_as(&manager)
        .await
        .assert_redirect();

    assert_eq!(
        paths_of(&repository).await?,
        [("research-grant".to_owned(), RepositoryPathState::Canonical)]
    );

    // From then on the edit form leaves the path alone, and no longer sends one.
    for form in [
        vec![("name", "Grant"), ("path", "travel-grant")],
        vec![("name", "Grant")],
    ] {
        app.patch(manage(&repository))
            .acting_as(&manager)
            .form(form)
            .await
            .assert_redirect_to(manage(&repository));
    }

    assert_eq!(
        paths_of(&repository).await?,
        [("research-grant".to_owned(), RepositoryPathState::Canonical)]
    );
    assert!(repository.change_draft_path("travel-grant").await.is_err());

    Ok(())
}

#[laravel::test]
async fn a_published_repository_takes_alternative_paths(app: Application) -> laravel::Result<()> {
    let Fixture { manager, organization } = fixture().await?;
    let repository = create!(Repository::factory().published() { organization: &organization }).await?;
    let canonical = repository.path().await?.slug;

    app.post(paths(&repository))
        .acting_as(&manager)
        .form([("path", "research-grant")])
        .await
        .assert_redirect_to_route(repositories::paths::index, &repository);

    app.get(paths(&repository))
        .acting_as(&manager)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Repositories/Paths")
        .equals("repository.id", repository.id)
        .equals("path", canonical.as_str())
        .has_count("alternatives", 1)
        .equals("alternatives.0.slug", "research-grant")
        .has_count("released", 0);

    // An alternative leads to the canonical path.
    app.get("/start/research-grant")
        .acting_as(&manager)
        .await
        .assert_redirect_to_route(applications::create, &canonical);
    app.get("/start/research-grant?answers[r574]=Paris&answers[dzvh][]=a%20b&answers[dzvh][]=c&utm_source=news")
        .acting_as(&manager)
        .await
        .assert_redirect_to(format!(
            "/start/{canonical}?answers%5Bdzvh%5D%5B%5D=a+b&answers%5Bdzvh%5D%5B%5D=c&answers%5Br574%5D=Paris"
        ));

    // Applications started from it go to the repository all the same.
    app.post("/start/research-grant")
        .acting_as(&manager)
        .await
        .assert_redirect();
    assert_eq!(repository.applications().count().await?, 1);

    for path in ["research-grant", canonical.as_str(), "Not a slug"] {
        app.post(paths(&repository))
            .acting_as(&manager)
            .form([("path", path)])
            .await
            .assert_invalid(&["path"]);
    }

    Ok(())
}

#[laravel::test]
async fn a_draft_has_no_alternative_paths(app: Application) -> laravel::Result<()> {
    let Fixture { manager, organization } = fixture().await?;
    let repository = create!(Repository::factory() { organization: &organization }).await?;

    app.post(paths(&repository))
        .acting_as(&manager)
        .form([("path", "research-grant")])
        .await
        .assert_conflict();

    assert_eq!(repository.paths().count().await?, 1);

    Ok(())
}

#[laravel::test]
async fn an_alternative_path_can_become_the_canonical_one(app: Application) -> laravel::Result<()> {
    let Fixture { manager, organization } = fixture().await?;
    let repository = create!(Repository::factory().published() { organization: &organization }).await?;
    let first = repository.path().await?;
    let alternative = repository.add_path("research-grant").await?;

    app.post(format!("{}/{}/promotion", paths(&repository), alternative.id))
        .acting_as(&manager)
        .await
        .assert_redirect_to_route(repositories::paths::index, &repository);

    assert_eq!(repository.path().await?.slug, "research-grant");
    assert_eq!(
        RepositoryPath::find_or_fail(first.id).await?.state,
        RepositoryPathState::Active
    );

    app.get("/start/research-grant").acting_as(&manager).await.assert_ok();
    app.get(format!("/start/{}", first.slug))
        .acting_as(&manager)
        .await
        .assert_redirect_to("/start/research-grant");

    // The canonical path is not an alternative to promote.
    app.post(format!("{}/{}/promotion", paths(&repository), alternative.id))
        .acting_as(&manager)
        .await
        .assert_conflict();

    Ok(())
}

#[laravel::test]
async fn a_released_path_stays_with_its_organization(app: Application) -> laravel::Result<()> {
    let Fixture { manager, organization } = fixture().await?;
    let repository = create!(Repository::factory().published() { organization: &organization }).await?;
    let sibling = create!(Repository::factory().published() { organization: &organization }).await?;
    let canonical = repository.path().await?;
    let alternative = repository.add_path("research-grant").await?;

    // A repository always keeps its canonical path.
    app.delete(format!("{}/{}", paths(&repository), canonical.id))
        .acting_as(&manager)
        .await
        .assert_conflict();

    app.delete(format!("{}/{}", paths(&repository), alternative.id))
        .acting_as(&manager)
        .await
        .assert_redirect_to_route(repositories::paths::index, &repository);

    let released = RepositoryPath::find_or_fail(alternative.id).await?;

    assert_eq!(released.state, RepositoryPathState::Released);
    assert_eq!(released.repository_id, None);
    assert_eq!(released.organization_id, organization.id);

    // It leads nowhere, and only its organization can use it again.
    app.get("/start/research-grant")
        .acting_as(&manager)
        .await
        .assert_not_found();

    let elsewhere = Repository::factory().published().create().await?;

    assert!(elsewhere.add_path("research-grant").await.is_err());

    app.get(paths(&sibling))
        .acting_as(&manager)
        .await
        .assert_inertia()
        .has_count("released", 1)
        .equals("released.0", "research-grant");
    app.post(paths(&sibling))
        .precognitive()
        .acting_as(&manager)
        .json(json!({ "path": "research-grant" }))
        .await
        .assert_successful_precognition();

    // Another of its repositories takes the same path back, not a copy of it.
    app.post(paths(&sibling))
        .acting_as(&manager)
        .form([("path", "research-grant")])
        .await
        .assert_redirect();

    let taken = RepositoryPath::find_or_fail(alternative.id).await?;

    assert_eq!(taken.state, RepositoryPathState::Active);
    assert_eq!(taken.repository_id, Some(sibling.id));
    // One canonical path for each of the three repositories, and the one that changed hands.
    app.assert_database_count("repository_paths", 4).await;

    Ok(())
}

#[laravel::test]
async fn a_draft_can_take_a_released_path(app: Application) -> laravel::Result<()> {
    let Fixture { manager, organization } = fixture().await?;
    let published = create!(Repository::factory().published() { organization: &organization }).await?;
    let alternative = published.add_path("research-grant").await?;
    published.release(&alternative).await?;

    app.post(format!("/organizations/{}/repositories", organization.id))
        .acting_as(&manager)
        .form([("name", "Grant"), ("path", "research-grant")])
        .await
        .assert_redirect();

    let repository = Repository::first_where(Repository::name.eq("Grant"))
        .await?
        .expect("the repository is created");

    assert_eq!(
        paths_of(&repository).await?,
        [("research-grant".to_owned(), RepositoryPathState::Draft)]
    );
    assert_eq!(path("research-grant").await?.id, alternative.id);

    Ok(())
}

#[laravel::test]
async fn a_released_path_a_draft_took_back_stays_with_the_organization(app: Application) -> laravel::Result<()> {
    let Fixture { manager, organization } = fixture().await?;
    let published = create!(Repository::factory().published() { organization: &organization }).await?;
    let alternative = published.add_path("research-grant").await?;
    published.release(&alternative).await?;

    let rival = User::factory().create().await?;
    let elsewhere = Organization::factory().with_member(&rival).create().await?;
    let stays_released = async || -> laravel::Result<()> {
        let path = RepositoryPath::find_or_fail(alternative.id).await?;

        assert_eq!(path.state, RepositoryPathState::Released);
        assert_eq!(path.organization_id, organization.id);

        // Links may still lead to it: no other organization gets it.
        app.post(format!("/organizations/{}/repositories", elsewhere.id))
            .acting_as(&rival)
            .form([("name", "Phish"), ("path", "research-grant")])
            .await
            .assert_invalid(&["path"]);

        Ok(())
    };

    // A draft takes the path back, then is given another: the path isn't deleted as the draft's
    // own would be.
    let draft = create!(Repository::factory() { organization: &organization }).await?;
    draft.change_draft_path("research-grant").await?;

    app.put(manage(&draft))
        .acting_as(&manager)
        .form([("name", "Grant"), ("path", "travel-grant")])
        .await
        .assert_redirect();

    stays_released().await?;

    // Nor is it when the draft that holds it is deleted.
    draft.change_draft_path("research-grant").await?;

    app.delete(manage(&draft)).acting_as(&manager).await.assert_redirect();

    app.assert_model_missing(&draft).await;
    stays_released().await?;

    // The path the draft had in between was its own, and is anyone's again.
    app.assert_database_missing("repository_paths", json!({ "slug": "travel-grant" }))
        .await;

    Ok(())
}

#[laravel::test]
async fn a_deleted_repository_leaves_its_published_paths_to_the_organization(app: Application) -> laravel::Result<()> {
    let Fixture { manager, organization } = fixture().await?;

    let draft = create!(Repository::factory() { organization: &organization }).await?;
    draft.change_draft_path("draft-grant").await?;

    let closed = create!(Repository::factory().closed() { organization: &organization }).await?;
    let canonical = closed.path().await?;
    closed.add_path("research-grant").await?;

    for repository in [&draft, &closed] {
        app.delete(manage(repository))
            .acting_as(&manager)
            .await
            .assert_redirect_to_route(organizations::show, &organization);
    }

    app.assert_database_count("repositories", 0).await;

    // A draft's path was never published, so it is free for anyone again.
    assert!(
        RepositoryPath::first_where(RepositoryPath::slug.eq("draft-grant"))
            .await?
            .is_none()
    );

    for slug in [canonical.slug.as_str(), "research-grant"] {
        let path = path(slug).await?;

        assert_eq!(path.state, RepositoryPathState::Released);
        assert_eq!(path.organization_id, organization.id);
    }

    Ok(())
}

#[laravel::test]
async fn only_organization_members_manage_paths(app: Application) -> laravel::Result<()> {
    let Fixture { organization, .. } = fixture().await?;
    let repository = create!(Repository::factory().published() { organization: &organization }).await?;
    let alternative = repository.add_path("research-grant").await?;

    // Reviewing a repository's applications isn't managing it.
    let reviewer = User::factory().create().await?;
    let team = repository.teams().query().first_or_fail().await?;
    team.enrol(&reviewer).await?;

    app.get(paths(&repository))
        .acting_as(&reviewer)
        .await
        .assert_not_found();
    app.post(paths(&repository))
        .acting_as(&reviewer)
        .form([("path", "travel-grant")])
        .await
        .assert_not_found();
    app.post(format!("{}/{}/promotion", paths(&repository), alternative.id))
        .acting_as(&reviewer)
        .await
        .assert_not_found();
    app.delete(format!("{}/{}", paths(&repository), alternative.id))
        .acting_as(&reviewer)
        .await
        .assert_not_found();

    // Nor does a path of another repository answer under this one.
    let other = create!(Repository::factory().published() { organization: &organization }).await?;
    let manager = User::factory().create().await?;
    organization.enrol(&manager).await?;

    app.delete(format!("{}/{}", paths(&other), alternative.id))
        .acting_as(&manager)
        .await
        .assert_not_found();

    assert_eq!(
        RepositoryPath::find_or_fail(alternative.id).await?.state,
        RepositoryPathState::Active
    );

    Ok(())
}
