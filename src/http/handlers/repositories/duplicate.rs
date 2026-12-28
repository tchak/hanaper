use laravel::db;
use laravel::inertia::{Page, props};
use laravel::lang;
use laravel::prelude::*;
use laravel::validation::{Rule, Rules};
use serde_json::json;

use crate::http::handlers::{organizations, repositories};
use crate::http::{NoAddress, Notice, SingleLine, render_page};
use crate::models::{Copied, Duplicate, Organization, Repository, Slug, Untaken, User};
use crate::policies::RepositoryPolicy;

#[laravel::input]
#[validate(authorize(RepositoryPolicy::update, route), rules = Self::rules)]
pub struct NewDuplicate {
    #[validate(required, max_length(255), SingleLine, NoAddress)]
    name: String,
    #[validate(max_length(2000))]
    description: Option<String>,
    #[validate(required, Slug)]
    path: String,
    #[validate(label = "form")]
    copies_form: bool,
    #[validate(label = "teams")]
    copies_teams: bool,
    #[validate(label = "submission")]
    copies_submission: bool,
    #[validate(label = "closing")]
    copies_closing: bool,
    #[validate(label = "labels")]
    copies_labels: bool,
}

impl NewDuplicate {
    async fn rules(&self, request: &Request, rules: Rules) -> laravel::Result<Rules> {
        let repository: Repository = request.bound().await?;

        Ok(rules.field(
            "path",
            [Rule::custom(Untaken {
                organization_id: repository.organization_id,
                holder: None,
            })],
        ))
    }
}

/// Where the duplicate of a repository, in any state, is named, and what it has of it is chosen.
pub async fn create(user: Authenticated<User>, repository: Repository) -> laravel::Result<Page> {
    user.authorize(RepositoryPolicy::update, &repository).await?;

    let organization = Organization::find_or_fail(repository.organization_id).await?;
    let suggested_name = lang::get!("Copy of :name", name = repository.name);
    // The form of a draft that was never published is copied as it is.
    let has_unpublished_changes = repository.has_history() && repository.has_changes().await?;
    let has_routing_rules = !repository.rules_in_order().await?.is_empty();

    Ok(render_page(
        "Repositories/Duplicate",
        lang::get!("Duplicate :name", name = repository.name),
        props! {
            repository => json!({
                "id": repository.id,
                "name": repository.name,
                "description": repository.description,
            }),
            organization => json!({ "id": organization.id, "name": organization.name }),
            suggested_name => suggested_name.chars().take(255).collect::<String>(),
            // What isn't copied, along with the form, the teams and the closing.
            has_unpublished_changes,
            has_routing_rules,
            closing_time_has_passed => repository.closing_time_has_passed(),
        },
    ))
}

pub async fn store(repository: Repository, Valid(input): Valid<NewDuplicate>) -> laravel::Result<Redirect> {
    let organization = Organization::find_or_fail(repository.organization_id).await?;
    let duplicate = Duplicate {
        name: input.name,
        description: input.description,
        path: input.path,
        copied: Copied {
            form: input.copies_form,
            teams: input.copies_teams,
            submission: input.copies_submission,
            closing: input.copies_closing,
            labels: input.copies_labels,
        },
    };

    let duplicate = db::transaction(async |_| {
        organizations::repositories::make_room(&organization).await?;

        repository.duplicate(duplicate).await
    })
    .await?;

    Notice::RepositoryDuplicated.flash()?;

    Ok(redirect!(repositories::show, &duplicate))
}
