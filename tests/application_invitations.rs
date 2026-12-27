use app::http::handlers::applications;
use app::models::{self, ApplicationInvitation, Invitation, Organization, Repository, User, UserEmail, invitation};
use laravel::model::{create, update};
use laravel::testing::prelude::*;
use laravel::time::Timestamp;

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

async fn invite(
    application: &models::Application,
    email: &str,
    inviter: Option<&User>,
) -> laravel::Result<ApplicationInvitation> {
    create!(ApplicationInvitation {
        application,
        email,
        expires_at: invitation::expiry(),
        invited_by_id: inviter.map(|inviter| inviter.id),
    })
    .await
}

fn path(application: &models::Application, invitation: &ApplicationInvitation) -> String {
    format!("/applications/{}/invitations/{}", application.id, invitation.id)
}

#[laravel::test]
async fn owners_can_cancel_an_invitation(app: Application) -> laravel::Result<()> {
    let owner = User::factory().create().await?;
    let application = application_of(&owner).await?;
    let invitation = invite(&application, "taylor@example.com", None).await?;

    app.delete(path(&application, &invitation))
        .acting_as(&owner)
        .await
        .assert_redirect_to_route(applications::owners::index, &application);

    app.assert_model_missing(&invitation).await;

    Ok(())
}

#[laravel::test]
async fn others_cannot_cancel_an_invitation(app: Application) -> laravel::Result<()> {
    let application = application_of(&User::factory().create().await?).await?;
    let invitation = invite(&application, "taylor@example.com", None).await?;
    let stranger = User::factory().create().await?;
    // Not even through an application of their own.
    let theirs = models::Application::start(&application.repository().first_or_fail().await?, &stranger).await?;

    app.delete(path(&application, &invitation))
        .acting_as(&stranger)
        .await
        .assert_not_found();
    app.delete(path(&theirs, &invitation))
        .acting_as(&stranger)
        .await
        .assert_not_found();

    app.assert_model_exists(&invitation).await;

    Ok(())
}

#[laravel::test]
async fn invited_people_see_their_invitations_with_their_applications(app: Application) -> laravel::Result<()> {
    let inviter = create!(User::factory() { email: "abigail@example.com" }).await?;
    let taylor = create!(User::factory() { email: "taylor@example.com" }).await?;
    let application = application_of(&User::factory().create().await?).await?;
    let invitation = invite(&application, "taylor@example.com", Some(&inviter)).await?;
    let elsewhere = application_of(&User::factory().create().await?).await?;
    let mut declined = invite(&elsewhere, "taylor@example.com", None).await?;
    update!(declined {
        declined_at: laravel::now()
    })
    .await?;

    app.get("/applications")
        .acting_as(&taylor)
        .await
        .assert_ok()
        .assert_inertia()
        .has_count("applications.data", 0)
        .has_count("invitations", 1)
        .equals("invitations.0.id", invitation.id.to_string())
        .equals("invitations.0.application_id", application.id.to_string())
        .equals("invitations.0.repository", "Research grant")
        .equals("invitations.0.organization", "Acme")
        .equals("invitations.0.invited_by", "abigail@example.com")
        // The header leads there, though they don't own an application yet.
        .equals("navigation.applications", true)
        .equals("navigation.invitations.applications", 1);

    Ok(())
}

#[laravel::test]
async fn invited_people_own_the_application_by_accepting(app: Application) -> laravel::Result<()> {
    let taylor = create!(User::factory() { email: "taylor@example.com" }).await?;
    let application = application_of(&User::factory().create().await?).await?;
    let invitation = invite(&application, "taylor@example.com", None).await?;

    app.get(format!("/applications/{}", application.id))
        .acting_as(&taylor)
        .await
        .assert_not_found();

    app.post(format!("{}/acceptance", path(&application, &invitation)))
        .acting_as(&taylor)
        .await
        .assert_redirect_to_route(applications::show, &application);

    app.assert_database_has(
        "application_ownerships",
        json!({ "application_id": application.id, "user_id": taylor.id }),
    )
    .await;
    app.assert_model_missing(&invitation).await;

    app.get(format!("/applications/{}", application.id))
        .acting_as(&taylor)
        .await
        .assert_ok();
    app.get(format!("/applications/{}/owners", application.id))
        .acting_as(&taylor)
        .await
        .assert_ok()
        .assert_inertia()
        .has_count("owners", 2);

    Ok(())
}

#[laravel::test]
async fn invited_people_can_decline(app: Application) -> laravel::Result<()> {
    let taylor = create!(User::factory() { email: "taylor@example.com" }).await?;
    let stranger = User::factory().create().await?;
    let application = application_of(&User::factory().create().await?).await?;
    let invitation = invite(&application, "taylor@example.com", None).await?;

    app.post(format!("{}/rejection", path(&application, &invitation)))
        .acting_as(&stranger)
        .await
        .assert_not_found();

    app.post(format!("{}/rejection", path(&application, &invitation)))
        .acting_as(&taylor)
        .await
        .assert_redirect_to_route(applications::index, ());

    assert!(invitation.fresh().await?.expect("the invitation is kept").is_declined());
    app.assert_database_count("application_ownerships", 1).await;

    Ok(())
}

#[laravel::test]
async fn an_invitation_to_an_unconfirmed_address_is_not_theirs_yet(app: Application) -> laravel::Result<()> {
    let taylor = User::factory().create().await?;
    let application = application_of(&User::factory().create().await?).await?;
    let invitation = invite(&application, "taylor@work.example", None).await?;

    create!(UserEmail {
        user: &taylor,
        email: "taylor@work.example",
        verified_at: None::<Timestamp>,
    })
    .await?;

    app.get("/applications")
        .acting_as(&taylor)
        .await
        .assert_inertia()
        .has_count("invitations", 0)
        .equals("navigation.invitations.applications", 0);
    app.post(format!("{}/acceptance", path(&application, &invitation)))
        .acting_as(&taylor)
        .await
        .assert_not_found();

    app.assert_database_count("application_ownerships", 1).await;

    Ok(())
}

#[laravel::test]
async fn an_invitation_that_no_longer_waits_cannot_be_answered(app: Application) -> laravel::Result<()> {
    let taylor = create!(User::factory() { email: "taylor@example.com" }).await?;
    let application = application_of(&User::factory().create().await?).await?;
    let elsewhere = application_of(&User::factory().create().await?).await?;
    let mut expired = invite(&application, "taylor@example.com", None).await?;
    update!(expired {
        expires_at: laravel::now().minus(1.day())
    })
    .await?;
    let mut declined = invite(&elsewhere, "taylor@example.com", None).await?;
    update!(declined {
        declined_at: laravel::now()
    })
    .await?;

    for (application, invitation) in [(&application, &expired), (&elsewhere, &declined)] {
        for answer in ["acceptance", "rejection"] {
            app.post(format!("{}/{answer}", path(application, invitation)))
                .acting_as(&taylor)
                .await
                .assert_forbidden();
        }
    }

    assert_eq!(models::Application::with_owner(&taylor).count().await?, 0);
    assert!(!expired.fresh().await?.expect("the invitation is kept").is_declined());

    Ok(())
}

#[laravel::test]
async fn an_invitation_is_only_answered_through_its_application(app: Application) -> laravel::Result<()> {
    let taylor = create!(User::factory() { email: "taylor@example.com" }).await?;
    let application = application_of(&User::factory().create().await?).await?;
    let invitation = invite(&application, "taylor@example.com", None).await?;
    // Not even through an application of their own.
    let theirs = models::Application::start(&application.repository().first_or_fail().await?, &taylor).await?;

    for answer in ["acceptance", "rejection"] {
        app.post(format!("{}/{answer}", path(&theirs, &invitation)))
            .acting_as(&taylor)
            .await
            .assert_not_found();
    }

    assert!(!application.is_owned_by(&taylor).await?);
    assert!(invitation.fresh().await?.expect("the invitation is kept").is_waiting());

    Ok(())
}

#[laravel::test]
async fn a_declined_invitation_cannot_be_cancelled_until_it_expires(app: Application) -> laravel::Result<()> {
    let owner = User::factory().create().await?;
    let application = application_of(&owner).await?;
    let mut invitation = invite(&application, "taylor@example.com", None).await?;
    update!(invitation {
        declined_at: laravel::now()
    })
    .await?;
    let cancel = || app.delete(path(&application, &invitation)).acting_as(&owner);

    // It is what keeps the person from being invited again.
    cancel().await.assert_conflict();
    app.assert_model_exists(&invitation).await;

    app.travel(8.days());
    cancel().await.assert_redirect();
    app.assert_model_missing(&invitation).await;

    Ok(())
}
