use laravel::auth::{Authenticate, RedirectIfAuthenticated, RequireVerifiedEmail};
use laravel::http::middleware::{LimitBody, LimitUploads, Throttle};
use laravel::prelude::*;
use laravel::rate_limit::Limit;
use laravel::routing::{Action, resource};

use crate::http::handlers::admin::users;
use crate::http::handlers::{
    applications, creator_request, email_verifications, organizations, password_reset_links, password_resets, profile,
    registrations, repositories, sessions, teams, welcome,
};
use crate::http::middleware::{ThrottleForm, mark_saved_at, require_administrator, require_two_factor};
use crate::models::Schema;

/// The largest answer there is, in bytes: the 100,000 characters of `NodeKind::MAX_TEXT_LENGTH`, of
/// up to 4 bytes each, and what is sent around them.
const MAX_ANSWER: usize = 512 * 1024;

pub fn routes(route: &mut Router) {
    route.get("/", welcome::show);

    // What there is to apply to is for anyone to see, and starting an application takes an account.
    route.get("/start/{path}", applications::create);
    route.get("/start/{path}/statistics", applications::statistics::show);

    route.middleware(RedirectIfAuthenticated).group(|route| {
        route.get("/signup", registrations::create);
        // Each sign-up hashes a password and writes to an address nobody has confirmed, so an
        // address can only ask for so many.
        route
            .post("/signup", registrations::store)
            .middleware(Throttle::per_minute(6).and(Limit::per_hour(60)).bucket("signup"));
        route.get("/signin", sessions::create);
        // Whatever the accounts tried: `sessions::store` limits the failures of each one itself.
        route
            .post("/signin", sessions::store)
            .middleware(Throttle::per_minute(30).bucket("signin"));
        route
            .get("/signin/passkey/options", sessions::passkeys::options::show)
            .middleware(Throttle::per_minute(30).bucket("passkey-signin-options"));
        route
            .post("/signin/passkey", sessions::passkeys::store)
            .middleware(Throttle::per_minute(12).bucket("passkey-signin"));
        route.get("/signin/two-factor", sessions::two_factor::create);
        // Whatever the accounts tried: `sessions::two_factor::store` limits the wrong codes of each
        // one itself.
        route
            .post("/signin/two-factor", sessions::two_factor::store)
            .middleware(Throttle::per_minute(30).bucket("signin-two-factor"));
    });

    route.middleware(RedirectIfAuthenticated).group(|route| {
        route.get("/forgot-password", password_reset_links::create);
        route.post("/forgot-password", password_reset_links::store).middleware(
            Throttle::per_minute(6)
                .and(Limit::per_hour(60))
                .bucket("password-reset-link"),
        );
        route.get("/reset-password/{token}", password_resets::create);
        route
            .post("/reset-password", password_resets::store)
            .middleware(Throttle::per_minute(6).bucket("password-reset"));
    });

    route.middleware(Authenticate).group(|route| {
        route.post("/signout", sessions::destroy);

        route.get("/verify-email", email_verifications::create);
        route
            .post("/verify-email", email_verifications::store)
            .middleware(throttle_confirmations("verification-resend"));
        route
            .get("/verify-email/{id}/{hash}", email_verifications::show)
            .middleware(Throttle::per_minute(6).bucket("verification-verify"));

        // Open to users who haven't confirmed their email address: it is their account all the same.
        route.get("/profile", profile::show);
        route.get("/profile/security", profile::security::show);
        route.put("/profile/locale", profile::locale::update);
        // Each change tells the address of the account, which nobody may have confirmed.
        route
            .put("/profile/password", profile::password::update)
            .middleware(throttle_confirmations("password-change"));
        route.delete("/profile/sessions/{session}", profile::sessions::destroy);
        route.delete("/profile/other-sessions", profile::other_sessions::destroy);
        // Checks the address as it is typed, which tells whether it is somebody's: hence only so many.
        route
            .post("/profile/emails", profile::emails::store)
            .precognitive()
            .middleware(
                ThrottleForm::new(throttle_confirmations("email-add"))
                    .checks(Throttle::per_minute(20).and(Limit::per_hour(60)).bucket("email-checks")),
            );
        route.delete("/profile/emails/{user_email}", profile::emails::destroy);
        route
            .post(
                "/profile/emails/{user_email}/verification",
                profile::emails::verification::store,
            )
            .middleware(throttle_confirmations("email-confirmation-resend"));
        route
            .get(
                "/profile/emails/{user_email}/verification",
                profile::emails::verification::show,
            )
            .middleware(Throttle::per_minute(6).bucket("email-confirmation"));
        route
            .post(
                "/profile/emails/{user_email}/promotion",
                profile::emails::promotion::store,
            )
            .middleware(Throttle::per_minute(6).bucket("email-promotion"));
        route.get("/profile/confirmation", profile::confirmation::show);
        route
            .post("/profile/confirmation", profile::confirmation::store)
            // As many tries as signing in gives: it is the same password that would be guessed.
            .middleware(Throttle::per_minute(6).and(Limit::per_hour(20)).bucket("confirmation"));
        route
            .get(
                "/profile/confirmation/passkey/options",
                profile::confirmation::passkey::options::show,
            )
            .middleware(Throttle::per_minute(30).bucket("confirmation-passkey-options"));
        route
            .post("/profile/confirmation/passkey", profile::confirmation::passkey::store)
            .middleware(Throttle::per_minute(12).bucket("confirmation-passkey"));
        route.delete("/profile/passkeys/{passkey}", profile::passkeys::destroy);

        // A passkey outlives a password reset, and so does an authenticator, so neither is for an
        // account whose address anyone could have signed up with: resetting the password has to
        // give that address's owner the account to themselves.
        route.middleware(RequireVerifiedEmail).group(|route| {
            route.get("/profile/passkeys/options", profile::passkeys::options::show);
            route.post("/profile/passkeys", profile::passkeys::store);

            route.get("/profile/two-factor", profile::two_factor::show);
            route.post("/profile/two-factor", profile::two_factor::store);
            // Turning it on, turning it off and replacing an authenticator each send an email.
            route
                .delete("/profile/two-factor", profile::two_factor::destroy)
                .middleware(Throttle::per_minute(6).bucket("two-factor-turn-off"));
            route
                .post(
                    "/profile/two-factor/confirmation",
                    profile::two_factor::confirmation::store,
                )
                .middleware(Throttle::per_minute(6).bucket("two-factor-confirmation"));
            route.post(
                "/profile/two-factor/recovery-codes",
                profile::two_factor::recovery_codes::store,
            );
            route
                .post(
                    "/profile/two-factor/replacement",
                    profile::two_factor::replacement::store,
                )
                .middleware(Throttle::per_minute(6).bucket("two-factor-replacement"));

            route.get("/profile/tokens", profile::tokens::index);
            route.get("/profile/tokens/create", profile::tokens::create);
            // Each token sends an email.
            route
                .post("/profile/tokens", profile::tokens::store)
                .middleware(Throttle::per_minute(6).bucket("token-create"));
            route.delete("/profile/tokens/{access_grant}", profile::tokens::destroy);
        });

        // Applicants fill in a draft before they confirm their email address, which they have to do to
        // submit it: the reviewers get to know who applied.
        route
            .post("/start/{path}", applications::store)
            .middleware(throttle_starts());
        resource!(applications::duplicate::{create, store})
            .single()
            .middleware_for([Action::Store], throttle_starts());
        resource!(applications::{index, show});
        resource!(applications::submission::{show, store})
            .single()
            .middleware_for([Action::Store], RequireVerifiedEmail)
            .middleware_for([Action::Store], throttle_submissions());
        resource!(applications::correction::{show, store, destroy})
            .single()
            .middleware_for([Action::Store, Action::Destroy], throttle_corrections());
        route
            .post(
                "/applications/{application}/correction/merge",
                applications::correction::merge::store,
            )
            .middleware(throttle_corrections());
        resource!(applications::pdf::{show})
            .single()
            .middleware(throttle_pdfs());
        route
            .middleware(throttle_writes())
            .middleware(LimitBody::bytes(MAX_ANSWER))
            .middleware(mark_saved_at)
            .group(|route| {
                resource!(applications::answers::{update, destroy});
                resource!(applications::rows::{store, update, destroy});
            });
        resource!(applications::fields::options::{index});
        resource!(applications::answers::versions::{index});
        resource!(applications::changesets::{show}).parameters([("changesets", "application_changeset")]);

        // What the members of organizations and teams do takes two-factor authentication. The lists
        // where an invitation waits don't, nor declining it, nor what the owners of an application
        // do among themselves.
        route
            .middleware(RequireVerifiedEmail)
            .middleware(require_two_factor)
            .group(|route| {
                // Their forms are checked as they are typed in.
                route.precognitive().group(|route| {
                    resource!(organizations::memberships::{store, destroy})
                        .parameters([("memberships", "organization_membership")])
                        .scope_bindings()
                        .middleware_for([Action::Store], ThrottleForm::new(throttle_invitations()));
                    resource!(teams::memberships::{store, destroy})
                        .parameters([("memberships", "team_membership")])
                        .scope_bindings()
                        .middleware_for([Action::Store], ThrottleForm::new(throttle_invitations()));
                    resource!(applications::ownerships::{store, destroy})
                        .parameters([("ownerships", "application_ownership")])
                        .scope_bindings()
                        .without_middleware::<require_two_factor>()
                        .middleware_for([Action::Store], ThrottleForm::new(throttle_invitations()));
                    resource!(organizations::repositories::{create, store})
                        .middleware_for([Action::Store], ThrottleForm::new(throttle_creations()));
                    resource!(repositories::duplicate::{create, store})
                        .single()
                        .middleware_for([Action::Store], ThrottleForm::new(throttle_creations()));
                    // Tells whether a path is taken, and takes it for a draft.
                    resource!(repositories::{index, show, edit, update, destroy}).middleware_for(
                        [Action::Update],
                        ThrottleForm::new(
                            Throttle::per_minute(30)
                                .and(Limit::per_day(1000))
                                .bucket("repository-updates"),
                        ),
                    );
                    resource!(repositories::paths::{index, store, destroy})
                        .parameters([("paths", "repository_path")])
                        .scope_bindings()
                        .middleware_for([Action::Store], ThrottleForm::new(throttle_creations()));
                    resource!(repositories::labels::{index, store, update, destroy})
                        .parameters([("labels", "repository_label")])
                        .scope_bindings()
                        .middleware_for([Action::Store], ThrottleForm::new(throttle_creations()));
                });

                resource!(creator_request::{create, store})
                    .single()
                    .middleware_for([Action::Store], throttle_creations());
                resource!(organizations::{index, create, store, show, edit, update})
                    .without_middleware_for::<require_two_factor>([Action::Index])
                    .middleware_for([Action::Store], throttle_creations());
                resource!(organizations::members::{index});
                resource!(organizations::invitations::{destroy})
                    .parameters([("invitations", "organization_invitation")])
                    .scope_bindings();
                // Answered by the person each was sent to, who isn't a member yet.
                resource!(organizations::invitations::acceptance::{store})
                    .parameters([("invitations", "organization_invitation")])
                    .single()
                    .scope_bindings();
                resource!(organizations::invitations::rejection::{store})
                    .parameters([("invitations", "organization_invitation")])
                    .single()
                    .scope_bindings()
                    .without_middleware::<require_two_factor>();
                resource!(organizations::teams::{index, create, store})
                    .middleware_for([Action::Store], throttle_creations());
                // Asked as the name of a repository is typed, like the checks of a form.
                resource!(organizations::path_suggestion::{show}).single().middleware(
                    Throttle::per_minute(60)
                        .and(Limit::per_hour(1000))
                        .bucket("path-suggestions"),
                );

                resource!(teams::{index, show, edit, update, destroy})
                    .without_middleware_for::<require_two_factor>([Action::Index]);
                resource!(teams::invitations::{destroy})
                    .parameters([("invitations", "team_invitation")])
                    .scope_bindings();
                resource!(teams::invitations::acceptance::{store})
                    .parameters([("invitations", "team_invitation")])
                    .single()
                    .scope_bindings();
                resource!(teams::invitations::rejection::{store})
                    .parameters([("invitations", "team_invitation")])
                    .single()
                    .scope_bindings()
                    .without_middleware::<require_two_factor>();

                route.without_middleware::<require_two_factor>().group(|route| {
                    resource!(applications::owners::{index});
                    resource!(applications::invitations::{destroy})
                        .parameters([("invitations", "application_invitation")])
                        .scope_bindings();
                    resource!(applications::invitations::acceptance::{store})
                        .parameters([("invitations", "application_invitation")])
                        .single()
                        .scope_bindings();
                    resource!(applications::invitations::rejection::{store})
                        .parameters([("invitations", "application_invitation")])
                        .single()
                        .scope_bindings();
                });

                resource!(repositories::publication::{create, store})
                    .single()
                    .middleware_for([Action::Store], throttle_publications());
                resource!(repositories::closing::{edit, update}).single();
                resource!(repositories::submission::{edit, update}).single();
                resource!(repositories::closure::{store})
                    .single()
                    .middleware_for([Action::Store], throttle_publications());
                resource!(repositories::applications::{index, show});
                resource!(repositories::applications::review::{store, destroy})
                    .single()
                    .middleware(throttle_reviews());
                resource!(repositories::applications::decision::{store, destroy})
                    .single()
                    .middleware(throttle_reviews());
                resource!(repositories::applications::handover::{store, destroy})
                    .single()
                    .middleware(throttle_reviews());
                resource!(repositories::applications::automatic_routing::{store})
                    .single()
                    .middleware(throttle_reviews());
                resource!(repositories::applications::as_submitted::{show}).single();
                resource!(repositories::applications::answers::versions::{index});
                resource!(repositories::applications::changesets::{show})
                    .parameters([("changesets", "application_changeset")]);
                resource!(repositories::applications::correction::{show, store, destroy})
                    .single()
                    .middleware_for([Action::Store, Action::Destroy], throttle_corrections());
                route
                    .prefix("/repositories/{repository}/applications/{application}/correction")
                    .group(|route| {
                        use repositories::applications::correction::{answers, fields, merge, outcome, rows};

                        route.get("/outcome", outcome::show);
                        route.post("/merge", merge::store).middleware(throttle_corrections());
                        route.get("/fields/{field}/options", fields::options::index);
                        route
                            .middleware(throttle_writes())
                            .middleware(LimitBody::bytes(MAX_ANSWER))
                            .middleware(mark_saved_at)
                            .group(|route| {
                                route.put("/answers/{answer}", answers::update);
                                route.delete("/answers/{answer}", answers::destroy);
                                route.post("/rows", rows::store);
                                route.put("/rows/{row}", rows::update);
                                route.delete("/rows/{row}", rows::destroy);
                            });
                    });
                resource!(repositories::applications::assessment::{show, store, destroy})
                    .single()
                    .middleware_for([Action::Store, Action::Destroy], throttle_corrections());
                route
                    .prefix("/repositories/{repository}/applications/{application}/assessment")
                    .group(|route| {
                        use repositories::applications::assessment::{answers, fields, merge, rows};

                        route.post("/merge", merge::store).middleware(throttle_corrections());
                        route.get("/fields/{field}/options", fields::options::index);
                        route
                            .middleware(throttle_writes())
                            .middleware(LimitBody::bytes(MAX_ANSWER))
                            .middleware(mark_saved_at)
                            .group(|route| {
                                route.put("/answers/{answer}", answers::update);
                                route.delete("/answers/{answer}", answers::destroy);
                                route.post("/rows", rows::store);
                                route.put("/rows/{row}", rows::update);
                                route.delete("/rows/{row}", rows::destroy);
                            });
                    });
                resource!(repositories::applications::pdf::{show})
                    .single()
                    .middleware(throttle_pdfs());
                // One label at a time, so that a reviewer never takes off one they didn't see put on.
                resource!(repositories::applications::labels::{store, destroy})
                    .parameters([("labels", "repository_label")]);
                resource!(repositories::views::{store, update, destroy})
                    .parameters([("views", "repository_view")])
                    .scope_bindings();
                resource!(repositories::views::export::{show})
                    .parameters([("views", "repository_view")])
                    .single()
                    .scope_bindings()
                    .middleware(throttle_exports());
                resource!(repositories::teams::{index, store, destroy}).scope_bindings();
                // A condition with all its values.
                resource!(repositories::teams::routing_rule::{edit, update, destroy})
                    .single()
                    .scope_bindings()
                    .middleware(LimitBody::bytes(256 * 1024));
                route
                    .put(
                        "/repositories/{repository}/teams/{team}/routing-rule/position",
                        repositories::teams::routing_rule::position::update,
                    )
                    .scope_bindings();
                resource!(repositories::default_team::{update}).single();
                resource!(repositories::paths::promotion::{store})
                    .parameters([("paths", "repository_path")])
                    .single()
                    .scope_bindings();
                resource!(repositories::schema::{show}).single();
                resource!(repositories::revisions::{index});
                // A choice comes with all its options and what each fills in, and a condition with all
                // its values: as much as a form holds in all.
                resource!(repositories::nodes::{store, update, destroy}).middleware(LimitBody::bytes(Schema::MAX_SIZE));
                resource!(repositories::nodes::position::{update}).single();
                resource!(repositories::nodes::options::{index});
                // A file is read to be shown, then read again to be imported, by whoever looks for
                // the right columns.
                resource!(repositories::option_import_preview::{store})
                    .single()
                    .middleware(LimitUploads::megabytes(6))
                    .middleware(Throttle::per_minute(30).bucket("option-import-preview"));
                // Each import keeps as many rows as a choice has options, for a day when no choice
                // takes it. A list that is pasted comes as text, however long it is.
                resource!(repositories::option_imports::{store})
                    .middleware(LimitBody::megabytes(8))
                    .middleware(LimitUploads::megabytes(6))
                    .middleware(
                        Throttle::per_minute(10)
                            .and(Limit::per_day(200))
                            .bucket("option-imports"),
                    );
            });

        // What the administrators of the platform do to its accounts. They are told to set
        // two-factor authentication up, and anyone else that there is nothing here.
        route
            .prefix("/admin")
            .middleware(require_administrator)
            .middleware(require_two_factor)
            .group(|route| {
                resource!(users::{index, show});
                resource!(users::lock::{store, destroy}).single();
                resource!(users::administrator::{store, destroy}).single();
                resource!(users::creator::{store, destroy}).single();
                resource!(users::creator_request::{destroy}).single();
            });
    });

    route.fallback(async || laravel::abort(404));
}

/// Adding a person writes to an address the user chooses, with a name they choose. Organizations,
/// teams and applications share the limit.
fn throttle_invitations() -> Throttle {
    Throttle::per_minute(10).and(Limit::per_day(100)).bucket("invitations")
}

/// Starting an application from the link of its repository and from another application share the
/// limit.
fn throttle_starts() -> Throttle {
    Throttle::per_minute(6)
        .and(Limit::per_day(100))
        .bucket("application-start")
}

/// Asking to confirm an address writes to it, and it may be somebody else's.
fn throttle_confirmations(bucket: &'static str) -> Throttle {
    Throttle::per_minute(6).and(Limit::per_hour(20)).bucket(bucket)
}

/// Publishing a repository and closing it share the limit. Each is added to the log of its
/// transitions, and a publication keeps a copy of its whole form.
fn throttle_publications() -> Throttle {
    Throttle::per_minute(10).and(Limit::per_day(200)).bucket("publications")
}

/// The answers of a form are saved as they are typed in, a field at a time: a write a second or so
/// while typing, which the client sends again later when it is throttled. Applicants and reviewers
/// share the limit.
fn throttle_writes() -> Throttle {
    Throttle::per_minute(120)
        .and(Limit::per_day(10_000))
        .bucket("application-writes")
}

/// Each submission holds every answer of the draft against its form, one that is refused included.
fn throttle_submissions() -> Throttle {
    Throttle::per_minute(20).and(Limit::per_day(300)).bucket("submissions")
}

/// Opening a correction or a review, discarding it and sending it share the limit. Each one sent is added to the
/// history of the application's answers.
fn throttle_corrections() -> Throttle {
    Throttle::per_minute(20).and(Limit::per_day(300)).bucket("corrections")
}

/// Starting a review, cancelling it, deciding and taking a decision back share the limit. Each is
/// added to the log of the application's transitions.
fn throttle_reviews() -> Throttle {
    Throttle::per_minute(30).and(Limit::per_day(1000)).bucket("reviews")
}

/// Each PDF is typeset as it is asked for, which takes a thread for a moment. Applicants and
/// reviewers share the limit.
fn throttle_pdfs() -> Throttle {
    Throttle::per_minute(10).and(Limit::per_day(300)).bucket("pdfs")
}

/// Each export reads every application a reviewer has of a repository, and writes them to the disk.
fn throttle_exports() -> Throttle {
    Throttle::per_minute(10).and(Limit::per_day(300)).bucket("exports")
}

/// Organizations, teams, repositories, their paths and their labels share the limit. A path is taken from every
/// other organization, and stays with its own once it is published.
fn throttle_creations() -> Throttle {
    Throttle::per_minute(20).and(Limit::per_day(200)).bucket("creations")
}
