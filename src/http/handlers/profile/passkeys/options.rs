use laravel::prelude::*;
use serde_json::{Value, json};
use webauthn_rs::prelude::Uuid;

use crate::http::handlers::profile::passkeys::REGISTRATION;
use crate::http::handlers::profile::password_confirmation;
use crate::models::{Passkey, User};

/// What the browser needs to ask an authenticator for a new passkey. Only for a user who has just
/// given their password: someone who got hold of a session mustn't be able to add a way in.
pub async fn show(Authenticated(user): Authenticated<User>, session: Session) -> laravel::Result<Json<Value>> {
    password_confirmation::require(&session)?;

    // Told before the authenticator creates a passkey that would be of no use.
    Passkey::check_room_for_one_more(&user).await?;

    // An authenticator that already holds one of the user's passkeys isn't asked for another.
    let existing = user
        .passkeys()
        .get()
        .await?
        .iter()
        .map(|passkey| passkey.to_credential().map(|credential| credential.cred_id().clone()))
        .collect::<laravel::Result<Vec<_>>>()?;

    let (challenge, registration) = Passkey::relying_party()?
        .start_passkey_registration(
            Uuid::from_bytes(*user.id.as_bytes()),
            &user.email,
            &user.email,
            Some(existing),
        )
        .map_err(laravel::Error::from)?;

    session.put(REGISTRATION, &registration);

    let mut options = serde_json::to_value(&challenge.public_key).map_err(laravel::Error::from)?;

    // Signing in doesn't ask who the user is, so the authenticator has to keep that with the
    // passkey: one that can't isn't of any use here.
    options["authenticatorSelection"]["residentKey"] = json!("required");
    options["authenticatorSelection"]["requireResidentKey"] = json!(true);

    Ok(Json(json!({ "options": options })))
}
