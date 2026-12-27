use laravel::db;
use laravel::errors::Status;
use laravel::lang;
use laravel::model::{Joined, joined};
use laravel::str::Uuid;
use laravel::task;

use crate::models::schema::{Condition, ParseError, RouteIssue, Routing, Schema};
use crate::models::{Application, Form, OptionSet, Repository, RepositoryRevision, Team, TeamAssignment};

/// What sends an application to a team of its repository: the answers its owners submit meet the
/// condition. The rules of a repository are gone through in their order, and the first one that is
/// met has it. An application that meets none goes to the default team.
///
/// A rule looks at the form applications are answering: the published one, or the draft of a
/// repository that never was published. It is held to it when it is saved, and follows it from
/// then on: see `Schema::settle_route`. A form that a rule doesn't fit isn't published.
///
/// It is kept with the assignment of the team to the repository, and goes with it: see
/// `TeamAssignment`.
#[derive(Clone, Debug)]
pub struct RoutingRule {
    pub team: Team,
    pub condition: Condition,
}

/// Why a rule isn't saved.
#[derive(Clone, Debug, thiserror::Error, Status)]
#[status(422)]
pub enum RoutingRuleRefused {
    #[error("{0}")]
    Malformed(ParseError),
    #[error("{}", lang::get!("The condition doesn't fit the form of the repository."))]
    Unfit(RouteIssue),
}

impl RoutingRule {
    fn of(team: Joined<Team, TeamAssignment>) -> Option<RoutingRule> {
        let condition = team.join.routing_condition.clone()?;

        Some(RoutingRule {
            team: team.model,
            condition,
        })
    }

    fn conditions(rules: &[RoutingRule]) -> Vec<Condition> {
        rules.iter().map(|rule| rule.condition.clone()).collect()
    }

    /// What is wrong with each of the rules, held to the schema.
    pub async fn issues(rules: &[RoutingRule], schema: &Schema) -> laravel::Result<Vec<Option<RouteIssue>>> {
        issues(RoutingRule::conditions(rules), schema).await
    }

    /// The same, along with the rules that overlap, which take longer to find.
    pub async fn check(rules: &[RoutingRule], schema: &Schema) -> laravel::Result<Routing> {
        let conditions = RoutingRule::conditions(rules);
        let schema = schema.clone();

        Ok(task::spawn_blocking(move || schema.routing(&conditions, Schema::latest_now())).await?)
    }
}

/// Holds the conditions to the schema, away from the threads that answer requests: see
/// `RepositoryRevision::issues`.
async fn issues(conditions: Vec<Condition>, schema: &Schema) -> laravel::Result<Vec<Option<RouteIssue>>> {
    let schema = schema.clone();

    Ok(task::spawn_blocking(move || schema.route_issues(&conditions, Schema::latest_now())).await?)
}

impl Repository {
    /// The rules in their order.
    pub async fn rules_in_order(&self) -> laravel::Result<Vec<RoutingRule>> {
        let teams = self
            .teams()
            .joined()
            .query(|teams| {
                teams
                    .filter(TeamAssignment::routing_condition.is_not_null())
                    .order_by(TeamAssignment::routing_position)
                    .order_by(Team::id)
            })
            .get()
            .await?;

        Ok(teams.into_iter().filter_map(RoutingRule::of).collect())
    }

    /// The rule that sends applications to the team, if it has one.
    pub async fn rule_of(&self, team: &Team) -> laravel::Result<Option<RoutingRule>> {
        Ok(self.teams().joined().find(team.id).await?.and_then(RoutingRule::of))
    }

    /// The team the application goes to with the answers of the form, which the schema shows: that
    /// of the first rule they meet, or the default one. Without any rule, an application that has
    /// a team stays with it.
    pub(super) async fn route(
        &self,
        application: &Application,
        schema: &Schema,
        form: &Form,
    ) -> laravel::Result<Option<Uuid>> {
        let rules = self.rules_in_order().await?;

        if rules.is_empty() {
            return Ok(application.team_id.or(self.default_team_id));
        }

        let scope = schema.routing_scope();
        let met = rules.iter().find(|rule| form.meets(&rule.condition, &scope));

        Ok(met.map(|rule| rule.team.id).or(self.default_team_id))
    }

    /// Gives the team, one of the repository's, the rule that sends applications to it, in place of
    /// the one it had. A new one comes after the others. Once the repository is no longer a
    /// draft, the team needs a member to review them.
    pub async fn set_routing_rule(&self, team: &Team, condition: Condition) -> laravel::Result<()> {
        db::transaction(async |_| {
            // The form that is published, and the other rules, stay as they are meanwhile.
            let current = self.locked().await?;

            if !current.has_team(team).await? {
                return Err(laravel::abort_with(
                    409,
                    lang::get!("This team is no longer assigned to the repository."),
                ));
            }

            // Removing the team's last member waits here, or is waited for.
            team.locked().await?;

            if current.needs_reviewers() && !team.memberships().exists().await? {
                return Err(laravel::abort_with(
                    409,
                    lang::get!("A team needs at least one member before applications are sent to it."),
                ));
            }

            condition.read_back().map_err(RoutingRuleRefused::Malformed)?;
            current.check_route(&condition).await?;

            let mut rules = current.rules_in_order().await?;
            let rule = RoutingRule {
                team: team.clone(),
                condition,
            };

            match rules.iter_mut().find(|rule| rule.team.id == team.id) {
                Some(held) => *held = rule,
                None => rules.push(rule),
            }

            self.save_rules(&rules).await
        })
        .await
    }

    /// Refuses a condition that the form applications are answering doesn't take, or that none of
    /// them could meet.
    async fn check_route(&self, condition: &Condition) -> laravel::Result<()> {
        let schema = self.active_schema().await?;

        // Lost options leave the rule to complete, which is refused as well.
        let mut held = condition.clone();
        let gone = OptionSet::missing(schema.set_options_routed_by(&held)).await?;
        schema.forget_set_options_of(&mut held, &gone);

        let is_whole = held == *condition;
        let issue = issues(vec![held], &schema).await?.swap_remove(0);

        match issue {
            Some(issue) => Err(RoutingRuleRefused::Unfit(issue).into()),
            None if !is_whole => Err(RoutingRuleRefused::Unfit(RouteIssue::Broken { issues: Vec::new() }).into()),
            None => Ok(()),
        }
    }

    /// Takes the rule of the team away, if it has one.
    pub async fn remove_routing_rule(&self, team: &Team) -> laravel::Result<()> {
        db::transaction(async |_| {
            self.locked().await?;

            self.teams()
                .update_join_row(
                    team,
                    joined!(TeamAssignment {
                        routing_position: None,
                        routing_condition: None,
                    }),
                )
                .await?;

            // The others close ranks, for a new one to come after them all.
            self.save_rules(&self.rules_in_order().await?).await
        })
        .await
    }

    /// Puts the rule of the team at the place among the others, counted from 0, or last.
    pub async fn move_routing_rule(&self, team: &Team, place: usize) -> laravel::Result<()> {
        db::transaction(async |_| {
            self.locked().await?;

            let mut rules = self.rules_in_order().await?;
            let Some(from) = rules.iter().position(|rule| rule.team.id == team.id) else {
                return Err(laravel::abort_with(
                    409,
                    lang::get!("This team no longer has a condition."),
                ));
            };
            let rule = rules.remove(from);
            rules.insert(place.min(rules.len()), rule);

            self.save_rules(&rules).await
        })
        .await
    }

    /// Keeps the rules, which are all those of the repository, in the order they are in.
    pub(super) async fn save_rules(&self, rules: &[RoutingRule]) -> laravel::Result<()> {
        for (place, rule) in rules.iter().enumerate() {
            self.save_rule(place, rule).await?;
        }

        Ok(())
    }

    async fn save_rule(&self, place: usize, rule: &RoutingRule) -> laravel::Result<()> {
        self.teams()
            .update_join_row(
                &rule.team,
                joined!(TeamAssignment {
                    routing_position: place as i32,
                    routing_condition: rule.condition.clone(),
                }),
            )
            .await?;

        Ok(())
    }

    /// The rules as they are once the form goes from a schema to another: see
    /// `Schema::settle_route`.
    pub(super) async fn rules_settled(&self, before: &Schema, after: &Schema) -> laravel::Result<Vec<RoutingRule>> {
        let mut rules = self.rules_in_order().await?;
        let mut named = Vec::new();

        for rule in &mut rules {
            after.settle_route(&mut rule.condition, before);
            named.extend(after.set_options_routed_by(&rule.condition));
        }

        let gone = OptionSet::missing(named.into_iter().collect()).await?;

        for rule in &mut rules {
            after.forget_set_options_of(&mut rule.condition, &gone);
        }

        Ok(rules)
    }

    /// Has the rules follow the form from a schema to another, which applications are answering
    /// from then on.
    pub(super) async fn settle_rules(&self, before: &Schema, after: &Schema) -> laravel::Result<()> {
        self.save_rules(&self.rules_settled(before, after).await?).await
    }

    /// Whether the form that is being prepared is the one applications are answering, as it is until
    /// the repository is first published.
    pub(super) async fn answers_draft(&self) -> laravel::Result<bool> {
        let was_published = self
            .revisions()
            .filter(RepositoryRevision::published_at.is_not_null())
            .exists()
            .await?;

        Ok(!was_published)
    }
}
