use laravel::db;
use laravel::inertia::{Page, props};
use laravel::lang;
use laravel::model::create;
use laravel::prelude::*;
use laravel::validation::{Rule, Rules, invalid};

use crate::http::handlers::repositories;
use crate::http::{NoAddress, SingleLine, render_page};
use crate::models::{Organization, Repository, Slug, Untaken, User};
use crate::policies::OrganizationPolicy;

#[laravel::input]
#[validate(authorize(OrganizationPolicy::update, route), rules = Self::rules)]
pub struct NewRepository {
    #[validate(required, max_length(255), SingleLine, NoAddress)]
    pub name: String,
    #[validate(max_length(2000))]
    pub description: Option<String>,
    #[validate(required, Slug)]
    pub path: String,
}

impl NewRepository {
    async fn rules(&self, request: &Request, rules: Rules) -> laravel::Result<Rules> {
        let organization: Organization = request.bound().await?;

        Ok(rules.field(
            "path",
            [Rule::custom(Untaken {
                organization_id: organization.id,
                holder: None,
            })],
        ))
    }
}

pub async fn create(user: Authenticated<User>, organization: Organization) -> laravel::Result<Page> {
    user.authorize(OrganizationPolicy::update, &organization).await?;

    Ok(render_page(
        "Organizations/Repositories/Create",
        lang::get!("Add repository"),
        props! { organization },
    ))
}

pub async fn store(organization: Organization, Valid(input): Valid<NewRepository>) -> laravel::Result<Redirect> {
    let NewRepository {
        name,
        description,
        path,
    } = input;

    // The repository, its draft revision and its path are created together or not at all.
    let repository = db::transaction(async |_| {
        make_room(&organization).await?;

        let repository = create!(Repository {
            organization: &organization,
            name,
            description,
        })
        .await?;

        repository.change_draft_path(&path).await?;

        Ok(repository)
    })
    .await?;

    Ok(redirect!(repositories::show, &repository))
}

/// Has whoever else is adding a repository to the organization wait until the transaction ends, and
/// refuses one more than it can have.
pub async fn make_room(organization: &Organization) -> laravel::Result<()> {
    organization.locked().await?;

    if organization.repositories().count().await? >= Repository::MAX_PER_ORGANIZATION {
        invalid!(name => lang::get!("An organisation can't have more than :max repositories.", max = Repository::MAX_PER_ORGANIZATION));
    }

    Ok(())
}
