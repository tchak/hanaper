use laravel::db::Transaction;

/// The answers of applications, stored as atoms written in changesets: see design/atoms.md.
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("applications", |table| {
            // How many ids of rows and items were handed out, to every changeset of the application.
            table.big_integer("next_id").default(0);
        })
        .await?;

    tx.schema()
        .create("application_changesets", |table| {
            table.uuid("id").primary();
            table.foreign_uuid("application_id").constrained().cascade_on_delete();
            // No cascade: a user can't be deleted while a changeset of theirs remains.
            table.foreign_uuid("author_id").nullable().references("users");
            table.string("kind");
            table.integer("sequence").nullable();
            // No cascade, like the revision the application answers.
            table.foreign_uuid("repository_revision_id").nullable().references("repository_revisions");
            table.timestamp("merged_at").nullable();
            table.text("user_agent").nullable();
            table.timestamps();

            table.unique(["application_id", "sequence"]);
            table.index(["author_id"]);
            table.index(["repository_revision_id"]);
        })
        .await?;

    // A changeset is merged all at once: its sequence comes with the revision it answered, and
    // when and from where it was merged.
    tx.query(
        "ALTER TABLE application_changesets ADD CONSTRAINT application_changesets_merged_at_once \
         CHECK ((sequence IS NULL) = (merged_at IS NULL) \
         AND (sequence IS NULL) = (repository_revision_id IS NULL) \
         AND (sequence IS NULL) = (user_agent IS NULL) \
         AND sequence >= 1)",
    )
    .statement()
    .await?;

    // Only the draft goes without an author, and only until it is submitted.
    tx.query(
        "ALTER TABLE application_changesets ADD CONSTRAINT application_changesets_authored \
         CHECK (author_id IS NOT NULL OR (kind = 'draft' AND sequence IS NULL))",
    )
    .statement()
    .await?;

    // An author has one open changeset of each kind, and an application one draft.
    tx.query(
        "CREATE UNIQUE INDEX application_changesets_one_open ON application_changesets \
         (application_id, author_id, kind) NULLS NOT DISTINCT WHERE sequence IS NULL",
    )
    .statement()
    .await?;

    // Nor two corrections, as an owner and as a reviewer: they would hold the same fields.
    tx.query(
        "CREATE UNIQUE INDEX application_changesets_one_correction ON application_changesets \
         (application_id, author_id) \
         WHERE sequence IS NULL AND kind IN ('owner_correction', 'reviewer_correction')",
    )
    .statement()
    .await?;

    tx.schema()
        .create("application_atoms", |table| {
            table.uuid("id").primary();
            table.foreign_uuid("application_id").constrained().cascade_on_delete();
            // Discarding a buffer deletes what was written in it.
            table
                .foreign_uuid("changeset_id")
                .references("application_changesets")
                .cascade_on_delete();
            // No cascade, like the author of a changeset.
            table.foreign_uuid("written_by_id").nullable().references("users");
            table.string("node_id");
            table.string("row_id").nullable();
            table.string("item_id").nullable();
            table.string("kind");
            table.jsonb("data");
            table.jsonb("filled").nullable();
            table.jsonb("filled_from").nullable();
            table.uuid("lid").nullable();
            table.foreign_uuid("replaces_id").nullable().references("application_atoms");
            table.integer("base").default(0);
            table.integer("since").nullable();
            table.integer("until").nullable();
            table.timestamps();

            // For the history of a key, and for main as of a sequence.
            table.index(["application_id", "node_id", "row_id", "item_id"]);
            table.index(["written_by_id"]);
            table.index(["replaces_id"]);
        })
        .await?;

    // An item has an id of its own, and a row marker names its row. An atom leaves main after it
    // came onto it, and loses its lid when it does.
    tx.query(
        "ALTER TABLE application_atoms ADD CONSTRAINT application_atoms_keyed_by_kind \
         CHECK ((kind = 'item') = (item_id IS NOT NULL) AND (kind <> 'row' OR row_id IS NOT NULL))",
    )
    .statement()
    .await?;

    tx.query(
        "ALTER TABLE application_atoms ADD CONSTRAINT application_atoms_on_main_in_order \
         CHECK ((until IS NULL OR (since IS NOT NULL AND until > since)) \
         AND (lid IS NULL OR since IS NULL) \
         AND base >= 0)",
    )
    .statement()
    .await?;

    // A buffer holds one atom per key, and main one live atom per key. A null row or item is a
    // key like any other.
    tx.query(
        "ALTER TABLE application_atoms ADD CONSTRAINT application_atoms_one_per_key_in_changeset \
         UNIQUE NULLS NOT DISTINCT (changeset_id, node_id, row_id, item_id)",
    )
    .statement()
    .await?;

    tx.query(
        "CREATE UNIQUE INDEX application_atoms_one_live_per_key ON application_atoms \
         (application_id, node_id, row_id, item_id) NULLS NOT DISTINCT \
         WHERE since IS NOT NULL AND until IS NULL",
    )
    .statement()
    .await?;

    tx.query(
        "CREATE UNIQUE INDEX application_atoms_lid_unique ON application_atoms (changeset_id, lid) \
         WHERE lid IS NOT NULL",
    )
    .statement()
    .await?;

    // For the marker of a row named by its id alone, whose repetition isn't known.
    tx.query("CREATE INDEX application_atoms_row_markers ON application_atoms (application_id, row_id) WHERE kind = 'row'")
        .statement()
        .await?;

    Ok(())
}
