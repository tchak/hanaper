use laravel::prelude::*;

use crate::http::Notice;
use crate::http::handlers::applications;
use crate::models::{Application, ApplicationChangeset, Merge, Role, User, UserAgent};
use crate::policies::ApplicationPolicy;

/// Merges the correction the owner has open, which the reviewers then see. What its answers lack
/// is refused by field, as at the submission.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    application: Application,
    user_agent: UserAgent,
) -> laravel::Result<Redirect> {
    user.authorize(ApplicationPolicy::view, &application).await?;

    if ApplicationChangeset::correction_of(&application, Role::Owner, &user)
        .await?
        .is_none()
    {
        Notice::CorrectionClosedMeanwhile.flash()?;

        return Ok(redirect!(applications::show, &application));
    }

    match ApplicationChangeset::merge_correction(&application, Role::Owner, &user, &user_agent).await? {
        Merge::Merged => Notice::CorrectionSent.flash()?,
        Merge::Unchanged => Notice::CorrectionUnchanged.flash()?,
        Merge::InConflict => {
            Notice::CorrectionInConflict.flash()?;

            return Ok(Redirect::back());
        }
    }

    Ok(redirect!(applications::show, &application))
}
