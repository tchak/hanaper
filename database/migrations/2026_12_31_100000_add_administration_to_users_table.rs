use laravel::db::{Transaction, col};

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("users", |table| {
            // Since when the user administers the platform: null for everyone else.
            table.timestamp("administrator_since").nullable();
            // Since when the account can't be used: null while it can.
            table.timestamp("locked_at").nullable();
        })
        .await?;

    tx.schema()
        .create("account_events", |table| {
            table.uuid("id").primary();
            table.foreign_uuid("user_id").constrained().cascade_on_delete();
            table.string("kind");
            // No cascade: an administrator can't be deleted while what they did to an account
            // remains. What was done from the command line has none.
            table.foreign_uuid("administrator_id").nullable().references("users");
            table.text("reason").nullable();
            // An event is never changed, so it is dated once.
            table.timestamp("created_at");

            table.index(["user_id", "created_at"]);
            table.index(["administrator_id"]);

            // Locking an account is explained to whoever reads its history.
            table.check(
                "account_events_explain_locks",
                col("reason").is_not_null() | col("kind").ne("locked"),
            );
        })
        .await
}
