use laravel::auth::Auth;
use laravel::http::{Next, middleware};
use laravel::prelude::*;

use crate::models::{AccessGrant, User};

/// Leaves the grant of the token a request was authenticated with in the context, for
/// `policies::granted` to tell what it permits. No policy asks it yet: a route that does more than
/// tell who the user is has to, before it takes a token.
#[middleware]
pub async fn carry_access_grant(auth: Auth<User>, request: Request, next: Next) -> laravel::Result<Response> {
    if let Some(token) = auth.token().await? {
        // Without a grant to narrow it, the token would pass for a session, which nothing narrows.
        let grant = AccessGrant::query()
            .filter(AccessGrant::personal_access_token_id.eq(token.id))
            .value(AccessGrant::id)
            .await?
            .or_abort(401)?;

        laravel::context::add_hidden(AccessGrant::CONTEXT_KEY, grant);
    }

    Ok(next.run(request).await)
}
