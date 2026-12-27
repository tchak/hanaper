use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("repository_labels", |table| {
            table.uuid("id").primary();
            table.foreign_uuid("repository_id").constrained().cascade_on_delete();
            table.string("name");
            // One of the palette's: see `LabelColor`.
            table.string("color");
            table.timestamps();

            table.index(["repository_id", "created_at"]);
        })
        .await?;

    // Two labels of a repository are never told apart by their case alone.
    tx.query("CREATE UNIQUE INDEX repository_labels_name_unique ON repository_labels (repository_id, lower(name))")
        .statement()
        .await?;

    // Removing a label takes it off the applications that have it.
    tx.schema()
        .create("application_repository_label", |table| {
            table.foreign_uuid("application_id").constrained().cascade_on_delete();
            table
                .foreign_uuid("repository_label_id")
                .constrained()
                .cascade_on_delete();
            // When it was put on: an application shows its labels in that order.
            table.timestamps();

            table
                .unique(["application_id", "repository_label_id"])
                .name("application_repository_label_unique");
            table.index(["repository_label_id"]);
        })
        .await
}
