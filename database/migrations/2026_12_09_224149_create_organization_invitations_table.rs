use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("organization_invitations", |table| {
            table.uuid("id").primary();
            table.foreign_uuid("organization_id").constrained().cascade_on_delete();
            table.string("email");
            table.timestamp("expires_at");
            table.timestamps();

            table.unique(["organization_id", "email"]);
            table.index(["email"]);
        })
        .await
}
