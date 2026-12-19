use laravel::prelude::*;

use super::{changed_meanwhile, ensure_of};
use crate::http::Notice;
use crate::models::{Application, Repository, User, UserAgent};
use crate::policies::ApplicationPolicy;

/// Puts a submitted application under review.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    repository: Repository,
    mut application: Application,
    user_agent: UserAgent,
) -> laravel::Result<Redirect> {
    user.authorize(ApplicationPolicy::review, &application).await?;
    ensure_of(&repository, &application).await?;

    if !application.can_be_put_under_review() {
        return changed_meanwhile();
    }

    application.start_review(&user, &user_agent).await?;

    Notice::ReviewStarted.flash()?;

    Ok(Redirect::back())
}

/// Takes an application under review back to submitted. Asking its owners for a correction will
/// add a message to it.
pub async fn destroy(
    Authenticated(user): Authenticated<User>,
    repository: Repository,
    mut application: Application,
    user_agent: UserAgent,
) -> laravel::Result<Redirect> {
    user.authorize(ApplicationPolicy::review, &application).await?;
    ensure_of(&repository, &application).await?;

    if !application.can_have_its_review_cancelled() {
        return changed_meanwhile();
    }

    application.cancel_review(&user, &user_agent).await?;

    Notice::ReviewCancelled.flash()?;

    Ok(Redirect::back())
}
