use app::http::handlers::organizations;
use app::models::{Organization, OrganizationInvitation, User};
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
        .assert_redirect_to(route!(organizations::members::index, &organization)?);

    app.assert_model_missing(&invitation).await;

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
