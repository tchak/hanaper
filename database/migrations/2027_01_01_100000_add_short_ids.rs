use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    // What short ids are made from. A number is never used again, even once what had it is deleted.
    tx.query("CREATE SEQUENCE repository_short_ids").statement().await?;
    tx.query("CREATE SEQUENCE application_short_ids").statement().await?;

    for table in ["repositories", "applications"] {
        tx.schema()
            .alter(table, |table| {
                table.string("short_id").unique();
            })
            .await?;
    }

    Ok(())
}
