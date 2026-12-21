use laravel::prelude::*;

use super::Place;
use crate::http::Notice;
use crate::http::handlers::repositories::applications::{self, ensure_of};
use crate::models::{Application, ApplicationChangeset, ChangesetKind, Merge, Repository, User, UserAgent};
use crate::policies::ApplicationPolicy;

/// Merges the review the reviewer has open, which the other reviewers then see. An answer that
/// isn't what its field takes is refused by field, but none is asked for.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    repository: Repository,
    application: Application,
    user_agent: UserAgent,
    Query(place): Query<Place>,
) -> laravel::Result<Redirect> {
    user.authorize(ApplicationPolicy::review, &application).await?;
    ensure_of(&repository, &application).await?;

    let shown = redirect!(applications::show, (&repository, &application)).with_query(place);

    if ApplicationChangeset::open_of(&application, ChangesetKind::Review, &user)
        .await?
        .is_none()
    {
        Notice::AssessmentClosedMeanwhile.flash()?;

        return Ok(shown);
    }

    match ApplicationChangeset::merge(&application, ChangesetKind::Review, &user, &user_agent).await? {
        Merge::Merged => Notice::AssessmentSubmitted.flash()?,
        Merge::Unchanged => Notice::AssessmentUnchanged.flash()?,
        Merge::InConflict => {
            Notice::AssessmentInConflict.flash()?;

            return Ok(Redirect::back());
        }
    }

    Ok(shown)
}
