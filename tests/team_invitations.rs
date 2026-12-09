use app::http::handlers::teams;
use app::models::{Organization, Team, TeamInvitation, User};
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
        .assert_redirect_to(route!(teams::show, &team)?);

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
