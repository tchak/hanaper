use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("repositories", |table| {
            table.timestamp("closes_at").nullable();
        })
        .await?;

    // One that is reopened isn't to close again at a time set before it was closed.
    tx.query(
        "ALTER TABLE repositories ADD CONSTRAINT repositories_closed_have_no_closing_time \
         CHECK (state <> 'closed' OR closes_at IS NULL)",
    )
    .statement()
    .await
    .map(|_| ())
}
