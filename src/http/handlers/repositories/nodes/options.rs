use laravel::prelude::*;
use serde_json::{Value, json};

use crate::http::handlers::repositories::nodes::NodeParams;
use crate::models::schema::OptionId;
use crate::models::{OptionSet, Repository, RepositoryRevision, User};
use crate::policies::RepositoryPolicy;

#[laravel::query]
pub struct Asked {
    /// What the labels of the options are to have. Left out, they all do.
    #[validate(max_length(200))]
    search: Option<String>,
    /// Which page of the options whose label has what is searched, for whoever goes through
    /// them all. From 1, which it is when left out.
    #[validate(min_value(1), max_value(10000))]
    page: Option<usize>,
    /// Whether the choice is one of the form that applications are answering, rather than of the
    /// one that is being prepared.
    #[default]
    active: bool,
    /// The options to tell of, in place of a search.
    #[validate(max_items(100))]
    ids: Option<Vec<OptionId>>,
    /// What the options to tell of go by, in place of a search: their value, or else their label,
    /// the way the options of another choice name them to fill this one in.
    #[validate(max_items(100))]
    named: Option<Vec<String>>,
}

/// Tells whoever picks among the options of a choice of the draft those they look for: a choice
/// may have more of them than a page is sent. A node that is no longer a choice still has those it
/// was published with, which its form goes back to when it is made a choice again.
pub async fn index(
    user: Authenticated<User>,
    repository: Repository,
    Params(params): Params<NodeParams>,
    Query(asked): Query<Asked>,
) -> laravel::Result<Json<Value>> {
    user.authorize(RepositoryPolicy::update, &repository).await?;

    let schema = match asked.active {
        true => repository.active_schema().await?,
        false => repository.draft_revision().first_or_fail().await?.schema,
    };
    let node = schema.node(&params.node).or_abort(404)?;
    let published = match node.attributes.kind.options() {
        Some(_) => None,
        None => {
            repository
                .published_revision()
                .value(RepositoryRevision::schema)
                .await?
        }
    };
    let options = schema.options_of(&params.node, published.as_ref()).or_abort(404)?;

    if let Some(ids) = asked.ids {
        return Ok(Json(json!({ "options": OptionSet::among(options, &ids).await? })));
    }

    if let Some(named) = asked.named {
        let named = OptionSet::named_among(options, named.iter().map(String::as_str)).await?;

        return Ok(Json(json!({ "options": named })));
    }

    let search = asked.search.unwrap_or_default();
    let page = asked.page.unwrap_or(1);

    Ok(Json(json!(OptionSet::page(options, &search, page).await?)))
}
