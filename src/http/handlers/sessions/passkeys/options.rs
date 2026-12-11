use laravel::prelude::*;
use serde_json::{Value, json};

use crate::http::handlers::sessions::passkeys::AUTHENTICATION;
use crate::models::Passkey;

/// What the browser needs to ask for one of the passkeys it knows for this application. It isn't
/// told whose: the passkey that answers says who is signing in.
pub async fn show(session: Session) -> laravel::Result<Json<Value>> {
    let (challenge, authentication) = Passkey::relying_party()?.start_discoverable_authentication()?;

    session.put(AUTHENTICATION, &authentication);

    Ok(Json(json!({ "options": challenge.public_key })))
}
