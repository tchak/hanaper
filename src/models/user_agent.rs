use std::convert::Infallible;

use laravel::axum::extract::FromRequestParts;
use laravel::axum::http::request::Parts;
use laravel::http::header::USER_AGENT;

/// What a change was made from: the browser of the user who made it, as its request names it.
/// A handler takes it as an argument.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UserAgent(String);

impl UserAgent {
    /// What stands for a request that doesn't say what sent it.
    const UNKNOWN: &'static str = "unknown";

    /// How many characters are kept of it, as many as the framework keeps for a session.
    const MAX_LENGTH: usize = 500;

    pub fn new(agent: &str) -> Self {
        Self(agent.chars().take(Self::MAX_LENGTH).collect())
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl<S: Send + Sync> FromRequestParts<S> for UserAgent {
    type Rejection = Infallible;

    async fn from_request_parts(parts: &mut Parts, _state: &S) -> Result<Self, Self::Rejection> {
        let agent = parts
            .headers
            .get(USER_AGENT)
            .and_then(|agent| agent.to_str().ok())
            .map(str::trim)
            .filter(|agent| !agent.is_empty());

        Ok(Self::new(agent.unwrap_or(Self::UNKNOWN)))
    }
}
