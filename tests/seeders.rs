use app::models::{self, Answers, ApplicationState, Repository, RepositoryRevision};
use app::seeders;
use laravel::testing::prelude::*;

/// An application in production. It has no database to reach: the one it would seed is that of `.env`.
fn in_production() -> Application {
    app::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_envs([
            ("APP_ENV", "production"),
            ("DATABASE_URL", "postgres://127.0.0.1:1/nowhere"),
            ("SHORT_ID_KEY", "testing"),
        ])
        .create()
}

#[laravel::test(app = in_production)]
async fn the_accounts_are_not_seeded_in_production(_app: Application) {
    // Each is signed in to with `password`.
    let refusal = seeders::users().await.expect_err("the seeds are refused");

    assert!(refusal.to_string().contains("not run in production"), "{refusal}");
}

#[laravel::test]
async fn the_fund_has_two_applications_in_each_state(app: Application) -> laravel::Result<()> {
    app.seed(seeders::database).await;

    for state in [
        ApplicationState::Draft,
        ApplicationState::Submitted,
        ApplicationState::UnderReview,
        ApplicationState::Approved,
        ApplicationState::Rejected,
        ApplicationState::Dismissed,
    ] {
        let count = models::Application::query()
            .filter(models::Application::state.eq(state))
            .count()
            .await?;

        assert_eq!(count, 2, "{state:?}");
    }

    Ok(())
}

#[laravel::test]
async fn the_fund_was_published_three_times_and_has_changes_under_way(app: Application) -> laravel::Result<()> {
    app.seed(seeders::database).await;

    let repository = Repository::query().sole().await?;
    let published = repository
        .revisions()
        .filter(RepositoryRevision::published_at.is_not_null())
        .count()
        .await?;

    assert_eq!(published, 3);
    assert!(repository.has_changes().await?);
    assert!(repository.publication().await?.issues.is_empty());

    Ok(())
}

#[laravel::test]
async fn a_town_fills_in_its_ward_which_fills_in_the_area_committee(app: Application) -> laravel::Result<()> {
    app.seed(seeders::database).await;

    let submitted = models::Application::query()
        .filter(models::Application::state.ne(ApplicationState::Draft))
        .get()
        .await?;
    let mut committees = 0;

    for application in submitted {
        let schema = application.schema().await?;
        let main = Answers::main(&application).await?.on(&schema);
        let placed = schema.placed();
        let labelled = |label: &str| placed.iter().find(|place| place.node.attributes.label == label);
        let written = |label: &str| main.value(&labelled(label)?.node.id, None)?.written(None);

        // No one answers the ward: the town does, by its label.
        assert!(written("Town or village").is_some());
        assert!(written("Ward").is_some());

        // The first form had no committee for the ward to fill in.
        if labelled("Area committee").is_some() {
            let committee = written("Area committee").expect("the ward fills in the committee");

            assert!(committee.ends_with(" area committee"), "{committee}");
            committees += 1;
        }
    }

    assert_eq!(committees, 7);

    Ok(())
}
