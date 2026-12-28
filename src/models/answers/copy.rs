//! The answers a draft starts with when its application is duplicated from another: see
//! "Duplicates" in design/atoms.md.

use std::collections::HashSet;

use laravel::model::row;
use laravel::str::Uuid;

use super::merge::insert_atoms;
use super::{Answers, ApplicationAtom, ApplicationChangeset, AtomData, ChangesetKind, Overlay};
use crate::models::schema::{Audience, NodeId};
use crate::models::{Application, Schema, User};

impl ApplicationChangeset {
    /// Copies to a draft that was just opened what the source, another application to the same
    /// repository, shows its owners and the schema of the draft still asks them. The rows keep their
    /// ids, so the application of the draft has to hand out its own after those of the source.
    ///
    /// No answer to a field for the reviewers only is copied, on either form, nor one they gave while
    /// it was: the form of a draft repository can open it to everyone since. One that the form of the
    /// source hides isn't either, as its owners aren't shown it. The read-only fields are worked out again.
    pub(in crate::models) async fn copy_from(
        &self,
        source: &Application,
        writer: &User,
        schema: &Schema,
    ) -> laravel::Result<()> {
        let source_schema = source.schema().await?;
        let answers = match ApplicationChangeset::open_draft_of(source).await? {
            Some(draft) => Overlay::of(source, &draft, &source_schema).await?.answers(),
            None => Answers::main(source).await?,
        };
        let (shown, copied) = (answers.on(&source_schema), answers.on(schema));
        let kept_to_reviewers: HashSet<&NodeId> = source_schema
            .placed()
            .into_iter()
            .filter(|place| place.node.attributes.audience == Audience::Reviewers)
            .map(|place| &place.node.id)
            .collect();
        let asked: HashSet<&NodeId> = schema
            .placed()
            .into_iter()
            .filter(|place| place.node.attributes.audience == Audience::Everyone && !place.node.attributes.read_only)
            .map(|place| &place.node.id)
            .filter(|node| !kept_to_reviewers.contains(node))
            .collect();
        let reviews: HashSet<Uuid> = ApplicationChangeset::query()
            .filter(ApplicationChangeset::application_id.eq(source.id))
            .filter(ApplicationChangeset::kind.eq(ChangesetKind::Review))
            .pluck(ApplicationChangeset::id)
            .await?
            .into_iter()
            .collect();

        let atoms = answers
            .atoms
            .into_values()
            .filter(|atom| {
                let (node, row) = (&atom.node_id, atom.row_id.as_ref());

                asked.contains(node)
                    && !reviews.contains(&atom.changeset_id)
                    && match &atom.data {
                        AtomData::Row(_) => {
                            row.is_some_and(|row| copied.rows(node).contains(row)) && shown.is_shown(node, None)
                        }
                        AtomData::Value(_) => copied.value(node, row).is_some() && shown.is_shown(node, row),
                    }
            })
            .map(|atom| {
                row!(ApplicationAtom {
                    application_id: self.application_id,
                    changeset_id: self.id,
                    written_by_id: writer.id,
                    node_id: atom.node_id,
                    row_id: atom.row_id,
                    kind: atom.data.kind(),
                    data: atom.data,
                    filled: atom.filled,
                    filled_from: atom.filled_from,
                })
            })
            .collect();

        insert_atoms(atoms).await
    }
}
