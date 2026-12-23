use laravel::db;
use laravel::inertia::{Page, props};
use laravel::lang;
use laravel::model::create;
use laravel::prelude::*;
use laravel::validation::invalid;
use serde_json::json;

use crate::http::handlers::teams;
use crate::http::{NoAddress, SingleLine, render_page};
use crate::models::{Organization, Team, User};
use crate::policies::OrganizationPolicy;

#[laravel::input(fills = Team)]
#[validate(authorize(OrganizationPolicy::update, route))]
pub struct NewTeam {
    #[validate(required, max_length(255), SingleLine, NoAddress)]
    pub name: String,
    #[validate(max_length(2000))]
    pub description: Option<String>,
}

pub async fn index(user: Authenticated<User>, organization: Organization) -> laravel::Result<Page> {
    user.authorize(OrganizationPolicy::view, &organization).await?;

    let teams: Vec<_> = organization
        .teams()
        .with_count((Team::memberships, Team::repositories, Team::applications))
        .order_by(Team::name)
        .order_by(Team::id)
        .get()
        .await?
        .iter()
        .map(|team| {
            json!({
                "id": team.id,
                "name": team.name,
                "description": team.description,
                "members_count": team.memberships.count(),
                "repositories_count": team.repositories.count(),
                // Only a submitted application has a team.
                "applications_count": team.applications.count(),
            })
        })
        .collect();

    Ok(render_page(
        "Organizations/Teams",
        lang::get!("Teams of :name", name = organization.name),
        props! { organization, teams },
    ))
}

pub async fn create(user: Authenticated<User>, organization: Organization) -> laravel::Result<Page> {
    user.authorize(OrganizationPolicy::update, &organization).await?;

    Ok(render_page(
        "Teams/Create",
        lang::get!("Add team"),
        props! { organization },
    ))
}

pub async fn store(organization: Organization, Valid(input): Valid<NewTeam>) -> laravel::Result<Redirect> {
    let team = db::transaction(async |_| {
        organization.locked().await?;

        if organization.teams().count().await? >= Team::MAX_PER_ORGANIZATION {
            invalid!(name => lang::get!("An organisation can't have more than :max teams.", max = Team::MAX_PER_ORGANIZATION));
        }

        create!(Team {
            organization: &organization,
            ..input
        })
        .await
    })
    .await?;

    Ok(redirect!(teams::show, &team))
}
