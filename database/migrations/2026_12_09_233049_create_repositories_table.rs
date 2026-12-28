use laravel::db::{Transaction, col, expr};

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("repositories", |table| {
            table.uuid("id").primary();
            table.foreign_uuid("organization_id").constrained().cascade_on_delete();
            table.string("name");
            table.text("description").nullable();
            table.string("state").default("draft");
            table.timestamp("published_at").nullable();
            table.timestamp("closed_at").nullable();
            table.timestamp("closes_at").nullable();
            table.boolean("accepts_drafts_once_closed").default(false);
            table.string("on_submission").default("wait");
            table.uuid("default_team_id").nullable();
            // A repository can be deleted whatever was duplicated from it.
            table
                .foreign_uuid("original_id")
                .nullable()
                .references("repositories")
                .null_on_delete();
            table.timestamps();

            table.index(["organization_id"]);
            table.index(["original_id"]);
            table.index(["default_team_id"]);
            // What its teams point to: see below.
            table.unique(["id", "organization_id"]);
            // One that is reopened isn't to close again at a time set before it was closed.
            table.check(
                "repositories_closed_have_no_closing_time",
                col("state").ne("closed") | col("closes_at").is_null(),
            );
        })
        .await?;

    tx.schema()
        .create("repository_team", |table| {
            table.uuid("repository_id");
            table.uuid("team_id");
            // That of the repository and of the team alike: the reviewers of another organization are
            // never given its applications.
            table.uuid("organization_id");
            table.integer("routing_position").nullable();
            table.jsonb("routing_condition").nullable();

            table.unique(["repository_id", "team_id"]);
            table.index(["team_id"]);
            table
                .foreign(["repository_id", "organization_id"])
                .references("repositories", ["id", "organization_id"])
                .cascade_on_delete();
            table
                .foreign(["team_id", "organization_id"])
                .references("teams", ["id", "organization_id"])
                .cascade_on_delete();
            // What sends applications to a team has a place among those of the other teams.
            table.check(
                "repository_team_routing_is_whole",
                expr(col("routing_position").is_null()).eq(col("routing_condition").is_null()),
            );
        })
        .await?;

    // The team submitted applications go to. It references the assignment rather than the team, so
    // the default is always one of the repository's teams and stays assigned. The check waits for
    // the end of the statement, which lets a repository be deleted along with its assignments.
    tx.schema()
        .alter("repositories", |table| {
            table
                .foreign(["id", "default_team_id"])
                .references("repository_team", ["repository_id", "team_id"])
                .no_action_on_delete();
        })
        .await
}
