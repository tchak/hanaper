use laravel::prelude::*;

use super::{changed_meanwhile, ensure_of};
use crate::http::Notice;
use crate::models::{Application, Decision, Repository, User, UserAgent};
use crate::policies::ApplicationPolicy;

#[laravel::input]
#[validate(authorize(ApplicationPolicy::review, route))]
pub struct Decide {
    decision: Decision,
    /// Only an approval goes without one.
    #[validate(required_unless(decision, Decision::Approved), max_length(5000))]
    reason: Option<String>,
}

#[laravel::input]
#[validate(authorize(ApplicationPolicy::review, route))]
pub struct Reopen {
    #[validate(required, max_length(5000))]
    reason: String,
}

/// Approves, rejects or dismisses an application under review.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    repository: Repository,
    mut application: Application,
    user_agent: UserAgent,
    Valid(input): Valid<Decide>,
) -> laravel::Result<Redirect> {
    ensure_of(&repository, &application).await?;

    if !application.can_be_decided_on() {
        return changed_meanwhile();
    }

    if application.lacks_review().await? {
        Notice::DecisionLacksAnswers.flash()?;

        return Ok(Redirect::back());
    }

    application
        .decide(input.decision, input.reason.as_deref(), &user, &user_agent)
        .await?;

    Notice::ApplicationDecided.flash()?;

    Ok(Redirect::back())
}

/// Takes back the decision made on an application, which is under review again.
pub async fn destroy(
    Authenticated(user): Authenticated<User>,
    repository: Repository,
    mut application: Application,
    user_agent: UserAgent,
    Valid(input): Valid<Reopen>,
) -> laravel::Result<Redirect> {
    ensure_of(&repository, &application).await?;

    if !application.can_be_reopened() {
        return changed_meanwhile();
    }

    application.reopen_review(&input.reason, &user, &user_agent).await?;

    Notice::ReviewReopened.flash()?;

    Ok(Redirect::back())
}
