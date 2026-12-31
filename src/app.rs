use laravel::foundation::ApplicationBuilder;
use laravel::http::middleware::{LimitBody, LimitUploads};
use laravel::{Application, inertia, lang, model};

use crate::config::appearance::Appearance;
use crate::config::proxies::Proxies;
use crate::http::middleware::{
    HandleInertiaRequests, carry_access_grant, localize, localize_for_user, refuse_locked, strip_null_characters,
};
use crate::models::{AccessToken, User};
use crate::routes;

/// The largest request there is, in bytes: the application's forms are short texts, and it takes no
/// file. A form that is refused is kept in the session, which anyone can start, so this is also
/// how much a guest can have stored at once.
const MAX_BODY: usize = 64 * 1024;

laravel::db::migrations!(fn migrations = "database/migrations");

pub fn configure() -> ApplicationBuilder {
    Application::configure()
        .with_migrations(migrations())
        .with_schema(laravel::db::schema!("database/schema"))
        .with_auth(|auth, _| {
            auth.session::<model::Users<User>>();
            auth.tokens().prefix(AccessToken::PREFIX);
        })
        .with_routing(|routing, _| {
            routing.web(routes::web::routes).api(routes::api::routes).health("/up");
        })
        .with_views(|views, config| {
            views.share("theme", config.section::<Appearance>().theme);
            views.minijinja(|environment| environment.add_function("locale", lang::locale));
        })
        .with_middleware(|middleware, config| {
            let proxies = &config.section::<Proxies>().trusted;

            // Left alone otherwise: the framework trusts the proxy of the hosts it knows.
            if !proxies.is_empty() {
                middleware.trust_proxies(proxies);
            }

            middleware
                .prepend(strip_null_characters)
                // Ahead of whatever may refuse the request, and says why.
                .prepend(localize)
                .append(LimitBody::bytes(MAX_BODY))
                .append(LimitUploads::bytes(MAX_BODY));
            middleware.api(|api| {
                api.append(refuse_locked);
                api.append(carry_access_grant);
            });
            middleware.web(|web| {
                // Ahead of Inertia, whose version tells the language.
                web.append(localize_for_user);
                web.append(inertia::middleware(HandleInertiaRequests));
                // Within Inertia, which has its browser follow where this sends it.
                web.append(refuse_locked);
            });
        })
}

pub fn create() -> Application {
    configure().create()
}
