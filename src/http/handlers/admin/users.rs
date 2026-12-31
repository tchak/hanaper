pub mod administrator;
pub mod creator;
pub mod creator_request;
pub mod lock;

use laravel::auth::MustVerifyEmail;
use laravel::inertia::{Page, props};
use laravel::lang;
use laravel::prelude::*;
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::http::render_page;
use crate::models::{AccountEvent, CreatorRequest, Organization, User, UserEmail};
use crate::policies::UserPolicy;

const PER_PAGE: u64 = 25;

/// The accounts a list is narrowed to.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum Only {
    Administrators,
    Locked,
    /// Those who wait for an answer to their request to create organizations.
    Requesting,
}

#[laravel::query]
#[derive(Serialize)]
pub struct Filters {
    /// Part of an address of the accounts to list, be it their primary one or another.
    #[transform(lowercase)]
    #[validate(max_length(255))]
    search: Option<String>,
    only: Option<Only>,
}

/// Every account of the platform, the latest first, a page at a time.
pub async fn index(Query(filters): Query<Filters>) -> laravel::Result<Page> {
    let users = User::query()
        .when_some(filters.search.as_deref(), |users, search| {
            users.has_where(User::emails, UserEmail::email.contains(search))
        })
        .when_some(filters.only, |users, only| match only {
            Only::Administrators => users.filter(User::administrator_since.is_not_null()),
            Only::Locked => users.filter(User::locked_at.is_not_null()),
            Only::Requesting => users.has_where(User::creator_requests, CreatorRequest::answered_at.is_null()),
        })
        .with_count(User::organization_memberships)
        .with_count_where(User::creator_requests, CreatorRequest::answered_at.is_null())
        .order_by(User::created_at.desc())
        .order_by(User::id.desc())
        .paginate(PER_PAGE)
        .await?
        .appends(&filters);

    let users = users.map(|user| {
        json!({
            "id": user.id,
            "email": user.email,
            "created_at": user.created_at,
            "is_confirmed": user.has_verified_email(),
            "has_two_factor": user.has_two_factor(),
            "is_administrator": user.is_administrator(),
            "is_locked": user.is_locked(),
            "organizations": user.organization_memberships.count(),
            "is_requesting": user.creator_requests.count() > 0,
        })
    });

    let requesting = CreatorRequest::query()
        .filter(CreatorRequest::answered_at.is_null())
        .count()
        .await?;

    Ok(render_page(
        "Admin/Users/Index",
        lang::get!("Accounts"),
        props! { users, filters, requesting },
    ))
}

/// An account: what it signs in with, where it belongs, and what administrators did to it. Nothing
/// of what its organizations, its teams or its applications hold.
pub async fn show(Authenticated(administrator): Authenticated<User>, user: User) -> laravel::Result<Page> {
    administrator.authorize(UserPolicy::view, &user).await?;

    let emails: Vec<_> = user
        .emails()
        .order_by(UserEmail::created_at)
        .order_by(UserEmail::id)
        .get()
        .await?
        .iter()
        .map(|email| {
            json!({
                "email": email.email,
                "is_confirmed": email.is_confirmed(),
                "is_primary": email.is_primary_of(&user),
            })
        })
        .collect();

    let organizations = Organization::with_member(&user)
        .order_by(Organization::name)
        .order_by(Organization::id)
        .pluck(Organization::name)
        .await?;

    let events: Vec<_> = user
        .account_events()
        .with(AccountEvent::administrator)
        .order_by(AccountEvent::created_at.desc())
        .order_by(AccountEvent::id.desc())
        .get()
        .await?
        .iter()
        .map(|event| {
            json!({
                "id": event.id,
                "kind": event.kind,
                "administrator": event.administrator.as_ref().map(|administrator| &administrator.email),
                "reason": event.reason,
                "created_at": event.created_at,
            })
        })
        .collect();

    let request = user
        .waiting_creator_requests()
        .first()
        .await?
        .map(|request| json!({ "message": request.message, "created_at": request.created_at }));

    let can = json!({
        "lock": administrator.can(UserPolicy::lock, &user).await?,
        "promote": administrator.can(UserPolicy::promote, &user).await?,
        "demote": administrator.can(UserPolicy::demote, &user).await?,
    });

    Ok(render_page(
        "Admin/Users/Show",
        &user.email,
        props! {
            user => json!({
                "id": user.id,
                "email": user.email,
                "created_at": user.created_at,
                "has_two_factor": user.has_two_factor(),
                "administrator_since": user.administrator_since,
                "locked_at": user.locked_at,
                "organization_creator_since": user.organization_creator_since,
            }),
            request,
            emails,
            organizations,
            events,
            can,
        },
    ))
}
