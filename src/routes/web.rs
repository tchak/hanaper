use laravel::auth::{Authenticate, RedirectIfAuthenticated};
use laravel::prelude::*;
use laravel::routing::resource;

use crate::http::handlers::{organizations, registrations, sessions, welcome};

pub fn routes(route: &mut Router) {
    route.get("/", welcome::show);

    route.middleware(RedirectIfAuthenticated).group(|route| {
        route.get("/signup", registrations::create);
        route.post("/signup", registrations::store);
        route.get("/signin", sessions::create);
        route.post("/signin", sessions::store);
    });

    route.middleware(Authenticate).group(|route| {
        route.post("/signout", sessions::destroy);

        resource!(organizations::{index, create, store});
    });

    route.fallback(async || laravel::abort(404));
}
