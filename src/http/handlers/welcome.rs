use laravel::inertia::{Page, props};

use crate::http::render_page;

pub async fn show() -> Page {
    render_page("Welcome", laravel::config().app.name.clone(), props! {})
}
