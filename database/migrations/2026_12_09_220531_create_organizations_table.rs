use laravel::db::{self, Transaction};

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("organizations", |table| {
            table.uuid("id").primary();
            table.string("name");
            table.text("description").nullable();
            // Who created it, which is only to count how many they did.
            table
                .foreign_uuid("created_by_id")
                .nullable()
                .references("users")
                .null_on_delete();
            table.timestamps();

            table.index(["created_by_id"]);
        })
        .await?;

    tx.schema()
        .create("organization_memberships", |table| {
            table.uuid("id").primary();
            table.foreign_uuid("organization_id").constrained().cascade_on_delete();
            table.foreign_uuid("user_id").constrained().cascade_on_delete();
            table.timestamps();

            table.unique(["organization_id", "user_id"]);
            table.index(["user_id"]);
        })
        .await?;

    tx.schema()
        .create("organization_invitations", |table| {
            table.uuid("id").primary();
            table.foreign_uuid("organization_id").constrained().cascade_on_delete();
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

            table.unique(["organization_id", "email"]);
            table.index(["email"]);
            table.index(["invited_by_id"]);
            table.index(["expires_at"]);
            table.check(
                "organization_invitations_email_in_lowercase",
                db::raw!("email = lower(email)"),
            );
        })
        .await
}
