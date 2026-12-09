use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("teams", |table| {
            table.uuid("id").primary();
            table.foreign_uuid("organization_id").constrained().cascade_on_delete();
            table.string("name");
            table.text("description").nullable();
            table.timestamps();

            table.index(["organization_id"]);
        })
        .await?;

    tx.schema()
        .create("team_memberships", |table| {
            table.uuid("id").primary();
            table.foreign_uuid("team_id").constrained().cascade_on_delete();
            table.foreign_uuid("user_id").constrained().cascade_on_delete();
            table.timestamps();

            table.unique(["team_id", "user_id"]);
            table.index(["user_id"]);
        })
        .await?;

    tx.schema()
        .create("team_invitations", |table| {
            table.uuid("id").primary();
            table.foreign_uuid("team_id").constrained().cascade_on_delete();
            table.string("email");
            table.timestamp("expires_at");
            table.timestamps();

            table.unique(["team_id", "email"]);
            table.index(["email"]);
        })
        .await
}
