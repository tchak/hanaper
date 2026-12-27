//! The applications made to a draft repository, which are only there to try it out.

use app::models::{
    AccessGrant, Application as Submission, ApplicationChangeset, ApplicationOwnership, ApplicationState,
    ApplicationTransition, ChangesetKind, Decision, FieldKey, Organization, Repository, Team, User, UserAgent,
};
use laravel::model::create;
use laravel::testing::prelude::*;
use serde_json::json;

use crate::support;

struct Fixture {
    /// Of the repository's organization, and an owner of its applications.
    manager: User,
    reviewer: User,
    team: Team,
    repository: Repository,
}

async fn draft_repository() -> laravel::Result<Fixture> {
    let manager = User::factory().create().await?;
    let reviewer = User::factory().create().await?;
    let organization = Organization::factory().with_member(&manager).create().await?;
    let team = create!(Team::factory().with_member(&reviewer) { organization: &organization }).await?;
    let repository = create!(Repository::factory().with_form() { organization: &organization }).await?;
    repository.assign(&team).await?;

    Ok(Fixture {
        manager,
        reviewer,
        team,
        repository: repository.fresh().await?.expect("the repository"),
    })
}

fn browser() -> UserAgent {
    UserAgent::new("Firefox")
}

impl Fixture {
    async fn submitted(&self) -> laravel::Result<Submission> {
        let mut application = Submission::start(&self.repository, &self.manager).await?;
        support::answer_name(&application, &self.manager).await?;
        application.submit(&self.manager, &browser()).await?;

        Ok(application)
    }

    /// An answer that takes the place of the one before it.
    async fn correct(&self, application: &Submission) -> laravel::Result<()> {
        let name = FieldKey {
            node: support::labelled(&application.schema().await?, "Name"),
            row: None,
        };

        ApplicationChangeset::open(application, ChangesetKind::OwnerCorrection, &self.manager)
            .await?
            .write_answer(&self.manager, &name, Some(json!("Grace")), 1)
            .await?;
        ApplicationChangeset::merge(application, ChangesetKind::OwnerCorrection, &self.manager, &browser()).await?;

        Ok(())
    }

    /// The pages about the application and its repository's, with who they are for.
    async fn pages(&self, application: &Submission) -> laravel::Result<Vec<(&User, String)>> {
        let applicants = format!("/applications/{}", application.id);
        let repository = format!("/repositories/{}/applications", self.repository.id);
        let reviewers = format!("{repository}/{}", application.id);
        let corrected = application
            .changesets()
            .filter(ApplicationChangeset::sequence.eq(2))
            .first_or_fail()
            .await?
            .id;

        for (kind, editor) in [
            (ChangesetKind::OwnerCorrection, &self.manager),
            (ChangesetKind::ReviewerCorrection, &self.reviewer),
            (ChangesetKind::Review, &self.reviewer),
        ] {
            ApplicationChangeset::open(application, kind, editor).await?;
        }

        Ok(vec![
            (&self.manager, format!("/start/{}", self.repository.path().await?.slug)),
            (&self.manager, applicants.clone()),
            (&self.manager, format!("{applicants}/submission")),
            (&self.manager, format!("{applicants}/correction")),
            (&self.manager, format!("{applicants}/changesets/{corrected}")),
            (&self.manager, format!("{applicants}/owners")),
            (&self.reviewer, repository),
            (&self.reviewer, reviewers.clone()),
            (&self.reviewer, format!("{reviewers}/as-submitted")),
            (&self.reviewer, format!("{reviewers}/correction")),
            (&self.reviewer, format!("{reviewers}/assessment")),
            (&self.reviewer, format!("{reviewers}/changesets/{corrected}")),
        ])
    }
}

#[laravel::test]
async fn the_pages_of_an_application_tell_whether_it_is_a_test(app: Application) -> laravel::Result<()> {
    let mut fixture = draft_repository().await?;

    for is_test in [true, false] {
        if !is_test {
            fixture.repository.publish(&fixture.manager, &browser()).await?;
        }

        let application = fixture.submitted().await?;
        fixture.correct(&application).await?;

        for (reader, url) in fixture.pages(&application).await? {
            app.get(&url)
                .acting_as(reader)
                .await
                .assert_ok()
                .assert_inertia()
                .equals("is_test", is_test);
        }

        app.get("/applications")
            .acting_as(&fixture.manager)
            .await
            .assert_ok()
            .assert_inertia()
            .has_count("applications.data", 1)
            .equals("applications.data.0.is_test", is_test);
    }

    Ok(())
}

#[laravel::test]
async fn publishing_a_draft_deletes_its_test_applications(app: Application) -> laravel::Result<()> {
    let mut fixture = draft_repository().await?;
    let other = draft_repository().await?;
    let kept = other.submitted().await?;

    let started = Submission::start(&fixture.repository, &fixture.manager).await?;
    let corrected = fixture.submitted().await?;
    fixture.correct(&corrected).await?;
    let mut approved = fixture.submitted().await?;
    approved.start_review(&fixture.reviewer, &browser()).await?;
    approved
        .decide(Decision::Approved, None, &fixture.reviewer, &browser())
        .await?;

    let confirmation = format!("/repositories/{}/publication", fixture.repository.id);
    app.get(format!("{confirmation}/create"))
        .acting_as(&fixture.manager)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("tests_count", 3);

    let version = fixture.repository.publication().await?.version;
    app.post(format!("{confirmation}?version={version}"))
        .acting_as(&fixture.manager)
        .await
        .assert_redirect();

    for test in [&started, &corrected, &approved] {
        app.assert_model_missing(test).await;
    }
    // Those of another draft stay, with what goes with them.
    app.assert_model_exists(&kept).await;
    assert_eq!(ApplicationOwnership::query().count().await?, 1);
    assert_eq!(ApplicationTransition::query().count().await?, 1);
    assert_eq!(ApplicationChangeset::query().count().await?, 1);

    // What was made since is no test: the next publication leaves it, and has none to tell of.
    fixture.repository = fixture.repository.fresh().await?.expect("the repository");
    let application = fixture.submitted().await?;
    fixture
        .repository
        .edit_schema(|schema| {
            let name = support::labelled(schema, "Name");
            let mut renamed = schema.node(&name).expect("the field").attributes.clone();
            renamed.label = "Full name".to_owned();

            schema.update_node(&name, renamed, None).map(|_| ())
        })
        .await?;

    app.get(format!("{confirmation}/create"))
        .acting_as(&fixture.manager)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("tests_count", 0);
    fixture.repository.publish(&fixture.manager, &browser()).await?;

    let application = application.fresh().await?.expect("the application");
    assert_eq!(application.state, ApplicationState::Submitted);
    assert_eq!(application.team_id, Some(fixture.team.id));

    Ok(())
}

#[laravel::test]
async fn a_publication_that_is_refused_keeps_the_test_applications(app: Application) -> laravel::Result<()> {
    let manager = User::factory().create().await?;
    let organization = Organization::factory().with_member(&manager).create().await?;
    // Without a team, it has nobody to review its applications.
    let mut repository = create!(Repository::factory().with_form() { organization: &organization }).await?;
    let test = Submission::start(&repository, &manager).await?;

    assert!(repository.publish(&manager, &browser()).await.is_err());

    app.assert_model_exists(&test).await;

    Ok(())
}

#[laravel::test]
async fn a_draft_is_deleted_along_with_its_test_applications(app: Application) -> laravel::Result<()> {
    let fixture = draft_repository().await?;
    let started = Submission::start(&fixture.repository, &fixture.manager).await?;
    let corrected = fixture.submitted().await?;
    fixture.correct(&corrected).await?;
    let path = format!("/repositories/{}", fixture.repository.id);

    app.get(format!("{path}/edit"))
        .acting_as(&fixture.manager)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("has_applications", false)
        .equals("tests_count", 2)
        .equals("can.delete", true);

    // Its reviewers don't manage it.
    app.delete(&path).acting_as(&fixture.reviewer).await.assert_not_found();
    app.assert_model_exists(&started).await;

    app.delete(&path).acting_as(&fixture.manager).await.assert_redirect();

    app.assert_model_missing(&fixture.repository).await;
    app.assert_model_missing(&started).await;
    app.assert_model_missing(&corrected).await;

    Ok(())
}

#[laravel::test]
async fn a_test_application_is_taken_from_what_the_tokens_of_its_owner_picked(
    _app: Application,
) -> laravel::Result<()> {
    let mut fixture = draft_repository().await?;
    let test = Submission::start(&fixture.repository, &fixture.manager).await?;
    let grant = AccessGrant::factory()
        .for_(AccessGrant::user, &fixture.manager)
        .create()
        .await?;
    grant.applications().attach([test.id]).await?;
    grant.applied_repositories().attach([fixture.repository.id]).await?;

    fixture.repository.publish(&fixture.manager, &browser()).await?;

    assert_eq!(grant.applications().query().count().await?, 0);
    assert_eq!(grant.applied_repositories().query().count().await?, 0);

    Ok(())
}
