use laravel::inertia::{self, Props, props};
use laravel::prelude::*;
use serde_json::{Value, json};

use crate::models::{Application, ApplicationInvitation, OrganizationInvitation, Repository, TeamInvitation, User};

pub struct HandleInertiaRequests;

impl inertia::Middleware for HandleInertiaRequests {
    async fn share(&self, request: &Request) -> laravel::Result<Props> {
        let user: Option<User> = request.user().await?;

        let member = user.clone();

        Ok(props! {
            name => laravel::config().app.name.clone(),
            auth => json!({ "user": user.map(|user| json!({ "id": user.id, "email": user.email })) }),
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
