use laravel::model::{BelongsTo, create, model};
use laravel::prelude::*;
use laravel::str::Uuid;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

use crate::models::User;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum AccountEventKind {
    AdministratorAdded,
    AdministratorRemoved,
    Locked,
    Unlocked,
    /// The user may create organizations from then on.
    CreatorAdded,
    CreatorRemoved,
    /// Their request to create organizations was refused.
    CreatorRefused,
}

/// What an administrator did to an account: what, when, and why when they had to say. The events of
/// an account are its history, which is only ever added to.
#[model]
pub struct AccountEvent {
    pub id: Uuid,
    pub user_id: Uuid,
    pub kind: AccountEventKind,
    /// None when it was done from the command line, by whoever runs the application.
    pub administrator_id: Option<Uuid>,
    /// Why the administrator did it: always given to lock an account.
    pub reason: Option<String>,
    pub created_at: Timestamp,

    #[belongs_to]
    pub user: BelongsTo<User>,
    #[belongs_to]
    pub administrator: BelongsTo<Option<User>>,
}

impl AccountEvent {
    pub async fn record(
        user: &User,
        kind: AccountEventKind,
        administrator: Option<&User>,
        reason: Option<&str>,
    ) -> laravel::Result<AccountEvent> {
        create!(AccountEvent {
            user,
            kind,
            administrator_id: administrator.map(|administrator| administrator.id),
            reason,
            created_at: laravel::now(),
        })
        .await
    }
}
