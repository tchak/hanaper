use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("option_sets", |table| {
            table.uuid("id").primary();
            table.foreign_uuid("repository_id").constrained().cascade_on_delete();
            // When a choice took the set. One that was imported and no choice took yet has none.
            table.timestamp("taken_at").nullable();
            // When a revision that names the set was published, from when it is left as it is.
            table.timestamp("published_at").nullable();
            table.timestamps();

            table.index(["repository_id"]);
            table.index(["taken_at", "created_at"]);
        })
        .await?;

    tx.schema()
        .create("option_set_options", |table| {
            table.foreign_uuid("option_set_id").constrained().cascade_on_delete();
            // Where the option comes among those of its set, which may skip places.
            table.integer("position");
            // The id its schema gave the option. One of a set no choice took yet has none.
            table.string("id").length(20).nullable();
            table.text("label");
            table.text("value").nullable();
            // The label as it is searched: without accents or capitals.
            table.text("search");

            table.primary(["option_set_id", "position"]);
            table.unique(["option_set_id", "id"]);
            table.unique(["option_set_id", "label"]);
            table.unique(["option_set_id", "value"]);
        })
        .await?;

    // Finds the options of a set whose label starts with what was typed.
    tx.query(
        "CREATE INDEX option_set_options_search_index ON option_set_options \
         (option_set_id, search text_pattern_ops)",
    )
    .statement()
    .await?;

    Ok(())
}
