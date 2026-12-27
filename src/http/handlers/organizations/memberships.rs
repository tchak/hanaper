use laravel::db;
use laravel::lang;
use laravel::prelude::*;
use laravel::validation::{Rule, Rules, invalid};

use crate::http::Notice;
use crate::http::handlers::organizations;
use crate::models::{Invitable, Invites, Organization, OrganizationMembership, User};
use crate::policies::OrganizationPolicy;

#[laravel::input]
#[validate(authorize(OrganizationPolicy::update, route), rules = Self::rules)]
pub struct NewMember {
    #[transform(lowercase)]
    #[validate(required, email, max_length(255))]
    email: String,
}

impl NewMember {
    async fn rules(&self, request: &Request, rules: Rules) -> laravel::Result<Rules> {
        let organization: Organization = request.bound().await?;

        Ok(rules.field("email", [Rule::custom(Invitable(organization))]))
    }
}

/// Invites the person, who joins once they accept.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    organization: Organization,
    Valid(input): Valid<NewMember>,
) -> laravel::Result<Redirect> {
    // The rule already looked, but somebody else may have invited them meanwhile.
    if let Err(refusal) = organization.invite(&input.email, &user).await? {
        invalid!(email => refusal.message::<Organization>());
    }

    Notice::MemberInvited.flash()?;

    Ok(Redirect::back())
}

/// Takes the member off the organization, and off nothing else: they stay in its teams, on purpose.
/// See `TeamMembership`.
pub async fn destroy(
    Authenticated(user): Authenticated<User>,
    organization: Organization,
    membership: OrganizationMembership,
) -> laravel::Result<Redirect> {
    user.authorize(OrganizationPolicy::update, &organization).await?;

    let leaving = membership.user_id == user.id;

    db::transaction(async |_| {
        // Removals of the same organization wait for each other here, so two members leaving at
        // once can't empty it.
        organization.locked().await?;

        // Whoever was removed since they asked, which was waited for just above, removes nobody.
        let is_still_member = organization
            .memberships()
            .filter(OrganizationMembership::user_id.eq(user.id))
            .exists()
            .await?;

        if !is_still_member {
            return Err(laravel::abort(404));
        }

        let others = organization
            .memberships()
            .filter(OrganizationMembership::id.ne(membership.id));

        if !others.exists().await? {
            return Err(laravel::abort_with(
                409,
                lang::get!("An organisation must keep at least one member."),
            ));
        }

        membership.delete().await
    })
    .await?;

    if leaving {
        Notice::OrganizationLeft.flash()?;

        return Ok(redirect!(organizations::index));
    }

    Notice::MemberRemoved.flash()?;

    Ok(redirect!(organizations::members::index, &organization))
}
