use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    // The secret of the user's authenticator and their unused recovery codes, encrypted. Null until
    // they have confirmed the setup.
    tx.schema()
        .alter("users", |table| {
            table.text("two_factor").nullable();
        })
        .await
}
