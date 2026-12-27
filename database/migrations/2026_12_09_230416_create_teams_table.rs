use laravel::db::{self, Transaction};

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("teams", |table| {
            table.uuid("id").primary();
            table.foreign_uuid("organization_id").constrained().cascade_on_delete();
            table.string("name");
            table.text("description").nullable();
            table.timestamps();

            table.index(["organization_id"]);
            // What the repositories a team is assigned to point to, for both to be of one organization.
            table.unique(["id", "organization_id"]);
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
            // When the person it was sent to said no. It keeps them from being asked again until it
            // expires.
            table.timestamp("declined_at").nullable();
            // Who sent it, which the person it was sent to sees before they answer.
            table
                .foreign_uuid("invited_by_id")
                .nullable()
                .references("users")
                .null_on_delete();
            table.timestamps();

            table.unique(["team_id", "email"]);
            table.index(["email"]);
            table.index(["invited_by_id"]);
            table.index(["expires_at"]);
            table.check("team_invitations_email_in_lowercase", db::raw!("email = lower(email)"));
        })
        .await
}
