use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("repositories", |table| {
            table.boolean("accepts_drafts_once_closed").default(false);
        })
        .await
}
