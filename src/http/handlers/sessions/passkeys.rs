pub mod options;

use laravel::auth::Auth;
use laravel::http::header::LOCATION;
use laravel::model::update;
use laravel::prelude::*;
use serde_json::{Value, json};
use webauthn_rs::prelude::{DiscoverableAuthentication, DiscoverableKey, PublicKeyCredential};

use crate::http::handlers::sessions;
use crate::models::{Passkey, User};

/// Where what `options::show` started waits, in the session, for `store` to finish it.
pub const AUTHENTICATION: &str = "passkeys.authentication";

#[laravel::input]
#[validate(anyone)]
pub struct PasskeySignIn {
    /// What the browser got from the authenticator, as `@laravel/passkeys` sends it.
    credential: Value,
}

/// Signs in the user whose passkey answered the challenge, and says where they go next.
pub async fn store(
    auth: Auth<User>,
    session: Session,
    Valid(input): Valid<PasskeySignIn>,
) -> laravel::Result<Json<Value>> {
    let refused = || laravel::abort_with(422, "This passkey doesn't match any account.");

    let authentication: DiscoverableAuthentication = session.pull(AUTHENTICATION).ok_or_else(refused)?;
    let response: PublicKeyCredential = serde_json::from_value(input.credential).map_err(|_| refused())?;
    let relying_party = Passkey::relying_party()?;

    // The answer names the passkey and the user it says it belongs to. Nothing in it is trusted
    // until its signature is checked against the public key we hold for that passkey.
    let (user_id, credential_id) = relying_party
        .identify_discoverable_authentication(&response)
        .map_err(|_| refused())?;

    let mut passkey = Passkey::query()
        .filter(Passkey::credential_id.eq(Passkey::encode_id(credential_id)))
        .first()
        .await?
        .filter(|passkey| passkey.user_id.as_bytes() == user_id.as_bytes())
        .ok_or_else(refused)?;

    let mut credential = passkey.to_credential()?;

    let result = relying_party
        .finish_discoverable_authentication_v2(&response, authentication, DiscoverableKey::from(&credential))
        .map_err(|_| refused())?;

    credential.update_credential(&result);

    update!(passkey {
        credential: serde_json::to_value(&credential).map_err(laravel::Error::from)?,
        last_used_at: laravel::now(),
    })
    .await?;

    let user = User::find_or_fail(passkey.user_id).await?;

    auth.login(&user).await?;

    let next = sessions::start(&user).await?.into_response();
    let redirect = next.headers().get(LOCATION).and_then(|location| location.to_str().ok());

    Ok(Json(json!({ "redirect": redirect })))
}
