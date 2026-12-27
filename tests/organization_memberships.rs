use app::http::Notice;
use app::http::handlers::{organizations, registrations};
use app::mail::InvitedToOrganization;
use app::models::invitation::MAX_WAITING;
use app::models::{
    Invitation, Invites, Organization, OrganizationInvitation, OrganizationMembership, Team, User, UserEmail,
};
use laravel::mail;
use laravel::model::create;
use laravel::testing::prelude::*;

async fn membership(organization: &Organization, user: &User) -> laravel::Result<OrganizationMembership> {
    create!(OrganizationMembership::factory() { organization, user }).await
}

fn memberships(organization: &Organization) -> String {
    format!("/organizations/{}/memberships", organization.id)
}

#[laravel::test]
async fn people_with_an_account_are_invited_too(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    let member = create!(User::factory() { email: "abigail@example.com" }).await?;
    let organization = create!(Organization::factory().with_member(&member) { name: "Acme" }).await?;

    create!(User::factory() { email: "taylor@example.com" }).await?;

    app.post(memberships(&organization))
        .acting_as(&member)
        .form([("email", "Taylor@Example.com")])
        .from(&format!("/organizations/{}/members", organization.id))
        .follow_redirects()
        .await
        .assert_ok()
        .assert_inertia()
        .component("Organizations/Members")
        .has_count("members", 1)
        .has_count("invitations", 1)
        .flash("notice", Notice::MemberInvited);

    app.assert_database_has(
        "organization_invitations",
        json!({ "organization_id": organization.id, "email": "taylor@example.com", "invited_by_id": member.id }),
    )
    .await;

    // They answer it once they are signed in.
    mail.assert_queued_where::<InvitedToOrganization>(|queued| {
        queued.has_to("taylor@example.com")
            && queued.subject() == "You've been invited to join Acme"
            && queued.mailable().url == route!(organizations::index).unwrap()
            && queued.html().is_some_and(|html| html.contains("abigail@example.com"))
    });

    Ok(())
}

#[laravel::test]
async fn a_declined_invitation_is_not_sent_again_until_it_expires(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    let member = User::factory().create().await?;
    let other = User::factory().create().await?;
    let organization = Organization::factory()
        .with_member(&member)
        .with_member(&other)
        .create()
        .await?;
    let invitation =
        create!(OrganizationInvitation::factory().declined() { organization: &organization, email: "taylor@example.com" })
            .await?;

    let invite = |user: &User| {
        app.post(memberships(&organization))
            .acting_as(user)
            .form([("email", "taylor@example.com")])
    };

    invite(&member).await.assert_invalid(&["email"]);
    mail.assert_nothing_sent();

    app.travel(8.days());

    invite(&other).await.assert_valid(&["email"]);

    let renewed = invitation.fresh().await?.expect("the invitation is kept");

    assert!(renewed.is_waiting());
    assert_eq!(renewed.invited_by_id, Some(other.id));
    mail.assert_queued_times::<InvitedToOrganization>(1);

    Ok(())
}

#[laravel::test]
async fn people_without_an_account_are_invited(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    let member = User::factory().create().await?;
    let organization = create!(Organization::factory().with_member(&member) { name: "Acme" }).await?;

    app.post(memberships(&organization))
        .acting_as(&member)
        .form([("email", "Taylor@Example.com")])
        .from(&format!("/organizations/{}/members", organization.id))
        .follow_redirects()
        .await
        .assert_ok()
        .assert_inertia()
        .has_count("members", 1)
        .has_count("invitations", 1)
        .equals("invitations.0.email", "taylor@example.com")
        .equals("invitations.0.expired", false)
        .flash("notice", Notice::MemberInvited);

    let invitation = OrganizationInvitation::first_where(OrganizationInvitation::email.eq("taylor@example.com"))
        .await?
        .expect("the invitation is created with a lowercased email");

    assert_eq!(invitation.organization_id, organization.id);
    assert!(!invitation.is_expired());

    app.travel(8.days());
    assert!(invitation.is_expired());

    mail.assert_queued_where::<InvitedToOrganization>(|queued| {
        queued.has_to("taylor@example.com")
            && queued.subject() == "You've been invited to join Acme"
            && queued.html().is_some_and(|html| html.contains("/signup"))
    });

    Ok(())
}

#[laravel::test]
async fn unverified_users_are_sent_to_their_invitations(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    let member = User::factory().create().await?;
    let organization = Organization::factory().with_member(&member).create().await?;

    create!(User::factory().unverified() { email: "taylor@example.com" }).await?;

    app.post(memberships(&organization))
        .acting_as(&member)
        .form([("email", "taylor@example.com")])
        .await
        .assert_redirect();

    app.assert_database_count("organization_memberships", 1).await;
    app.assert_database_has(
        "organization_invitations",
        json!({ "organization_id": organization.id, "email": "taylor@example.com" }),
    )
    .await;

    mail.assert_queued_where::<InvitedToOrganization>(|queued| {
        queued.has_to("taylor@example.com") && queued.mailable().url == route!(organizations::index).unwrap()
    });

    Ok(())
}

#[laravel::test]
async fn an_address_somebody_added_without_confirming_it_is_nobodys_yet(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    let member = User::factory().create().await?;
    let organization = Organization::factory().with_member(&member).create().await?;

    // Held by a member, who would otherwise keep its owner from being invited.
    create!(UserEmail {
        user: &member,
        email: "taylor@example.com"
    })
    .await?;

    app.post(memberships(&organization))
        .acting_as(&member)
        .form([("email", "taylor@example.com")])
        .await
        .assert_redirect();

    mail.assert_queued_where::<InvitedToOrganization>(|queued| {
        queued.has_to("taylor@example.com") && queued.mailable().url == route!(registrations::create).unwrap()
    });

    Ok(())
}

#[laravel::test]
async fn members_cannot_be_added_twice(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    let member = User::factory().create().await?;
    let organization = Organization::factory().with_member(&member).create().await?;

    app.post(memberships(&organization))
        .acting_as(&member)
        .form([("email", member.email.as_str())])
        .await
        .assert_invalid(&["email"]);

    app.assert_database_count("organization_memberships", 1).await;
    mail.assert_nothing_sent();

    Ok(())
}

#[laravel::test]
async fn the_address_of_a_new_member_is_checked_as_it_is_typed(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    let member = User::factory().create().await?;
    let organization = Organization::factory().with_member(&member).create().await?;
    create!(OrganizationInvitation::factory() { organization: &organization, email: "invited@example.com" }).await?;

    let check = |user: &User, email: &str| {
        app.post(memberships(&organization))
            .precognitive()
            .header("Precognition-Validate-Only", "email")
            .acting_as(user)
            .json(json!({ "email": email }))
    };

    for refused in [member.email.as_str(), "invited@example.com"] {
        check(&member, refused)
            .await
            .assert_status(422)
            .assert_invalid(&["email"]);
    }

    // Whether or not the address is an account's.
    let other = User::factory().create().await?;

    for accepted in [other.email.as_str(), "taylor@example.com"] {
        check(&member, accepted).await.assert_successful_precognition();
    }

    check(&other, "taylor@example.com").await.assert_not_found();

    app.assert_database_count("organization_memberships", 1).await;
    app.assert_database_count("organization_invitations", 1).await;
    mail.assert_nothing_sent();

    Ok(())
}

#[laravel::test]
async fn a_pending_invitation_cannot_be_sent_twice(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    let member = User::factory().create().await?;
    let organization = Organization::factory().with_member(&member).create().await?;

    create!(OrganizationInvitation::factory() { organization: &organization, email: "taylor@example.com" }).await?;

    app.post(memberships(&organization))
        .acting_as(&member)
        .form([("email", "taylor@example.com")])
        .await
        .assert_invalid(&["email"]);

    app.assert_database_count("organization_invitations", 1).await;
    mail.assert_nothing_sent();

    Ok(())
}

#[laravel::test]
async fn an_expired_invitation_is_renewed(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    let member = User::factory().create().await?;
    let organization = Organization::factory().with_member(&member).create().await?;

    let invitation =
        create!(OrganizationInvitation::factory().expired() { organization: &organization, email: "taylor@example.com" })
            .await?;

    app.post(memberships(&organization))
        .acting_as(&member)
        .form([("email", "taylor@example.com")])
        .await
        .assert_redirect();

    app.assert_database_count("organization_invitations", 1).await;
    assert!(!invitation.fresh().await?.expect("the invitation is kept").is_expired());

    mail.assert_queued_times::<InvitedToOrganization>(1);

    Ok(())
}

#[laravel::test]
async fn adding_a_member_needs_an_email(app: Application) -> laravel::Result<()> {
    let member = User::factory().create().await?;
    let organization = Organization::factory().with_member(&member).create().await?;

    app.post(memberships(&organization))
        .acting_as(&member)
        .form([("email", "not an email")])
        .await
        .assert_invalid(&["email"]);

    app.assert_database_count("organization_invitations", 0).await;

    Ok(())
}

#[laravel::test]
async fn members_can_remove_other_members(app: Application) -> laravel::Result<()> {
    let member = User::factory().create().await?;
    let other = User::factory().create().await?;
    let organization = Organization::factory().with_member(&member).create().await?;
    let removed = membership(&organization, &other).await?;

    app.delete(format!("{}/{}", memberships(&organization), removed.id))
        .acting_as(&member)
        .await
        .assert_redirect_to_route(organizations::members::index, &organization);

    app.assert_model_missing(&removed).await;
    app.assert_database_count("organization_memberships", 1).await;

    Ok(())
}

#[laravel::test]
async fn members_can_leave(app: Application) -> laravel::Result<()> {
    let member = User::factory().create().await?;
    let other = User::factory().create().await?;
    let organization = Organization::factory().with_member(&other).create().await?;
    let own = membership(&organization, &member).await?;

    app.delete(format!("{}/{}", memberships(&organization), own.id))
        .acting_as(&member)
        .await
        .assert_redirect_to_route(organizations::index, ());

    app.assert_model_missing(&own).await;

    app.get(format!("/organizations/{}", organization.id))
        .acting_as(&member)
        .await
        .assert_not_found();

    Ok(())
}

/// A product decision: see `TeamMembership`.
#[laravel::test]
async fn whoever_leaves_the_organization_or_is_removed_stays_in_its_teams(app: Application) -> laravel::Result<()> {
    let member = User::factory().create().await?;
    let leaving = User::factory().create().await?;
    let removed = User::factory().create().await?;
    let organization = Organization::factory().with_member(&member).create().await?;
    let team =
        create!(Team::factory().with_member(&leaving).with_member(&removed) { organization: &organization }).await?;

    for (user, by) in [(&leaving, &leaving), (&removed, &member)] {
        let membership = membership(&organization, user).await?;

        app.delete(format!("{}/{}", memberships(&organization), membership.id))
            .acting_as(by)
            .await
            .assert_redirect();
        app.assert_model_missing(&membership).await;

        assert!(team.has_member(user).await?);
        app.get(format!("/teams/{}", team.id)).acting_as(user).await.assert_ok();
    }

    Ok(())
}

#[laravel::test]
async fn the_last_member_cannot_leave(app: Application) -> laravel::Result<()> {
    let member = User::factory().create().await?;
    let organization = Organization::factory().create().await?;
    let own = membership(&organization, &member).await?;

    app.delete(format!("{}/{}", memberships(&organization), own.id))
        .acting_as(&member)
        .await
        .assert_conflict();

    app.assert_model_exists(&own).await;

    Ok(())
}

#[laravel::test]
async fn strangers_cannot_manage_members(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    let member = User::factory().create().await?;
    let other = User::factory().create().await?;
    let stranger = User::factory().create().await?;
    let organization = Organization::factory().with_member(&member).create().await?;
    let target = membership(&organization, &other).await?;

    app.post(memberships(&organization))
        .acting_as(&stranger)
        .form([("email", stranger.email.as_str())])
        .await
        .assert_not_found();

    app.delete(format!("{}/{}", memberships(&organization), target.id))
        .acting_as(&stranger)
        .await
        .assert_not_found();

    app.assert_database_count("organization_memberships", 2).await;
    mail.assert_nothing_sent();

    Ok(())
}

#[laravel::test]
async fn members_cannot_remove_members_of_another_organization(app: Application) -> laravel::Result<()> {
    let member = User::factory().create().await?;
    let other = User::factory().create().await?;
    let organization = Organization::factory().with_member(&member).create().await?;
    let elsewhere = Organization::factory().with_member(&other).create().await?;
    let target = membership(&elsewhere, &member).await?;

    membership(&organization, &other).await?;

    app.delete(format!("{}/{}", memberships(&organization), target.id))
        .acting_as(&member)
        .await
        .assert_not_found();

    app.assert_model_exists(&target).await;

    Ok(())
}

#[laravel::test]
async fn invitations_are_throttled(app: Application) -> laravel::Result<()> {
    let _mail = mail::fake();
    let member = User::factory().create().await?;
    let other = User::factory().create().await?;
    let organization = Organization::factory()
        .with_member(&member)
        .with_member(&other)
        .create()
        .await?;
    let team = create!(Team::factory() { organization: &organization }).await?;

    let invite = |path: String, user: &User, email: &str| app.post(path).acting_as(user).form([("email", email)]);
    let teams = format!("/teams/{}/memberships", team.id);

    for number in 0..5 {
        let email = format!("person{number}@example.com");

        invite(memberships(&organization), &member, &email)
            .await
            .assert_redirect();
        invite(teams.clone(), &member, &email).await.assert_redirect();
    }

    // Organizations and teams share the limit, which is each user's own.
    invite(memberships(&organization), &member, "last@example.com")
        .await
        .assert_too_many_requests();
    invite(teams, &member, "last@example.com")
        .await
        .assert_too_many_requests();
    invite(memberships(&organization), &other, "last@example.com")
        .await
        .assert_redirect();

    assert_eq!(organization.invitations().count().await?, 6);

    Ok(())
}

#[laravel::test]
async fn only_so_many_invitations_wait_at_once(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    let member = User::factory().create().await?;
    let organization = Organization::factory().with_member(&member).create().await?;

    OrganizationInvitation::factory()
        .for_(OrganizationInvitation::organization, &organization)
        .count(MAX_WAITING as usize - 1)
        .create()
        .await?;
    create!(OrganizationInvitation::factory().expired() { organization: &organization }).await?;
    create!(OrganizationInvitation::factory().declined() { organization: &organization }).await?;

    let invite = |email: &str| {
        app.post(memberships(&organization))
            .acting_as(&member)
            .form([("email", email)])
    };

    // Neither one that expired nor one that was declined waits any more.
    invite("taylor@example.com").await.assert_valid(&["email"]);
    invite("jess@example.com").await.assert_invalid(&["email"]);

    // Nor is someone who has an account an exception.
    let confirmed = User::factory().create().await?;
    invite(&confirmed.email).await.assert_invalid(&["email"]);

    mail.assert_queued_times::<InvitedToOrganization>(1);

    Ok(())
}

#[laravel::test]
async fn an_invitation_that_cannot_be_sent_is_not_kept(app: Application) -> laravel::Result<()> {
    let member = User::factory().create().await?;
    // An email can't have such a subject.
    let organization = create!(Organization::factory().with_member(&member) { name: "Acme\nCouncil" }).await?;

    app.post(memberships(&organization))
        .acting_as(&member)
        .form([("email", "taylor@example.com")])
        .await
        .assert_internal_server_error();

    assert_eq!(organization.invitations().count().await?, 0);

    Ok(())
}

#[laravel::test]
async fn a_member_who_is_removed_meanwhile_removes_nobody(app: Application) -> laravel::Result<()> {
    let abigail = User::factory().create().await?;
    let taylor = User::factory().create().await?;
    let third = User::factory().create().await?;
    let organization = Organization::factory().with_member(&third).create().await?;
    let of_abigail = membership(&organization, &abigail).await?;
    let of_taylor = membership(&organization, &taylor).await?;
    let remove = |member: &OrganizationMembership, user| {
        app.delete(format!("{}/{}", memberships(&organization), member.id))
            .acting_as(user)
    };

    // Both are members when they ask, and only one still is once the other is removed.
    let (first, second) = tokio::join!(remove(&of_taylor, &abigail), remove(&of_abigail, &taylor));

    first.assert_redirect();
    second.assert_not_found();

    app.assert_model_missing(&of_taylor).await;
    app.assert_model_exists(&of_abigail).await;

    Ok(())
}
