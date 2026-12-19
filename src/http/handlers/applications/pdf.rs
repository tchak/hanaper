use laravel::http::Download;
use laravel::prelude::*;

use crate::models::{Application, ApplicationDocument, Reader, User};
use crate::policies::ApplicationPolicy;

/// The application as a PDF for its owners, once it is submitted.
pub async fn show(Authenticated(user): Authenticated<User>, application: Application) -> laravel::Result<Download> {
    user.authorize(ApplicationPolicy::view, &application).await?;

    let document = ApplicationDocument::of(&application, Reader::Applicant).await?;

    Ok(Download::new(document.file_name(), document.render().await?))
}
