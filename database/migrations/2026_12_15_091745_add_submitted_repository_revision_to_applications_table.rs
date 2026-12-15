use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("applications", |table| {
            // No cascade, like the revision the application answers.
            table
                .foreign_uuid("submitted_repository_revision_id")
                .nullable()
                .references("repository_revisions");

            table.index(["submitted_repository_revision_id"]);
        })
        .await?;

    // Until now an application stayed on the revision it was submitted on.
    tx.query(
        "UPDATE applications SET submitted_repository_revision_id = repository_revision_id \
         WHERE submitted_at IS NOT NULL",
    )
    .statement()
    .await?;

    // An application keeps the revision it was submitted on, whatever is published afterwards.
    tx.query(
        "ALTER TABLE applications ADD CONSTRAINT applications_submitted_on_a_revision \
         CHECK (submitted_at IS NULL OR submitted_repository_revision_id IS NOT NULL)",
    )
    .statement()
    .await?;

    Ok(())
}
