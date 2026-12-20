use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("access_grants", |table| {
            table.uuid("id").primary();
            table.foreign_uuid("user_id").constrained().cascade_on_delete();
            table.string("name");
            // For each kind of resource, what the grant lets its tokens do (`read` or `write`, none
            // when null), and whether to all of the user's or only to those it selects.
            table.string("organization_permission").nullable();
            table.boolean("all_organizations").default(false);
            table.string("team_permission").nullable();
            table.boolean("all_teams").default(false);
            table.string("application_permission").nullable();
            table.boolean("all_applications").default(false);
            table.timestamps();

            table.index(["user_id"]);
        })
        .await?;

    // What a grant selects goes with what it selects: a deleted team leaves the grants that had it.
    for (table_name, column, unique) in [
        ("access_grant_organization", "organization_id", "access_grant_organization_unique"),
        ("access_grant_team", "team_id", "access_grant_team_unique"),
        ("access_grant_application", "application_id", "access_grant_application_unique"),
    ] {
        tx.schema()
            .create(table_name, |table| {
                table.foreign_uuid("access_grant_id").constrained().cascade_on_delete();
                table.foreign_uuid(column).constrained().cascade_on_delete();

                table.unique(["access_grant_id", column]).name(unique);
                table.index([column]);
            })
            .await?;
    }

    tx.schema()
        .create("access_tokens", |table| {
            table.uuid("id").primary();
            table.foreign_uuid("access_grant_id").constrained().cascade_on_delete();
            // The SHA-256 of the token: the token itself is only ever shown to whoever asked for it.
            table.string("token_hash").unique();
            table.timestamp("expires_at");
            table.timestamp("last_used_at").nullable();
            table.timestamps();

            table.index(["access_grant_id"]);
            table.index(["expires_at"]);
        })
        .await
}
