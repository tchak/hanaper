use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("organizations", |table| {
            table.uuid("id").primary();
            table.string("name");
            table.text("description").nullable();
            table.timestamps();
        })
        .await?;

    tx.schema()
        .create("organization_memberships", |table| {
            table.uuid("id").primary();
            table.foreign_uuid("organization_id").constrained().cascade_on_delete();
            table.foreign_uuid("user_id").constrained().cascade_on_delete();
            table.timestamps();

            table.unique(["organization_id", "user_id"]);
            table.index(["user_id"]);
        })
        .await
}
