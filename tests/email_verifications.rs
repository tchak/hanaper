use app::http::handlers::{applications, email_verifications, organizations};
use app::mail::{AddedToOrganization, AddedToTeam};
use app::models::{Organization, OrganizationInvitation, Team, TeamInvitation, User};
use laravel::auth::{MustVerifyEmail, VerificationEmail};
use laravel::mail;
use laravel::model::create;
use laravel::testing::prelude::*;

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
        .flash("notice", "verification_link_sent");

    mail.assert_queued_where::<VerificationEmail>(|queued| queued.has_to(&user.email));

    Ok(())
}

#[laravel::test]
async fn opening_the_link_verifies_the_email(app: Application) -> laravel::Result<()> {
    let user = User::factory().unverified().create().await?;
    let link = verification_link(&app, &user).await;

    app.get(&link)
        .acting_as(&user)
        .await
        .assert_redirect_to(route!(applications::index)?);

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
        .assert_redirect_to(route!(email_verifications::create)?);

    assert!(!user.fresh().await?.expect("the user exists").has_verified_email());

    Ok(())
}

#[laravel::test]
async fn verifying_an_email_accepts_its_invitations(app: Application) -> laravel::Result<()> {
    let user = create!(User::factory().unverified() { email: "taylor@example.com" }).await?;
    let acme = create!(Organization::factory() { name: "Acme" }).await?;
    let stale = Organization::factory().create().await?;
    let other = Organization::factory().create().await?;

    create!(OrganizationInvitation::factory() { organization: &acme, email: "taylor@example.com" }).await?;
    create!(OrganizationInvitation::factory().expired() { organization: &stale, email: "taylor@example.com" }).await?;
    create!(OrganizationInvitation::factory() { organization: &other, email: "abigail@example.com" }).await?;

    let link = verification_link(&app, &user).await;
    let mail = mail::fake();

    // Now a member of an organization, the user starts on their organizations.
    app.get(&link)
        .acting_as(&user)
        .await
        .assert_redirect_to(route!(organizations::index)?);

    app.assert_database_count("organization_memberships", 1).await;
    app.assert_database_has(
        "organization_memberships",
        json!({ "organization_id": acme.id, "user_id": user.id }),
    )
    .await;

    app.assert_database_missing("organization_invitations", json!({ "organization_id": acme.id }))
        .await;
    app.assert_database_has("organization_invitations", json!({ "organization_id": stale.id }))
        .await;
    app.assert_database_has("organization_invitations", json!({ "organization_id": other.id }))
        .await;

    mail.assert_queued_times::<AddedToOrganization>(1);
    mail.assert_queued_where::<AddedToOrganization>(|queued| {
        queued.has_to("taylor@example.com") && queued.mailable().organization == "Acme"
    });

    Ok(())
}

#[laravel::test]
async fn verifying_an_email_accepts_its_team_invitations(app: Application) -> laravel::Result<()> {
    let user = create!(User::factory().unverified() { email: "taylor@example.com" }).await?;
    let rockets = create!(Team::factory() { name: "Rockets" }).await?;
    let stale = Team::factory().create().await?;

    create!(TeamInvitation::factory() { team: &rockets, email: "taylor@example.com" }).await?;
    create!(TeamInvitation::factory().expired() { team: &stale, email: "taylor@example.com" }).await?;

    let link = verification_link(&app, &user).await;
    let mail = mail::fake();

    // The team has no repository yet, so the user starts on their applications.
    app.get(&link)
        .acting_as(&user)
        .await
        .assert_redirect_to(route!(applications::index)?);

    app.assert_database_count("team_memberships", 1).await;
    app.assert_database_has("team_memberships", json!({ "team_id": rockets.id, "user_id": user.id }))
        .await;
    app.assert_database_count("organization_memberships", 0).await;

    app.assert_database_missing("team_invitations", json!({ "team_id": rockets.id }))
        .await;
    app.assert_database_has("team_invitations", json!({ "team_id": stale.id }))
        .await;

    mail.assert_queued_times::<AddedToTeam>(1);
    mail.assert_queued_where::<AddedToTeam>(|queued| {
        queued.has_to("taylor@example.com") && queued.mailable().team == "Rockets"
    });

    let user = user.fresh().await?.expect("the user exists");

    app.get("/teams")
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .has_count("teams", 1)
        .equals("teams.0.name", "Rockets");

    Ok(())
}
