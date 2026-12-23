use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("users", |table| {
            // The language of those that were there before, which was the only one.
            table.string("locale").default("en-GB");
        })
        .await
}
