use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("user_emails", |table| {
            table.uuid("id").primary();
            table.foreign_uuid("user_id").constrained().cascade_on_delete();
            // An address belongs to one account, confirmed or not.
            table.string("email").unique();
            table.timestamp("verified_at").nullable();
            table.timestamps();

            table.index(["user_id"]);
        })
        .await?;

    // Users who existed before had one address, which stays their primary one: `users.email` is
    // the copy of it that signing in and the mail sent to a user go by.
    tx.query(
        "INSERT INTO user_emails (id, user_id, email, verified_at, created_at, updated_at) \
         SELECT gen_random_uuid(), id, email, email_verified_at, created_at, now() FROM users",
    )
    .statement()
    .await?;

    Ok(())
}
