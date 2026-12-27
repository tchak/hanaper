use laravel::db::{self, Transaction};

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("users", |table| {
            table.uuid("id").primary();
            table.string("email").unique();
            table.timestamp("email_verified_at").nullable();
            table.string("password");
            table.remember_token();
            table.string("locale");
            table.timestamps();

            // Addresses are compared as they are written, so each is only ever written in lowercase.
            table.check("users_email_in_lowercase", db::raw!("email = lower(email)"));
        })
        .await?;

    tx.schema()
        .create("user_emails", |table| {
            table.uuid("id").primary();
            table.foreign_uuid("user_id").constrained().cascade_on_delete();
            // An address belongs to one account, confirmed or not.
            table.string("email").unique();
            table.timestamp("verified_at").nullable();
            table.timestamps();

            // What the link below points to. It also finds a user's addresses.
            table.unique(["user_id", "email"]);
            table.check("user_emails_email_in_lowercase", db::raw!("email = lower(email)"));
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
