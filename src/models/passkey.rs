use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use laravel::lang;
use laravel::model::{BelongsTo, model, update};
use laravel::str::Uuid;
use laravel::time::Timestamp;
use serde_json::Value;
use webauthn_rs::prelude::{AuthenticationResult, Passkey as Credential, Url, Webauthn, WebauthnBuilder};

use crate::models::User;

/// A credential kept by a user's device or password manager, which signs them in without a
/// password. The application only holds its public key.
#[model]
pub struct Passkey {
    pub id: Uuid,
    pub user_id: Uuid,
    pub name: String,
    #[serde(skip)]
    pub credential_id: String,
    /// A `webauthn_rs` passkey: the public key, and the counters that go with it.
    #[serde(skip)]
    pub credential: Value,
    pub last_used_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub user: BelongsTo<User>,
}

impl Passkey {
    pub const MAX_PER_USER: u64 = 20;

    /// The longest `credential_id` there is room for. WebAuthn lets an id have 1,023 bytes, which
    /// would be more once encoded, but authenticators make do with far fewer.
    pub const MAX_ID_LENGTH: usize = 1024;

    /// Refuses a user who has as many passkeys as an account can hold.
    pub async fn check_room_for_one_more(user: &User) -> laravel::Result<()> {
        if user.passkeys().count().await? >= Self::MAX_PER_USER {
            return Err(laravel::abort_with(
                409,
                lang::get!("This account has as many passkeys as it can hold. Remove one first."),
            ));
        }

        Ok(())
    }

    /// What checks passkeys for this application. Passkeys are bound to the host of `APP_URL`:
    /// they stop working if the application moves to another one.
    pub fn relying_party() -> laravel::Result<Webauthn> {
        let app = &laravel::config().app;
        let origin = Url::parse(&app.url).map_err(laravel::Error::from)?;
        let host = origin
            .host_str()
            .ok_or_else(|| laravel::Error::msg("APP_URL has no host to bind passkeys to."))?;

        WebauthnBuilder::new(host, &origin)
            .and_then(|builder| builder.rp_name(&app.name).build())
            .map_err(laravel::Error::from)
    }

    /// How a credential's id is written in `credential_id`.
    pub fn encode_id(id: &[u8]) -> String {
        URL_SAFE_NO_PAD.encode(id)
    }

    pub fn to_credential(&self) -> laravel::Result<Credential> {
        serde_json::from_value(self.credential.clone()).map_err(laravel::Error::from)
    }

    /// Keeps what signing with the passkey changed of it, its counter among them, and when it was used.
    pub async fn record_use(&mut self, result: &AuthenticationResult) -> laravel::Result<()> {
        let mut credential = self.to_credential()?;
        credential.update_credential(result);

        update!(self {
            credential: serde_json::to_value(&credential).map_err(laravel::Error::from)?,
            last_used_at: laravel::now(),
        })
        .await
    }
}
