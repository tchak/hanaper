use laravel::prelude::*;

use crate::models::User;

/// The user a token acts for.
pub async fn show(Authenticated(user): Authenticated<User>) -> Json<User> {
    Json(user)
}
