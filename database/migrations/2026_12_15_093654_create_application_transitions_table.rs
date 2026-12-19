use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("application_transitions", |table| {
            table.uuid("id").primary();
            table.foreign_uuid("application_id").constrained().cascade_on_delete();
            table.string("from_state");
            table.string("to_state");
            // No cascade: a user can't be deleted while a transition they made remains. A
            // transition that no user made has none.
            table.foreign_uuid("user_id").nullable().constrained();
            // No cascade, like the revision the application answers.
            table.foreign_uuid("repository_revision_id").constrained();
            table.text("user_agent");
            table.text("reason").nullable();
            // A transition is never changed, so it is dated once.
            table.timestamp("created_at");

            table.index(["application_id", "created_at"]);
            table.index(["user_id"]);
            table.index(["repository_revision_id"]);
        })
        .await?;

    tx.query(
        "ALTER TABLE application_transitions ADD CONSTRAINT application_transitions_change_the_state \
         CHECK (from_state <> to_state)",
    )
    .statement()
    .await?;

    // Rejecting, dismissing and taking a decision back are explained to whoever reads the log.
    tx.query(
        "ALTER TABLE application_transitions ADD CONSTRAINT application_transitions_explain_decisions \
         CHECK (reason IS NOT NULL OR (to_state NOT IN ('rejected', 'dismissed') \
         AND from_state NOT IN ('approved', 'rejected', 'dismissed')))",
    )
    .statement()
    .await?;

    // The submissions made until now, from what the applications kept of them. Where they were
    // made from wasn't kept.
    tx.query(
        "INSERT INTO application_transitions \
         (id, application_id, from_state, to_state, user_id, repository_revision_id, user_agent, created_at) \
         SELECT gen_random_uuid(), id, 'draft', 'submitted', submitted_by_id, submitted_repository_revision_id, \
         'redpoll (backfill)', submitted_at \
         FROM applications WHERE submitted_at IS NOT NULL",
    )
    .statement()
    .await?;

    Ok(())
}
