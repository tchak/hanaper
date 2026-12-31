use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("users", |table| {
            // Since when the user may create organizations: null until an administrator lets them.
            table.timestamp("organization_creator_since").nullable();
        })
        .await?;

    tx.schema()
        .create("creator_requests", |table| {
            table.uuid("id").primary();
            table.foreign_uuid("user_id").constrained().cascade_on_delete();
            table.text("message");
            // Null while the request waits for an administrator.
            table.timestamp("answered_at").nullable();
            // No cascade, as for the events of an account.
            table.foreign_uuid("answered_by_id").nullable().references("users");
            // Why it was refused, told to the user: null when it was accepted.
            table.text("refusal").nullable();
            table.timestamp("created_at");

            table.index(["user_id", "created_at"]);
            table.index(["answered_by_id"]);
        })
        .await
}
