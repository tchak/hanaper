use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("repositories", |table| {
            table.string("state").default("draft");
            table.timestamp("published_at").nullable();
            table.timestamp("closed_at").nullable();
        })
        .await
}
