use laravel::lang;
use laravel::prelude::*;
use serde_json::{Value, json};

use crate::http::handlers::profile::confirmation::passkey::AUTHENTICATION;
use crate::models::Passkey;
use crate::models::User;

/// What the browser needs to ask for one of the user's own passkeys, which proves it is them.
pub async fn show(Authenticated(user): Authenticated<User>, session: Session) -> laravel::Result<Json<Value>> {
    let credentials = user
        .passkeys()
        .get()
        .await?
        .iter()
        .map(Passkey::to_credential)
        .collect::<laravel::Result<Vec<_>>>()?;

    if credentials.is_empty() {
        return Err(laravel::abort_with(404, lang::get!("You have no passkeys.")));
    }

    let (challenge, authentication) = Passkey::relying_party()?
        .start_passkey_authentication(&credentials)
        .map_err(laravel::Error::from)?;

    session.put(AUTHENTICATION, &authentication);

    Ok(Json(json!({ "options": challenge.public_key })))
}
