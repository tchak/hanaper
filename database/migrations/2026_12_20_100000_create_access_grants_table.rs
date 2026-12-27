use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    // The framework's own table, which is the only one to write to it, for users whose ids are UUIDs.
    tx.schema()
        .create("personal_access_tokens", |table| {
            table.id();
            table.foreign_uuid("user_id").constrained().cascade_on_delete();
            table.string("name");
            table.string("token").length(64);
            table.text("scopes");
            table.timestamp("last_used_at").nullable();
            table.timestamp("expires_at").nullable();
            table.timestamp("created_at");

            table.index(["user_id"]);
            table.index(["expires_at"]);
        })
        .await?;

    tx.schema()
        .create("access_grants", |table| {
            table.uuid("id").primary();
            table.foreign_uuid("user_id").constrained().cascade_on_delete();
            // The token the grant narrows. However the token is deleted, the grant goes with it.
            table
                .foreign_id("personal_access_token_id")
                .nullable()
                .constrained()
                .cascade_on_delete();
            // For each kind of resource, what the grant lets its tokens do (`read` or `write`, none
            // when null), and to which: all of the user's (`all`), those it selects (`picked`), or
            // only what is on the repositories it selects for that kind (`repositories`).
            table.string("organization_permission").nullable();
            table.string("organization_reach").default("picked");
            table.string("team_permission").nullable();
            table.string("team_reach").default("picked");
            table.string("application_permission").nullable();
            table.string("application_reach").default("picked");
            table.timestamps();

            table.index(["user_id"]);
            table.unique(["personal_access_token_id"]);
        })
        .await?;

    // What a grant selects goes with what it selects: a deleted team leaves the grants that had it.
    for (table_name, column, unique) in [
        (
            "access_grant_organization",
            "organization_id",
            "access_grant_organization_unique",
        ),
        ("access_grant_team", "team_id", "access_grant_team_unique"),
        (
            "access_grant_application",
            "application_id",
            "access_grant_application_unique",
        ),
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

    // The repositories a grant selects, for each kind of resource it narrows to them: the same
    // repository may be managed by one token and reviewed by another.
    tx.schema()
        .create("access_grant_repository", |table| {
            table.foreign_uuid("access_grant_id").constrained().cascade_on_delete();
            table.foreign_uuid("repository_id").constrained().cascade_on_delete();
            table.string("kind");

            table
                .unique(["access_grant_id", "repository_id", "kind"])
                .name("access_grant_repository_unique");
            table.index(["repository_id"]);
        })
        .await
}
