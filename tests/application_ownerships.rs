use app::http::Notice;
use app::http::handlers::{applications, registrations};
use app::mail::InvitedToApplication;
use app::models::{
    self, ApplicationInvitation, ApplicationOwnership, Decision, Invitation, Organization, Repository, Team, User,
    UserAgent, invitation,
};
use laravel::mail;
use laravel::model::{create, update};
use laravel::testing::prelude::*;

use crate::support;

/// An application to the Research grant of Acme, started by `owner`.
async fn application_of(owner: &User) -> laravel::Result<models::Application> {
    let organization = create!(Organization::factory() { name: "Acme" }).await?;
    let repository = create!(Repository::factory().published() {
        organization: &organization,
        name: "Research grant",
    })
    .await?;

    models::Application::start(&repository, owner).await
}

async fn invite(application: &models::Application, email: &str) -> laravel::Result<ApplicationInvitation> {
    create!(ApplicationInvitation {
        application,
        email,
        expires_at: invitation::expiry(),
    })
    .await
}

fn ownerships(application: &models::Application) -> String {
    format!("/applications/{}/ownerships", application.id)
}

fn owners(application: &models::Application) -> String {
    format!("/applications/{}/owners", application.id)
}

#[laravel::test]
async fn owners_invite_people_with_an_account(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    let owner = create!(User::factory() { email: "abigail@example.com" }).await?;
    let application = application_of(&owner).await?;

    create!(User::factory() { email: "taylor@example.com" }).await?;

    app.post(ownerships(&application))
        .acting_as(&owner)
        .form([("email", "Taylor@Example.com")])
        .from(&owners(&application))
        .follow_redirects()
        .await
        .assert_ok()
        .assert_inertia()
        .component("Applications/Owners")
        .has_count("owners", 1)
        .has_count("invitations", 1)
        .equals("invitations.0.email", "taylor@example.com")
        .flash("notice", Notice::MemberInvited);

    app.assert_database_has(
        "application_invitations",
        json!({ "application_id": application.id, "email": "taylor@example.com", "invited_by_id": owner.id }),
    )
    .await;

    // They answer it once they are signed in.
    mail.assert_queued_where::<InvitedToApplication>(|queued| {
        queued.has_to("taylor@example.com")
            && queued.subject() == "You've been invited to an application to Research grant"
            && queued.mailable().organization == "Acme"
            && queued.mailable().url == route!(applications::index).unwrap()
            && queued.html().is_some_and(|html| html.contains("abigail@example.com"))
    });

    Ok(())
}

#[laravel::test]
async fn owners_invite_people_without_an_account(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    let owner = User::factory().create().await?;
    let application = application_of(&owner).await?;

    app.post(ownerships(&application))
        .acting_as(&owner)
        .form([("email", "taylor@example.com")])
        .await
        .assert_redirect();

    mail.assert_queued_where::<InvitedToApplication>(|queued| {
        queued.has_to("taylor@example.com") && queued.mailable().url == route!(registrations::create).unwrap()
    });

    Ok(())
}

#[laravel::test]
async fn owners_invite_once_the_application_is_decided_on(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    let owner = User::factory().create().await?;
    let reviewer = User::factory().create().await?;
    let team = Team::factory().with_member(&reviewer).create().await?;
    let repository = create!(Repository::factory().with_form() { organization_id: team.organization_id }).await?;
    let user_agent = UserAgent::new("Firefox");

    repository.assign(&team).await?;
    let mut application = models::Application::start(&repository, &owner).await?;
    support::answer_name(&application, &owner).await?;
    application.submit(&owner, &user_agent).await?;
    application.start_review(&reviewer, &user_agent).await?;
    application
        .decide(Decision::Rejected, Some("Out of scope."), &reviewer, &user_agent)
        .await?;

    app.post(ownerships(&application))
        .acting_as(&owner)
        .form([("email", "taylor@example.com")])
        .await
        .assert_redirect();

    mail.assert_queued_times::<InvitedToApplication>(1);

    Ok(())
}

#[laravel::test]
async fn owners_and_the_people_already_invited_are_not_invited_again(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    let owner = User::factory().create().await?;
    let application = application_of(&owner).await?;
    let co_owner = User::factory().create().await?;

    create!(ApplicationOwnership {
        application: &application,
        user: &co_owner
    })
    .await?;
    invite(&application, "invited@example.com").await?;
    let mut declined = invite(&application, "declined@example.com").await?;
    update!(declined {
        declined_at: laravel::now()
    })
    .await?;

    for refused in [co_owner.email.as_str(), "invited@example.com", "declined@example.com"] {
        app.post(ownerships(&application))
            .acting_as(&owner)
            .form([("email", refused)])
            .await
            .assert_invalid(&["email"]);
    }

    app.assert_database_count("application_ownerships", 2).await;
    mail.assert_nothing_sent();

    Ok(())
}

#[laravel::test]
async fn an_expired_invitation_is_renewed(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    let owner = User::factory().create().await?;
    let application = application_of(&owner).await?;
    let mut expired = invite(&application, "taylor@example.com").await?;
    update!(expired {
        expires_at: laravel::now().minus(1.day()).timestamp()
    })
    .await?;

    app.post(ownerships(&application))
        .acting_as(&owner)
        .form([("email", "taylor@example.com")])
        .await
        .assert_redirect();

    app.assert_database_count("application_invitations", 1).await;
    assert!(!expired.fresh().await?.expect("the invitation is kept").is_expired());
    mail.assert_queued_times::<InvitedToApplication>(1);

    Ok(())
}

#[laravel::test]
async fn only_owners_manage_the_owners(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    let owner = User::factory().create().await?;
    let stranger = User::factory().create().await?;
    let application = application_of(&owner).await?;
    let ownership = application.ownerships().first_or_fail().await?;

    app.get(owners(&application))
        .acting_as(&stranger)
        .await
        .assert_not_found();
    app.post(ownerships(&application))
        .acting_as(&stranger)
        .form([("email", "taylor@example.com")])
        .await
        .assert_not_found();
    app.delete(format!("{}/{}", ownerships(&application), ownership.id))
        .acting_as(&stranger)
        .await
        .assert_not_found();

    app.assert_database_count("application_invitations", 0).await;
    app.assert_model_exists(&ownership).await;
    mail.assert_nothing_sent();

    Ok(())
}

#[laravel::test]
async fn owners_who_have_not_confirmed_their_address_cannot_invite(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    let owner = User::factory().unverified().create().await?;
    let application = application_of(&owner).await?;

    app.post(ownerships(&application))
        .acting_as(&owner)
        .form([("email", "taylor@example.com")])
        .await
        .assert_redirect_to("/verify-email");

    app.assert_database_count("application_invitations", 0).await;
    mail.assert_nothing_sent();

    Ok(())
}

#[laravel::test]
async fn owners_remove_each_other(app: Application) -> laravel::Result<()> {
    let owner = User::factory().create().await?;
    let application = application_of(&owner).await?;
    let other = create!(ApplicationOwnership {
        application: &application,
        user: User::factory().create().await?
    })
    .await?;

    app.delete(format!("{}/{}", ownerships(&application), other.id))
        .acting_as(&owner)
        .follow_redirects()
        .await
        .assert_ok()
        .assert_inertia()
        .component("Applications/Owners")
        .has_count("owners", 1)
        .flash("notice", Notice::OwnerRemoved);

    app.assert_model_missing(&other).await;

    Ok(())
}

#[laravel::test]
async fn owners_can_leave_but_the_last_one_cannot(app: Application) -> laravel::Result<()> {
    let owner = User::factory().create().await?;
    let co_owner = User::factory().create().await?;
    let application = application_of(&owner).await?;
    let first = application.ownerships().first_or_fail().await?;
    let second = create!(ApplicationOwnership {
        application: &application,
        user: &co_owner
    })
    .await?;

    app.delete(format!("{}/{}", ownerships(&application), first.id))
        .acting_as(&owner)
        .follow_redirects()
        .await
        .assert_ok()
        .assert_inertia()
        .component("Applications/Index")
        .flash("notice", Notice::ApplicationLeft);

    app.assert_model_missing(&first).await;
    app.get(format!("/applications/{}", application.id))
        .acting_as(&owner)
        .await
        .assert_not_found();

    app.delete(format!("{}/{}", ownerships(&application), second.id))
        .acting_as(&co_owner)
        .await
        .assert_status(409);

    app.assert_model_exists(&second).await;

    Ok(())
}

#[laravel::test]
async fn the_owner_of_another_application_cannot_be_removed_through_this_one(app: Application) -> laravel::Result<()> {
    let owner = User::factory().create().await?;
    let application = application_of(&owner).await?;
    create!(ApplicationOwnership {
        application: &application,
        user: User::factory().create().await?
    })
    .await?;
    let elsewhere = application_of(&User::factory().create().await?).await?;
    let theirs = elsewhere.ownerships().first_or_fail().await?;

    app.delete(format!("{}/{}", ownerships(&application), theirs.id))
        .acting_as(&owner)
        .await
        .assert_not_found();

    app.assert_model_exists(&theirs).await;

    Ok(())
}
