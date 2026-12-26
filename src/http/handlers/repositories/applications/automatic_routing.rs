use laravel::prelude::*;

use super::{changed_meanwhile, ensure_of};
use crate::http::Notice;
use crate::http::handlers::repositories::applications;
use crate::models::{Application, Repository, Routed, User, UserAgent};
use crate::policies::ApplicationPolicy;

/// Has the answers of an application that was moved by hand tell its team again, from now on.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    repository: Repository,
    mut application: Application,
    user_agent: UserAgent,
) -> laravel::Result<Redirect> {
    user.authorize(ApplicationPolicy::review, &application).await?;
    ensure_of(&repository, &application).await?;

    if !application.can_be_handed_over() || application.routed == Routed::Automatically {
        return changed_meanwhile();
    }

    application.route_automatically(&user, &user_agent).await?;

    Notice::AutomaticRoutingRestored.flash()?;

    // It may have gone to a team the reviewer isn't in.
    Ok(match application.is_reviewed_by(&user).await? {
        true => redirect!(applications::show, (&repository, &application)),
        false => redirect!(applications::index, &repository),
    })
}
