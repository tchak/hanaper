use laravel::prelude::*;
use laravel::validation::{Rule, Rules, invalid};

use crate::http::Notice;
use crate::http::handlers::applications;
use crate::models::{Application, ApplicationOwnership, Invitable, Invites, User};
use crate::policies::ApplicationPolicy;

#[laravel::input]
#[validate(authorize(ApplicationPolicy::manage_owners, route), rules = Self::rules)]
pub struct NewOwner {
    #[transform(lowercase)]
    #[validate(required, email, max_length(255))]
    email: String,
}

impl NewOwner {
    async fn rules(&self, request: &Request, rules: Rules) -> laravel::Result<Rules> {
        let application: Application = request.bound().await?;

        Ok(rules.field("email", [Rule::custom(Invitable(application))]))
    }
}

/// Invites the person, who owns the application once they accept.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    application: Application,
    Valid(input): Valid<NewOwner>,
) -> laravel::Result<Redirect> {
    // The rule already looked, but somebody else may have invited them meanwhile.
    if let Err(refusal) = application.invite(&input.email, &user).await? {
        invalid!(email => refusal.message::<Application>());
    }

    Notice::MemberInvited.flash()?;

    Ok(Redirect::back())
}

pub async fn destroy(
    Authenticated(user): Authenticated<User>,
    application: Application,
    ownership: ApplicationOwnership,
) -> laravel::Result<Redirect> {
    user.authorize(ApplicationPolicy::manage_owners, &application).await?;

    let leaving = ownership.user_id == user.id;

    application.remove_owner(ownership).await?;

    if leaving {
        Notice::ApplicationLeft.flash()?;

        return Ok(redirect!(applications::index));
    }

    Notice::OwnerRemoved.flash()?;

    Ok(redirect!(applications::owners::index, &application))
}
