pub mod position;

use std::collections::BTreeSet;

use laravel::inertia::{Page, props};
use laravel::lang;
use laravel::prelude::*;
use laravel::validation::{InvalidInput, invalid};
use serde_json::{Value, json};

use crate::http::handlers::repositories::schema::conditions;
use crate::http::handlers::repositories::teams;
use crate::http::{Notice, render_page};
use crate::models::schema::condition::{Contradiction, RuleIssue};
use crate::models::schema::{Condition, RouteIssue};
use crate::models::{OptionSet, Organization, Repository, RoutingRule, RoutingRuleRefused, Schema, Team, User};
use crate::policies::RepositoryPolicy;

#[laravel::input]
#[validate(authorize(RepositoryPolicy::update, route))]
pub struct RuleInput {
    /// What sends an application to the team, the way a condition is written: see `NodeInput`.
    #[validate(required)]
    condition: Value,
}

/// Where a manager says which applications go to one of the repository's teams, by the fields of
/// the form that applications are answering.
pub async fn edit(user: Authenticated<User>, repository: Repository, team: Team) -> laravel::Result<Page> {
    user.authorize(RepositoryPolicy::update, &repository).await?;

    let organization = Organization::find_or_fail(repository.organization_id).await?;
    let schema = repository.active_schema().await?;
    let rules: Vec<RoutingRule> = repository.rule_of(&team).await?.into_iter().collect();
    let issue = RoutingRule::issues(&rules, &schema).await?.pop().flatten();
    let condition = rules.first().map(|rule| &rule.condition);
    let set_options = condition
        .map(|condition| schema.set_options_routed_by(condition))
        .unwrap_or_default();
    let sources: Vec<_> = schema.routing_scope().sources().iter().map(|node| &node.id).collect();

    Ok(render_page(
        "Repositories/RoutingRule",
        lang::get!(
            "Applications for :team, :repository",
            team = team.name,
            repository = repository.name,
        ),
        props! {
            repository => json!({ "id": repository.id, "name": repository.name }),
            organization => json!({ "id": organization.id, "name": organization.name }),
            team => json!({ "id": team.id, "name": team.name }),
            condition,
            // What keeps the condition from sending any application to the team, or some of them.
            issue,
            nodes => schema.nodes(),
            // The fields a condition can look at, among the nodes.
            sources,
            conditions => conditions(),
            set_options => OptionSet::labels(&set_options).await?,
            decimals => Schema::MAX_DECIMALS,
        },
    ))
}

pub async fn update(repository: Repository, team: Team, Valid(input): Valid<RuleInput>) -> laravel::Result<Redirect> {
    let condition = match Condition::parse(&input.condition) {
        Ok(condition) => condition,
        Err(error) => invalid!("condition" => error.to_string()),
    };

    repository
        .set_routing_rule(&team, condition)
        .await
        .map_err(for_the_form)?;

    Notice::RoutingRuleSaved.flash()?;

    Ok(redirect!(teams::index, &repository))
}

pub async fn destroy(user: Authenticated<User>, repository: Repository, team: Team) -> laravel::Result<Redirect> {
    user.authorize(RepositoryPolicy::update, &repository).await?;

    repository.remove_routing_rule(&team).await?;

    Notice::RoutingRuleRemoved.flash()?;

    Ok(redirect!(teams::index, &repository))
}

/// What is refused of a condition goes back to its form, under each of the rules it holds that has
/// a part in it: `condition.1` for the second one.
fn for_the_form(error: laravel::Error) -> laravel::Error {
    let Some(refusal) = error.downcast_ref::<RoutingRuleRefused>() else {
        return error;
    };

    let mut errors = InvalidInput::new();
    // A rule on its own is the first one, as it would be among others.
    let field = |place: &[usize]| format!("condition.{}", place.last().copied().unwrap_or(0));

    match refusal {
        RoutingRuleRefused::Unfit(RouteIssue::Broken { issues }) if !issues.is_empty() => {
            for issue in issues {
                let message = match &issue.issue {
                    RuleIssue::SourceOutOfScope => {
                        lang::get!("Applications can't be sent to a team by the answer to this field.")
                    }
                    issue => issue.to_string(),
                };

                errors.add(field(&issue.rule), message);
            }
        }
        RoutingRuleRefused::Unfit(RouteIssue::NeverMet { contradictions }) => {
            errors.add("condition", lang::get!("No application can meet this condition."));

            for place in at_odds(contradictions) {
                errors.add(
                    field(&place),
                    lang::get!("This rule can't be met, on its own or along with the others."),
                );
            }
        }
        RoutingRuleRefused::Unfit(RouteIssue::RulesNeverMet { rules }) => {
            for rule in rules {
                errors.add(field(&rule.place), lang::get!("No application can meet this rule."));
            }
        }
        RoutingRuleRefused::Malformed(_) | RoutingRuleRefused::Unfit(_) => {
            errors.add("condition", refusal.to_string());
        }
    }

    errors.into()
}

/// The places of the rules that have a part in what keeps the condition from being met, each once.
fn at_odds(contradictions: &[Contradiction]) -> BTreeSet<Vec<usize>> {
    contradictions
        .iter()
        .flat_map(|contradiction| {
            let needing = contradiction.others.iter().filter_map(|other| other.needed_by.as_ref());

            contradiction.rules.iter().chain(needing).cloned()
        })
        .collect()
}
