use app::http::Notice;
use app::http::handlers::profile::two_factor;
use app::http::handlers::{applications, email_verifications, organizations, teams};
use app::models::{Organization, OrganizationInvitation, Team, TeamInvitation, User};
use laravel::auth::{MustVerifyEmail, VerificationEmail};
use laravel::mail;
use laravel::model::create;
use laravel::testing::prelude::*;

/// Where a user who has just confirmed their address is offered two-factor authentication, on
/// their way to the page they start on.
fn offer_before(start: String) -> String {
    let path = start.strip_prefix(&laravel::config().app.url).unwrap().to_owned();

    route!(two_factor::show, next = path, optional = "true").unwrap()
}

async fn verification_link(app: &Application, user: &User) -> String {
    let mail = mail::fake();

    app.post("/verify-email").acting_as(user).await.assert_redirect();

    mail.queued::<VerificationEmail>()[0].mailable().url.clone()
}

#[laravel::test]
async fn unverified_users_are_held_at_the_notice(app: Application) -> laravel::Result<()> {
    let user = User::factory().unverified().create().await?;
    let notice = route!(email_verifications::create)?;

    app.get("/organizations")
        .acting_as(&user)
        .await
        .assert_redirect_to(&notice);
    app.post("/organizations")
        .acting_as(&user)
        .form([("name", "Acme")])
        .await
        .assert_redirect_to(&notice);

    app.get("/verify-email")
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .component("EmailVerifications/Create");

    app.assert_database_count("organizations", 0).await;

    Ok(())
}

#[laravel::test]
async fn verified_users_skip_the_notice(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    let user = User::factory().create().await?;
    let home = route!(organizations::index)?;

    app.get("/verify-email")
        .acting_as(&user)
        .await
        .assert_redirect_to(&home);
    app.post("/verify-email")
        .acting_as(&user)
        .await
        .assert_redirect_to(&home);

    mail.assert_nothing_sent();

    Ok(())
}

#[laravel::test]
async fn users_can_ask_for_a_new_link(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    let user = User::factory().unverified().create().await?;

    app.post("/verify-email")
        .acting_as(&user)
        .from("/verify-email")
        .follow_redirects()
        .await
        .assert_ok()
        .assert_inertia()
        .component("EmailVerifications/Create")
        .flash("notice", Notice::VerificationLinkSent);

    mail.assert_queued_to::<VerificationEmail>(&user.email);

    Ok(())
}

#[laravel::test]
async fn opening_the_link_verifies_the_email(app: Application) -> laravel::Result<()> {
    let user = User::factory().unverified().create().await?;
    let link = verification_link(&app, &user).await;

    // They are offered two-factor authentication on their way to where they start.
    app.get(&link)
        .acting_as(&user)
        .await
        .assert_redirect_to(offer_before(route!(applications::index)?));

    assert!(user.fresh().await?.expect("the user exists").has_verified_email());

    Ok(())
}

#[laravel::test]
async fn an_expired_link_sends_the_user_back_to_the_notice(app: Application) -> laravel::Result<()> {
    let user = User::factory().unverified().create().await?;
    let link = verification_link(&app, &user).await;

    app.travel(61.minutes());

    app.get(&link)
        .acting_as(&user)
        .await
        .assert_redirect_to_route(email_verifications::create, ());

    assert!(!user.fresh().await?.expect("the user exists").has_verified_email());

    Ok(())
}

#[laravel::test]
async fn verifying_an_email_leaves_its_invitations_to_be_answered(app: Application) -> laravel::Result<()> {
    let user = create!(User::factory().unverified() { email: "taylor@example.com" }).await?;
    let acme = Organization::factory().create().await?;

    create!(OrganizationInvitation::factory() { organization: &acme, email: "taylor@example.com" }).await?;

    let link = verification_link(&app, &user).await;

    // The user starts on the invitations waiting for them.
    app.get(&link)
        .acting_as(&user)
        .await
        .assert_redirect_to(offer_before(route!(organizations::index)?));

    app.assert_database_count("organization_memberships", 0).await;
    app.assert_database_count("organization_invitations", 1).await;

    Ok(())
}

#[laravel::test]
async fn a_user_invited_to_a_team_only_starts_on_their_team_invitations(app: Application) -> laravel::Result<()> {
    let user = create!(User::factory().unverified() { email: "taylor@example.com" }).await?;
    let rockets = Team::factory().create().await?;

    create!(TeamInvitation::factory() { team: &rockets, email: "taylor@example.com" }).await?;

    let link = verification_link(&app, &user).await;

    app.get(&link)
        .acting_as(&user)
        .await
        .assert_redirect_to(offer_before(route!(teams::index)?));

    app.assert_database_count("team_memberships", 0).await;
    app.assert_database_count("team_invitations", 1).await;

    Ok(())
}

#[laravel::test]
async fn a_user_asks_for_only_so_many_links(app: Application) -> laravel::Result<()> {
    let _mail = mail::fake();
    let user = User::factory().unverified().create().await?;

    for _ in 0..6 {
        app.post("/verify-email").acting_as(&user).await.assert_redirect();
    }

    app.post("/verify-email")
        .acting_as(&user)
        .await
        .assert_too_many_requests();

    Ok(())
}
