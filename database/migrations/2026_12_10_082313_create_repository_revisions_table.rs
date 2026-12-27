use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("repository_revisions", |table| {
            table.uuid("id").primary();
            table.foreign_uuid("repository_id").constrained().cascade_on_delete();
            // The empty schema.
            table.jsonb("schema").default(r#"{"next_id": 0, "nodes": []}"#);
            table.timestamp("published_at").nullable();
            table.timestamps();

            table.index(["repository_id", "published_at"]);
            // What applications point to, for one to be of the repository of its revisions.
            table.unique(["id", "repository_id"]);
        })
        .await?;

    // A repository has exactly one draft revision: the one that isn't published yet.
    tx.query(
        "CREATE UNIQUE INDEX repository_revisions_draft_unique ON repository_revisions (repository_id) \
         WHERE published_at IS NULL",
    )
    .statement()
    .await?;

    Ok(())
}
