use laravel::db::{self, Transaction, col, expr};

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("applications", |table| {
            table.uuid("id").primary();
            // No cascade on what an application refers to: neither a revision, and so its
            // repository, nor a team, nor a user can be deleted from under it.
            table.uuid("repository_id");
            table.uuid("repository_revision_id");
            table.string("state").default("draft");
            table.timestamp("submitted_at").nullable();
            table.foreign_uuid("submitted_by_id").nullable().references("users");
            table.uuid("submitted_repository_revision_id").nullable();
            table.foreign_uuid("team_id").nullable().constrained();
            // Whether its answers tell which team it is with, or a reviewer did.
            table.string("routed").default("automatically");
            table.timestamp("review_started_at").nullable();
            table
                .foreign_uuid("review_started_by_id")
                .nullable()
                .references("users");
            table.timestamp("decided_at").nullable();
            table.foreign_uuid("decided_by_id").nullable().references("users");
            // How many ids of rows and items were handed out, to every changeset of the application.
            table.big_integer("next_id").default(0);
            // When the owners of a draft were told that it is about to be deleted. It only counts
            // until the draft is written to again.
            table.timestamp("expiry_warned_at").nullable();
            // The closing time the owners of a draft were told of, which may have changed since.
            table.timestamp("closing_warned_of").nullable();
            table.timestamps();

            // The table of its reviewers and the exports go through a repository's in this order.
            table.index(["repository_id", "submitted_at", "id"]);
            table.index(["repository_revision_id"]);
            table.index(["submitted_repository_revision_id"]);
            table.index(["team_id"]);

            // Both revisions are of its repository.
            table
                .foreign(["repository_revision_id", "repository_id"])
                .references("repository_revisions", ["id", "repository_id"]);
            table
                .foreign(["submitted_repository_revision_id", "repository_id"])
                .references("repository_revisions", ["id", "repository_id"])
                .name("applications_submitted_repository_revision_foreign");

            // An application is assigned to a team when it is submitted, and keeps one from then on.
            table.check(
                "applications_submitted_to_a_team",
                col("submitted_at").is_null() | col("team_id").is_not_null(),
            );
            // It keeps the revision it was submitted on, whatever is published afterwards.
            table.check(
                "applications_submitted_on_a_revision",
                col("submitted_at").is_null() | col("submitted_repository_revision_id").is_not_null(),
            );
            // The dates tell how the application came to the state it is in, so they go with it: its
            // review has started once it is under review, and it is decided on once in a final state.
            table.check(
                "applications_review_started_once_under_review",
                expr(col("review_started_at").is_not_null()).eq(col("state").is_in([
                    "under_review",
                    "approved",
                    "rejected",
                    "dismissed",
                ])),
            );
            table.check(
                "applications_decided_once_final",
                expr(col("decided_at").is_not_null()).eq(col("state").is_in(["approved", "rejected", "dismissed"])),
            );
        })
        .await?;

    tx.schema()
        .create("application_ownerships", |table| {
            table.uuid("id").primary();
            table.foreign_uuid("application_id").constrained().cascade_on_delete();
            table.foreign_uuid("user_id").constrained().cascade_on_delete();
            table.timestamps();

            table.unique(["application_id", "user_id"]);
            table.index(["user_id"]);
        })
        .await?;

    tx.schema()
        .create("application_invitations", |table| {
            table.uuid("id").primary();
            table.foreign_uuid("application_id").constrained().cascade_on_delete();
            table.string("email");
            table.timestamp("expires_at");
            // When the person it was sent to said no. It keeps them from being asked again until it
            // expires.
            table.timestamp("declined_at").nullable();
            // Who sent it, which the person it was sent to sees before they answer.
            table
                .foreign_uuid("invited_by_id")
                .nullable()
                .references("users")
                .null_on_delete();
            table.timestamps();

            table.unique(["application_id", "email"]);
            table.index(["email"]);
            table.index(["invited_by_id"]);
            table.index(["expires_at"]);
            table.check(
                "application_invitations_email_in_lowercase",
                db::raw!("email = lower(email)"),
            );
        })
        .await
}
