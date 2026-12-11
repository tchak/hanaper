use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("repository_paths", |table| {
            // Whether a published repository has held the path: links may lead to it, so it stays
            // with its organization from then on.
            table.boolean("published").default(false);
        })
        .await?;

    tx.query("UPDATE repository_paths SET published = true WHERE state <> 'draft'")
        .statement()
        .await?;

    // Only a draft's path can be one that was never published.
    tx.query(
        "ALTER TABLE repository_paths ADD CONSTRAINT repository_paths_unpublished_is_draft \
         CHECK (published OR state = 'draft')",
    )
    .statement()
    .await?;

    Ok(())
}
