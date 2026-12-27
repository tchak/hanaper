use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("passkeys", |table| {
            table.uuid("id").primary();
            table.foreign_uuid("user_id").constrained().cascade_on_delete();
            // What the user calls it, to tell their passkeys apart.
            table.string("name");
            // The id its authenticator gave the credential, which is how it names itself on sign-in.
            table.string("credential_id").length(1024).unique();
            // Its public key, and what else is needed to check its signatures.
            table.jsonb("credential");
            table.timestamp("last_used_at").nullable();
            table.timestamps();

            table.index(["user_id"]);
        })
        .await
}
