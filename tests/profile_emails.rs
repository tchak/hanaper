use app::http::Notice;
use app::http::handlers::profile;
use app::mail::{ConfirmEmailAddress, InvitedToOrganization, PrimaryEmailChanged};
use app::models::{
    Application as Submission, ApplicationInvitation, Organization, OrganizationInvitation, Repository, Team,
    TeamInvitation, User, UserEmail,
};
use app::seeders;
use laravel::auth::{MustVerifyEmail, VerificationEmail};
use laravel::db;
use laravel::mail;
use laravel::model::{create, update};
use laravel::testing::prelude::*;

use crate::support::confirmed;

/// Another address of the user's, confirmed or not.
async fn address(user: &User, email: &str, confirmed: bool) -> laravel::Result<UserEmail> {
    create!(UserEmail {
        user,
        email,
        verified_at: confirmed.then(|| laravel::now().timestamp()),
    })
    .await
}

fn path(email: &UserEmail) -> String {
    format!("/profile/emails/{}", email.id)
}

/// The link sent to an address for its user to confirm it.
async fn confirmation_link(app: &Application, user: &User, email: &UserEmail) -> String {
    let mail = mail::fake();

    app.post(format!("{}/verification", path(email)))
        .acting_as(user)
        .await
        .assert_redirect_to_route(profile::show, ());

    mail.queued::<ConfirmEmailAddress>()[0].mailable().url.clone()
}

async fn is_confirmed(email: &UserEmail) -> laravel::Result<bool> {
    Ok(email.fresh().await?.expect("the address exists").is_confirmed())
}

#[laravel::test]
async fn guests_are_sent_to_sign_in(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let email = address(&user, "taylor@work.example", false).await?;

    app.post("/profile/emails").await.assert_redirect_to("/signin");
    app.delete(path(&email)).await.assert_redirect_to("/signin");
    app.post(format!("{}/verification", path(&email)))
        .await
        .assert_redirect_to("/signin");
    app.get(format!("{}/verification", path(&email)))
        .await
        .assert_redirect_to("/signin");
    app.post(format!("{}/promotion", path(&email)))
        .await
        .assert_redirect_to("/signin");

    Ok(())
}

#[laravel::test]
async fn users_start_with_the_address_they_signed_up_with(app: Application) -> laravel::Result<()> {
    app.post("/signup")
        .form([("email", "taylor@example.com"), ("password", "correct horse")])
        .await
        .assert_redirect();

    let user = User::first_where(User::email.eq("taylor@example.com"))
        .await?
        .expect("the user is created");

    app.get("/profile")
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .has_count("emails", 1)
        .equals("emails.0.email", "taylor@example.com")
        .equals("emails.0.primary", true)
        .equals("emails.0.confirmed", false);

    Ok(())
}

#[laravel::test]
async fn the_profile_lists_the_primary_address_first(app: Application) -> laravel::Result<()> {
    let user = create!(User::factory() { email: "taylor@example.com" }).await?;
    let stranger = User::factory().create().await?;

    app.travel(-2.hours());
    let work = address(&user, "taylor@work.example", true).await?;
    app.travel(1.hour());
    address(&user, "taylor@club.example", false).await?;
    address(&stranger, "abigail@work.example", true).await?;

    app.get("/profile")
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Profile/Show")
        .has_count("emails", 3)
        .equals("emails.0.email", "taylor@example.com")
        .equals("emails.0.primary", true)
        .equals("emails.0.confirmed", true)
        .equals("emails.1.id", work.id)
        .equals("emails.1.email", "taylor@work.example")
        .equals("emails.1.primary", false)
        .equals("emails.1.confirmed", true)
        .equals("emails.2.email", "taylor@club.example")
        .equals("emails.2.confirmed", false);

    Ok(())
}

#[laravel::test]
async fn users_add_an_address(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    let user = create!(User::factory() { email: "taylor@example.com" }).await?;
    let stranger = User::factory().create().await?;

    address(&stranger, "abigail@work.example", true).await?;
    address(&user, "taylor@club.example", false).await?;

    for taken in [
        "not-an-address",
        "",
        "taylor@example.com",
        "taylor@club.example",
        "Abigail@Work.Example",
    ] {
        app.post("/profile/emails")
            .acting_as(&user)
            .form([("email", taken)])
            .await
            .assert_invalid(&["email"]);
    }

    mail.assert_nothing_sent();

    app.post("/profile/emails")
        .acting_as(&user)
        .form([("email", "Taylor@Work.Example")])
        .follow_redirects()
        .await
        .assert_ok()
        .assert_inertia()
        .component("Profile/Show")
        .has_count("emails", 3)
        .equals("emails.2.email", "taylor@work.example")
        .equals("emails.2.primary", false)
        .equals("emails.2.confirmed", false)
        .flash("notice", Notice::EmailAdded);

    // The link goes to the address that was added, not to the one the user is known by.
    mail.assert_queued_where::<ConfirmEmailAddress>(|queued| {
        queued.has_to("taylor@work.example")
            && queued.subject() == "Confirm your email address"
            && queued.mailable().email == "taylor@work.example"
            && queued.html().is_some_and(|html| html.contains("60 minutes"))
    });

    Ok(())
}

#[laravel::test]
async fn an_account_holds_a_limited_number_of_addresses(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    for n in 1..UserEmail::MAX_PER_USER {
        address(&user, &format!("taylor-{n}@example.com"), false).await?;
    }

    app.post("/profile/emails")
        .acting_as(&user)
        .form([("email", "one-too-many@example.com")])
        .await
        .assert_invalid(&["email"]);

    app.assert_database_missing("user_emails", json!({ "email": "one-too-many@example.com" }))
        .await;

    Ok(())
}

#[laravel::test]
async fn an_address_is_checked_as_it_is_typed(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    let user = User::factory().create().await?;
    create!(User::factory() { email: "jess@example.com" }).await?;

    let check = |email: &str| {
        app.post("/profile/emails")
            .precognitive()
            .header("Precognition-Validate-Only", "email")
            .acting_as(&user)
            .json(json!({ "email": email }))
    };

    check("Jess@Example.com")
        .await
        .assert_status(422)
        .assert_invalid(&["email"]);

    // Few enough a minute for it not to be a way to look addresses up.
    for _ in 1..20 {
        check("taylor@work.example").await.assert_successful_precognition();
    }

    check("taylor@work.example").await.assert_too_many_requests();

    app.assert_database_missing("user_emails", json!({ "email": "taylor@work.example" }))
        .await;
    mail.assert_nothing_sent();

    // Which doesn't keep the user from adding one.
    app.post("/profile/emails")
        .acting_as(&user)
        .form([("email", "taylor@work.example")])
        .await
        .assert_redirect_to_route(profile::show, ());
    mail.assert_queued_to::<ConfirmEmailAddress>("taylor@work.example");

    Ok(())
}

#[laravel::test]
async fn users_confirm_an_address_with_the_link_sent_to_it(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let email = address(&user, "taylor@work.example", false).await?;
    let link = confirmation_link(&app, &user, &email).await;

    app.get(&link)
        .acting_as(&user)
        .follow_redirects()
        .await
        .assert_ok()
        .assert_inertia()
        .component("Profile/Show")
        .equals("emails.1.confirmed", true)
        .flash("notice", Notice::EmailVerified);

    // Opening the link again changes nothing.
    app.get(&link)
        .acting_as(&user)
        .await
        .assert_redirect_to_route(profile::show, ());

    assert!(is_confirmed(&email).await?);

    Ok(())
}

#[laravel::test]
async fn confirming_the_primary_address_confirms_the_account(app: Application) -> laravel::Result<()> {
    let user = create!(User::factory().unverified() { email: "taylor@example.com" }).await?;
    let primary = UserEmail::first_where(UserEmail::email.eq("taylor@example.com"))
        .await?
        .expect("the user has a primary address");
    let link = confirmation_link(&app, &user, &primary).await;

    app.get(&link)
        .acting_as(&user)
        .await
        .assert_redirect_to_route(profile::show, ());

    assert!(is_confirmed(&primary).await?);
    assert!(user.fresh().await?.expect("the user exists").has_verified_email());

    Ok(())
}

#[laravel::test]
async fn a_link_that_is_not_good_any_more_confirms_nothing(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let stranger = User::factory().create().await?;
    let email = address(&user, "taylor@work.example", false).await?;
    let link = confirmation_link(&app, &user, &email).await;

    // Without its signature, with one that was changed, and for somebody else.
    let unsigned = format!("{}/verification", path(&email));
    let tampered = format!("{link}0");

    for (link, visitor) in [(&unsigned, &user), (&tampered, &user), (&link, &stranger)] {
        app.get(link)
            .acting_as(visitor)
            .follow_redirects()
            .await
            .assert_ok()
            .assert_inertia()
            .component("Profile/Show")
            .flash("notice", Notice::VerificationLinkInvalid);
    }

    app.travel(61.minutes());

    app.get(&link)
        .acting_as(&user)
        .follow_redirects()
        .await
        .assert_ok()
        .assert_inertia()
        .flash("notice", Notice::VerificationLinkInvalid);

    assert!(!is_confirmed(&email).await?);

    Ok(())
}

#[laravel::test]
async fn users_ask_for_the_link_again(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    let user = User::factory().create().await?;
    let stranger = User::factory().create().await?;
    let pending = address(&user, "taylor@work.example", false).await?;
    let confirmed = address(&user, "taylor@club.example", true).await?;

    app.post(format!("{}/verification", path(&pending)))
        .acting_as(&user)
        .follow_redirects()
        .await
        .assert_ok()
        .assert_inertia()
        .component("Profile/Show")
        .flash("notice", Notice::VerificationLinkSent);

    mail.assert_queued_to::<ConfirmEmailAddress>("taylor@work.example");
    assert_eq!(mail.queued::<ConfirmEmailAddress>().len(), 1);

    // Not for an address that is confirmed already, nor for somebody else's.
    app.post(format!("{}/verification", path(&confirmed)))
        .acting_as(&user)
        .await
        .assert_redirect_to_route(profile::show, ());
    app.post(format!("{}/verification", path(&pending)))
        .acting_as(&stranger)
        .await
        .assert_not_found();

    assert_eq!(mail.queued::<ConfirmEmailAddress>().len(), 1);

    Ok(())
}

#[laravel::test]
async fn users_make_a_confirmed_address_their_primary_one(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    let user = create!(User::factory().without_two_factor() { email: "taylor@example.com" }).await?;
    let stranger = User::factory().create().await?;
    let pending = address(&user, "taylor@club.example", false).await?;
    let work = address(&user, "taylor@work.example", true).await?;

    // Not one that isn't confirmed, nor somebody else's.
    app.post(format!("{}/promotion", path(&pending)))
        .acting_as(&user)
        .with_session(confirmed())
        .await
        .assert_conflict();
    app.post(format!("{}/promotion", path(&work)))
        .acting_as(&stranger)
        .with_session(confirmed())
        .await
        .assert_not_found();

    // Nor without confirming it is them: the primary address is where password reset links go, so
    // being signed in isn't enough to change it.
    app.post(format!("{}/promotion", path(&work)))
        .acting_as(&user)
        .await
        .assert_forbidden();

    assert_eq!(
        user.fresh().await?.expect("the user exists").email,
        "taylor@example.com"
    );
    mail.assert_nothing_sent();

    app.post(format!("{}/promotion", path(&work)))
        .acting_as(&user)
        .with_session(confirmed())
        .follow_redirects()
        .await
        .assert_ok()
        .assert_inertia()
        .component("Profile/Show")
        .flash("notice", Notice::PrimaryEmailChanged);

    app.get("/profile")
        .acting_as(&user.fresh().await?.expect("the user exists"))
        .await
        .assert_inertia()
        .has_count("emails", 3)
        .equals("emails.0.email", "taylor@work.example")
        .equals("emails.0.primary", true)
        .equals("emails.1.email", "taylor@example.com")
        .equals("emails.1.primary", false)
        .equals("emails.1.confirmed", true)
        .equals("auth.user.email", "taylor@work.example");

    // The address that was replaced is told, in case the change isn't the user's.
    mail.assert_queued_where::<PrimaryEmailChanged>(|queued| {
        queued.has_to("taylor@example.com")
            && queued.subject() == "Your primary email address was changed"
            && queued.html().is_some_and(|html| html.contains("taylor@work.example"))
    });

    // The primary address is the one to sign in with.
    app.post("/signin")
        .form([("email", "taylor@example.com"), ("password", "password")])
        .await
        .assert_invalid(&["email"]);
    app.post("/signin")
        .form([("email", "taylor@work.example"), ("password", "password")])
        .await
        .assert_redirect()
        .assert_authenticated_as(&user);

    Ok(())
}

#[laravel::test]
async fn a_user_who_mistyped_their_address_replaces_it(app: Application) -> laravel::Result<()> {
    let user = create!(User::factory().unverified() { email: "tailor@example.com" }).await?;
    let email = address(&user, "taylor@example.com", false).await?;
    let link = confirmation_link(&app, &user, &email).await;

    app.get(&link).acting_as(&user).await.assert_redirect();

    // Confirming another address doesn't confirm the one the account goes by.
    let user = user.fresh().await?.expect("the user exists");
    assert!(!user.has_verified_email());

    app.post(format!("{}/promotion", path(&email)))
        .acting_as(&user)
        .with_session(confirmed())
        .await
        .assert_redirect_to_route(profile::show, ());

    let user = user.fresh().await?.expect("the user exists");
    assert_eq!(user.email, "taylor@example.com");
    assert!(user.has_verified_email());

    let mistyped = UserEmail::first_where(UserEmail::email.eq("tailor@example.com"))
        .await?
        .expect("the first address is kept");

    app.delete(path(&mistyped))
        .acting_as(&user)
        .follow_redirects()
        .await
        .assert_ok()
        .assert_inertia()
        .has_count("emails", 1)
        .flash("notice", Notice::EmailRemoved);

    Ok(())
}

#[laravel::test]
async fn users_remove_an_address_that_is_not_their_primary_one(app: Application) -> laravel::Result<()> {
    let user = create!(User::factory() { email: "taylor@example.com" }).await?;
    let stranger = User::factory().create().await?;
    let work = address(&user, "taylor@work.example", true).await?;
    let primary = UserEmail::first_where(UserEmail::email.eq("taylor@example.com"))
        .await?
        .expect("the user has a primary address");

    app.delete(path(&primary)).acting_as(&user).await.assert_forbidden();
    app.delete(path(&work)).acting_as(&stranger).await.assert_not_found();

    app.assert_database_count("user_emails", 3).await;

    app.delete(path(&work))
        .acting_as(&user)
        .follow_redirects()
        .await
        .assert_ok()
        .assert_inertia()
        .component("Profile/Show")
        .has_count("emails", 1)
        .flash("notice", Notice::EmailRemoved);

    app.assert_database_missing("user_emails", json!({ "email": "taylor@work.example" }))
        .await;

    Ok(())
}

#[laravel::test]
async fn nobody_signs_up_with_an_address_of_another_account(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    address(&user, "taylor@work.example", true).await?;
    create!(User::factory().unverified() { email: "abigail@example.com" }).await?;

    // The one an account signed up with is taken before it is confirmed: whoever reads its mail
    // resets the password.
    for taken in ["Taylor@Work.Example", "abigail@example.com"] {
        app.post("/signup")
            .form([("email", taken), ("password", "correct horse")])
            .await
            .assert_invalid(&["email"]);
    }

    app.assert_database_count("users", 2).await;

    Ok(())
}

#[laravel::test]
async fn an_address_added_without_being_confirmed_goes_to_whoever_claims_it(app: Application) -> laravel::Result<()> {
    let squatter = User::factory().create().await?;
    let user = User::factory().create().await?;
    let home = address(&squatter, "taylor@example.com", false).await?;
    let work = address(&squatter, "taylor@work.example", false).await?;
    let link = confirmation_link(&app, &squatter, &home).await;

    app.post("/profile/emails")
        .acting_as(&user)
        .form([("email", "taylor@work.example")])
        .await
        .assert_redirect_to_route(profile::show, ());
    app.post("/signup")
        .form([("email", "Taylor@Example.com"), ("password", "correct horse")])
        .await
        .assert_redirect();

    app.assert_model_missing(&work).await;
    app.assert_model_missing(&home).await;
    app.assert_database_has("users", json!({ "email": "taylor@example.com" }))
        .await;
    app.assert_database_has(
        "user_emails",
        json!({ "email": "taylor@work.example", "user_id": user.id }),
    )
    .await;

    // The link the account was sent before no longer confirms anything.
    app.get(&link)
        .acting_as(&squatter)
        .await
        .assert_redirect_to_route(profile::show, ());
    assert_eq!(squatter.emails().count().await?, 1);

    Ok(())
}

#[laravel::test]
async fn confirming_the_signup_address_confirms_the_primary_address(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    let user = create!(User::factory().unverified() { email: "taylor@example.com" }).await?;

    app.post("/verify-email").acting_as(&user).await.assert_redirect();

    let link = mail.queued::<VerificationEmail>()[0].mailable().url.clone();

    app.get(&link).acting_as(&user).await.assert_redirect();

    app.get("/profile")
        .acting_as(&user.fresh().await?.expect("the user exists"))
        .await
        .assert_inertia()
        .has_count("emails", 1)
        .equals("emails.0.primary", true)
        .equals("emails.0.confirmed", true);

    Ok(())
}

#[laravel::test]
async fn people_accept_an_invitation_sent_to_any_address_they_have_confirmed(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    let member = User::factory().create().await?;
    let organization = create!(Organization::factory().with_member(&member) { name: "Acme" }).await?;
    let taylor = create!(User::factory() { email: "taylor@example.com" }).await?;

    address(&taylor, "taylor@work.example", true).await?;

    app.post(format!("/organizations/{}/memberships", organization.id))
        .acting_as(&member)
        .form([("email", "taylor@work.example")])
        .await
        .assert_redirect();

    // Written to at the address it was sent to.
    mail.assert_queued_to::<InvitedToOrganization>("taylor@work.example");

    let invitation = organization.invitations().first_or_fail().await?;

    app.post(format!(
        "/organizations/{}/invitations/{}/acceptance",
        organization.id, invitation.id
    ))
    .acting_as(&taylor)
    .await
    .assert_redirect();

    app.assert_database_has(
        "organization_memberships",
        json!({ "organization_id": organization.id, "user_id": taylor.id }),
    )
    .await;

    // By whichever of these they are looked up, they are a member already.
    for known in ["taylor@example.com", "taylor@work.example"] {
        app.post(format!("/organizations/{}/memberships", organization.id))
            .acting_as(&member)
            .form([("email", known)])
            .await
            .assert_invalid(&["email"]);
    }

    mail.assert_queued_times::<InvitedToOrganization>(1);

    Ok(())
}

#[laravel::test]
async fn confirming_an_address_joins_nothing_by_itself(app: Application) -> laravel::Result<()> {
    let acme = Organization::factory().create().await?;
    let team = create!(Team::factory() { organization: &acme }).await?;
    let taylor = create!(User::factory() { email: "taylor@example.com" }).await?;
    let work = address(&taylor, "taylor@work.example", false).await?;

    create!(OrganizationInvitation::factory() { organization: &acme, email: "taylor@work.example" }).await?;
    create!(TeamInvitation::factory() { team: &team, email: "taylor@work.example" }).await?;

    let link = confirmation_link(&app, &taylor, &work).await;

    app.get(&link).acting_as(&taylor).await.assert_redirect();

    // The invitations wait for an answer, which the address now lets them give.
    app.assert_database_count("organization_memberships", 0).await;
    app.assert_database_count("team_memberships", 0).await;
    app.assert_database_count("organization_invitations", 1).await;
    app.assert_database_count("team_invitations", 1).await;

    Ok(())
}

/// Has the database check now what it otherwise checks when a transaction commits, which a test's
/// never does.
async fn check_constraints_now() -> laravel::Result<()> {
    db::query!("SET CONSTRAINTS ALL IMMEDIATE").statement().await?;

    Ok(())
}

#[laravel::test]
async fn the_database_keeps_a_user_with_their_primary_address(_app: Application) -> laravel::Result<()> {
    let user = create!(User::factory() { email: "taylor@example.com" }).await?;
    let stranger = create!(User::factory() { email: "jordan@example.com" }).await?;
    let primary = user.primary_email().await?;

    check_constraints_now().await?;

    // Each attempt in a transaction of its own, which is all that the refusal undoes.
    let removal = db::transaction(async |_| primary.delete().await).await;
    assert!(removal.is_err(), "a primary address can't be removed");

    for address in ["taylor@nowhere.example", stranger.email.as_str()] {
        let mut user = user.clone();
        let change = db::transaction(async |_| update!(user { email: address }).await).await;

        assert!(change.is_err(), "{address} isn't one of the user's addresses");
    }

    assert_eq!(
        User::find_or_fail(user.id).await?.primary_email().await?.email,
        "taylor@example.com"
    );

    Ok(())
}

#[laravel::test]
async fn the_database_only_keeps_addresses_in_lowercase(_app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let repository = Repository::factory().with_form().create().await?;
    let application = Submission::start(&repository, &user).await?;
    let expires_at = laravel::now().timestamp();
    let email = "Taylor@example.com";

    // Each attempt in a transaction of its own, which is all that the refusal undoes.
    let refused = [
        db::transaction(async |_| create!(User::factory() { email }).await.map(|_| ())).await,
        db::transaction(async |_| address(&user, email, true).await.map(|_| ())).await,
        db::transaction(async |_| create!(OrganizationInvitation::factory() { email }).await.map(|_| ())).await,
        db::transaction(async |_| create!(TeamInvitation::factory() { email }).await.map(|_| ())).await,
        db::transaction(async |_| {
            create!(ApplicationInvitation {
                application: &application,
                email,
                expires_at
            })
            .await
            .map(|_| ())
        })
        .await,
    ];

    for refused in refused {
        let refusal = format!("{:?}", refused.expect_err("an address with a capital"));

        assert!(refusal.contains("email_in_lowercase"), "{refusal}");
    }

    Ok(())
}

#[laravel::test]
async fn a_seeded_user_has_their_primary_address(app: Application) -> laravel::Result<()> {
    app.seed(seeders::database).await;

    check_constraints_now().await?;

    let user = User::with_address("applicant@example.com")
        .await?
        .expect("the seeder creates this user");
    let email = user.primary_email().await?;

    assert!(email.is_primary_of(&user));
    assert!(email.is_confirmed());

    Ok(())
}

#[laravel::test]
async fn an_address_removed_meanwhile_is_not_made_primary(app: Application) -> laravel::Result<()> {
    let mut user = create!(User::factory() { email: "taylor@example.com" }).await?;
    let work = address(&user, "taylor@work.example", true).await?;

    // Removed from another browser tab, after this one loaded it.
    work.clone().delete().await?;

    let refusal = user
        .promote(&work)
        .await
        .expect_err("the address is no longer the user's");

    assert_eq!(refusal.status().as_u16(), 409);
    app.assert_database_has("users", json!({ "id": user.id, "email": "taylor@example.com" }))
        .await;

    Ok(())
}

#[laravel::test]
async fn an_address_made_primary_meanwhile_is_not_removed(app: Application) -> laravel::Result<()> {
    let user = create!(User::factory() { email: "taylor@example.com" }).await?;
    let work = address(&user, "taylor@work.example", true).await?;

    // Made the primary address from another browser tab, after this one loaded the user.
    let replaced = user.clone().promote(&work).await?;
    assert_eq!(replaced.as_deref(), Some("taylor@example.com"));

    let refusal = user
        .remove_email(work.clone())
        .await
        .expect_err("the address is now the primary one");

    assert_eq!(refusal.status().as_u16(), 409);
    app.assert_model_exists(&work).await;

    Ok(())
}

#[laravel::test]
async fn a_user_asks_to_confirm_an_address_only_so_many_times(app: Application) -> laravel::Result<()> {
    let _mail = mail::fake();
    let user = User::factory().create().await?;
    let email = address(&user, "taylor@work.example", false).await?;
    let resend = || app.post(format!("{}/verification", path(&email))).acting_as(&user);

    for _ in 0..6 {
        resend().await.assert_redirect();
    }

    resend().await.assert_too_many_requests();

    Ok(())
}
