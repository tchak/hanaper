use laravel::db::Transaction;

/// The applications started before their answers were stored get the draft that an application
/// is started with.
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.query(
        "INSERT INTO application_changesets (id, application_id, kind, created_at, updated_at) \
         SELECT gen_random_uuid(), id, 'draft', now(), now() FROM applications \
         WHERE state = 'draft' \
         AND NOT EXISTS (SELECT 1 FROM application_changesets WHERE application_id = applications.id)",
    )
    .statement()
    .await?;

    Ok(())
}
