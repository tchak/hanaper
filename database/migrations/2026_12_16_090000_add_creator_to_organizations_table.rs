use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("organizations", |table| {
            // Who created it, which is only to count how many they did. Nobody is known to have
            // created those that were there before.
            table
                .foreign_uuid("created_by_id")
                .nullable()
                .references("users")
                .null_on_delete();

            table.index(["created_by_id"]);
        })
        .await
}
