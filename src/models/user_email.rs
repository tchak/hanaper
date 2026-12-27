use laravel::db::{self, Condition};
use laravel::lang;
use laravel::model::{BelongsTo, model, update};
use laravel::prelude::*;
use laravel::str::Uuid;
use laravel::time::Timestamp;
use laravel::validation::InvalidInput;

use crate::models::User;

/// One of the addresses a user can be reached at. The primary one is the address copied to
/// `users.email`, which signing in and the mail sent to the user go by: see `User::promote`.
#[model]
pub struct UserEmail {
    pub id: Uuid,
    pub user_id: Uuid,
    pub email: String,
    pub verified_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub user: BelongsTo<User>,
}

impl UserEmail {
    pub const MAX_PER_USER: u64 = 10;
    pub const MINUTES_TO_CONFIRM: i64 = 60;

    pub fn is_confirmed(&self) -> bool {
        self.verified_at.is_some()
    }

    pub fn is_primary_of(&self, user: &User) -> bool {
        self.user_id == user.id && self.email == user.email
    }

    /// Whether the address is taken: it is confirmed, or the one its user signed up with, who may
    /// be reached at it to reset their password. Any other may be somebody else's, and gives way to
    /// whoever claims it.
    pub fn is_held() -> Condition {
        UserEmail::verified_at.is_not_null() | UserEmail::user.exists_where(User::email.eq(UserEmail::email))
    }

    /// Takes the address from the account that added it without confirming it, if one did. It is
    /// for whoever adds it to another, in the same transaction.
    pub async fn release(address: &str) -> laravel::Result<()> {
        UserEmail::query()
            .filter(UserEmail::email.eq(address) & !UserEmail::is_held())
            .delete()
            .await?;

        Ok(())
    }

    /// What writing an address failed with, as its form tells it: another account may take the
    /// address once the form has found it free, and the database refuses the second then.
    pub fn or_taken(error: laravel::Error) -> laravel::Error {
        match db::is_unique_violation(&error) {
            true => InvalidInput::new()
                .with("email", lang::get!("This email address is already taken."))
                .into(),
            false => error,
        }
    }

    /// The addresses the user confirmed, as a query to filter others by.
    pub fn confirmed_addresses_of(user: &User) -> db::Builder {
        db::table("user_emails")
            .select(["email"])
            .filter(db::col("user_id").eq(user.id))
            .filter(db::col("verified_at").is_not_null())
    }

    /// Records that the user reads the mail sent to this address, which lets them answer the
    /// invitations sent to it. Confirming twice changes nothing.
    pub async fn confirm(&mut self, user: &mut User) -> laravel::Result<()> {
        db::transaction(async |_| {
            if !self.is_confirmed() {
                update!(self {
                    verified_at: laravel::now()
                })
                .await?;
            }

            if self.is_primary_of(user) && user.email_verified_at.is_none() {
                update!(user {
                    email_verified_at: self.verified_at
                })
                .await?;
            }

            Ok(())
        })
        .await
    }
}
