pub mod options;

use laravel::db;
use laravel::lang;
use laravel::mail;
use laravel::model::create;
use laravel::prelude::*;
use serde_json::{Value, json};
use webauthn_rs::prelude::{PasskeyRegistration, RegisterPublicKeyCredential};

use crate::http::handlers::profile::{self, confirmation};
use crate::http::{Notice, SingleLine};
use crate::mail::PasskeyAdded;
use crate::models::{Passkey, User};
use crate::policies::PasskeyPolicy;

/// Where what `options::show` started waits, in the session, for `store` to finish it.
pub const REGISTRATION: &str = "passkeys.registration";

#[laravel::input]
#[validate(authenticated)]
pub struct NewPasskey {
    #[validate(required, max_length(100), SingleLine)]
    name: String,
    /// What the browser got from the authenticator, as `@laravel/passkeys` sends it.
    credential: Value,
}

/// Keeps the passkey the browser has just created. The user is told by email, as a passkey
/// outlives a change of password.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    session: Session,
    Valid(input): Valid<NewPasskey>,
) -> laravel::Result<Json<Value>> {
    let refused = || laravel::abort_with(422, lang::get!("The passkey couldn't be added. Try again."));

    // What `options::show` started stays in the session, where it mustn't outlast the confirmation.
    confirmation::require(&session)?;

    let registration: PasskeyRegistration = session.pull(REGISTRATION).ok_or_else(refused)?;
    let response: RegisterPublicKeyCredential = serde_json::from_value(input.credential).map_err(|_| refused())?;
    let credential = Passkey::relying_party()?
        .finish_passkey_registration(&response, &registration)
        .map_err(|_| refused())?;

    let credential_id = Passkey::encode_id(credential.cred_id());

    if credential_id.len() > Passkey::MAX_ID_LENGTH {
        return Err(refused());
    }

    let passkey = db::transaction(async |_| {
        user.locked().await?;
        Passkey::check_room_for_one_more(&user).await?;

        create!(Passkey {
            user: &user,
            name: &input.name,
            credential_id,
            credential: serde_json::to_value(&credential).map_err(laravel::Error::from)?,
        })
        .await
    })
    .await
    .map_err(|error| match db::is_unique_violation(&error) {
        true => refused(),
        false => error,
    })?;

    mail::to(&user).queue(PasskeyAdded::new(&passkey)?).await?;

    Notice::PasskeyAdded.flash()?;

    Ok(Json(json!({ "id": passkey.id, "name": passkey.name })))
}

pub async fn destroy(Authenticated(user): Authenticated<User>, passkey: Passkey) -> laravel::Result<Redirect> {
    user.authorize(PasskeyPolicy::delete, &passkey).await?;

    passkey.delete().await?;

    Notice::PasskeyRemoved.flash()?;

    Ok(redirect!(profile::security::show))
}
