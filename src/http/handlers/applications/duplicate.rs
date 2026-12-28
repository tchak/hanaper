use laravel::auth::MustVerifyEmail;
use laravel::inertia::{Page, props};
use laravel::lang;
use laravel::prelude::*;
use laravel::str::Uuid;
use laravel::validation::invalid;
use serde_json::json;

use crate::http::handlers::applications;
use crate::http::{Notice, render_application_page};
use crate::models::{Application, ApplicationOwnership, Repository, User};
use crate::policies::ApplicationPolicy;

#[laravel::input]
#[validate(authorize(ApplicationPolicy::duplicate, route))]
pub struct NewDuplicate {
    #[validate(label = "answers")]
    copies_answers: bool,
    /// The ownerships of those who are kept, among the other owners of the application.
    #[validate(distinct, max_items(200))]
    owners: Vec<Uuid>,
}

/// Where an owner says what the application they start from another has of it.
pub async fn create(Authenticated(user): Authenticated<User>, application: Application) -> laravel::Result<Page> {
    user.authorize(ApplicationPolicy::duplicate, &application).await?;

    let mut repository = application.repository().first_or_fail().await?;
    repository.load(Repository::organization).await?;
    let owners: Vec<_> = owners_to_keep(&application, &user)
        .await?
        .iter()
        .map(|ownership| json!({ "id": ownership.id, "email": ownership.user.email }))
        .collect();

    Ok(render_application_page(
        "Applications/Duplicate",
        lang::get!("Duplicate the application to :name", name = repository.name),
        &repository,
        props! {
            application => json!({ "id": application.id }),
            repository => json!({ "name": repository.name }),
            organization => json!({ "name": repository.organization.name }),
            // The other owners, who can be kept.
            owners,
            // Whether the form was changed since the one the application answers.
            has_other_form => application.repository_revision_id != repository.active_revision_id().await?,
        },
    ))
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    application: Application,
    Valid(input): Valid<NewDuplicate>,
) -> laravel::Result<Redirect> {
    let kept: Vec<ApplicationOwnership> = owners_to_keep(&application, &user)
        .await?
        .into_iter()
        .filter(|ownership| input.owners.contains(&ownership.id))
        .collect();

    if kept.len() != input.owners.len() {
        invalid!(owners => lang::get!("Someone you chose no longer owns the application. Choose again who to keep."));
    }

    let duplicate = application.duplicate(&user, input.copies_answers, &kept).await?;

    match kept.is_empty() {
        true => Notice::ApplicationDuplicated,
        false => Notice::ApplicationDuplicatedWithOwners,
    }
    .flash()?;

    Ok(redirect!(applications::show, &duplicate))
}

/// The other owners of the application, for a user who can invite them: one who hasn't confirmed their
/// address invites nobody.
async fn owners_to_keep(application: &Application, user: &User) -> laravel::Result<Vec<ApplicationOwnership>> {
    match user.has_verified_email() {
        true => application.co_owners(user).await,
        false => Ok(Vec::new()),
    }
}
