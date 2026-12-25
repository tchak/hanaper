use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("repositories", |table| {
            table.string("on_submission").default("wait");
        })
        .await
}
