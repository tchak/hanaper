use laravel::db::{Transaction, col, expr};

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("repository_paths", |table| {
            table.uuid("id").primary();
            // A path belongs to its organization for good, and goes away only with it.
            table.foreign_uuid("organization_id").constrained().cascade_on_delete();
            // No cascade: the paths of a deleted repository stay with the organization.
            table.foreign_uuid("repository_id").nullable().constrained();
            table.string("slug").unique();
            table.string("state");
            // Whether a published repository has held the path: links may lead to it, so it stays
            // with its organization from then on.
            table.boolean("published").default(false);
            table.timestamps();

            table.index(["organization_id", "state"]);
            table.index(["repository_id"]);

            // A released path is one that no repository holds any more.
            table.check(
                "repository_paths_released_without_repository",
                expr(col("state").eq("released")).eq(col("repository_id").is_null()),
            );
            // Only a draft's path can be one that was never published.
            table.check(
                "repository_paths_unpublished_is_draft",
                col("published").eq(true) | col("state").eq("draft"),
            );
        })
        .await?;

    // A repository has one main path: its draft path, which publishing makes the canonical one.
    tx.query(
        "CREATE UNIQUE INDEX repository_paths_main_unique ON repository_paths (repository_id) \
         WHERE state IN ('draft', 'canonical')",
    )
    .statement()
    .await?;

    Ok(())
}
