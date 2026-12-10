use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("applications", |table| {
            // No cascade: a team can't be deleted while applications are assigned to it.
            table.foreign_uuid("team_id").nullable().references("teams");

            table.index(["team_id"]);
        })
        .await?;

    // An application is assigned to a team when it is submitted, and keeps one from then on.
    tx.query(
        "ALTER TABLE applications ADD CONSTRAINT applications_submitted_to_a_team \
         CHECK (submitted_at IS NULL OR team_id IS NOT NULL)",
    )
    .statement()
    .await?;

    Ok(())
}
