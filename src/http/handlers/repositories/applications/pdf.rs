use laravel::http::Download;
use laravel::prelude::*;

use super::ensure_of;
use crate::models::{Application, ApplicationDocument, Reader, Repository, User};
use crate::policies::ApplicationPolicy;

/// The application as a PDF for the reviewers of the team it was submitted to.
pub async fn show(
    Authenticated(user): Authenticated<User>,
    repository: Repository,
    application: Application,
) -> laravel::Result<Download> {
    user.authorize(ApplicationPolicy::review, &application).await?;
    ensure_of(&repository, &application).await?;

    let document = ApplicationDocument::of(&application, Reader::Reviewer).await?;

    Ok(Download::new(document.file_name(), document.render().await?))
}
