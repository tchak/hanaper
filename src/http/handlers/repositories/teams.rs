pub mod routing_rule;

use laravel::inertia::{Page, props};
use laravel::lang;
use laravel::prelude::*;
use laravel::str::Uuid;
use laravel::validation::invalid;
use serde_json::json;

use crate::http::{Notice, render_page};
use crate::models::{Application, OptionSet, Organization, Repository, RepositoryRevision, RoutingRule, Team, User};
use crate::policies::RepositoryPolicy;

#[laravel::input]
#[validate(authorize(RepositoryPolicy::update, route))]
pub struct Assignment {
    #[validate(required, label = "team")]
    team_id: Uuid,
}

/// The teams assigned to the repository, what sends applications to each, and the form that
/// assigns another.
pub async fn index(user: Authenticated<User>, repository: Repository) -> laravel::Result<Page> {
    user.authorize(RepositoryPolicy::update, &repository).await?;

    let organization = Organization::find_or_fail(repository.organization_id).await?;

    let mut assigned = repository
        .teams()
        .query()
        .with_count(Team::memberships)
        .with_count_where(
            Team::applications,
            Application::repository_revision.exists_where(RepositoryRevision::repository_id.eq(repository.id)),
        )
        .order_by(Team::name)
        .order_by(Team::id)
        .get()
        .await?;
    // The default team comes first.
    assigned.sort_by_key(|team| !repository.is_default_team(team));

    let rules = repository.rules_in_order().await?;
    let is_shared = assigned.len() > 1;
    let teams: Vec<_> = assigned
        .iter()
        .map(|team| {
            let applications_count = team.applications.count();
            let is_default = repository.is_default_team(team);
            let members_count = team.memberships.count();

            json!({
                "id": team.id,
                "name": team.name,
                "description": team.description,
                "members_count": members_count,
                "applications_count": applications_count,
                "is_default": is_default,
                "can_remove": !is_default && applications_count == 0,
                // A repository that is no longer a draft needs a default team with members.
                "can_make_default": !is_default && (!repository.needs_reviewers() || members_count > 0),
                // A condition picks among several teams. The default one can have its own, to come ahead of another.
                "can_be_routed_to": is_shared
                    && rules.iter().all(|rule| rule.team.id != team.id)
                    && (!repository.needs_reviewers() || members_count > 0),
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

    let schema = repository.active_schema().await?;
    let routing = RoutingRule::check(&rules, &schema).await?;
    let set_options = rules
        .iter()
        .flat_map(|rule| schema.set_options_routed_by(&rule.condition))
        .collect();
    let routing_rules: Vec<_> = rules
        .iter()
        .zip(&routing.issues)
        .enumerate()
        .map(|(index, (rule, issue))| {
            let overlapped = routing.overlaps.iter().filter(|(_, later)| *later == index);
            let overlapped: Vec<_> = overlapped.map(|(earlier, _)| &rules[*earlier].team.name).collect();

            json!({
                "team": { "id": rule.team.id, "name": rule.team.name },
                "condition": schema.described_route(&rule.condition),
                "issue": issue,
                // The teams ahead of it that may have an application it would have.
                "overlapped_by": overlapped,
            })
        })
        .collect();

    Ok(render_page(
        "Repositories/Teams",
        lang::get!("Teams of :name", name = repository.name),
        props! {
            repository => json!({ "id": repository.id, "name": repository.name }),
            organization => json!({ "id": organization.id, "name": organization.name }),
            teams,
            // In the order they are gone through.
            routing_rules,
            // Whether there was too much to compare to tell of all those that overlap.
            has_unchecked_overlaps => routing.has_unchecked_overlaps,
            // The labels of the options they name, for those an option set keeps.
            set_options => OptionSet::labels(&set_options).await?,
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
        invalid!(team_id => lang::get!("Choose a team of the repository's organisation."));
    };

    if repository.has_team(&team).await? {
        invalid!(team_id => lang::get!("This team is already assigned to the repository."));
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
