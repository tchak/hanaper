use app::http::handlers::applications;
use app::mail::PasskeyAdded;
use app::models::{Passkey, User};
use laravel::mail;
use laravel::model::create;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use serde_json::Value;
use webauthn_authenticator_rs::WebauthnAuthenticator;
use webauthn_authenticator_rs::softpasskey::SoftPasskey;
use webauthn_rs::prelude::{CreationChallengeResponse, RequestChallengeResponse, Url};

/// What stands in for a phone or a password manager: it creates passkeys and signs with them.
///
/// It can't keep who a passkey is for, as the authenticators the application asks for do. So the
/// tests don't ask it to, and name the passkey and its user for it on sign-in. Neither is part of
/// what a passkey signs: the application checks the signatures just the same.
struct Authenticator {
    device: SoftPasskey,
    origin: Url,
}

impl Authenticator {
    fn new() -> Self {
        Self {
            device: SoftPasskey::new(true),
            origin: Url::parse(&laravel::config().app.url).expect("APP_URL is a URL"),
        }
    }

    /// Answers the options the application gives to create a passkey.
    fn create(&mut self, mut options: Value) -> Value {
        options["authenticatorSelection"]["requireResidentKey"] = json!(false);

        let options: CreationChallengeResponse =
            serde_json::from_value(json!({ "publicKey": options })).expect("the options are well formed");
        let credential = self
            .device
            .do_registration(self.origin.clone(), options)
            .expect("the passkey is created");

        serde_json::to_value(credential).unwrap()
    }

    /// Answers the options the application gives to sign in, with the passkey of that id, as the
    /// passkey of that user.
    fn sign(&mut self, mut options: Value, credential_id: &Value, user: &User) -> Value {
        options["allowCredentials"] = json!([{ "type": "public-key", "id": credential_id }]);

        let options: RequestChallengeResponse =
            serde_json::from_value(json!({ "publicKey": options })).expect("the options are well formed");
        let mut credential = serde_json::to_value(
            self.device
                .do_authentication(self.origin.clone(), options)
                .expect("the passkey signs"),
        )
        .unwrap();

        credential["response"]["userHandle"] = json!(Passkey::encode_id(user.id.as_bytes()));

        credential
    }
}

/// Signs the user in with their password. The response carries the session's cookie.
async fn sign_in(app: &Application, user: &User) -> TestResponse {
    let response = app
        .post("/signin")
        .form([("email", user.email.as_str()), ("password", "password")])
        .await;

    response.assert_redirect();

    response
}

/// Gives the password again, which is what lets a session add a passkey.
async fn confirm_password(app: &Application, session: &TestResponse) -> TestResponse {
    let response = app
        .post("/profile/password-confirmation")
        .with_cookies_from(session)
        .form([("current_password", "password")])
        .await;

    response.assert_redirect();

    response
}

/// Adds a passkey to the account of the session, as the browser does: it asks for options, has the
/// authenticator answer them, and sends the answer. Returns the answer, which holds the passkey's id.
async fn add_passkey(
    app: &Application,
    authenticator: &mut Authenticator,
    session: &TestResponse,
    name: &str,
) -> Value {
    let confirmed = confirm_password(app, session).await;
    let options = app.get("/profile/passkeys/options").with_cookies_from(&confirmed).await;

    options.assert_ok();

    let credential = authenticator.create(options.json()["options"].clone());

    app.post("/profile/passkeys")
        .with_cookies_from(&options)
        .json(json!({ "name": name, "credential": credential }))
        .await
        .assert_ok()
        .assert_json(json!({ "name": name }));

    credential
}

/// Signs in with a passkey, as the browser does. Returns the application's last answer.
async fn sign_in_with_passkey(
    app: &Application,
    authenticator: &mut Authenticator,
    credential: &Value,
    user: &User,
) -> TestResponse {
    let options = app.get("/signin/passkey/options").await;

    options.assert_ok();

    let answer = authenticator.sign(options.json()["options"].clone(), &credential["id"], user);

    app.post("/signin/passkey")
        .with_cookies_from(&options)
        .json(json!({ "credential": answer, "remember": false }))
        .await
}

#[laravel::test]
async fn guests_are_sent_to_sign_in(app: Application) -> laravel::Result<()> {
    app.post("/profile/password-confirmation")
        .await
        .assert_redirect_to("/signin");
    app.get("/profile/passkeys/options").await.assert_redirect_to("/signin");
    app.post("/profile/passkeys").await.assert_redirect_to("/signin");
    app.delete("/profile/passkeys/anything")
        .await
        .assert_redirect_to("/signin");

    Ok(())
}

#[laravel::test]
async fn adding_a_passkey_takes_the_password(app: Application) -> laravel::Result<()> {
    let mut authenticator = Authenticator::new();
    let user = User::factory().create().await?;
    let session = sign_in(&app, &user).await;

    // Being signed in isn't enough: someone who got hold of a session mustn't add a way in.
    app.get("/profile/passkeys/options")
        .with_cookies_from(&session)
        .await
        .assert_forbidden();

    app.post("/profile/password-confirmation")
        .with_cookies_from(&session)
        .form([("current_password", "not-my-password")])
        .await
        .assert_invalid(&["current_password"]);
    app.get("/profile/passkeys/options")
        .with_cookies_from(&session)
        .await
        .assert_forbidden();

    let confirmed = confirm_password(&app, &session).await;
    let options = app.get("/profile/passkeys/options").with_cookies_from(&confirmed).await;

    options
        .assert_ok()
        .assert_json_path("options.rp.id", "localhost")
        .assert_json_path("options.user.name", user.email.as_str())
        .assert_json_path("options.authenticatorSelection.residentKey", "required")
        .assert_json_path("options.authenticatorSelection.userVerification", "required");

    // The password is good for a few minutes only: to ask for options, and to answer them.
    app.travel(6.minutes());

    app.get("/profile/passkeys/options")
        .with_cookies_from(&options)
        .await
        .assert_forbidden();

    let late = authenticator.create(options.json()["options"].clone());

    app.post("/profile/passkeys")
        .with_cookies_from(&options)
        .json(json!({ "name": "MacBook", "credential": late }))
        .await
        .assert_forbidden();

    app.assert_database_count("passkeys", 0).await;

    Ok(())
}

#[laravel::test]
async fn adding_a_passkey_takes_a_confirmed_address(app: Application) -> laravel::Result<()> {
    // Anyone can sign up with an address that isn't theirs. Its owner takes the account back by
    // resetting the password, which a passkey added meanwhile would outlive.
    let user = User::factory().unverified().create().await?;
    let session = sign_in(&app, &user).await;
    let confirmed = confirm_password(&app, &session).await;

    app.get("/profile/passkeys/options")
        .with_cookies_from(&confirmed)
        .header("accept", "application/json")
        .await
        .assert_forbidden();
    app.post("/profile/passkeys")
        .with_cookies_from(&confirmed)
        .json(json!({ "name": "MacBook", "credential": {} }))
        .await
        .assert_forbidden();

    app.assert_database_count("passkeys", 0).await;

    Ok(())
}

#[laravel::test]
async fn users_add_a_passkey(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    let mut authenticator = Authenticator::new();
    let user = User::factory().create().await?;
    let session = sign_in(&app, &user).await;

    let credential = add_passkey(&app, &mut authenticator, &session, "MacBook").await;

    let passkey = user.passkeys().first().await?.expect("the passkey is kept");
    assert_eq!(passkey.name, "MacBook");
    assert_eq!(json!(passkey.credential_id), credential["id"]);
    assert!(passkey.last_used_at.is_none());

    // The user is told by email, in case the passkey isn't theirs.
    mail.assert_queued_where::<PasskeyAdded>(|queued| {
        queued.has_to(&user.email)
            && queued.subject() == "A passkey was added to your account"
            && queued.html().is_some_and(|html| html.contains("MacBook"))
    });

    let profile = app.get("/profile").with_cookies_from(&session).await;

    profile
        .assert_ok()
        .assert_inertia()
        .component("Profile/Show")
        .has_count("passkeys", 1)
        .equals("passkeys.0.id", passkey.id)
        .equals("passkeys.0.name", "MacBook")
        .equals("passkeys.0.last_used_at", Value::Null)
        .flash("notice", "passkey_added");

    // What makes the passkey work stays on the server.
    assert!(!profile.text().contains("credential"));

    // The password was good for one passkey: the next one takes it again.
    app.get("/profile/passkeys/options")
        .with_cookies_from(&session)
        .await
        .assert_forbidden();

    // The authenticator that holds a passkey of the account is not asked for another.
    let confirmed = confirm_password(&app, &session).await;

    app.get("/profile/passkeys/options")
        .with_cookies_from(&confirmed)
        .await
        .assert_ok()
        .assert_json_count_at("options.excludeCredentials", 1)
        .assert_json_path("options.excludeCredentials.0.id", credential["id"].as_str().unwrap());

    Ok(())
}

#[laravel::test]
async fn an_account_holds_a_limited_number_of_passkeys(app: Application) -> laravel::Result<()> {
    let _mail = mail::fake();
    let mut authenticator = Authenticator::new();
    let user = User::factory().create().await?;
    let session = sign_in(&app, &user).await;

    add_passkey(&app, &mut authenticator, &session, "MacBook").await;

    // The options of one more are given while there is room for it.
    let confirmed = confirm_password(&app, &session).await;
    let options = app.get("/profile/passkeys/options").with_cookies_from(&confirmed).await;
    options.assert_ok();

    let first = user.passkeys().first_or_fail().await?;
    for number in 1..Passkey::MAX_PER_USER {
        create!(Passkey {
            user: &user,
            name: "Another",
            credential_id: format!("another-{number}"),
            credential: first.credential.clone(),
        })
        .await?;
    }

    let credential = Authenticator::new().create(options.json()["options"].clone());
    app.post("/profile/passkeys")
        .with_cookies_from(&options)
        .json(json!({ "name": "One too many", "credential": credential }))
        .await
        .assert_status(409);

    let confirmed = confirm_password(&app, &session).await;
    app.get("/profile/passkeys/options")
        .with_cookies_from(&confirmed)
        .await
        .assert_status(409);

    assert_eq!(user.passkeys().count().await?, Passkey::MAX_PER_USER);

    Ok(())
}

#[laravel::test]
async fn a_passkey_is_only_kept_when_it_answers_the_options_it_was_given(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    let mut authenticator = Authenticator::new();
    let user = User::factory().create().await?;
    let session = sign_in(&app, &user).await;
    let confirmed = confirm_password(&app, &session).await;

    let first = app.get("/profile/passkeys/options").with_cookies_from(&confirmed).await;
    let stale = authenticator.create(first.json()["options"].clone());

    // Asking again replaces the options: an answer to the first ones is too late.
    let second = app.get("/profile/passkeys/options").with_cookies_from(&confirmed).await;

    for body in [
        json!({ "name": "MacBook", "credential": stale }),
        json!({ "name": "MacBook", "credential": { "id": "nonsense" } }),
        json!({ "name": "MacBook" }),
    ] {
        app.post("/profile/passkeys")
            .with_cookies_from(&second)
            .json(body)
            .await
            .assert_unprocessable();
    }

    // Nor without a name, nor from a session that never asked for options.
    let third = app.get("/profile/passkeys/options").with_cookies_from(&confirmed).await;
    let fresh = authenticator.create(third.json()["options"].clone());
    let elsewhere = confirm_password(&app, &sign_in(&app, &user).await).await;

    app.post("/profile/passkeys")
        .with_cookies_from(&third)
        .json(json!({ "name": "", "credential": fresh }))
        .await
        .assert_unprocessable();
    app.post("/profile/passkeys")
        .with_cookies_from(&elsewhere)
        .json(json!({ "name": "MacBook", "credential": fresh }))
        .await
        .assert_unprocessable();

    app.assert_database_count("passkeys", 0).await;
    mail.assert_nothing_sent();

    Ok(())
}

#[laravel::test]
async fn users_sign_in_with_a_passkey(app: Application) -> laravel::Result<()> {
    let _mail = mail::fake();
    let mut authenticator = Authenticator::new();
    let user = User::factory().create().await?;
    let stranger = User::factory().create().await?;
    let session = sign_in(&app, &user).await;
    let credential = add_passkey(&app, &mut authenticator, &session, "MacBook").await;

    // The options name nobody: the passkey that answers says who is signing in.
    app.get("/signin/passkey/options")
        .await
        .assert_ok()
        .assert_json_path("options.rpId", "localhost")
        .assert_json_path("options.userVerification", "required")
        .assert_json_count_at("options.allowCredentials", 0);

    app.travel(1.hour());

    let response = sign_in_with_passkey(&app, &mut authenticator, &credential, &user).await;

    // Like anyone who has just signed in, they are told where to go next.
    response
        .assert_ok()
        .assert_json(json!({ "redirect": route!(applications::index)? }))
        .assert_authenticated_as(&user);

    app.get("/profile")
        .with_cookies_from(&response)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Profile/Show")
        .equals("passkeys.0.last_used_at", laravel::now().timestamp());

    // A passkey doesn't sign in as someone else.
    sign_in_with_passkey(&app, &mut authenticator, &credential, &stranger)
        .await
        .assert_unprocessable()
        .assert_guest();

    Ok(())
}

#[laravel::test]
async fn an_answer_signs_in_once(app: Application) -> laravel::Result<()> {
    let _mail = mail::fake();
    let mut authenticator = Authenticator::new();
    let user = User::factory().create().await?;
    let session = sign_in(&app, &user).await;
    let credential = add_passkey(&app, &mut authenticator, &session, "MacBook").await;

    let options = app.get("/signin/passkey/options").await;
    let answer = authenticator.sign(options.json()["options"].clone(), &credential["id"], &user);

    app.post("/signin/passkey")
        .with_cookies_from(&options)
        .json(json!({ "credential": answer }))
        .await
        .assert_ok()
        .assert_authenticated_as(&user);

    // The same answer again, to the same options then to new ones.
    app.post("/signin/passkey")
        .with_cookies_from(&options)
        .json(json!({ "credential": answer }))
        .await
        .assert_unprocessable()
        .assert_guest();

    let options = app.get("/signin/passkey/options").await;

    app.post("/signin/passkey")
        .with_cookies_from(&options)
        .json(json!({ "credential": answer }))
        .await
        .assert_unprocessable()
        .assert_guest();

    // And one that was never asked for.
    app.post("/signin/passkey")
        .json(json!({ "credential": answer }))
        .await
        .assert_unprocessable()
        .assert_guest();

    Ok(())
}

#[laravel::test]
async fn users_remove_a_passkey(app: Application) -> laravel::Result<()> {
    let _mail = mail::fake();
    let mut authenticator = Authenticator::new();
    let user = User::factory().create().await?;
    let stranger = User::factory().create().await?;
    let session = sign_in(&app, &user).await;
    let credential = add_passkey(&app, &mut authenticator, &session, "MacBook").await;
    let passkey = user.passkeys().first().await?.expect("the passkey is kept");
    let path = format!("/profile/passkeys/{}", passkey.id);

    app.delete(&path).acting_as(&stranger).await.assert_not_found();

    app.assert_database_count("passkeys", 1).await;

    app.delete(&path)
        .acting_as(&user)
        .follow_redirects()
        .await
        .assert_ok()
        .assert_inertia()
        .component("Profile/Show")
        .has_count("passkeys", 0)
        .flash("notice", "passkey_removed");

    // It doesn't sign in any more.
    sign_in_with_passkey(&app, &mut authenticator, &credential, &user)
        .await
        .assert_unprocessable()
        .assert_guest();

    Ok(())
}

#[laravel::test]
async fn changing_the_password_keeps_passkeys(app: Application) -> laravel::Result<()> {
    let _mail = mail::fake();
    let mut authenticator = Authenticator::new();
    let user = User::factory().create().await?;
    let session = sign_in(&app, &user).await;
    let credential = add_passkey(&app, &mut authenticator, &session, "MacBook").await;

    app.put("/profile/password")
        .with_cookies_from(&session)
        .form([("current_password", "password"), ("password", "correct horse battery")])
        .await
        .assert_redirect();

    sign_in_with_passkey(&app, &mut authenticator, &credential, &user)
        .await
        .assert_ok()
        .assert_authenticated_as(&user);

    Ok(())
}
