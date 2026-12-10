use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("repository_revisions", |table| {
            table.uuid("id").primary();
            table.foreign_uuid("repository_id").constrained().cascade_on_delete();
            table.timestamp("published_at").nullable();
            table.timestamps();

            table.index(["repository_id", "published_at"]);
        })
        .await?;

    // A repository has exactly one draft revision: the one that isn't published yet.
    tx.query(
        "CREATE UNIQUE INDEX repository_revisions_draft_unique ON repository_revisions (repository_id) \
         WHERE published_at IS NULL",
    )
    .statement()
    .await?;

    // Repositories that were published before revisions existed get the revision they published.
    tx.query(
        "INSERT INTO repository_revisions (id, repository_id, published_at, created_at, updated_at) \
         SELECT gen_random_uuid(), id, published_at, published_at, published_at \
         FROM repositories WHERE published_at IS NOT NULL",
    )
    .statement()
    .await?;

    tx.query(
        "INSERT INTO repository_revisions (id, repository_id, created_at, updated_at) \
         SELECT gen_random_uuid(), id, now(), now() FROM repositories",
    )
    .statement()
    .await?;

    Ok(())
}
