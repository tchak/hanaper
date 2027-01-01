use app::http::Notice;
use app::mail::{OrganizationsAllowed, OrganizationsRefused};
use app::models::{AccountEventKind, CreatorRequest, Organization, User};
use laravel::mail;
use laravel::model::create;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;

fn account(user: &User) -> String {
    format!("/admin/users/{}", user.id)
}

async fn fresh(user: &User) -> laravel::Result<User> {
    Ok(user.fresh().await?.expect("the user exists"))
}

async fn ask(app: &Application, user: &User, message: &str) -> TestResponse {
    app.post("/creator-request")
        .acting_as(user)
        .form([("message", message)])
        .await
}

#[laravel::test]
async fn creating_an_organisation_takes_the_word_of_an_administrator(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let creator = User::factory().creator().create().await?;

    app.get("/organizations/create")
        .acting_as(&user)
        .await
        .assert_redirect_to("/creator-request/create");
    app.post("/organizations")
        .acting_as(&user)
        .form([("name", "Grants")])
        .await
        .assert_forbidden();

    assert_eq!(Organization::query().count().await?, 0);

    app.get("/organizations/create")
        .acting_as(&creator)
        .await
        .assert_inertia()
        .component("Organizations/Create");
    app.post("/organizations")
        .acting_as(&creator)
        .form([("name", "Grants")])
        .await
        .assert_redirect_to("/organizations");

    assert_eq!(Organization::query().count().await?, 1);

    Ok(())
}

#[laravel::test]
async fn joining_an_organisation_takes_no_approval(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let organization = Organization::factory().with_member(&user).create().await?;

    app.get(format!("/organizations/{}", organization.id))
        .acting_as(&user)
        .await
        .assert_ok();

    Ok(())
}

#[laravel::test]
async fn a_user_asks_once_to_create_organisations(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    app.get("/creator-request/create")
        .acting_as(&user)
        .await
        .assert_inertia()
        .component("Organizations/CreatorRequest")
        .equals("waiting", ())
        .equals("refused", ());

    ask(&app, &user, "").await.assert_invalid(&["message"]);

    app.post("/creator-request")
        .acting_as(&user)
        .form([("message", "We run the grants of the city.")])
        .follow_redirects()
        .await
        .assert_inertia()
        .component("Organizations/CreatorRequest")
        .flash("notice", Notice::CreatorRequestSent);
    ask(&app, &user, "Again")
        .await
        .assert_redirect_to("/creator-request/create");

    let requests = user.creator_requests().get().await?;

    assert_eq!(requests.len(), 1);
    assert_eq!(requests[0].message, "We run the grants of the city.");

    app.get("/creator-request/create")
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("waiting.message", "We run the grants of the city.");

    Ok(())
}

#[laravel::test]
async fn a_user_who_may_create_organisations_has_nothing_to_ask(app: Application) -> laravel::Result<()> {
    let creator = User::factory().creator().create().await?;

    app.get("/creator-request/create")
        .acting_as(&creator)
        .await
        .assert_redirect_to("/organizations/create");

    ask(&app, &creator, "More").await.assert_redirect();

    assert_eq!(CreatorRequest::query().count().await?, 0);

    Ok(())
}

#[laravel::test]
async fn an_administrator_accepts_a_request(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    let administrator = User::factory().administrator().create().await?;
    let user = User::factory().create().await?;

    ask(&app, &user, "We run the grants of the city.").await;

    app.get("/admin/users?only=requesting")
        .acting_as(&administrator)
        .await
        .assert_inertia()
        .equals("users.total", 1)
        .equals("users.data.0.id", user.id)
        .equals("users.data.0.is_requesting", true)
        .equals("requesting", 1);
    app.get(account(&user))
        .acting_as(&administrator)
        .await
        .assert_inertia()
        .equals("request.message", "We run the grants of the city.");

    app.post(format!("{}/creator", account(&user)))
        .acting_as(&administrator)
        .follow_redirects()
        .await
        .assert_inertia()
        .flash("notice", Notice::CreatorAdded);

    let user = fresh(&user).await?;
    let request = user.creator_requests().first_or_fail().await?;
    let events = user.account_events().get().await?;

    assert!(user.may_create_organizations());
    assert!(request.answered_at.is_some());
    assert_eq!(request.answered_by_id, Some(administrator.id));
    assert_eq!(request.refusal, None);
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].kind, AccountEventKind::CreatorAdded);
    assert_eq!(events[0].administrator_id, Some(administrator.id));
    mail.assert_queued_to::<OrganizationsAllowed>(&user.email);

    app.get(account(&user))
        .acting_as(&administrator)
        .await
        .assert_inertia()
        .equals("request", ());

    Ok(())
}

#[laravel::test]
async fn an_administrator_refuses_a_request_for_a_reason(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    let administrator = User::factory().administrator().create().await?;
    let user = User::factory().create().await?;

    ask(&app, &user, "Let me in").await;

    app.delete(format!("{}/creator-request", account(&user)))
        .acting_as(&administrator)
        .await
        .assert_invalid(&["reason"]);
    app.delete(format!("{}/creator-request", account(&user)))
        .acting_as(&administrator)
        .form([("reason", "Tell us who you are.\nAnd what for.")])
        .follow_redirects()
        .await
        .assert_inertia()
        .flash("notice", Notice::CreatorRequestRefused);

    let user = fresh(&user).await?;
    let events = user.account_events().get().await?;

    assert!(!user.may_create_organizations());
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].kind, AccountEventKind::CreatorRefused);
    assert_eq!(events[0].reason.as_deref(), Some("Tell us who you are.\nAnd what for."));
    mail.assert_queued_where::<OrganizationsRefused>(|queued| {
        queued.has_to(&user.email)
            && queued
                .html()
                .is_some_and(|html| html.contains("Tell us who you are.<br>And what for."))
    });

    app.get("/creator-request/create")
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("waiting", ())
        .equals("refused.reason", "Tell us who you are.\nAnd what for.");

    // Refused, they may ask again.
    ask(&app, &user, "I am the clerk of the city.").await;

    assert_eq!(user.waiting_creator_requests().count().await?, 1);
    assert_eq!(user.creator_requests().count().await?, 2);

    Ok(())
}

#[laravel::test]
async fn a_refusal_is_forgotten_once_an_administrator_let_the_user(app: Application) -> laravel::Result<()> {
    let administrator = User::factory().administrator().create().await?;
    let mut user = User::factory().create().await?;

    // Let and stopped before they are refused, which changes nothing of the refusal.
    user.allow_organizations(&administrator).await?;
    user.disallow_organizations(&administrator).await?;
    user.ask_to_create_organizations("Let me in").await?;
    user.refuse_organizations(&administrator, "Tell us who you are.")
        .await?;

    app.get("/creator-request/create")
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("refused.reason", "Tell us who you are.");

    user.allow_organizations(&administrator).await?;
    user.disallow_organizations(&administrator).await?;

    app.get("/creator-request/create")
        .acting_as(&user)
        .await
        .assert_inertia()
        .component("Organizations/CreatorRequest")
        .equals("refused", ());

    Ok(())
}

#[laravel::test]
async fn a_user_stopped_meanwhile_creates_no_organisation(app: Application) -> laravel::Result<()> {
    let administrator = User::factory().administrator().create().await?;
    let creator = User::factory().creator().create().await?;

    // Stopped once the request loaded the user, who could still create one then.
    creator.clone().disallow_organizations(&administrator).await?;

    app.post("/organizations")
        .acting_as(&creator)
        .form([("name", "Grants")])
        .await
        .assert_forbidden();

    assert_eq!(Organization::query().count().await?, 0);

    Ok(())
}

#[laravel::test]
async fn there_is_nothing_to_refuse_without_a_request(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    let administrator = User::factory().administrator().create().await?;
    let user = User::factory().create().await?;

    app.delete(format!("{}/creator-request", account(&user)))
        .acting_as(&administrator)
        .form([("reason", "No")])
        .await
        .assert_redirect_to(account(&user));

    assert!(user.account_events().get().await?.is_empty());
    assert!(mail.queued::<OrganizationsRefused>().is_empty());

    Ok(())
}

#[laravel::test]
async fn an_administrator_lets_a_user_create_organisations_unasked_and_takes_it_back(
    app: Application,
) -> laravel::Result<()> {
    let mail = mail::fake();
    let administrator = User::factory().administrator().create().await?;
    let user = User::factory().create().await?;
    let url = format!("{}/creator", account(&user));

    app.post(&url).acting_as(&administrator).await.assert_redirect();
    app.post(&url).acting_as(&administrator).await.assert_redirect();

    assert!(fresh(&user).await?.may_create_organizations());
    assert_eq!(mail.queued::<OrganizationsAllowed>().len(), 1);

    let organization = create!(Organization::factory().with_member(&user) { created_by_id: user.id }).await?;

    app.delete(&url)
        .acting_as(&administrator)
        .follow_redirects()
        .await
        .assert_inertia()
        .flash("notice", Notice::CreatorRemoved);

    let user = fresh(&user).await?;
    let kinds: Vec<_> = user
        .account_events()
        .order_by(app::models::AccountEvent::created_at)
        .order_by(app::models::AccountEvent::id)
        .pluck(app::models::AccountEvent::kind)
        .await?;

    assert!(!user.may_create_organizations());
    assert_eq!(
        kinds,
        [AccountEventKind::CreatorAdded, AccountEventKind::CreatorRemoved]
    );
    assert!(organization.fresh().await?.is_some());

    Ok(())
}

#[laravel::test]
async fn only_administrators_decide_who_creates_organisations(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let other = User::factory().create().await?;

    ask(&app, &other, "Let me in").await;

    app.post(format!("{}/creator", account(&other)))
        .acting_as(&user)
        .await
        .assert_not_found();
    app.post(format!("{}/creator", account(&user)))
        .acting_as(&user)
        .await
        .assert_not_found();
    app.delete(format!("{}/creator-request", account(&other)))
        .acting_as(&user)
        .form([("reason", "No")])
        .await
        .assert_not_found();

    assert!(!fresh(&other).await?.may_create_organizations());
    assert!(!fresh(&user).await?.may_create_organizations());
    assert_eq!(other.waiting_creator_requests().count().await?, 1);

    Ok(())
}
