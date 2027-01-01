use laravel::db::{FromRow, Transaction};
use laravel::str::Uuid;

use crate::models::{Numbered, ShortId};

#[derive(FromRow)]
struct Unnamed {
    id: Uuid,
    sequence: i64,
}

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    // What short ids are made from. A number is never used again, even once what had it is deleted.
    tx.query("CREATE SEQUENCE repository_short_ids").statement().await?;
    tx.query("CREATE SEQUENCE application_short_ids").statement().await?;

    for table in ["repositories", "applications"] {
        tx.schema()
            .alter(table, |table| {
                table.string("short_id").nullable().unique();
            })
            .await?;
    }

    // Those there are already are numbered in the order they were created in.
    for (numbered, sequences, name) in [
        (
            Numbered::Repositories,
            "SELECT id, nextval('repository_short_ids') AS sequence \
             FROM (SELECT id FROM repositories ORDER BY created_at, id) AS unnamed",
            "UPDATE repositories SET short_id = $1 WHERE id = $2",
        ),
        (
            Numbered::Applications,
            "SELECT id, nextval('application_short_ids') AS sequence \
             FROM (SELECT id FROM applications ORDER BY created_at, id) AS unnamed",
            "UPDATE applications SET short_id = $1 WHERE id = $2",
        ),
    ] {
        for Unnamed { id, sequence } in tx.query(sequences).select_as().await? {
            let short_id = ShortId::nth(numbered, sequence.try_into()?)
                .ok_or_else(|| laravel::Error::msg("there are no short ids left"))?;

            tx.query(name).bind(short_id.as_str()).bind(id).statement().await?;
        }
    }

    for table in ["repositories", "applications"] {
        tx.schema()
            .alter(table, |table| {
                table.string("short_id").change();
            })
            .await?;
    }

    Ok(())
}
