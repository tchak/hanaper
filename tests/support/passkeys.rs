//! What the tests that use passkeys share: an authenticator, and the steps a browser takes.

use app::models::{Passkey, User};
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
pub struct Authenticator {
    device: SoftPasskey,
    origin: Url,
}

impl Authenticator {
    pub fn new() -> Self {
        Self {
            device: SoftPasskey::new(true),
            origin: Url::parse(&laravel::config().app.url).expect("APP_URL is a URL"),
        }
    }

    /// Answers the options the application gives to create a passkey.
    pub fn create(&mut self, mut options: Value) -> Value {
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
    pub fn sign(&mut self, mut options: Value, credential_id: &Value, user: &User) -> Value {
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
pub async fn sign_in(app: &Application, user: &User) -> TestResponse {
    let response = app
        .post("/signin")
        .form([("email", user.email.as_str()), ("password", "password")])
        .await;

    response.assert_redirect();

    response
}

/// Gives the password again, which confirms it is the user of the session for a few minutes.
pub async fn confirm_password(app: &Application, session: &TestResponse) -> TestResponse {
    let response = app
        .post("/profile/confirmation")
        .with_cookies_from(session)
        .form([("current_password", "password")])
        .await;

    response.assert_ok();

    response
}

/// Adds a passkey to the account of the session, as the browser does: it asks for options, has the
/// authenticator answer them, and sends the answer. Returns the answer, which holds the passkey's id.
pub async fn add_passkey(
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
pub async fn sign_in_with_passkey(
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
