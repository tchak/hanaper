use laravel::http::{Next, Request, Response, middleware};
use laravel::lang;

use crate::models::User;

/// Answers in the language the browser prefers, among those of `lang/`.
#[middleware]
pub async fn localize(request: Request, next: Next) -> Response {
    lang::set_locale(request.preferred_locale());

    next.run(request).await
}

/// Answers a user in the language they chose, whatever their browser prefers. Runs once the session
/// has started, which tells who they are.
#[middleware]
pub async fn localize_for_user(request: Request, next: Next) -> laravel::Result<Response> {
    if let Some(user) = request.user::<User>().await? {
        lang::set_locale(user.locale.code());
    }

    Ok(next.run(request).await)
}
