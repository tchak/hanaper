use laravel::http::{Next, Request, Response, middleware};
use laravel::time::Timestamp;

/// Tells when a write to the answers of an application was saved, on the clock that says when they
/// were read (`Form::read_at`): the page that sent it knows by it the answers that don't have it.
#[middleware]
pub async fn mark_saved_at(request: Request, next: Next) -> Response {
    let response = next.run(request).await;

    if !response.status().is_success() {
        return response;
    }

    let saved_at: Timestamp = laravel::now().into();

    response.with_header("x-saved-at", saved_at.as_millisecond().to_string())
}
