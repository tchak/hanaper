use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("applications", |table| {
            // The closing time the owners of a draft were told of, which may have changed since.
            table.timestamp("closing_warned_of").nullable();
        })
        .await
}
