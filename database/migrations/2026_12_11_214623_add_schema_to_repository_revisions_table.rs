use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("repository_revisions", |table| {
            // The empty schema, which the revisions there already start from too.
            table
                .jsonb("schema")
                .default(r#"{"version": 1, "next_id": 0, "nodes": []}"#);
        })
        .await
}
