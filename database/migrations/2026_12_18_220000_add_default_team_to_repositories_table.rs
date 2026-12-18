use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("repositories", |table| {
            // The team submitted applications go to. It references the assignment rather than the
            // team, so the default is always one of the repository's teams and stays assigned. The
            // check waits for the end of the statement, which lets a repository be deleted along
            // with its assignments.
            table.uuid("default_team_id").nullable();
            table
                .foreign(["id", "default_team_id"])
                .references("repository_team", ["repository_id", "team_id"])
                .no_action_on_delete();

            table.index(["default_team_id"]);
        })
        .await?;

    // Which team was assigned first is not known: the first by name is taken, among those with
    // members when there are some, as a published repository needs.
    tx.query(
        "UPDATE repositories SET default_team_id = ( \
         SELECT teams.id FROM repository_team JOIN teams ON teams.id = repository_team.team_id \
         WHERE repository_team.repository_id = repositories.id \
         ORDER BY EXISTS (SELECT 1 FROM team_memberships WHERE team_id = teams.id) DESC, teams.name, teams.id \
         LIMIT 1)",
    )
    .statement()
    .await?;

    Ok(())
}
