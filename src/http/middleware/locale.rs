use laravel::http::{Next, Request, Response, middleware};
use laravel::lang;

/// Answers in the language the browser prefers, among those of `lang/`.
#[middleware]
pub async fn localize(request: Request, next: Next) -> Response {
    lang::set_locale(request.preferred_locale());

    next.run(request).await
}
