use laravel::model::{BelongsTo, model};
use laravel::str::Uuid;
use laravel::time::Timestamp;

use crate::models::User;

/// What a user wrote to the administrators to be let create organizations, and what they were
/// answered. A user has one waiting at most, and may ask again once it is refused.
#[model]
pub struct CreatorRequest {
    pub id: Uuid,
    pub user_id: Uuid,
    /// Who they are and what the organization is for, in their words.
    pub message: String,
    /// None while it waits for an administrator.
    pub answered_at: Option<Timestamp>,
    pub answered_by_id: Option<Uuid>,
    /// Why it was refused, which the user is told. None when it was accepted.
    pub refusal: Option<String>,
    pub created_at: Timestamp,

    #[belongs_to]
    pub user: BelongsTo<User>,
}
