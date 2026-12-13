use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("repository_views", |table| {
            table.uuid("id").primary();
            table.foreign_uuid("repository_id").constrained().cascade_on_delete();
            // A view is its reviewer's own: each of them sets up the applications table as they like.
            table.foreign_uuid("user_id").constrained().cascade_on_delete();
            table.string("name");
            // The columns of the applications table the view shows.
            table.jsonb("columns");
            table.timestamps();

            table.index(["repository_id", "user_id"]);
        })
        .await
}
