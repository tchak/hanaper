use app::models::{self, ApplicationState, Repository, RepositoryRevision};
use app::seeders;
use laravel::testing::prelude::*;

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
