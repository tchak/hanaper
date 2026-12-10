use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("applications", |table| {
            table.uuid("id").primary();
            // No cascade: a revision, and so its repository, can't be deleted from under the
            // applications made to it.
            table.foreign_uuid("repository_revision_id").constrained();
            table.string("state").default("draft");
            table.timestamps();

            table.index(["repository_revision_id"]);
        })
        .await?;

    tx.schema()
        .create("application_ownerships", |table| {
            table.uuid("id").primary();
            table.foreign_uuid("application_id").constrained().cascade_on_delete();
            table.foreign_uuid("user_id").constrained().cascade_on_delete();
            table.timestamps();

            table.unique(["application_id", "user_id"]);
            table.index(["user_id"]);
        })
        .await
}
