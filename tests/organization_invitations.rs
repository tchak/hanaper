use app::http::Notice;
use app::http::handlers::organizations;
use app::models::{
    Invitation, Invites, Organization, OrganizationInvitation, OrganizationMembership, Refusal, TeamInvitation, User,
    UserEmail,
};
use laravel::model::create;
use laravel::testing::prelude::*;

fn path(organization: &Organization, invitation: &OrganizationInvitation) -> String {
    format!("/organizations/{}/invitations/{}", organization.id, invitation.id)
}

#[laravel::test]
async fn members_can_cancel_an_invitation(app: Application) -> laravel::Result<()> {
    let member = User::factory().create().await?;
    let organization = Organization::factory().with_member(&member).create().await?;
    let invitation = create!(OrganizationInvitation::factory() { organization: &organization }).await?;

    app.delete(path(&organization, &invitation))
        .acting_as(&member)
        .await
        .assert_redirect_to_route(organizations::members::index, &organization);

    app.assert_model_missing(&invitation).await;

    Ok(())
}

#[laravel::test]
async fn a_declined_invitation_cannot_be_cancelled_until_it_expires(app: Application) -> laravel::Result<()> {
    let member = User::factory().create().await?;
    let organization = Organization::factory().with_member(&member).create().await?;
    let invitation = create!(OrganizationInvitation::factory().declined() { organization: &organization }).await?;
    let cancel = || app.delete(path(&organization, &invitation)).acting_as(&member);

    // It is what keeps the person from being invited again.
    cancel().await.assert_conflict();
    app.assert_model_exists(&invitation).await;

    app.travel(8.days());
    cancel().await.assert_redirect();
    app.assert_model_missing(&invitation).await;

    Ok(())
}

#[laravel::test]
async fn declining_holds_for_every_address_the_person_confirmed(app: Application) -> laravel::Result<()> {
    let member = User::factory().create().await?;
    let taylor = User::factory().create().await?;
    address(&taylor, "taylor@work.test", true).await?;
    let organization = Organization::factory().with_member(&member).create().await?;
    create!(OrganizationInvitation::factory().declined() {
        organization: &organization,
        email: taylor.email.clone(),
    })
    .await?;
    let refusal = async || organization.refusal("taylor@work.test").await;

    assert_eq!(refusal().await?, Some(Refusal::Declined));

    app.travel(8.days());
    assert_eq!(refusal().await?, None);

    Ok(())
}

#[laravel::test]
async fn strangers_cannot_cancel_an_invitation(app: Application) -> laravel::Result<()> {
    let stranger = User::factory().create().await?;
    let organization = Organization::factory().create().await?;
    let invitation = create!(OrganizationInvitation::factory() { organization: &organization }).await?;

    app.delete(path(&organization, &invitation))
        .acting_as(&stranger)
        .await
        .assert_not_found();

    app.assert_model_exists(&invitation).await;

    Ok(())
}

#[laravel::test]
async fn members_cannot_cancel_an_invitation_to_another_organization(app: Application) -> laravel::Result<()> {
    let member = User::factory().create().await?;
    let organization = Organization::factory().with_member(&member).create().await?;
    let invitation = OrganizationInvitation::factory().create().await?;

    app.delete(path(&organization, &invitation))
        .acting_as(&member)
        .await
        .assert_not_found();

    app.assert_model_exists(&invitation).await;

    Ok(())
}

fn acceptance(organization: &Organization, invitation: &OrganizationInvitation) -> String {
    format!("{}/acceptance", path(organization, invitation))
}

fn rejection(organization: &Organization, invitation: &OrganizationInvitation) -> String {
    format!("{}/rejection", path(organization, invitation))
}

async fn address(user: &User, email: &str, confirmed: bool) -> laravel::Result<UserEmail> {
    create!(UserEmail {
        user,
        email,
        verified_at: confirmed.then(|| laravel::now().timestamp()),
    })
    .await
}

#[laravel::test]
async fn invited_people_see_the_invitations_waiting_for_them(app: Application) -> laravel::Result<()> {
    let inviter = create!(User::factory() { email: "abigail@example.com" }).await?;
    let taylor = create!(User::factory() { email: "taylor@example.com" }).await?;
    let acme = create!(Organization::factory() { name: "Acme" }).await?;
    let globex = create!(Organization::factory() { name: "Globex" }).await?;

    address(&taylor, "taylor@work.example", false).await?;

    create!(OrganizationInvitation::factory() { organization: &acme, email: "taylor@example.com", invited_by: &inviter })
        .await?;
    // Not to be answered any more, or not by Taylor.
    create!(OrganizationInvitation::factory().expired() { email: "taylor@example.com" }).await?;
    create!(OrganizationInvitation::factory().declined() { email: "taylor@example.com" }).await?;
    create!(OrganizationInvitation::factory() { email: "abigail@example.com" }).await?;

    // Anybody can add an address to their account: until they confirm it, what was sent to it
    // isn't theirs to see.
    create!(OrganizationInvitation::factory() { organization: &globex, email: "taylor@work.example" }).await?;

    app.get("/organizations")
        .acting_as(&taylor)
        .await
        .assert_ok()
        .assert_inertia()
        .has_count("organizations", 0)
        .has_count("invitations", 1)
        .equals("invitations.0.organization.name", "Acme")
        .equals("invitations.0.invited_by", "abigail@example.com");

    Ok(())
}

#[laravel::test]
async fn invited_people_join_by_accepting(app: Application) -> laravel::Result<()> {
    let taylor = create!(User::factory() { email: "taylor@example.com" }).await?;
    let organization = Organization::factory().create().await?;

    address(&taylor, "taylor@work.example", true).await?;

    let invitation =
        create!(OrganizationInvitation::factory() { organization: &organization, email: "taylor@example.com" }).await?;
    // Sent to another of their addresses, which joining makes no longer needed.
    let other =
        create!(OrganizationInvitation::factory() { organization: &organization, email: "taylor@work.example" })
            .await?;

    app.post(acceptance(&organization, &invitation))
        .acting_as(&taylor)
        .follow_redirects()
        .await
        .assert_ok()
        .assert_inertia()
        .component("Organizations/Show")
        .flash("notice", Notice::InvitationAccepted);

    app.assert_database_has(
        "organization_memberships",
        json!({ "organization_id": organization.id, "user_id": taylor.id }),
    )
    .await;
    app.assert_model_missing(&invitation).await;
    app.assert_model_missing(&other).await;

    Ok(())
}

#[laravel::test]
async fn accepting_leaves_what_was_sent_to_an_unconfirmed_address(app: Application) -> laravel::Result<()> {
    let taylor = create!(User::factory() { email: "taylor@example.com" }).await?;
    let organization = Organization::factory().create().await?;

    // Which may be somebody else's.
    address(&taylor, "jess@example.com", false).await?;

    let invitation =
        create!(OrganizationInvitation::factory() { organization: &organization, email: "taylor@example.com" }).await?;
    let other =
        create!(OrganizationInvitation::factory() { organization: &organization, email: "jess@example.com" }).await?;

    app.post(acceptance(&organization, &invitation))
        .acting_as(&taylor)
        .await
        .assert_redirect();

    app.assert_model_missing(&invitation).await;
    app.assert_model_exists(&other).await;

    Ok(())
}

#[laravel::test]
async fn an_invitation_accepted_meanwhile_cannot_be_cancelled(_app: Application) -> laravel::Result<()> {
    let taylor = create!(User::factory() { email: "taylor@example.com" }).await?;
    let organization = Organization::factory().create().await?;
    let invitation =
        create!(OrganizationInvitation::factory() { organization: &organization, email: "taylor@example.com" }).await?;

    organization.accept(&invitation, &taylor).await?;

    assert!(organization.cancel(&invitation).await.is_err());

    Ok(())
}

#[laravel::test]
async fn accepting_as_a_member_already_drops_the_invitation(app: Application) -> laravel::Result<()> {
    let taylor = create!(User::factory() { email: "taylor@example.com" }).await?;
    let organization = Organization::factory().with_member(&taylor).create().await?;
    let invitation =
        create!(OrganizationInvitation::factory() { organization: &organization, email: "taylor@example.com" }).await?;

    app.post(acceptance(&organization, &invitation))
        .acting_as(&taylor)
        .await
        .assert_redirect_to_route(organizations::show, &organization);

    app.assert_database_count("organization_memberships", 1).await;
    app.assert_model_missing(&invitation).await;

    Ok(())
}

#[laravel::test]
async fn invited_people_can_decline(app: Application) -> laravel::Result<()> {
    let member = User::factory().create().await?;
    let taylor = create!(User::factory() { email: "taylor@example.com" }).await?;
    let organization = Organization::factory().with_member(&member).create().await?;
    let invitation =
        create!(OrganizationInvitation::factory() { organization: &organization, email: "taylor@example.com" }).await?;

    app.post(rejection(&organization, &invitation))
        .acting_as(&taylor)
        .follow_redirects()
        .await
        .assert_ok()
        .assert_inertia()
        .component("Organizations/Index")
        .has_count("invitations", 0)
        .flash("notice", Notice::InvitationDeclined);

    let declined = invitation.fresh().await?.expect("the invitation is kept");

    assert!(declined.is_declined());
    app.assert_database_count("organization_memberships", 1).await;

    // Its members see that it was.
    app.get(format!("/organizations/{}/members", organization.id))
        .acting_as(&member)
        .await
        .assert_inertia()
        .has_count("invitations", 1)
        .has("invitations.0.declined_at");

    Ok(())
}

#[laravel::test]
async fn only_the_person_invited_answers_an_invitation(app: Application) -> laravel::Result<()> {
    let member = User::factory().create().await?;
    let stranger = User::factory().create().await?;
    let taylor = create!(User::factory() { email: "taylor@example.com" }).await?;
    let organization = Organization::factory().with_member(&member).create().await?;

    address(&taylor, "taylor@work.example", false).await?;

    let invitation =
        create!(OrganizationInvitation::factory() { organization: &organization, email: "taylor@example.com" }).await?;
    let unconfirmed =
        create!(OrganizationInvitation::factory() { organization: &organization, email: "taylor@work.example" })
            .await?;

    for user in [&member, &stranger] {
        app.post(acceptance(&organization, &invitation))
            .acting_as(user)
            .await
            .assert_not_found();
        app.post(rejection(&organization, &invitation))
            .acting_as(user)
            .await
            .assert_not_found();
    }

    // Owning the address isn't known until it is confirmed.
    app.post(acceptance(&organization, &unconfirmed))
        .acting_as(&taylor)
        .await
        .assert_not_found();
    app.post(rejection(&organization, &unconfirmed))
        .acting_as(&taylor)
        .await
        .assert_not_found();

    // Nor is an invitation answered through another organization.
    let elsewhere = Organization::factory().create().await?;

    app.post(acceptance(&elsewhere, &invitation))
        .acting_as(&taylor)
        .await
        .assert_not_found();

    app.assert_database_count("organization_memberships", 1).await;
    assert!(invitation.fresh().await?.expect("the invitation is kept").is_waiting());
    assert!(unconfirmed.fresh().await?.expect("the invitation is kept").is_waiting());

    Ok(())
}

#[laravel::test]
async fn an_invitation_that_no_longer_waits_cannot_be_answered(app: Application) -> laravel::Result<()> {
    let taylor = create!(User::factory() { email: "taylor@example.com" }).await?;
    let acme = Organization::factory().create().await?;
    let globex = Organization::factory().create().await?;
    let expired =
        create!(OrganizationInvitation::factory().expired() { organization: &acme, email: "taylor@example.com" })
            .await?;
    let declined =
        create!(OrganizationInvitation::factory().declined() { organization: &globex, email: "taylor@example.com" })
            .await?;

    for (organization, invitation) in [(&acme, &expired), (&globex, &declined)] {
        app.post(acceptance(organization, invitation))
            .acting_as(&taylor)
            .await
            .assert_forbidden();
        app.post(rejection(organization, invitation))
            .acting_as(&taylor)
            .await
            .assert_forbidden();
    }

    assert_eq!(
        OrganizationMembership::query()
            .filter(OrganizationMembership::user_id.eq(taylor.id))
            .count()
            .await?,
        0
    );

    Ok(())
}

#[laravel::test]
async fn the_header_counts_the_invitations_waiting_for_an_answer(app: Application) -> laravel::Result<()> {
    let taylor = create!(User::factory() { email: "taylor@example.com" }).await?;
    let organization = Organization::factory().create().await?;

    address(&taylor, "taylor@work.example", false).await?;

    let invitation =
        create!(OrganizationInvitation::factory() { organization: &organization, email: "taylor@example.com" }).await?;
    create!(OrganizationInvitation::factory().declined() { email: "taylor@example.com" }).await?;
    create!(TeamInvitation::factory() { email: "taylor@example.com" }).await?;
    // Not counted until the address is confirmed.
    create!(TeamInvitation::factory() { email: "taylor@work.example" }).await?;

    let counted = |organizations: u64, teams: u64| {
        let app = &app;
        let taylor = &taylor;

        async move {
            app.get("/profile")
                .acting_as(taylor)
                .await
                .assert_inertia()
                .equals("navigation.invitations.organizations", organizations)
                .equals("navigation.invitations.teams", teams);
        }
    };

    counted(1, 1).await;

    app.post(acceptance(&organization, &invitation))
        .acting_as(&taylor)
        .await
        .assert_redirect();

    counted(0, 1).await;

    Ok(())
}
