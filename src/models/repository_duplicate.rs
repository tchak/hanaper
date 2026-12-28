use std::collections::HashMap;

use laravel::db;
use laravel::model::{create, joined, update};

use crate::models::{OnSubmission, OptionSet, Repository, RepositoryLabel, TeamAssignment};

/// The repository another is duplicated into: how it is named, and what it has of the other.
#[derive(Clone, Debug)]
pub struct Duplicate {
    pub name: String,
    pub description: Option<String>,
    pub path: String,
    pub copied: Copied,
}

/// What a duplicate has of its repository. It starts without the rest, as any new repository does.
#[derive(Clone, Copy, Debug)]
pub struct Copied {
    /// The form applications are answering: see `Repository::active_schema`.
    pub form: bool,
    /// The teams, which of them is the default one and, along with the form they look at, the
    /// rules that send applications to them.
    pub teams: bool,
    pub submission: bool,
    /// When it closes, unless that has passed, and what becomes of its drafts then.
    pub closing: bool,
    pub labels: bool,
}

impl Repository {
    /// Adds a draft to the organization that starts with what is copied of the repository, whatever
    /// the state of that one. Its applications, its history, its alternative paths and the views of
    /// its reviewers stay its own.
    pub async fn duplicate(&self, duplicate: Duplicate) -> laravel::Result<Repository> {
        let Duplicate {
            name,
            description,
            path,
            copied,
        } = duplicate;

        db::transaction(async |_| {
            // Its form, and the rules that look at it, are read as one: nothing is published meanwhile.
            let source = self.locked().await?;
            let on_submission = match copied.submission {
                true => source.on_submission,
                false => OnSubmission::Wait,
            };
            // A draft whose closing time has passed can't be published.
            let closes_at = source
                .closes_at
                .filter(|_| copied.closing && !source.closing_time_has_passed());

            let mut repository = create!(Repository {
                organization_id: source.organization_id,
                original_id: source.id,
                name,
                description,
                on_submission,
                closes_at,
                accepts_drafts_once_closed: copied.closing && source.accepts_drafts_once_closed,
            })
            .await?;

            repository.change_draft_path(&path).await?;

            if copied.form {
                repository.copy_form(&source).await?;
            }

            if copied.teams {
                repository.copy_teams(&source, copied.form).await?;
            }

            if copied.labels {
                repository.copy_labels(&source).await?;
            }

            Ok(repository)
        })
        .await
    }

    /// The nodes and the options keep their ids, which the conditions name them by.
    async fn copy_form(&self, source: &Repository) -> laravel::Result<()> {
        let mut schema = source.active_schema().await?;
        let mut sets = HashMap::new();

        for set in schema.option_sets() {
            sets.insert(set, OptionSet::copy(set, self).await?);
        }

        schema.become_duplicate(&sets);

        self.edit_schema(|draft| {
            *draft = schema;

            Ok(())
        })
        .await
    }

    async fn copy_teams(&mut self, source: &Repository, with_rules: bool) -> laravel::Result<()> {
        let assignments: Vec<_> = source
            .teams()
            .joined()
            .get()
            .await?
            .into_iter()
            .map(|team| {
                let assignment = joined!(TeamAssignment {
                    organization_id: source.organization_id,
                    routing_position: team.join.routing_position.filter(|_| with_rules),
                    routing_condition: team.join.routing_condition.clone().filter(|_| with_rules),
                });

                (team.model.id, assignment)
            })
            .collect();

        self.teams().attach(assignments).await?;

        update!(self {
            default_team_id: source.default_team_id
        })
        .await
    }

    async fn copy_labels(&self, source: &Repository) -> laravel::Result<()> {
        for label in RepositoryLabel::in_order(source.labels()).get().await? {
            create!(RepositoryLabel {
                repository: self,
                name: label.name,
                color: label.color,
            })
            .await?;
        }

        Ok(())
    }
}
