use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("option_sets", |table| {
            table.uuid("id").primary();
            table.foreign_uuid("repository_id").constrained().cascade_on_delete();
            // When a choice took the set. One that was imported and no choice took yet has none.
            table.timestamp("taken_at").nullable();
            // The version of its options that is written to: the one the draft names.
            table.integer("version").default(1);
            // The last version a revision was published with, from when it is left as it is.
            table.integer("published_version").default(0);
            // The fields an import fills in, and from which of its columns. The choice that takes
            // it says from then on which it does.
            table.jsonb("fills").default("[]");
            table.timestamps();

            table.index(["repository_id"]);
            table.index(["taken_at", "created_at"]);
        })
        .await?;

    tx.schema()
        .create("option_set_options", |table| {
            table.foreign_uuid("option_set_id").constrained().cascade_on_delete();
            // Where the option comes among those of its set, which leave room between them.
            table.big_integer("position");
            // The id its schema gave the option. One of a set no choice took yet has none.
            table.string("id").length(20).nullable();
            table.text("label");
            table.text("value").nullable();
            // The label as it is searched: without accents or capitals.
            table.text("search");
            // What picking the option fills in other fields with, by their ids: the cells of the
            // spreadsheet it was imported from, as they were written.
            table.jsonb("cells").default("{}");
            // The versions of its set the option is as the row has it: from the first, and until
            // the one that changed or removed it, if any did.
            table.integer("from_version").default(1);
            table.integer("until_version").nullable();

            table.primary(["option_set_id", "position", "from_version"]);
            table.unique(["option_set_id", "id", "from_version"]);
            // An option is looked for by its value or its label in any version, which the unique indexes
            // below don't have.
            table.index(["option_set_id", "value"]);
            table.index(["option_set_id", "label"]);
        })
        .await?;

    // The options are told apart in the version that is written to, the only one that changes.
    tx.query(
        "CREATE UNIQUE INDEX option_set_options_current_label_unique \
         ON option_set_options (option_set_id, label) WHERE until_version IS NULL",
    )
    .statement()
    .await?;
    tx.query(
        "CREATE UNIQUE INDEX option_set_options_current_value_unique \
         ON option_set_options (option_set_id, value) WHERE until_version IS NULL",
    )
    .statement()
    .await?;

    Ok(())
}
