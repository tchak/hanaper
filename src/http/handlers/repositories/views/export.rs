use laravel::http::Download;
use laravel::prelude::*;
use laravel::stream::try_stream;
use tokio::io::{AsyncReadExt, AsyncSeekExt};

use super::shown;
use crate::http::Notice;
use crate::models::{ApplicationExport, Repository, RepositoryView, User};
use crate::policies::RepositoryViewPolicy;
use crate::spreadsheet::Format;

/// How much of the file is read, then sent, at a time.
const CHUNK: usize = 64 * 1024;

#[laravel::query]
pub struct Asked {
    format: Format,
}

/// The applications of the repository as a spreadsheet, in the columns of the reviewer's view. It
/// is sent once it is whole, so that what goes wrong is told on a page rather than by a download
/// that stops.
pub async fn show(
    Authenticated(user): Authenticated<User>,
    repository: Repository,
    repository_view: RepositoryView,
    Query(Asked { format }): Query<Asked>,
) -> laravel::Result<Response> {
    user.authorize(RepositoryViewPolicy::export, &repository_view).await?;

    let export = ApplicationExport::of(&repository, &repository_view, &user).await?;

    let Some(file) = export.write(format).await? else {
        Notice::ExportTooLarge.flash()?;

        return Ok(shown(&repository, &repository_view).into_response());
    };

    let mut file = tokio::fs::File::from_std(file);
    // It is whole, so the browser is told how much there is to come.
    let length = file.metadata().await?.len();
    let chunks = try_stream! {
        file.rewind().await?;

        loop {
            let mut chunk = Vec::with_capacity(CHUNK);

            if file.read_buf(&mut chunk).await? == 0 {
                break;
            }

            yield chunk;
        }
    };

    Ok(
        Download::try_stream::<_, Vec<u8>, std::io::Error>(export.file_name(format), chunks)
            .with_header("content-length", length.to_string())
            .into_response(),
    )
}
