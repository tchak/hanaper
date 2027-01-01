use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::LazyLock;

use laravel::inertia::{self, Props, props};
use laravel::lang;
use laravel::prelude::*;
use serde_json::{Value, json};

use crate::models::{Application, ApplicationInvitation, OrganizationInvitation, Repository, TeamInvitation, User};

/// Tells a build of the frontend from any other, by the files it is made of. Read once: a new build
/// comes with a new start of the server.
static BUILD: LazyLock<u64> = LazyLock::new(|| {
    let mut hasher = DefaultHasher::new();
    std::fs::read(laravel::config().app.public_path("build/manifest.json"))
        .unwrap_or_default()
        .hash(&mut hasher);

    hasher.finish()
});

pub struct HandleInertiaRequests;

impl inertia::Middleware for HandleInertiaRequests {
    /// The browser holds a single language, so it loads the page afresh once it is to be in another:
    /// when the user changes theirs, or signs in or out of an account that has another.
    fn version(&self) -> Option<String> {
        Some(format!("{}-{:x}", lang::locale(), *BUILD))
    }

    async fn share(&self, request: &Request) -> laravel::Result<Props> {
        let user: Option<User> = request.user().await?;

        let member = user.clone();

        Ok(props! {
            name => laravel::config().app.name.clone(),
            locale => lang::locale(),
            auth => json!({
                "user": user.map(|user| json!({
                    "id": user.id,
                    "email": user.email,
                    "is_administrator": user.is_administrator(),
                })),
            }),
            // The header only links to the lists that have something in them for this user, and
            // counts the invitations waiting for them. Lazy, so that only a response that shows the
            // header asks: a redirect or a JSON answer doesn't.
            navigation => inertia::lazy(async move || -> laravel::Result<Value> {
                Ok(match &member {
                    Some(user) => {
                        let applications = ApplicationInvitation::waiting_for(user).count().await?;

                        json!({
                            "repositories": Repository::with_member(user).exists().await?,
                            // The invitations to own one wait on the list of applications.
                            "applications": applications > 0 || Application::with_owner(user).exists().await?,
                            "invitations": {
                                "organizations": OrganizationInvitation::waiting_for(user).count().await?,
                                "teams": TeamInvitation::waiting_for(user).count().await?,
                                "applications": applications,
                            },
                        })
                    }
                    None => json!({
                        "repositories": false,
                        "applications": false,
                        "invitations": { "organizations": 0, "teams": 0, "applications": 0 },
                    }),
                })
            }),
        })
    }

    fn configure(&self, config: inertia::Config) -> inertia::Config {
        config.encrypt_history(true)
    }

    fn error_page(&self) -> Option<&str> {
        Some("Error")
    }
}
