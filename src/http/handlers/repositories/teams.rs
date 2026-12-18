use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::str::Uuid;
use laravel::validation::invalid;
use serde_json::json;

use crate::http::Notice;
use crate::models::{Application, Organization, Repository, Team, User};
use crate::policies::RepositoryPolicy;

#[laravel::input]
#[validate(authorize(RepositoryPolicy::update, route))]
pub struct Assignment {
    #[validate(required, label = "team")]
    team_id: Uuid,
}

/// The teams assigned to the repository, and the form that assigns another.
pub async fn index(user: Authenticated<User>, repository: Repository) -> laravel::Result<Page> {
    user.authorize(RepositoryPolicy::update, &repository).await?;

    let organization = Organization::find_or_fail(repository.organization_id).await?;

    let mut assigned = repository
        .teams()
        .query()
        .with_count(Team::memberships)
        .order_by(Team::name)
        .order_by(Team::id)
        .get()
        .await?;
    // The default team comes first.
    assigned.sort_by_key(|team| !repository.is_default_team(team));

    let with_applications: Vec<Option<Uuid>> = repository
        .applications()
        .filter(Application::team_id.is_not_null())
        .distinct()
        .pluck(Application::team_id)
        .await?;

    let teams: Vec<_> = assigned
        .iter()
        .map(|team| {
            let has_applications = with_applications.contains(&Some(team.id));
            let is_default = repository.is_default_team(team);
            let members_count = team.memberships.count();

            json!({
                "id": team.id,
                "name": team.name,
                "description": team.description,
                "members_count": members_count,
                "is_default": is_default,
                "has_applications": has_applications,
                "can_remove": !is_default && !has_applications,
                // A repository that is no longer a draft needs a default team with members.
                "can_make_default": !is_default && (!repository.needs_reviewers() || members_count > 0),
            })
        })
        .collect();

    let available_teams: Vec<_> = organization
        .teams()
        .filter(Team::id.is_not_in(assigned.iter().map(|team| team.id)))
        .order_by(Team::name)
        .order_by(Team::id)
        .get()
        .await?
        .iter()
        .map(|team| json!({ "id": team.id, "name": team.name }))
        .collect();

    Ok(inertia::render(
        "Repositories/Teams",
        props! {
            repository => json!({ "id": repository.id, "name": repository.name }),
            organization => json!({ "id": organization.id, "name": organization.name }),
            teams,
            available_teams,
        },
    ))
}

/// Assigns the team, which becomes the default one if it is the first: see `Repository::assign`.
pub async fn store(repository: Repository, Valid(input): Valid<Assignment>) -> laravel::Result<Redirect> {
    let team = Team::query()
        .filter(Team::id.eq(input.team_id))
        .filter(Team::organization_id.eq(repository.organization_id))
        .first()
        .await?;

    let Some(team) = team else {
        invalid!(team_id => "Choose a team of the repository's organisation.");
    };

    if repository.has_team(&team).await? {
        invalid!(team_id => "This team is already assigned to the repository.");
    }

    repository.assign(&team).await?;

    Notice::TeamAssigned.flash()?;

    Ok(redirect!(index, &repository))
}

pub async fn destroy(user: Authenticated<User>, repository: Repository, team: Team) -> laravel::Result<Redirect> {
    user.authorize(RepositoryPolicy::update, &repository).await?;

    repository.unassign(&team).await?;

    Notice::TeamUnassigned.flash()?;

    Ok(redirect!(index, &repository))
}
