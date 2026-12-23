pub mod options;

use laravel::lang;
use laravel::prelude::*;
use serde_json::{Value, json};
use webauthn_rs::prelude::{PasskeyAuthentication, PublicKeyCredential};

use crate::http::handlers::profile::confirmation;
use crate::models::{Passkey, User};

/// Where what `options::show` started waits, in the session, for `store` to finish it.
pub const AUTHENTICATION: &str = "confirmation.passkey";

#[laravel::input]
#[validate(authenticated)]
pub struct PasskeyConfirmation {
    /// What the browser got from the authenticator, as `@laravel/passkeys` sends it.
    credential: Value,
}

/// Confirms it is the user when one of their own passkeys answered the challenge.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    session: Session,
    Valid(input): Valid<PasskeyConfirmation>,
) -> laravel::Result<Json<Value>> {
    let refused = || laravel::abort_with(422, lang::get!("This passkey isn't one of yours."));

    let authentication: PasskeyAuthentication = session.pull(AUTHENTICATION).ok_or_else(refused)?;
    let response: PublicKeyCredential = serde_json::from_value(input.credential).map_err(|_| refused())?;

    // The challenge only allowed the user's passkeys, and the answer is checked against the public
    // keys it named: one signed by anyone else's doesn't get through.
    let result = Passkey::relying_party()?
        .finish_passkey_authentication(&response, &authentication)
        .map_err(|_| refused())?;

    let mut passkey = user
        .passkeys()
        .filter(Passkey::credential_id.eq(Passkey::encode_id(result.cred_id())))
        .first()
        .await?
        .ok_or_else(refused)?;

    passkey.record_use(&result).await?;

    confirmation::confirm(&session);

    Ok(Json(json!({})))
}
