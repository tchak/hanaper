use laravel::inertia::{self, Props, props};
use laravel::prelude::*;
use serde_json::json;

use crate::models::{Application, Repository, User};

pub struct HandleInertiaRequests;

impl inertia::Middleware for HandleInertiaRequests {
    async fn share(&self, request: &Request) -> laravel::Result<Props> {
        let user: Option<User> = request.user().await?;

        // The header only links to the lists that have something in them for this user.
        let navigation = match &user {
            Some(user) => json!({
                "repositories": Repository::with_member(user).exists().await?,
                "applications": Application::with_owner(user).exists().await?,
            }),
            None => json!({ "repositories": false, "applications": false }),
        };

        Ok(props! {
            name => laravel::config().app.name.clone(),
            status => request.session().ok().and_then(|session| session.get::<String>("status")),
            auth => json!({ "user": user.map(|user| json!({ "id": user.id, "email": user.email })) }),
            navigation,
        })
    }

    fn configure(&self, config: inertia::Config) -> inertia::Config {
        config.encrypt_history(true)
    }

    fn error_page(&self) -> Option<&str> {
        Some("Error")
    }
}
