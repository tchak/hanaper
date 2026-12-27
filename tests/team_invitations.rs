use app::http::handlers::teams;
use app::models::{Invitation, Organization, Team, TeamInvitation, User};
use laravel::model::create;
use laravel::testing::prelude::*;

fn path(team: &Team, invitation: &TeamInvitation) -> String {
    format!("/teams/{}/invitations/{}", team.id, invitation.id)
}

#[laravel::test]
async fn organization_members_can_cancel_an_invitation(app: Application) -> laravel::Result<()> {
    let manager = User::factory().create().await?;
    let organization = Organization::factory().with_member(&manager).create().await?;
    let team = create!(Team::factory() { organization: &organization }).await?;
    let invitation = create!(TeamInvitation::factory() { team: &team }).await?;

    app.delete(path(&team, &invitation))
        .acting_as(&manager)
        .await
        .assert_redirect_to_route(teams::show, &team);

    app.assert_model_missing(&invitation).await;

    Ok(())
}

#[laravel::test]
async fn others_cannot_cancel_an_invitation(app: Application) -> laravel::Result<()> {
    let member = User::factory().create().await?;
    let stranger = User::factory().create().await?;
    let team = Team::factory().with_member(&member).create().await?;
    let invitation = create!(TeamInvitation::factory() { team: &team }).await?;

    app.delete(path(&team, &invitation))
        .acting_as(&member)
        .await
        .assert_forbidden();
    app.delete(path(&team, &invitation))
        .acting_as(&stranger)
        .await
        .assert_not_found();

    app.assert_model_exists(&invitation).await;

    Ok(())
}

#[laravel::test]
async fn an_invitation_to_another_team_cannot_be_cancelled_through_this_one(app: Application) -> laravel::Result<()> {
    let manager = User::factory().create().await?;
    let organization = Organization::factory().with_member(&manager).create().await?;
    let team = create!(Team::factory() { organization: &organization }).await?;
    let invitation = TeamInvitation::factory().create().await?;

    app.delete(path(&team, &invitation))
        .acting_as(&manager)
        .await
        .assert_not_found();

    app.assert_model_exists(&invitation).await;

    Ok(())
}

#[laravel::test]
async fn invited_people_see_their_team_invitations(app: Application) -> laravel::Result<()> {
    let inviter = create!(User::factory() { email: "abigail@example.com" }).await?;
    let taylor = create!(User::factory() { email: "taylor@example.com" }).await?;
    let organization = create!(Organization::factory() { name: "Acme" }).await?;
    let team = create!(Team::factory() { organization: &organization, name: "Rockets" }).await?;

    create!(TeamInvitation::factory() { team: &team, email: "taylor@example.com", invited_by: &inviter }).await?;
    create!(TeamInvitation::factory().declined() { email: "taylor@example.com" }).await?;

    app.get("/teams")
        .acting_as(&taylor)
        .await
        .assert_ok()
        .assert_inertia()
        .has_count("teams", 0)
        .has_count("invitations", 1)
        .equals("invitations.0.team.name", "Rockets")
        .equals("invitations.0.organization", "Acme")
        .equals("invitations.0.invited_by", "abigail@example.com");

    Ok(())
}

#[laravel::test]
async fn invited_people_join_a_team_by_accepting(app: Application) -> laravel::Result<()> {
    let taylor = create!(User::factory() { email: "taylor@example.com" }).await?;
    let team = Team::factory().create().await?;
    let invitation = create!(TeamInvitation::factory() { team: &team, email: "taylor@example.com" }).await?;

    app.post(format!("{}/acceptance", path(&team, &invitation)))
        .acting_as(&taylor)
        .await
        .assert_redirect_to_route(teams::show, &team);

    app.assert_database_has("team_memberships", json!({ "team_id": team.id, "user_id": taylor.id }))
        .await;
    // Joining a team doesn't make someone a member of its organization.
    app.assert_database_count("organization_memberships", 0).await;
    app.assert_model_missing(&invitation).await;

    Ok(())
}

#[laravel::test]
async fn invited_people_can_decline_a_team(app: Application) -> laravel::Result<()> {
    let taylor = create!(User::factory() { email: "taylor@example.com" }).await?;
    let stranger = User::factory().create().await?;
    let team = Team::factory().create().await?;
    let invitation = create!(TeamInvitation::factory() { team: &team, email: "taylor@example.com" }).await?;

    app.post(format!("{}/rejection", path(&team, &invitation)))
        .acting_as(&stranger)
        .await
        .assert_not_found();

    app.post(format!("{}/rejection", path(&team, &invitation)))
        .acting_as(&taylor)
        .await
        .assert_redirect_to_route(teams::index, ());

    assert!(invitation.fresh().await?.expect("the invitation is kept").is_declined());
    app.assert_database_count("team_memberships", 0).await;

    Ok(())
}

#[laravel::test]
async fn a_declined_invitation_cannot_be_cancelled_until_it_expires(app: Application) -> laravel::Result<()> {
    let manager = User::factory().create().await?;
    let organization = Organization::factory().with_member(&manager).create().await?;
    let team = create!(Team::factory() { organization: &organization }).await?;
    let invitation = create!(TeamInvitation::factory().declined() { team: &team }).await?;
    let cancel = || app.delete(path(&team, &invitation)).acting_as(&manager);

    // It is what keeps the person from being invited again.
    cancel().await.assert_conflict();
    app.assert_model_exists(&invitation).await;

    app.travel(8.days());
    cancel().await.assert_redirect();
    app.assert_model_missing(&invitation).await;

    Ok(())
}

#[laravel::test]
async fn an_invitation_that_no_longer_waits_cannot_be_answered(app: Application) -> laravel::Result<()> {
    let taylor = create!(User::factory() { email: "taylor@example.com" }).await?;
    let rockets = Team::factory().create().await?;
    let probes = Team::factory().create().await?;
    let expired = create!(TeamInvitation::factory().expired() { team: &rockets, email: "taylor@example.com" }).await?;
    let declined = create!(TeamInvitation::factory().declined() { team: &probes, email: "taylor@example.com" }).await?;

    for (team, invitation) in [(&rockets, &expired), (&probes, &declined)] {
        app.post(format!("{}/acceptance", path(team, invitation)))
            .acting_as(&taylor)
            .await
            .assert_forbidden();
        app.post(format!("{}/rejection", path(team, invitation)))
            .acting_as(&taylor)
            .await
            .assert_forbidden();
    }

    app.assert_database_count("team_memberships", 0).await;

    Ok(())
}

#[laravel::test]
async fn an_invitation_to_another_team_cannot_be_answered_through_this_one(app: Application) -> laravel::Result<()> {
    let taylor = create!(User::factory() { email: "taylor@example.com" }).await?;
    let team = Team::factory().create().await?;
    let invitation = create!(TeamInvitation::factory() { email: "taylor@example.com" }).await?;

    app.post(format!("{}/acceptance", path(&team, &invitation)))
        .acting_as(&taylor)
        .await
        .assert_not_found();
    app.post(format!("{}/rejection", path(&team, &invitation)))
        .acting_as(&taylor)
        .await
        .assert_not_found();

    app.assert_database_count("team_memberships", 0).await;
    assert!(invitation.fresh().await?.expect("the invitation is kept").is_waiting());

    Ok(())
}
