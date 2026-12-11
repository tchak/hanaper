use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    // A user who was created without their address, as a seeder that mutes events did, gets it now.
    tx.query(
        "INSERT INTO user_emails (id, user_id, email, verified_at, created_at, updated_at) \
         SELECT gen_random_uuid(), id, email, email_verified_at, created_at, now() FROM users \
         WHERE NOT EXISTS ( \
             SELECT 1 FROM user_emails \
             WHERE user_emails.user_id = users.id AND user_emails.email = users.email \
         )",
    )
    .statement()
    .await?;

    tx.schema()
        .alter("user_emails", |table| {
            // What the link below points to. It also finds a user's addresses, as the index it replaces did.
            table.unique(["user_id", "email"]);
            table.drop_index(["user_id"]);
        })
        .await?;

    // `users.email` is a copy of the user's primary address, which signing in and the mail sent to
    // a user go by. The copy can only be of one of the user's own addresses, and that address can't
    // be removed while it is the primary one. Checked when the transaction commits, as a user is
    // created before their first address.
    tx.schema()
        .alter("users", |table| {
            table
                .foreign(["id", "email"])
                .references("user_emails", ["user_id", "email"])
                .initially_deferred()
                .name("users_primary_email_foreign");
        })
        .await
}
