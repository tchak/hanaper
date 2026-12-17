use laravel::http::middleware::Throttle;
use laravel::http::{Middleware, Next, Request, Response};
use laravel::rate_limit::Limit;

/// Limits how often a form is sent, and apart from that how often what is typed in it is checked:
/// a form is checked many times before it is sent once.
pub struct ThrottleForm {
    submissions: Throttle,
    checks: Throttle,
}

impl ThrottleForm {
    /// The forms that don't say otherwise share the limit of their checks.
    pub fn new(submissions: Throttle) -> Self {
        Self {
            submissions,
            checks: Throttle::per_minute(60)
                .and(Limit::per_hour(1000))
                .bucket("form-checks"),
        }
    }

    /// Gives the checks of a form a limit of their own, for one whose checks tell something.
    pub fn checks(mut self, checks: Throttle) -> Self {
        self.checks = checks;
        self
    }
}

impl Middleware for ThrottleForm {
    async fn handle(&self, request: Request, next: Next) -> laravel::Result<Response> {
        match request.is_precognitive() {
            true => self.checks.handle(request, next).await,
            false => self.submissions.handle(request, next).await,
        }
    }
}
