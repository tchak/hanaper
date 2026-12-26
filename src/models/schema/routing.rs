use laravel::time::civil;
use serde::Serialize;

use super::condition::{ConditionIssue, Contradiction, Resolved, Scope, Solver, Unmet};
use super::diff::{self, DescribedCondition};
use super::{Condition, Schema};

/// What keeps a condition from routing the applications it should.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "issue", rename_all = "snake_case")]
pub enum RouteIssue {
    /// It lacks something, or the form refuses something of it. No application is routed by it.
    Broken { issues: Vec<ConditionIssue> },
    /// No answers meet it.
    NeverMet { contradictions: Vec<Contradiction> },
    /// Answers meet it, but never by some of the rules its `or` holds by.
    RulesNeverMet { rules: Vec<Unmet> },
}

/// What there is to tell of the conditions that route applications, by their places among them.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Routing {
    /// What is wrong with each, if anything.
    pub issues: Vec<Option<RouteIssue>>,
    /// Those that the same answers may meet, two by two, the first of the two first. Two that
    /// aren't there are never met together. Some that are may not be either: that a field has to
    /// be answered isn't looked at, nor are conditions that would take too long to tell.
    pub overlaps: Vec<(usize, usize)>,
    /// Whether there were too many to hold each against every other: overlaps may be left out.
    pub has_unchecked_overlaps: bool,
}

impl Routing {
    /// How much is looked at for the overlaps before the search for them stops, over all the pairs
    /// there are: see `Search::MAX_LOOKS`, which is for each.
    const MAX_LOOKS: usize = 3_000_000;
}

impl Schema {
    /// What a condition that routes applications may refer to: see `Scope::for_routing`.
    pub fn routing_scope(&self) -> Scope<'_> {
        Scope::for_routing(&self.placed())
    }

    /// Looks for what is wrong with the conditions that route applications, at the moment `now`: see
    /// `never_holding`.
    pub fn route_issues(&self, routes: &[Condition], now: civil::DateTime) -> Vec<Option<RouteIssue>> {
        self.look_into(routes, now, 0).issues
    }

    /// Looks for what is wrong with them, and for those that overlap.
    pub fn routing(&self, routes: &[Condition], now: civil::DateTime) -> Routing {
        self.look_into(routes, now, Routing::MAX_LOOKS)
    }

    fn look_into(&self, routes: &[Condition], now: civil::DateTime, max_looks: usize) -> Routing {
        let mut routing = Routing::default();

        if routes.is_empty() {
            return routing;
        }

        let placed = self.placed();
        let conditions = Solver::conditions(&placed);
        let solver = Solver::new(&placed, &conditions, now);
        let scope = Scope::for_routing(&placed);
        // Those that can be met: any other overlaps with none.
        let mut met: Vec<(usize, Resolved)> = Vec::new();

        for (index, route) in routes.iter().enumerate() {
            let issue = match route.check(&scope) {
                Ok(resolved) => {
                    let issue = RouteIssue::of(solver.unmet(&resolved));

                    if !matches!(issue, Some(RouteIssue::NeverMet { .. })) {
                        met.push((index, resolved));
                    }

                    issue
                }
                Err(issues) => Some(RouteIssue::Broken { issues }),
            };

            routing.issues.push(issue);
        }

        let pairs = met
            .iter()
            .enumerate()
            .flat_map(|(count, later)| met[..count].iter().map(move |earlier| (earlier, later)));
        let mut looks = 0;

        for ((earlier, first), (later, second)) in pairs {
            if looks >= max_looks {
                routing.has_unchecked_overlaps = true;
                break;
            }

            let both = Resolved::All(vec![first.clone(), second.clone()]);
            let (can_hold, took) = solver.can_hold(&both);
            looks += took;

            if can_hold {
                routing.overlaps.push((*earlier, *later));
            }
        }

        routing
    }

    /// The condition, which routes applications, with the fields it looks at.
    pub fn described_route(&self, route: &Condition) -> DescribedCondition {
        diff::described_among(route.clone(), &self.placed())
    }
}

impl RouteIssue {
    fn of(mut unmet: Vec<Unmet>) -> Option<RouteIssue> {
        match unmet.first()?.place.is_empty() {
            true => Some(RouteIssue::NeverMet {
                contradictions: unmet.swap_remove(0).contradictions,
            }),
            false => Some(RouteIssue::RulesNeverMet { rules: unmet }),
        }
    }
}
