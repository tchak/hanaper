use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("applications", |table| {
            table.timestamp("submitted_at").nullable();
            // No cascade: a user can't be deleted while an application they submitted remains.
            table.foreign_uuid("submitted_by_id").nullable().references("users");
        })
        .await
}
