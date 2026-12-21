use laravel::prelude::*;
use serde_json::{Value, json};

use crate::http::handlers::applications::fields::FieldParams;
use crate::models::schema::{Audience, OptionId};
use crate::models::{Application, OptionSet, User};
use crate::policies::ApplicationPolicy;

#[laravel::query]
pub struct Asked {
    /// What the labels of the options are to have. Left out, they all do.
    #[validate(max_length(200))]
    search: Option<String>,
    /// The options to tell of, in place of a search.
    #[validate(max_items(100))]
    ids: Option<Vec<OptionId>>,
}

/// Tells an applicant the options of a choice of their form that have what they type: an option
/// set may keep thousands of them, which the page isn't sent.
pub async fn index(
    Authenticated(user): Authenticated<User>,
    application: Application,
    Params(params): Params<FieldParams>,
    Query(asked): Query<Asked>,
) -> laravel::Result<Json<Value>> {
    user.authorize(ApplicationPolicy::view, &application).await?;

    found(&application, Audience::Everyone, &params, asked).await
}

/// The options that are asked for of a choice for the audience.
pub(crate) async fn found(
    application: &Application,
    audience: Audience,
    params: &FieldParams,
    asked: Asked,
) -> laravel::Result<Json<Value>> {
    let schema = application.schema().await?;
    let node = schema
        .node(&params.field)
        .filter(|node| node.attributes.audience == audience)
        .or_abort(404)?;
    let options = node.attributes.kind.options().or_abort(404)?;

    if let Some(ids) = asked.ids {
        return Ok(Json(json!({ "options": OptionSet::among(options, &ids).await? })));
    }

    let search = asked.search.unwrap_or_default();

    Ok(Json(json!(OptionSet::page(options, &search, 1).await?)))
}
