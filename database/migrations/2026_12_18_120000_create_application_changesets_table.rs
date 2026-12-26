use laravel::db::{Transaction, col, expr};

/// The answers of applications, stored as atoms written in changesets: see design/atoms.md.
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("application_changesets", |table| {
            table.uuid("id").primary();
            table.foreign_uuid("application_id").constrained().cascade_on_delete();
            // No cascade: a user can't be deleted while a changeset of theirs remains.
            table.foreign_uuid("author_id").nullable().references("users");
            table.string("kind");
            table.integer("sequence").nullable();
            // No cascade, like the revision the application answers.
            table.foreign_uuid("repository_revision_id").nullable().constrained();
            // The team the application was with once the changeset was merged. A team can be
            // deleted once it has no application left, while those that left it remember it.
            table.foreign_uuid("team_id").nullable().constrained().null_on_delete();
            table.timestamp("merged_at").nullable();
            table.text("user_agent").nullable();
            table.timestamps();

            table.unique(["application_id", "sequence"]);
            table.index(["author_id"]);
            table.index(["repository_revision_id"]);
            table.index(["team_id"]);

            // A changeset is merged all at once: its sequence comes with the revision it answered,
            // and when and from where it was merged.
            table.check(
                "application_changesets_merged_at_once",
                expr(col("sequence").is_null()).eq(col("merged_at").is_null())
                    & expr(col("sequence").is_null()).eq(col("repository_revision_id").is_null())
                    & expr(col("sequence").is_null()).eq(col("user_agent").is_null())
                    & col("sequence").ge(1),
            );
            // Only the draft goes without an author, and only until it is submitted.
            table.check(
                "application_changesets_authored",
                col("author_id").is_not_null() | (col("kind").eq("draft") & col("sequence").is_null()),
            );
        })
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

            // An item has an id of its own, and a row marker names its row.
            table.check(
                "application_atoms_keyed_by_kind",
                expr(col("kind").eq("item")).eq(col("item_id").is_not_null())
                    & (col("kind").ne("row") | col("row_id").is_not_null()),
            );
            // An atom leaves main after it came onto it, and loses its lid when it does.
            table.check(
                "application_atoms_on_main_in_order",
                (col("until").is_null() | (col("since").is_not_null() & col("until").gt(col("since"))))
                    & (col("lid").is_null() | col("since").is_null())
                    & col("base").ge(0),
            );
        })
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
