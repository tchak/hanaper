use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("applications", |table| {
            // When the owners of a draft were told that it is about to be deleted. It only counts
            // until the draft is written to again.
            table.timestamp("expiry_warned_at").nullable();
        })
        .await?;

    tx.query(
        "UPDATE applications SET expiry_warned_at = draft.expiry_warned_at \
         FROM application_changesets AS draft \
         WHERE draft.application_id = applications.id AND draft.kind = 'draft' AND draft.sequence IS NULL",
    )
    .statement()
    .await?;

    tx.schema()
        .alter("application_changesets", |table| {
            table.drop_column("expiry_warned_at");
        })
        .await
}
