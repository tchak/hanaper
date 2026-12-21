use laravel::prelude::*;

use crate::http::Notice;
use crate::http::handlers::repositories::applications::{self, ensure_of};
use crate::models::{Application, ApplicationChangeset, ChangesetKind, Merge, Repository, User, UserAgent};
use crate::policies::ApplicationPolicy;

/// Merges the correction the reviewer has open, which its owners then see. What its answers lack
/// is refused by field, as it is of an owner.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    repository: Repository,
    application: Application,
    user_agent: UserAgent,
) -> laravel::Result<Redirect> {
    user.authorize(ApplicationPolicy::review, &application).await?;
    ensure_of(&repository, &application).await?;

    if ApplicationChangeset::open_of(&application, ChangesetKind::ReviewerCorrection, &user)
        .await?
        .is_none()
    {
        Notice::CorrectionClosedMeanwhile.flash()?;

        return Ok(redirect!(applications::show, (&repository, &application)));
    }

    match ApplicationChangeset::merge(&application, ChangesetKind::ReviewerCorrection, &user, &user_agent).await? {
        Merge::Merged => Notice::CorrectionSent.flash()?,
        Merge::Unchanged => Notice::CorrectionUnchanged.flash()?,
        Merge::InConflict => {
            Notice::CorrectionInConflict.flash()?;

            return Ok(Redirect::back());
        }
    }

    Ok(redirect!(applications::show, (&repository, &application)))
}
