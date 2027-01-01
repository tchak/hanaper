use laravel::inertia::props;
use laravel::lang;
use laravel::prelude::*;
use serde_json::json;

use crate::http::handlers::organizations;
use crate::http::{Notice, render_page};
use crate::models::{AccountEvent, AccountEventKind, CreatorRequest, User};

#[laravel::input]
#[validate(authenticated)]
pub struct NewRequest {
    #[validate(required, max_length(2000))]
    message: String,
}

/// Where a user asks the administrators to be let create organizations, and reads where their
/// request stands.
pub async fn create(Authenticated(user): Authenticated<User>) -> laravel::Result<Response> {
    if user.may_create_organizations() {
        return Ok(redirect!(organizations::create).into_response());
    }

    let latest = user
        .creator_requests()
        .order_by(CreatorRequest::created_at.desc())
        .order_by(CreatorRequest::id.desc())
        .first()
        .await?;

    let waiting = latest
        .as_ref()
        .filter(|request| request.answered_at.is_none())
        .map(|request| json!({ "message": request.message, "created_at": request.created_at }));

    // A refusal explains nothing anymore once an administrator let them, even if they were stopped
    // since.
    let last_allowed_at = user
        .account_events()
        .filter(AccountEvent::kind.eq(AccountEventKind::CreatorAdded))
        .max(AccountEvent::created_at)
        .await?;
    let refused = latest
        .as_ref()
        .filter(|request| request.answered_at > last_allowed_at)
        .and_then(|request| Some(json!({ "reason": request.refusal.as_ref()?, "answered_at": request.answered_at })));

    Ok(render_page(
        "Organizations/CreatorRequest",
        lang::get!("Ask to create organisations"),
        props! { waiting, refused },
    )
    .into_response())
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    Valid(input): Valid<NewRequest>,
) -> laravel::Result<Redirect> {
    if user.ask_to_create_organizations(&input.message).await? {
        Notice::CreatorRequestSent.flash()?;
    }

    Ok(redirect!(create))
}
