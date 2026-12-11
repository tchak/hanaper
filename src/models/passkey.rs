use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use laravel::model::{BelongsTo, model};
use laravel::str::Uuid;
use laravel::time::Timestamp;
use serde_json::Value;
use webauthn_rs::prelude::{Passkey as Credential, Url, Webauthn, WebauthnBuilder};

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
}
