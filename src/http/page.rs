use laravel::head::{self, Head};
use laravel::inertia::{self, IntoProps, Page};

/// Renders a page with its title: that of the document, which the name of the application comes after,
/// and the `title` prop, for the page to be named and headed by the same words.
#[expect(clippy::disallowed_methods, reason = "this is what gives a page its title")]
pub fn render_page(component: &str, title: impl Into<String>, props: impl IntoProps) -> Page {
    let title = title.into();

    head::merge(if title == laravel::config().app.name {
        Head::new().exact_title(&title)
    } else {
        Head::new().title(&title)
    });

    inertia::render(component, props).with("title", title)
}
