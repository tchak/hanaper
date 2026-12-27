use app::http::Notice;
use app::http::handlers::teams;
use app::mail::InvitedToTeam;
use app::models::invitation::MAX_WAITING;
use app::models::{Invitation, Organization, Team, TeamInvitation, TeamMembership, User};
use laravel::mail;
use laravel::model::create;
use laravel::testing::prelude::*;

/// A team named Rockets in an organization named Acme, which `manager` belongs to.
async fn team_managed_by(manager: &User) -> laravel::Result<Team> {
    let organization = create!(Organization::factory().with_member(manager) { name: "Acme" }).await?;

    create!(Team::factory() { organization: &organization, name: "Rockets" }).await
}

fn memberships(team: &Team) -> String {
    format!("/teams/{}/memberships", team.id)
}

#[laravel::test]
async fn people_with_an_account_are_invited_too(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    let manager = create!(User::factory() { email: "abigail@example.com" }).await?;
    let team = team_managed_by(&manager).await?;

    create!(User::factory() { email: "taylor@example.com" }).await?;

    app.post(memberships(&team))
        .acting_as(&manager)
        .form([("email", "Taylor@Example.com")])
        .from(&format!("/teams/{}", team.id))
        .follow_redirects()
        .await
        .assert_ok()
        .assert_inertia()
        .component("Teams/Show")
        .has_count("members", 0)
        .has_count("invitations", 1)
        .flash("notice", Notice::MemberInvited);

    app.assert_database_has(
        "team_invitations",
        json!({ "team_id": team.id, "email": "taylor@example.com", "invited_by_id": manager.id }),
    )
    .await;

    // They answer it once they are signed in.
    mail.assert_queued_where::<InvitedToTeam>(|queued| {
        queued.has_to("taylor@example.com")
            && queued.subject() == "You've been invited to join the Rockets team"
            && queued.mailable().organization == "Acme"
            && queued.mailable().url == route!(teams::index).unwrap()
            && queued.html().is_some_and(|html| html.contains("abigail@example.com"))
    });

    Ok(())
}

#[laravel::test]
async fn people_without_an_account_are_invited(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    let manager = User::factory().create().await?;
    let team = team_managed_by(&manager).await?;

    app.post(memberships(&team))
        .acting_as(&manager)
        .form([("email", "Taylor@Example.com")])
        .from(&format!("/teams/{}", team.id))
        .follow_redirects()
        .await
        .assert_ok()
        .assert_inertia()
        .has_count("members", 0)
        .has_count("invitations", 1)
        .equals("invitations.0.email", "taylor@example.com")
        .flash("notice", Notice::MemberInvited);

    let invitation = TeamInvitation::first_where(TeamInvitation::email.eq("taylor@example.com"))
        .await?
        .expect("the invitation is created with a lowercased email");

    assert_eq!(invitation.team_id, team.id);
    assert!(!invitation.is_expired());

    app.travel(8.days());
    assert!(invitation.is_expired());

    mail.assert_queued_where::<InvitedToTeam>(|queued| {
        queued.has_to("taylor@example.com")
            && queued.subject() == "You've been invited to join the Rockets team"
            && queued
                .html()
                .is_some_and(|html| html.contains("/signup") && html.contains("Acme"))
    });

    Ok(())
}

#[laravel::test]
async fn unverified_users_are_sent_to_their_invitations(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    let manager = User::factory().create().await?;
    let team = team_managed_by(&manager).await?;

    create!(User::factory().unverified() { email: "taylor@example.com" }).await?;

    app.post(memberships(&team))
        .acting_as(&manager)
        .form([("email", "taylor@example.com")])
        .await
        .assert_redirect();

    app.assert_database_count("team_memberships", 0).await;
    app.assert_database_has(
        "team_invitations",
        json!({ "team_id": team.id, "email": "taylor@example.com" }),
    )
    .await;

    mail.assert_queued_where::<InvitedToTeam>(|queued| {
        queued.has_to("taylor@example.com") && queued.mailable().url == route!(teams::index).unwrap()
    });

    Ok(())
}

#[laravel::test]
async fn members_cannot_be_added_twice(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    let manager = User::factory().create().await?;
    let team = team_managed_by(&manager).await?;
    let taylor = User::factory().create().await?;

    create!(TeamMembership::factory() { team: &team, user: &taylor }).await?;

    app.post(memberships(&team))
        .acting_as(&manager)
        .form([("email", taylor.email.as_str())])
        .await
        .assert_invalid(&["email"]);

    app.assert_database_count("team_memberships", 1).await;
    mail.assert_nothing_sent();

    Ok(())
}

#[laravel::test]
async fn the_address_of_a_new_member_is_checked_as_it_is_typed(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    let member = User::factory().create().await?;
    let manager = User::factory().create().await?;
    let team = team_managed_by(&manager).await?;
    create!(TeamMembership::factory() { team: &team, user: &member }).await?;
    create!(TeamInvitation::factory() { team: &team, email: "invited@example.com" }).await?;

    let check = |user: &User, email: &str| {
        app.post(memberships(&team))
            .precognitive()
            .header("Precognition-Validate-Only", "email")
            .acting_as(user)
            .json(json!({ "email": email }))
    };

    for refused in [member.email.as_str(), "invited@example.com"] {
        check(&manager, refused)
            .await
            .assert_status(422)
            .assert_invalid(&["email"]);
    }

    // Whether or not the address is an account's.
    let other = User::factory().create().await?;

    for accepted in [other.email.as_str(), "taylor@example.com"] {
        check(&manager, accepted).await.assert_successful_precognition();
    }

    check(&other, "taylor@example.com").await.assert_not_found();

    app.assert_database_count("team_memberships", 1).await;
    app.assert_database_count("team_invitations", 1).await;
    mail.assert_nothing_sent();

    Ok(())
}

#[laravel::test]
async fn a_pending_invitation_cannot_be_sent_twice_but_an_expired_one_is_renewed(
    app: Application,
) -> laravel::Result<()> {
    let mail = mail::fake();
    let manager = User::factory().create().await?;
    let team = team_managed_by(&manager).await?;

    create!(TeamInvitation::factory() { team: &team, email: "taylor@example.com" }).await?;
    let expired = create!(TeamInvitation::factory().expired() { team: &team, email: "abigail@example.com" }).await?;

    app.post(memberships(&team))
        .acting_as(&manager)
        .form([("email", "taylor@example.com")])
        .await
        .assert_invalid(&["email"]);

    mail.assert_nothing_sent();

    app.post(memberships(&team))
        .acting_as(&manager)
        .form([("email", "abigail@example.com")])
        .await
        .assert_redirect();

    app.assert_database_count("team_invitations", 2).await;
    assert!(!expired.fresh().await?.expect("the invitation is kept").is_expired());

    mail.assert_queued_times::<InvitedToTeam>(1);

    Ok(())
}

#[laravel::test]
async fn organization_members_can_remove_team_members(app: Application) -> laravel::Result<()> {
    let manager = User::factory().create().await?;
    let team = team_managed_by(&manager).await?;
    let only = create!(TeamMembership::factory() { team: &team }).await?;

    app.delete(format!("{}/{}", memberships(&team), only.id))
        .acting_as(&manager)
        .await
        .assert_redirect_to_route(teams::show, &team);

    // Unlike an organization, a team may be left without members.
    app.assert_database_count("team_memberships", 0).await;

    Ok(())
}

#[laravel::test]
async fn team_members_can_leave(app: Application) -> laravel::Result<()> {
    let member = User::factory().create().await?;
    let team = Team::factory().create().await?;
    let own = create!(TeamMembership::factory() { team: &team, user: &member }).await?;
    let other = create!(TeamMembership::factory() { team: &team }).await?;

    app.delete(format!("{}/{}", memberships(&team), own.id))
        .acting_as(&member)
        .follow_redirects()
        .await
        .assert_ok()
        .assert_inertia()
        .component("Teams/Index")
        .has_count("teams", 0)
        .flash("notice", Notice::TeamLeft);

    app.assert_model_missing(&own).await;
    app.assert_model_exists(&other).await;

    Ok(())
}

#[laravel::test]
async fn team_members_cannot_manage_members(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    let member = User::factory().create().await?;
    let team = Team::factory().create().await?;
    let own = create!(TeamMembership::factory() { team: &team, user: &member }).await?;
    let other = create!(TeamMembership::factory() { team: &team }).await?;

    app.post(memberships(&team))
        .acting_as(&member)
        .form([("email", "taylor@example.com")])
        .await
        .assert_forbidden();

    app.delete(format!("{}/{}", memberships(&team), other.id))
        .acting_as(&member)
        .await
        .assert_forbidden();

    app.assert_model_exists(&own).await;
    app.assert_model_exists(&other).await;
    app.assert_database_count("team_invitations", 0).await;
    mail.assert_nothing_sent();

    Ok(())
}

#[laravel::test]
async fn strangers_cannot_manage_members(app: Application) -> laravel::Result<()> {
    let stranger = User::factory().create().await?;
    let team = Team::factory().create().await?;
    let membership = create!(TeamMembership::factory() { team: &team }).await?;

    app.post(memberships(&team))
        .acting_as(&stranger)
        .form([("email", stranger.email.as_str())])
        .await
        .assert_not_found();
    app.delete(format!("{}/{}", memberships(&team), membership.id))
        .acting_as(&stranger)
        .await
        .assert_not_found();

    app.assert_database_count("team_memberships", 1).await;

    Ok(())
}

#[laravel::test]
async fn members_of_another_team_cannot_be_removed_through_this_one(app: Application) -> laravel::Result<()> {
    let manager = User::factory().create().await?;
    let team = team_managed_by(&manager).await?;
    let elsewhere = TeamMembership::factory().create().await?;

    app.delete(format!("{}/{}", memberships(&team), elsewhere.id))
        .acting_as(&manager)
        .await
        .assert_not_found();

    app.assert_model_exists(&elsewhere).await;

    Ok(())
}

#[laravel::test]
async fn a_declined_invitation_is_not_sent_again_until_it_expires(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    let manager = User::factory().create().await?;
    let team = team_managed_by(&manager).await?;
    let invitation = create!(TeamInvitation::factory().declined() { team: &team, email: "taylor@example.com" }).await?;

    let invite = || {
        app.post(memberships(&team))
            .acting_as(&manager)
            .form([("email", "taylor@example.com")])
    };

    invite().await.assert_invalid(&["email"]);
    mail.assert_nothing_sent();

    app.travel(8.days());

    invite().await.assert_valid(&["email"]);

    let renewed = invitation.fresh().await?.expect("the invitation is kept");

    assert!(renewed.is_waiting());
    assert_eq!(renewed.invited_by_id, Some(manager.id));
    mail.assert_queued_times::<InvitedToTeam>(1);

    Ok(())
}

#[laravel::test]
async fn only_so_many_invitations_wait_at_once(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    let manager = User::factory().create().await?;
    let team = team_managed_by(&manager).await?;

    TeamInvitation::factory()
        .for_(TeamInvitation::team, &team)
        .count(MAX_WAITING as usize - 1)
        .create()
        .await?;
    create!(TeamInvitation::factory().expired() { team: &team }).await?;
    create!(TeamInvitation::factory().declined() { team: &team }).await?;

    let invite = |email: &str| {
        app.post(memberships(&team))
            .acting_as(&manager)
            .form([("email", email)])
    };

    // Neither one that expired nor one that was declined waits any more.
    invite("taylor@example.com").await.assert_valid(&["email"]);
    invite("jess@example.com").await.assert_invalid(&["email"]);

    mail.assert_queued_times::<InvitedToTeam>(1);

    Ok(())
}
