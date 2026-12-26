use laravel::db::{Transaction, col};

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("application_transitions", |table| {
            table.uuid("id").primary();
            table.foreign_uuid("application_id").constrained().cascade_on_delete();
            table.string("from_state");
            table.string("to_state");
            // No cascade: a user can't be deleted while a transition they made remains. A
            // transition that no user made has none.
            table.foreign_uuid("user_id").nullable().constrained();
            // No cascade, like the revision the application answers.
            table.foreign_uuid("repository_revision_id").constrained();
            table.text("user_agent");
            table.text("reason").nullable();
            // A transition is never changed, so it is dated once.
            table.timestamp("created_at");

            table.index(["application_id", "created_at"]);
            table.index(["user_id"]);
            table.index(["repository_revision_id"]);

            table.check(
                "application_transitions_change_the_state",
                col("from_state").ne(col("to_state")),
            );
            // Rejecting, dismissing and taking a decision back are explained to whoever reads the log.
            table.check(
                "application_transitions_explain_decisions",
                col("reason").is_not_null()
                    | (col("to_state").is_not_in(["rejected", "dismissed"])
                        & col("from_state").is_not_in(["approved", "rejected", "dismissed"])),
            );
        })
        .await
}
