use laravel::db::{Transaction, col};

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("repository_transitions", |table| {
            table.uuid("id").primary();
            table.foreign_uuid("repository_id").constrained().cascade_on_delete();
            table.string("from_state");
            table.string("to_state");
            // No cascade: a user can't be deleted while a transition they made remains. A
            // transition that no user made has none.
            table.foreign_uuid("user_id").nullable().constrained();
            // The revision that was published once the transition was made. It goes with its
            // repository, as the transition does.
            table
                .foreign_uuid("repository_revision_id")
                .constrained()
                .cascade_on_delete();
            table.text("user_agent");
            // A transition is never changed, so it is dated once.
            table.timestamp("created_at");

            table.index(["repository_id", "created_at"]);
            table.index(["user_id"]);
            table.index(["repository_revision_id"]);

            table.check(
                "repository_transitions_change_the_state",
                col("from_state").ne(col("to_state")),
            );
        })
        .await
}
