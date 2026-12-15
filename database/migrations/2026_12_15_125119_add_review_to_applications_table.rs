use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("applications", |table| {
            // No cascade: a user can't be deleted while an application they reviewed remains.
            table.timestamp("review_started_at").nullable();
            table.foreign_uuid("review_started_by_id").nullable().references("users");
            table.timestamp("decided_at").nullable();
            table.foreign_uuid("decided_by_id").nullable().references("users");
        })
        .await?;

    // The dates tell how the application came to the state it is in, so they go with it: its
    // review has started once it is under review, and it is decided on once in a final state.
    tx.query(
        "ALTER TABLE applications ADD CONSTRAINT applications_review_started_once_under_review \
         CHECK ((review_started_at IS NOT NULL) = (state IN ('under_review', 'approved', 'rejected', 'dismissed')))",
    )
    .statement()
    .await?;

    tx.query(
        "ALTER TABLE applications ADD CONSTRAINT applications_decided_once_final \
         CHECK ((decided_at IS NOT NULL) = (state IN ('approved', 'rejected', 'dismissed')))",
    )
    .statement()
    .await?;

    Ok(())
}
