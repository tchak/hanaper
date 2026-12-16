use laravel::prelude::*;
use serde_json::{Value, json};

use crate::http::handlers::repositories::nodes::NodeParams;
use crate::models::schema::OptionId;
use crate::models::{Lookup, OptionSet, Repository, User};
use crate::policies::RepositoryPolicy;

#[laravel::query]
pub struct Asked {
    /// What the labels of the options are to have. Left out, the first options are found.
    #[validate(max_length(200))]
    search: Option<String>,
    /// The options to tell of, in place of a search.
    #[validate(max_items(100))]
    ids: Option<Vec<OptionId>>,
    /// Which page of the options whose label has what is searched, for whoever goes through
    /// them all, in place of the first of them. From 1.
    #[validate(min_value(1), max_value(10000))]
    page: Option<usize>,
}

/// Tells whoever picks among the options of a choice of the draft those they look for: a choice
/// may have more of them than a page is sent.
pub async fn index(
    user: Authenticated<User>,
    repository: Repository,
    Params(params): Params<NodeParams>,
    Query(asked): Query<Asked>,
) -> laravel::Result<Json<Value>> {
    user.authorize(RepositoryPolicy::update, &repository).await?;

    let draft = repository.draft_revision().first_or_fail().await?;
    let node = draft.schema.node(&params.node).or_abort(404)?;
    let options = node.attributes.kind.options().or_abort(404)?;

    if let Some(page) = asked.page {
        let search = asked.search.unwrap_or_default();

        return Ok(Json(json!(OptionSet::page(options, &search, page).await?)));
    }

    let lookup = match asked.ids {
        Some(ids) => Lookup::Ids(ids),
        None => Lookup::Search(asked.search.unwrap_or_default()),
    };

    Ok(Json(json!({ "options": lookup.among(options).await? })))
}
