use app::console::{
    forget_abandoned_imports, forget_expired_access_tokens, forget_idle_guests, forget_stale_invitations,
};
use app::models::schema::Cells;
use app::models::{
    self, AccessGrant, AccessToken, ApplicationInvitation, ImportedOption, OptionSet, OrganizationInvitation,
    Repository, TeamInvitation, User, UserSession, invitation,
};
use laravel::model::create;
use laravel::str::Uuid;
use laravel::testing::prelude::*;

async fn session(id: &str, user_id: Option<Uuid>, minutes_ago: i64) -> laravel::Result<UserSession> {
    create!(UserSession {
        id,
        user_id,
        ip_address: "203.0.113.7",
        user_agent: "Firefox",
        payload: "",
        last_activity: laravel::now().minus(minutes_ago.minutes()).timestamp(),
    })
    .await
}

#[laravel::test]
async fn idle_guests_are_forgotten_before_users(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let idle = session("idle-guest", None, 121).await?;
    let browsing = session("browsing-guest", None, 119).await?;
    let signed_in = session("signed-in", Some(user.id), 60 * 24 * 7).await?;

    forget_idle_guests().await?;

    app.assert_model_missing(&idle).await;
    app.assert_model_exists(&browsing).await;
    app.assert_model_exists(&signed_in).await;

    Ok(())
}

#[laravel::test]
async fn imports_no_choice_took_are_forgotten_after_a_day(app: Application) -> laravel::Result<()> {
    let repository = Repository::factory().create().await?;
    let towns = [ImportedOption {
        label: "Paris".to_owned(),
        value: None,
        cells: Cells::default(),
    }];
    let abandoned = OptionSet::import(&repository, &towns, Vec::new()).await?;

    app.travel(23.hours());

    let waiting = OptionSet::import(&repository, &towns, Vec::new()).await?;

    app.travel(2.hours());
    forget_abandoned_imports().await?;

    app.assert_model_missing(&abandoned).await;
    app.assert_model_exists(&waiting).await;

    Ok(())
}

#[laravel::test]
async fn invitations_are_forgotten_a_month_after_they_expire(app: Application) -> laravel::Result<()> {
    let stale = OrganizationInvitation::factory().declined().create().await?;
    let stale_team = TeamInvitation::factory().create().await?;
    let application = models::Application::start(
        &Repository::factory().published().create().await?,
        &User::factory().create().await?,
    )
    .await?;
    let stale_application = create!(ApplicationInvitation {
        application: &application,
        email: "taylor@example.com",
        expires_at: invitation::expiry(),
    })
    .await?;

    app.travel((7 + 30).days());

    let expired = OrganizationInvitation::factory().expired().create().await?;
    let waiting = TeamInvitation::factory().create().await?;

    app.travel(1.day());
    forget_stale_invitations().await?;

    app.assert_model_missing(&stale).await;
    app.assert_model_missing(&stale_team).await;
    app.assert_model_missing(&stale_application).await;
    app.assert_model_exists(&expired).await;
    app.assert_model_exists(&waiting).await;

    Ok(())
}

#[laravel::test]
async fn expired_access_tokens_are_forgotten_with_the_grants_they_leave_empty(app: Application) -> laravel::Result<()> {
    let tomorrow = || laravel::now().plus(1.day()).timestamp();
    let expired = AccessGrant::factory().create().await?;
    AccessToken::issue(&expired, tomorrow()).await?;
    let renewed = AccessGrant::factory().create().await?;
    AccessToken::issue(&renewed, tomorrow()).await?;

    app.travel(2.days());

    AccessToken::issue(&renewed, tomorrow()).await?;
    forget_expired_access_tokens().await?;

    app.assert_model_missing(&expired).await;
    app.assert_model_exists(&renewed).await;
    assert_eq!(renewed.tokens().count().await?, 1);

    Ok(())
}
