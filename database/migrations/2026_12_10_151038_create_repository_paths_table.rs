use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("repository_paths", |table| {
            table.uuid("id").primary();
            // A path belongs to its organization for good, and goes away only with it.
            table.foreign_uuid("organization_id").constrained().cascade_on_delete();
            // No cascade: the paths of a deleted repository stay with the organization.
            table.foreign_uuid("repository_id").nullable().references("repositories");
            table.string("slug").unique();
            table.string("state");
            table.timestamps();

            table.index(["organization_id", "state"]);
            table.index(["repository_id"]);
        })
        .await?;

    // A released path is one that no repository holds any more.
    tx.query(
        "ALTER TABLE repository_paths ADD CONSTRAINT repository_paths_released_without_repository \
         CHECK ((state = 'released') = (repository_id IS NULL))",
    )
    .statement()
    .await?;

    // A repository has one main path: its draft path, which publishing makes the canonical one.
    tx.query(
        "CREATE UNIQUE INDEX repository_paths_main_unique ON repository_paths (repository_id) \
         WHERE state IN ('draft', 'canonical')",
    )
    .statement()
    .await?;

    // Repositories that existed before paths keep the start link they had, which was their id.
    tx.query(
        "INSERT INTO repository_paths (id, organization_id, repository_id, slug, state, created_at, updated_at) \
         SELECT gen_random_uuid(), organization_id, id, id::text, \
         CASE WHEN state = 'draft' THEN 'draft' ELSE 'canonical' END, now(), now() \
         FROM repositories",
    )
    .statement()
    .await?;

    Ok(())
}
