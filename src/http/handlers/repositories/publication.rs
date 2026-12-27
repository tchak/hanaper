use laravel::inertia::{Page, props};
use laravel::lang;
use laravel::prelude::*;
use laravel::validation::InvalidInput;
use serde_json::json;

use crate::http::handlers::repositories;
use crate::http::{Notice, render_page};
use crate::models::{OptionSet, Organization, PublicationChanged, Repository, RepositoryState, User, UserAgent};
use crate::policies::RepositoryPolicy;

/// The publication as the page that confirms it showed it.
#[laravel::query]
pub struct Seen {
    /// Left out, no publication was seen: none is confirmed.
    #[default]
    version: String,
}

/// Where a publication is confirmed, in view of what it changes of the form applicants fill in
/// and of what stands in its way. Open to whoever manages the repository, so they see the latter.
pub async fn create(user: Authenticated<User>, repository: Repository) -> laravel::Result<Page> {
    user.authorize(RepositoryPolicy::update, &repository).await?;

    let organization = Organization::find_or_fail(repository.organization_id).await?;
    let publication = repository.publication().await?;
    let can = json!({ "publish": publication.refusal().is_none() });
    let tests_count = repository.tests_count().await?;
    let title = match repository.state {
        RepositoryState::Draft | RepositoryState::Published => lang::get!("Publish :name", name = repository.name),
        RepositoryState::Closed => lang::get!("Reopen :name", name = repository.name),
    };

    Ok(render_page(
        "Repositories/Publication",
        title,
        props! {
            repository => json!({ "id": repository.id, "name": repository.name, "state": repository.state, "closes_at": repository.closes_at }),
            organization => json!({ "id": organization.id, "name": organization.name }),
            // The labels of the options that the conditions among the changes name, for those
            // an option set keeps: the changes tell those a choice lists itself.
            set_options => OptionSet::labels(&publication.changes.set_options_named()).await?,
            changes => publication.changes,
            issues => publication.issues,
            // The conditions that send applications to a team and that the form wouldn't fit.
            routing_issues => publication.routing_issues,
            has_reviewers => publication.has_reviewers,
            // The teams that such a condition sends applications to, for nobody to review them.
            teams_without_members => publication.teams_without_members,
            closing_time_has_passed => publication.closing_time_has_passed,
            // The applications made to try the draft out, which publishing it deletes.
            tests_count,
            version => publication.version,
            can,
        },
    ))
}

/// Publishes a draft, the changes to the form of a published repository, or reopens a closed one,
/// as it was confirmed. What stands in the way is looked for once, as it is published, rather than
/// by the policy as well.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    mut repository: Repository,
    user_agent: UserAgent,
    Query(seen): Query<Seen>,
) -> laravel::Result<Redirect> {
    user.authorize(RepositoryPolicy::update, &repository).await?;

    let notice = match repository.state {
        RepositoryState::Draft => Notice::RepositoryPublished,
        RepositoryState::Published => Notice::FormPublished,
        RepositoryState::Closed => Notice::RepositoryReopened,
    };

    repository
        .publish_as_confirmed(&seen.version, &user, &user_agent)
        .await
        .map_err(for_the_confirmation)?;
    notice.flash()?;

    Ok(redirect!(repositories::show, &repository))
}

/// A publication that is no longer the one that was confirmed goes back to the page that
/// confirms it, which shows what it has become.
fn for_the_confirmation(error: laravel::Error) -> laravel::Error {
    if error.downcast_ref::<PublicationChanged>().is_none() {
        return error;
    }

    let mut errors = InvalidInput::new();
    errors.add("version", error.to_string());

    errors.into()
}
