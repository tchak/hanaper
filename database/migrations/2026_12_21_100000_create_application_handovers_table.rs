use laravel::db::{Transaction, col, expr};

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("application_handovers", |table| {
            table.uuid("id").primary();
            table.foreign_uuid("application_id").constrained().cascade_on_delete();
            // A team can be deleted once it has no application left, while those that left it
            // remember that they had one.
            table
                .foreign_uuid("from_team_id")
                .nullable()
                .references("teams")
                .null_on_delete();
            table
                .foreign_uuid("to_team_id")
                .nullable()
                .references("teams")
                .null_on_delete();
            table.string("cause");
            // What the application was left with: see its column of the same name.
            table.string("routed");
            // A changeset that was merged is only deleted with its application.
            table
                .foreign_uuid("changeset_id")
                .nullable()
                .references("application_changesets")
                .cascade_on_delete();
            // No cascade: a user can't be deleted while a handover they made remains.
            table.foreign_uuid("user_id").constrained();
            table.text("user_agent");
            // A handover is never changed, so it is dated once.
            table.timestamp("created_at");

            table.index(["application_id", "created_at"]);
            table.index(["from_team_id"]);
            table.index(["to_team_id"]);
            table.unique(["changeset_id"]);
            table.index(["user_id"]);

            // The answers that sent it to the team are those of a changeset.
            table.check(
                "application_handovers_by_answers",
                expr(col("changeset_id").is_not_null()).eq(col("cause").is_in(["submission", "correction"])),
            );
        })
        .await
}
