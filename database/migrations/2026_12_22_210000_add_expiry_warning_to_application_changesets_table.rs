use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("application_changesets", |table| {
            // When its owners were told that a draft is about to be deleted, unless it was written
            // to since.
            table.timestamp("expiry_warned_at").nullable();
        })
        .await?;

    // A draft is kept for a while after it was last written to, which `updated_at` tells from now on.
    tx.query(
        "UPDATE application_changesets SET updated_at = written.at \
         FROM (SELECT changeset_id, max(updated_at) AS at FROM application_atoms GROUP BY changeset_id) AS written \
         WHERE written.changeset_id = application_changesets.id \
         AND application_changesets.sequence IS NULL \
         AND written.at > application_changesets.updated_at",
    )
    .statement()
    .await?;

    Ok(())
}
