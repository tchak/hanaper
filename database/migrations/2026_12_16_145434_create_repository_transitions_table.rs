use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("repository_transitions", |table| {
            table.uuid("id").primary();
            table.foreign_uuid("repository_id").constrained().cascade_on_delete();
            table.string("from_state");
            table.string("to_state");
            // No cascade: a user can't be deleted while a transition they made remains. A
            // transition that no user made has none.
            table.foreign_uuid("user_id").nullable().constrained();
            // The revision that was published once the transition was made. It goes with its
            // repository, as the transition does.
            table
                .foreign_uuid("repository_revision_id")
                .constrained()
                .cascade_on_delete();
            table.text("user_agent");
            // A transition is never changed, so it is dated once.
            table.timestamp("created_at");

            table.index(["repository_id", "created_at"]);
            table.index(["user_id"]);
            table.index(["repository_revision_id"]);
        })
        .await?;

    tx.query(
        "ALTER TABLE repository_transitions ADD CONSTRAINT repository_transitions_change_the_state \
         CHECK (from_state <> to_state)",
    )
    .statement()
    .await?;

    // The transitions made until now, from what the repositories kept of them: when each was first
    // published, last closed, and last reopened. Who made them and from where wasn't kept, nor
    // when a repository was closed and reopened before the last time.
    tx.query(
        "INSERT INTO repository_transitions \
         (id, repository_id, from_state, to_state, repository_revision_id, user_agent, created_at) \
         SELECT gen_random_uuid(), repository_id, 'draft', 'published', id, 'redpoll (backfill)', published_at \
         FROM ( \
             SELECT DISTINCT ON (repository_id) id, repository_id, published_at \
             FROM repository_revisions WHERE published_at IS NOT NULL \
             ORDER BY repository_id, published_at \
         ) AS first_published",
    )
    .statement()
    .await?;

    tx.query(
        "INSERT INTO repository_transitions \
         (id, repository_id, from_state, to_state, repository_revision_id, user_agent, created_at) \
         SELECT gen_random_uuid(), repositories.id, 'published', 'closed', revision.id, 'redpoll (backfill)', \
         repositories.closed_at \
         FROM repositories \
         JOIN LATERAL ( \
             SELECT id FROM repository_revisions \
             WHERE repository_id = repositories.id AND published_at <= repositories.closed_at \
             ORDER BY published_at DESC LIMIT 1 \
         ) AS revision ON true \
         WHERE repositories.closed_at IS NOT NULL",
    )
    .statement()
    .await?;

    // A repository that is published and was closed has been reopened since, which dated it.
    tx.query(
        "INSERT INTO repository_transitions \
         (id, repository_id, from_state, to_state, repository_revision_id, user_agent, created_at) \
         SELECT gen_random_uuid(), repositories.id, 'closed', 'published', revision.id, 'redpoll (backfill)', \
         repositories.published_at \
         FROM repositories \
         JOIN LATERAL ( \
             SELECT id FROM repository_revisions \
             WHERE repository_id = repositories.id AND published_at <= repositories.published_at \
             ORDER BY published_at DESC LIMIT 1 \
         ) AS revision ON true \
         WHERE repositories.state = 'published' AND repositories.closed_at IS NOT NULL",
    )
    .statement()
    .await?;

    Ok(())
}
