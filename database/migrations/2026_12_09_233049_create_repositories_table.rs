use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("repositories", |table| {
            table.uuid("id").primary();
            table.foreign_uuid("organization_id").constrained().cascade_on_delete();
            table.string("name");
            table.text("description").nullable();
            table.timestamps();

            table.index(["organization_id"]);
        })
        .await?;

    tx.schema()
        .create("repository_team", |table| {
            table.foreign_uuid("repository_id").constrained().cascade_on_delete();
            table.foreign_uuid("team_id").constrained().cascade_on_delete();

            table.unique(["repository_id", "team_id"]);
            table.index(["team_id"]);
        })
        .await
}
