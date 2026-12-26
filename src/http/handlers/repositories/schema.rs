use laravel::inertia::{Page, props};
use laravel::lang;
use laravel::prelude::*;
use serde_json::json;

use crate::http::render_page;
use crate::models::schema::condition::Operator;
use crate::models::schema::{Condition, NodeKind, NodeType, Unit};
use crate::models::{OptionSet, Organization, Repository, RepositoryRevision, Schema, User};
use crate::policies::RepositoryPolicy;

/// Where the organization's members edit the form the repository asks for: the schema of its
/// draft revision, with the nodes for the reviewers, which its managers get to see.
pub async fn show(user: Authenticated<User>, repository: Repository) -> laravel::Result<Page> {
    user.authorize(RepositoryPolicy::update, &repository).await?;

    let organization = Organization::find_or_fail(repository.organization_id).await?;
    let draft = repository.draft_revision().first_or_fail().await?;
    let published = repository
        .published_revision()
        .value(RepositoryRevision::schema)
        .await?
        .unwrap_or_default();
    let mut sets = draft.schema.option_sets();
    sets.extend(published.option_sets());

    Ok(render_page(
        "Repositories/Schema",
        lang::get!("Form of :name", name = repository.name),
        props! {
            repository => json!({
                "id": repository.id,
                "name": repository.name,
                "state": repository.state,
                "on_submission": repository.on_submission,
            }),
            organization => json!({ "id": organization.id, "name": organization.name }),
            nodes => draft.schema.nodes(),
            // What the form lacks to be published, which the editor marks the nodes with.
            issues => draft.issues().await?,
            conditions => conditions(),
            // The nodes that were published for the reviewers only, which can't be opened to everyone.
            kept_to_reviewers => published.nodes_for_reviewers(),
            // The other types each node can be given, for those that can be given any.
            retypes => draft.schema.retypes(Some(&published)),
            // The type each node was published with, which the answers it was given have.
            published_types => published.node_types(),
            // The unit each number was published with, which it then keeps one that converts to.
            published_units => published.units(),
            // The options each choice was published with, which the answers it was given name.
            published_options => published.inline_options(),
            // The option set each choice was published with, for those that left their options to
            // one, which a choice that is no longer one goes back to.
            published_option_sets => published.sets_by_choice(),
            // The fields that such a choice fills in again once it is one.
            published_fills => published.fills_by_choice(),
            // How many options each of these option sets has, and the first of them: the page
            // lists none of the others.
            option_sets => OptionSet::summaries(sets).await?,
            // The labels of the options the conditions name that option sets keep, by set and by
            // id: the page has those a choice lists itself, and looks the others up as it goes.
            set_options => OptionSet::labels(&draft.schema.set_options_named()).await?,
            // The units a number can be counted in, and what each is worth of the smallest of its dimension.
            units => Unit::ALL.map(|unit| json!({ "unit": unit, "dimension": unit.dimension(), "ratio": unit.ratio() })),
            has_history => repository.has_history(),
            limits => json!({
                "nodes": Schema::MAX_NODES,
                "section_depth": Schema::MAX_SECTION_DEPTH,
                "repeated_section_depth": Schema::MAX_REPEATED_SECTION_DEPTH,
                "inline_options": Schema::MAX_INLINE_OPTIONS,
                "decimals": Schema::MAX_DECIMALS,
                "text_length": NodeKind::MAX_TEXT_LENGTH,
            }),
        },
    ))
}

/// What the editor of a condition goes by: the operators a rule takes on a field of each type,
/// how many values each of them takes, and how many rules a condition holds.
pub(crate) fn conditions() -> serde_json::Value {
    let fields: Vec<_> = NodeType::ALL
        .into_iter()
        .filter_map(|node_type| Some((node_type, node_type.value_type()?)))
        .map(|(node_type, value_type)| {
            json!({ "type": node_type, "value_type": value_type, "operators": value_type.operators() })
        })
        .collect();
    let operators = Operator::ALL.map(|operator| {
        let values = operator.values();

        json!({ "operator": operator, "min_values": values.start(), "max_values": values.end() })
    });

    json!({ "fields": fields, "operators": operators, "max_rules": Condition::MAX_RULES })
}
