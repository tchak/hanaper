use app::http::handlers::{organizations, sessions};
use app::models::{Organization, OrganizationInvitation, User};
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
    let user = User::factory().creator().create().await?;

    app.get("/organizations/create")
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Organizations/Create");

    Ok(())
}

#[laravel::test]
async fn a_name_holds_no_web_address(app: Application) -> laravel::Result<()> {
    let user = User::factory().creator().create().await?;

    for name in ["Sign in at https://evil.example", "WWW.evil.example"] {
        app.post("/organizations")
            .acting_as(&user)
            .form([("name", name)])
            .await
            .assert_invalid(&["name"]);
    }

    app.assert_database_count("organizations", 0).await;

    Ok(())
}

#[laravel::test]
async fn users_become_the_first_member_of_the_organizations_they_create(app: Application) -> laravel::Result<()> {
    let user = User::factory().creator().create().await?;

    app.post("/organizations")
        .acting_as(&user)
        .form([("name", "Acme"), ("description", "Anvils and rockets.")])
        .await
        .assert_redirect_to_route(organizations::index, ());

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
    let user = User::factory().creator().create().await?;

    app.post("/organizations")
        .acting_as(&user)
        .form([("name", "Acme"), ("description", "")])
        .await
        .assert_redirect_to_route(organizations::index, ());

    app.assert_database_has("organizations", json!({ "name": "Acme", "description": null }))
        .await;

    Ok(())
}

#[laravel::test]
async fn an_organization_needs_a_name(app: Application) -> laravel::Result<()> {
    let user = User::factory().creator().create().await?;

    app.post("/organizations")
        .acting_as(&user)
        .form([("name", ""), ("description", "Anvils and rockets.")])
        .await
        .assert_invalid(&["name"]);

    app.assert_database_count("organizations", 0).await;

    Ok(())
}

#[laravel::test]
async fn members_see_the_members_and_invitations_of_an_organization(app: Application) -> laravel::Result<()> {
    let user = create!(User::factory() { email: "taylor@example.com" }).await?;
    let organization =
        create!(Organization::factory().with_member(&user) { name: "Acme", description: "Anvils and rockets." })
            .await?;

    create!(OrganizationInvitation::factory() { organization: &organization, email: "abigail@example.com" }).await?;
    create!(OrganizationInvitation::factory().expired() { organization: &organization, email: "zoe@example.com" })
        .await?;

    // The organization's main page lists its repositories and leaves its people to another page.
    app.get(format!("/organizations/{}", organization.id))
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Organizations/Show")
        .equals("organization.name", "Acme")
        .equals("organization.description", "Anvils and rockets.")
        .has_count("repositories", 0)
        .missing("members")
        .missing("invitations")
        .missing("teams");

    app.get(format!("/organizations/{}/members", organization.id))
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Organizations/Members")
        .equals("organization.name", "Acme")
        .has_count("members", 1)
        .equals("members.0.email", "taylor@example.com")
        .equals("members.0.user_id", user.id)
        .missing("members.0.user")
        .has_count("invitations", 2)
        .equals("invitations.0.email", "abigail@example.com")
        .equals("invitations.0.expired", false)
        .equals("invitations.1.email", "zoe@example.com")
        .equals("invitations.1.expired", true);

    Ok(())
}

#[laravel::test]
async fn strangers_cannot_see_or_change_an_organization(app: Application) -> laravel::Result<()> {
    let stranger = User::factory().create().await?;
    let organization = create!(Organization::factory() { name: "Acme" }).await?;
    let path = format!("/organizations/{}", organization.id);

    app.get(&path).acting_as(&stranger).await.assert_not_found();
    app.get(format!("{path}/teams"))
        .acting_as(&stranger)
        .await
        .assert_not_found();
    app.get(format!("{path}/members"))
        .acting_as(&stranger)
        .await
        .assert_not_found();
    app.get(format!("{path}/edit"))
        .acting_as(&stranger)
        .await
        .assert_not_found();
    app.patch(&path)
        .acting_as(&stranger)
        .form([("name", "Initech")])
        .await
        .assert_not_found();

    app.assert_database_has("organizations", json!({ "name": "Acme" }))
        .await;

    Ok(())
}

#[laravel::test]
async fn members_can_rename_and_describe_an_organization(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let organization = create!(Organization::factory().with_member(&user) { name: "Acme" }).await?;
    let path = format!("/organizations/{}", organization.id);

    app.get(format!("{path}/edit"))
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Organizations/Edit")
        .equals("organization.name", "Acme");

    app.patch(&path)
        .acting_as(&user)
        .form([
            ("name", "Acme Corporation"),
            ("description", "Anvils, rockets and giant magnets."),
        ])
        .await
        .assert_redirect_to_route(organizations::show, &organization);

    app.assert_database_has(
        "organizations",
        json!({
            "id": organization.id,
            "name": "Acme Corporation",
            "description": "Anvils, rockets and giant magnets.",
        }),
    )
    .await;

    app.patch(&path)
        .acting_as(&user)
        .form([("name", "Acme Corporation"), ("description", "")])
        .await
        .assert_redirect();

    app.assert_database_has("organizations", json!({ "id": organization.id, "description": null }))
        .await;

    app.patch(&path)
        .acting_as(&user)
        .form([("name", "")])
        .await
        .assert_invalid(&["name"]);

    Ok(())
}

#[laravel::test]
async fn a_name_is_visible_and_on_one_line(app: Application) -> laravel::Result<()> {
    let user = User::factory().creator().create().await?;
    let create = |name: &str| app.post("/organizations").acting_as(&user).form([("name", name)]);

    for name in [
        "Acme\nCouncil",
        "Acme\tCouncil",
        "Acme\u{2028}Council",
        "Acme\u{202e}Council",
        "\u{200b}",
        "\u{3164}",
    ] {
        create(name).await.assert_invalid(&["name"]);
    }

    for name in ["Mairie d’Évry", "بلدية", "👩‍👩‍👧 Family"] {
        create(name).await.assert_valid(&["name"]);
    }

    app.assert_database_count("organizations", 3).await;

    Ok(())
}
