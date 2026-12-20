use laravel::auth::Authenticate;
use laravel::http::middleware::Throttle;
use laravel::prelude::*;

use crate::http::guards::AccessTokens;
use crate::http::handlers::api;

pub fn routes(route: &mut Router) {
    route
        .middleware(Authenticate::via::<AccessTokens>())
        .middleware(Throttle::per_minute(60).bucket("api"))
        .group(|route| {
            route.get("/user", api::user::show);
        });
}
