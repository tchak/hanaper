use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("repository_team", |table| {
            table.integer("routing_position").nullable();
            table.jsonb("routing_condition").nullable();
        })
        .await?;

    // What sends applications to a team has a place among those of the other teams.
    tx.query(
        "ALTER TABLE repository_team ADD CONSTRAINT repository_team_routing_is_whole \
         CHECK ((routing_position IS NULL) = (routing_condition IS NULL))",
    )
    .statement()
    .await?;

    tx.schema()
        .alter("application_changesets", |table| {
            // The team the application was with once the changeset was merged. A team can be
            // deleted once it has no application left, while those that left it remember it.
            table.foreign_uuid("team_id").nullable().constrained().null_on_delete();

            table.index(["team_id"]);
        })
        .await?;

    // No application has changed teams so far.
    tx.query(
        "UPDATE application_changesets SET team_id = applications.team_id FROM applications \
         WHERE applications.id = application_changesets.application_id AND sequence IS NOT NULL",
    )
    .statement()
    .await?;

    Ok(())
}
