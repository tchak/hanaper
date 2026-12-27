use app::console::forget_what_was_left;
use app::models::retention::warn_of_expiring_drafts;
use app::models::{
    self, AccessGrant, ApplicationOwnership, Organization, OrganizationMembership, Repository, Team, TeamMembership,
    User,
};
use laravel::mail;
use laravel::model::create;
use laravel::testing::prelude::*;

async fn grant_of(user: &User) -> laravel::Result<AccessGrant> {
    AccessGrant::factory().for_(AccessGrant::user, user).create().await
}

#[laravel::test]
async fn leaving_an_organization_takes_it_from_what_the_tokens_of_the_user_picked(
    app: Application,
) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let colleague = User::factory().create().await?;
    let left = Organization::factory().with_member(&colleague).create().await?;
    let kept = Organization::factory().with_member(&user).create().await?;
    let membership = create!(OrganizationMembership::factory() { organization: &left, user: &user }).await?;
    let left_repository = create!(Repository::factory() { organization: &left }).await?;
    let kept_repository = create!(Repository::factory() { organization: &kept }).await?;

    let grant = grant_of(&user).await?;
    grant.organizations().attach([left.id, kept.id]).await?;
    grant
        .managed_repositories()
        .attach([left_repository.id, kept_repository.id])
        .await?;
    let of_colleague = grant_of(&colleague).await?;
    of_colleague.organizations().attach([left.id]).await?;

    app.delete(format!("/organizations/{}/memberships/{}", left.id, membership.id))
        .acting_as(&user)
        .await
        .assert_redirect();

    let organizations = || grant.organizations().query().pluck(Organization::id);
    assert_eq!(organizations().await?, [kept.id]);
    assert_eq!(
        grant.managed_repositories().query().pluck(Repository::id).await?,
        [kept_repository.id]
    );
    assert_eq!(of_colleague.organizations().query().count().await?, 1);

    // Joining again doesn't give the tokens the organization back.
    create!(OrganizationMembership::factory() { organization: &left, user: &user }).await?;

    assert_eq!(organizations().await?, [kept.id]);

    Ok(())
}

#[laravel::test]
async fn leaving_a_team_takes_it_and_what_it_alone_reviewed_from_what_the_tokens_of_the_user_picked(
    app: Application,
) -> laravel::Result<()> {
    let manager = User::factory().create().await?;
    let user = User::factory().create().await?;
    let organization = Organization::factory().with_member(&manager).create().await?;
    let left = create!(Team::factory() { organization: &organization }).await?;
    let kept = create!(Team::factory().with_member(&user) { organization: &organization }).await?;
    let membership = create!(TeamMembership::factory() { team: &left, user: &user }).await?;
    let reviewed_by_left = create!(Repository::factory() { organization: &organization }).await?;
    let reviewed_by_both = create!(Repository::factory() { organization: &organization }).await?;
    reviewed_by_left.assign(&left).await?;
    reviewed_by_both.assign(&left).await?;
    reviewed_by_both.assign(&kept).await?;

    let grant = grant_of(&user).await?;
    grant.teams().attach([left.id, kept.id]).await?;
    grant
        .reviewed_repositories()
        .attach([reviewed_by_left.id, reviewed_by_both.id])
        .await?;

    app.delete(format!("/teams/{}/memberships/{}", left.id, membership.id))
        .acting_as(&manager)
        .await
        .assert_redirect();

    assert_eq!(grant.teams().query().pluck(Team::id).await?, [kept.id]);
    assert_eq!(
        grant.reviewed_repositories().query().pluck(Repository::id).await?,
        [reviewed_by_both.id]
    );

    Ok(())
}

#[laravel::test]
async fn an_owner_who_leaves_an_application_takes_it_from_what_their_tokens_picked(
    app: Application,
) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let co_owner = User::factory().create().await?;
    let left_repository = Repository::factory().published().create().await?;
    let kept_repository = Repository::factory().published().create().await?;
    let left = models::Application::start(&left_repository, &co_owner).await?;
    let kept = models::Application::start(&kept_repository, &user).await?;
    let ownership = create!(ApplicationOwnership {
        application: &left,
        user: &user
    })
    .await?;

    let grant = grant_of(&user).await?;
    grant.applications().attach([left.id, kept.id]).await?;
    grant
        .applied_repositories()
        .attach([left_repository.id, kept_repository.id])
        .await?;

    app.delete(format!("/applications/{}/ownerships/{}", left.id, ownership.id))
        .acting_as(&user)
        .await
        .assert_redirect();

    assert_eq!(
        grant.applications().query().pluck(models::Application::id).await?,
        [kept.id]
    );
    assert_eq!(
        grant.applied_repositories().query().pluck(Repository::id).await?,
        [kept_repository.id]
    );

    Ok(())
}

#[laravel::test]
async fn a_draft_that_is_deleted_for_being_left_is_taken_from_what_the_tokens_of_its_owner_picked(
    app: Application,
) -> laravel::Result<()> {
    let _mail = mail::fake();
    let user = User::factory().create().await?;
    let left_repository = Repository::factory().published().create().await?;
    let kept_repository = Repository::factory().published().create().await?;
    let left = models::Application::start(&left_repository, &user).await?;

    // Its owner is told a week before two months have gone by.
    app.travel(55.days());
    forget_what_was_left().await?;
    warn_of_expiring_drafts().await?;

    let kept = models::Application::start(&kept_repository, &user).await?;
    let grant = grant_of(&user).await?;
    grant.applications().attach([left.id, kept.id]).await?;
    grant
        .applied_repositories()
        .attach([left_repository.id, kept_repository.id])
        .await?;

    app.travel(8.days());
    forget_what_was_left().await?;

    app.assert_model_missing(&left).await;
    assert_eq!(
        grant.applications().query().pluck(models::Application::id).await?,
        [kept.id]
    );
    // Which the database does not see to, as it does for the application.
    assert_eq!(
        grant.applied_repositories().query().pluck(Repository::id).await?,
        [kept_repository.id]
    );

    Ok(())
}

#[laravel::test]
async fn a_team_no_longer_assigned_takes_the_repository_from_what_the_tokens_of_its_members_review(
    app: Application,
) -> laravel::Result<()> {
    let manager = User::factory().create().await?;
    let through_it_alone = User::factory().create().await?;
    let through_another_too = User::factory().create().await?;
    let organization = Organization::factory().with_member(&manager).create().await?;
    let repository = create!(Repository::factory() { organization: &organization }).await?;
    let default = create!(Team::factory().with_member(&through_another_too) { organization: &organization }).await?;
    let unassigned = create!(
        Team::factory().with_member(&through_it_alone).with_member(&through_another_too) {
            organization: &organization
        }
    )
    .await?;
    repository.assign(&default).await?;
    repository.assign(&unassigned).await?;

    let lost = grant_of(&through_it_alone).await?;
    lost.reviewed_repositories().attach([repository.id]).await?;
    let kept = grant_of(&through_another_too).await?;
    kept.reviewed_repositories().attach([repository.id]).await?;
    // Picked to be managed, which no team has a say in.
    let managed = grant_of(&manager).await?;
    managed.managed_repositories().attach([repository.id]).await?;

    app.delete(format!("/repositories/{}/teams/{}", repository.id, unassigned.id))
        .acting_as(&manager)
        .await
        .assert_redirect();

    assert_eq!(lost.reviewed_repositories().query().count().await?, 0);
    assert_eq!(kept.reviewed_repositories().query().count().await?, 1);
    assert_eq!(managed.managed_repositories().query().count().await?, 1);

    Ok(())
}
