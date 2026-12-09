use app::http::handlers::{organizations, sessions};
use app::models::{Organization, User};
use laravel::model::create;
use laravel::testing::prelude::*;

#[laravel::test]
async fn guests_are_sent_to_the_signin_page(app: Application) -> laravel::Result<()> {
    let signin = route!(sessions::create)?;

    app.get("/organizations").await.assert_redirect_to(&signin);
    app.get("/organizations/create").await.assert_redirect_to(&signin);
    app.post("/organizations")
        .form([("name", "Acme")])
        .await
        .assert_redirect_to(&signin);

    app.assert_database_count("organizations", 0).await;

    Ok(())
}

#[laravel::test]
async fn users_see_only_the_organizations_they_belong_to(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let stranger = User::factory().create().await?;

    create!(Organization::factory().with_member(&user) { name: "Zenith" }).await?;
    create!(Organization::factory().with_member(&user) { name: "Acme", description: "Anvils and rockets." }).await?;
    create!(Organization::factory().with_member(&stranger) { name: "Initech" }).await?;

    app.get("/organizations")
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Organizations/Index")
        .has_count("organizations", 2)
        .equals("organizations.0.name", "Acme")
        .equals("organizations.0.description", "Anvils and rockets.")
        .equals("organizations.1.name", "Zenith");

    Ok(())
}

#[laravel::test]
async fn the_new_organization_page_renders(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    app.get("/organizations/create")
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Organizations/Create");

    Ok(())
}

#[laravel::test]
async fn users_become_the_first_member_of_the_organizations_they_create(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    app.post("/organizations")
        .acting_as(&user)
        .form([("name", "Acme"), ("description", "Anvils and rockets.")])
        .await
        .assert_redirect_to(route!(organizations::index)?);

    let organization = Organization::first_where(Organization::name.eq("Acme"))
        .await?
        .expect("the organization is created");

    assert_eq!(organization.description.as_deref(), Some("Anvils and rockets."));

    app.assert_database_count("organization_memberships", 1).await;
    app.assert_database_has(
        "organization_memberships",
        json!({ "organization_id": organization.id, "user_id": user.id }),
    )
    .await;

    Ok(())
}

#[laravel::test]
async fn an_organization_does_not_need_a_description(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    app.post("/organizations")
        .acting_as(&user)
        .form([("name", "Acme"), ("description", "")])
        .await
        .assert_redirect_to(route!(organizations::index)?);

    app.assert_database_has("organizations", json!({ "name": "Acme", "description": null }))
        .await;

    Ok(())
}

#[laravel::test]
async fn an_organization_needs_a_name(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    app.post("/organizations")
        .acting_as(&user)
        .form([("name", ""), ("description", "Anvils and rockets.")])
        .await
        .assert_invalid(&["name"]);

    app.assert_database_count("organizations", 0).await;

    Ok(())
}
