use laravel::auth::RequestGuard;
use laravel::container::singleton;
use laravel::model::update;
use laravel::prelude::*;
use laravel::time::ToSpan;

use crate::models::{AccessGrant, AccessToken, User};

/// Authenticates a request with the bearer token of an access grant, as the user who gave it.
/// The grant is left in the context for `policies::granted` to tell what it permits. No policy
/// asks it yet: a route that does more than tell who the user is has to, before it takes a token.
#[singleton]
pub struct AccessTokens;

impl RequestGuard for AccessTokens {
    type User = User;

    async fn user(&self, request: &mut Request) -> laravel::Result<Option<User>> {
        let Some(token) = request.bearer_token() else {
            return Err(challenge("Bearer"));
        };

        let invalid = || challenge(r#"Bearer error="invalid_token""#);

        if !token.starts_with(AccessToken::PREFIX) {
            return Err(invalid());
        }

        let mut token = AccessToken::query()
            .filter(AccessToken::token_hash.eq(AccessToken::hash_of(token)))
            .filter(AccessToken::is_live())
            .first()
            .await?
            .ok_or_else(invalid)?;
        let grant = AccessGrant::remembered(token.access_grant_id)
            .await?
            .ok_or_else(invalid)?;
        let user = User::find_or_fail(grant.user_id).await?;

        // Telling a token that is used from one that isn't doesn't need a write per request.
        let a_minute_ago = laravel::now().minus(1.minute()).timestamp();
        if token.last_used_at.is_none_or(|used| used < a_minute_ago) {
            update!(token {
                last_used_at: laravel::now(),
            })
            .await?;
        }

        laravel::context::add_hidden(AccessGrant::CONTEXT_KEY, grant.id);

        Ok(Some(user))
    }
}

fn challenge(value: &str) -> laravel::Error {
    laravel::abort(401).with_header("WWW-Authenticate", value)
}
