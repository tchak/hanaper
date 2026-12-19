use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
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
        })
        .await
}
