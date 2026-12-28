use app::http::Notice;
use app::models::schema::{Audience, Cells, ChoiceOption, NodeAttributes, NodeId, NodeKind, Unit};
use app::models::{
    Copied, Duplicate, FormOptions, Import, ImportMode, ImportedOption, LabelColor, OnSubmission, OptionSet,
    Organization, Repository, RepositoryLabel, RepositoryPath, RepositoryState, Schema, SetEdits, Team, User,
};
use laravel::model::{create, update};
use laravel::testing::prelude::*;
use serde_json::{Value, json};

use crate::repository_routing::{Fixture, browser, published, team_of};
use crate::support::{after, first, labelled, on_page, write_answer};

const EVERYTHING: Copied = Copied {
    form: true,
    teams: true,
    submission: true,
    closing: true,
    labels: true,
};

const NOTHING: Copied = Copied {
    form: false,
    teams: false,
    submission: false,
    closing: false,
    labels: false,
};

fn named(path: &str, copied: Copied) -> Duplicate {
    Duplicate {
        name: "Copy".to_owned(),
        description: None,
        path: path.to_owned(),
        copied,
    }
}

/// What the form that duplicates a repository sends, with the same said of everything it copies.
fn sent(path: &str, copies: bool) -> Value {
    json!({
        "name": "Copy of Grants",
        "description": "For next year.",
        "path": path,
        "copies_form": copies,
        "copies_teams": copies,
        "copies_submission": copies,
        "copies_closing": copies,
        "copies_labels": copies,
    })
}

fn store(repository: &Repository) -> String {
    format!("/repositories/{}/duplicate", repository.id)
}

async fn organization_and_manager() -> laravel::Result<(Organization, User)> {
    let manager = User::factory().create().await?;
    let organization = Organization::factory().with_member(&manager).create().await?;

    Ok((organization, manager))
}

async fn draft_schema(repository: &Repository) -> laravel::Result<Schema> {
    Ok(repository.draft_revision().first_or_fail().await?.schema)
}

fn field(label: &str, kind: NodeKind) -> NodeAttributes {
    NodeAttributes {
        label: label.to_owned(),
        description: None,
        audience: Audience::Everyone,
        read_only: false,
        condition: None,
        kind,
    }
}

fn number(unit: Unit) -> NodeKind {
    NodeKind::Integer {
        required: false,
        positive: false,
        min: None,
        max: None,
        unit: Some(unit),
    }
}

#[laravel::test]
async fn a_repository_in_any_state_is_duplicated_into_a_draft(app: Application) -> laravel::Result<()> {
    let (organization, manager) = organization_and_manager().await?;
    let organization_id = organization.id;
    let draft = create!(Repository::factory().with_form() { organization_id, name: "Grants" }).await?;
    let published = create!(Repository::factory().with_form().published() { organization_id, name: "Grants" }).await?;
    let closed = create!(Repository::factory().with_form().closed() { organization_id, name: "Grants" }).await?;

    for (path, repository) in [("of-draft", draft), ("of-published", published), ("of-closed", closed)] {
        app.get(format!("{}/create", store(&repository)))
            .acting_as(&manager)
            .await
            .assert_ok()
            .assert_inertia()
            .component("Repositories/Duplicate")
            .equals("name", laravel::config().app.name.clone())
            .equals("suggested_name", "Copy of Grants")
            .equals("has_unpublished_changes", false);

        app.post(store(&repository))
            .acting_as(&manager)
            .json(sent(path, true))
            .follow_redirects()
            .await
            .assert_ok()
            .assert_inertia()
            .component("Repositories/Show")
            .equals("repository.name", "Copy of Grants")
            .flash("notice", Notice::RepositoryDuplicated);

        let copy = RepositoryPath::find_held(path).await?.holder()?.clone();

        assert_ne!(copy.id, repository.id);
        assert_eq!(copy.organization_id, organization.id);
        assert_eq!(copy.original_id, Some(repository.id));
        assert_eq!(copy.name, "Copy of Grants");
        assert_eq!(copy.description.as_deref(), Some("For next year."));
        assert_eq!(copy.state, RepositoryState::Draft);
        assert_eq!(copy.published_at, None);
        assert_eq!(copy.closed_at, None);
        assert_eq!(draft_schema(&copy).await?, repository.active_schema().await?);
        assert!(copy.published_revision().first().await?.is_none());
        assert!(!copy.transitions().exists().await?);
    }

    Ok(())
}

#[laravel::test]
async fn a_duplicate_has_the_settings_that_are_copied_or_else_those_of_a_new_repository(
    _app: Application,
) -> laravel::Result<()> {
    let closes_at = laravel::now().plus(7.days()).timestamp();
    let repository = create!(Repository::factory().with_form().published() {
        closes_at,
        accepts_drafts_once_closed: true,
        on_submission: OnSubmission::StartReview,
    })
    .await?;

    for (name, color) in [
        ("Urgent", LabelColor::Red),
        ("Complete", LabelColor::Green),
        ("Late", LabelColor::Gray),
        ("Again", LabelColor::Blue),
    ] {
        create!(RepositoryLabel {
            repository: &repository,
            name,
            color
        })
        .await?;
    }

    let alike = repository.duplicate(named("alike", EVERYTHING)).await?.locked().await?;
    let labels = RepositoryLabel::in_order(alike.labels()).get().await?;

    // The database keeps less of a moment than the source was created with.
    assert_eq!(alike.closes_at, repository.locked().await?.closes_at);
    assert!(alike.closes_at.is_some());
    assert!(alike.accepts_drafts_once_closed);
    assert_eq!(alike.on_submission, OnSubmission::StartReview);
    assert_eq!(alike.default_team_id, repository.locked().await?.default_team_id);
    assert_eq!(
        labels
            .iter()
            .map(|label| (label.name.as_str(), label.color))
            .collect::<Vec<_>>(),
        [
            ("Urgent", LabelColor::Red),
            ("Complete", LabelColor::Green),
            ("Late", LabelColor::Gray),
            ("Again", LabelColor::Blue),
        ]
    );

    let blank = repository.duplicate(named("blank", NOTHING)).await?.locked().await?;

    assert_eq!(blank.closes_at, None);
    assert!(!blank.accepts_drafts_once_closed);
    assert_eq!(blank.on_submission, OnSubmission::Wait);
    assert_eq!(blank.default_team_id, None);
    assert_eq!(blank.teams().count().await?, 0);
    assert_eq!(blank.labels().count().await?, 0);
    assert_eq!(draft_schema(&blank).await?, Schema::default());

    Ok(())
}

#[laravel::test]
async fn a_closing_time_that_has_passed_is_not_copied(app: Application) -> laravel::Result<()> {
    let (organization, manager) = organization_and_manager().await?;
    let repository = create!(Repository::factory().with_form().published() {
        organization: &organization,
        closes_at: laravel::now().minus(1.hour()).timestamp(),
        accepts_drafts_once_closed: true,
    })
    .await?;

    app.get(format!("{}/create", store(&repository)))
        .acting_as(&manager)
        .await
        .assert_inertia()
        .equals("closing_time_has_passed", true);

    let mut copy = repository.duplicate(named("copy", EVERYTHING)).await?;

    assert_eq!(copy.closes_at, None);
    assert!(copy.accepts_drafts_once_closed);

    copy.publish(&manager, &browser()).await
}

#[laravel::test]
async fn the_changes_that_are_not_published_are_not_copied(app: Application) -> laravel::Result<()> {
    let (organization, manager) = organization_and_manager().await?;
    let repository = create!(Repository::factory().with_form().published() { organization: &organization }).await?;

    repository
        .edit_schema(|schema| schema.add_node(field("Draft only", NodeKind::Section), first()))
        .await?;

    app.get(format!("{}/create", store(&repository)))
        .acting_as(&manager)
        .await
        .assert_inertia()
        .equals("has_unpublished_changes", true);

    let copy = repository.duplicate(named("copy", EVERYTHING)).await?;
    let schema = draft_schema(&copy).await?;

    assert_eq!(schema, repository.active_schema().await?);
    assert_ne!(schema, draft_schema(&repository).await?);

    Ok(())
}

#[laravel::test]
async fn the_numbers_of_a_duplicate_were_published_in_no_unit(_app: Application) -> laravel::Result<()> {
    let manager = User::factory().create().await?;
    let mut repository = Repository::factory().with_form().with_reviewers().create().await?;
    let height = repository
        .edit_schema(|schema| schema.add_node(field("Height", number(Unit::Centimetre)), first()))
        .await?;
    repository.publish(&manager, &browser()).await?;

    let schema = draft_schema(&repository.duplicate(named("copy", EVERYTHING)).await?).await?;
    let copied = schema.node(&height).expect("the node keeps its id");

    assert_eq!(copied.attributes.kind.unit(), Some(Unit::Centimetre));
    assert_eq!(copied.first_unit, None);

    Ok(())
}

#[laravel::test]
async fn the_conditions_of_the_teams_are_copied_along_with_the_form(_app: Application) -> laravel::Result<()> {
    let fixture = published().await?;
    fixture.send(&fixture.seniors, fixture.on_age(">=", 60)).await?;
    fixture.send(&fixture.juniors, fixture.on_age("<", 18)).await?;
    let Fixture {
        repository, manager, ..
    } = &fixture;
    let teams = |repository: &Repository| repository.teams().query().order_by(Team::name).pluck(Team::name);
    let rules = |rules: Vec<app::models::RoutingRule>| -> Vec<_> {
        rules.into_iter().map(|rule| (rule.team.id, rule.condition)).collect()
    };

    let mut copy = repository.duplicate(named("copy", EVERYTHING)).await?;

    assert_eq!(teams(&copy).await?, ["Generalists", "Juniors", "Seniors"]);
    assert_eq!(
        rules(copy.rules_in_order().await?),
        rules(repository.rules_in_order().await?)
    );

    // The copy takes applications of its own, which go where its conditions say.
    copy.publish(manager, &browser()).await?;
    let applicant = User::factory().create().await?;
    let mut application = app::models::Application::start(&copy, &applicant).await?;
    write_answer(&application, &applicant, &fixture.name, json!("Ada")).await?;
    write_answer(&application, &applicant, &fixture.age, json!(70)).await?;
    application.submit(&applicant, &browser()).await?;

    assert_eq!(team_of(&application).await?, "Seniors");
    assert!(!repository.applications().exists().await?);

    let without_form = Copied {
        form: false,
        ..EVERYTHING
    };
    let blank = repository.duplicate(named("blank", without_form)).await?;

    assert_eq!(teams(&blank).await?, ["Generalists", "Juniors", "Seniors"]);
    assert_eq!(blank.default_team_id, repository.locked().await?.default_team_id);
    assert!(blank.rules_in_order().await?.is_empty());

    Ok(())
}

/// Gives the form a choice whose options are too many for the form to list itself.
async fn add_towns(repository: &Repository) -> laravel::Result<NodeId> {
    let options: Vec<_> = (1..=101)
        .map(|number| ImportedOption {
            label: format!("Town {number}"),
            value: None,
            cells: Cells::default(),
        })
        .collect();
    let import = Import {
        set: OptionSet::import(repository, &options, Vec::new()).await?.id,
        mode: ImportMode::Replace,
    };
    let options = FormOptions {
        import: Some(import),
        ..FormOptions::default()
    };

    repository
        .edit_node(None, Some(options), |schema, _, options| {
            let options = options.expect("the options of the import");
            let choice = NodeKind::Choice {
                required: false,
                options,
            };
            let name = labelled(schema, "Name");
            schema.add_node(field("Town", choice), after(&name))?;

            Ok(Vec::new())
        })
        .await?;

    Ok(labelled(&draft_schema(repository).await?, "Town"))
}

async fn rename(repository: &Repository, choice: &NodeId, option: &ChoiceOption, label: &str) -> laravel::Result<()> {
    let options = FormOptions {
        edits: SetEdits {
            changed: vec![ChoiceOption {
                label: label.to_owned(),
                ..option.clone()
            }],
            removed: Vec::new(),
        },
        ..FormOptions::default()
    };
    let edits = draft_schema(repository).await?.node(choice).expect("the choice").edits;

    repository
        .edit_node(Some((choice, edits)), Some(options), |schema, _, options| {
            let mut town = schema.node(choice).expect("the choice").attributes.clone();
            town.kind.set_options(options.expect("the options of the set"));
            schema.update_node(choice, town, None)?;

            Ok(Vec::new())
        })
        .await?;

    Ok(())
}

#[laravel::test]
async fn a_duplicate_has_option_sets_of_its_own(_app: Application) -> laravel::Result<()> {
    let manager = User::factory().create().await?;
    let mut repository = Repository::factory().with_form().with_reviewers().create().await?;
    let town = add_towns(&repository).await?;
    let options = repository.options_of(&town).await?;
    repository.publish(&manager, &browser()).await?;

    // What isn't published is no part of the copy, though the same set keeps it.
    rename(&repository, &town, &options[0], "Renamed since").await?;

    let mut copy = repository.duplicate(named("copy", EVERYTHING)).await?;

    assert_eq!(copy.options_of(&town).await?, options);
    assert_eq!(copy.option_sets().count().await?, 1);
    assert_eq!(repository.option_sets().count().await?, 1);

    // Each changes its options without the other.
    rename(&copy, &town, &options[1], "Renamed in the copy").await?;

    assert_eq!(copy.options_of(&town).await?[0].label, "Town 1");
    assert_eq!(copy.options_of(&town).await?[1].label, "Renamed in the copy");
    assert_eq!(repository.options_of(&town).await?[0].label, "Renamed since");
    assert_eq!(repository.options_of(&town).await?[1].label, "Town 2");

    copy.publish(&manager, &browser()).await?;
    update!(repository {
        state: RepositoryState::Closed
    })
    .await?;
    repository.delete_and_release_paths().await?;

    assert_eq!(copy.options_of(&town).await?.len(), 101);
    assert_eq!(on_page(&copy.active_schema().await?).len(), 2);

    Ok(())
}

#[laravel::test]
async fn a_duplicate_needs_a_name_and_a_path_that_is_free(app: Application) -> laravel::Result<()> {
    let (organization, manager) = organization_and_manager().await?;
    let repository = create!(Repository::factory() { organization: &organization }).await?;
    repository.change_draft_path("grants").await?;

    let mut unnamed = sent("next-grants", true);
    unnamed["name"] = json!("");

    for (refused, field) in [(unnamed, "name"), (sent("grants", true), "path")] {
        app.post(store(&repository))
            .acting_as(&manager)
            .json(refused)
            .await
            .assert_invalid(&[field]);
    }

    app.assert_database_count("repositories", 1).await;

    Ok(())
}

#[laravel::test]
async fn a_duplicate_outlives_its_original(app: Application) -> laravel::Result<()> {
    let (organization, manager) = organization_and_manager().await?;
    let original = create!(Repository::factory().with_form() { organization: &organization }).await?;
    let copy = original.duplicate(named("copy", EVERYTHING)).await?;

    assert_eq!(copy.original().first().await?.map(|found| found.id), Some(original.id));

    app.delete(format!("/repositories/{}", original.id))
        .acting_as(&manager)
        .await
        .assert_redirect();

    app.assert_model_missing(&original).await;
    assert_eq!(copy.locked().await?.original_id, None);

    Ok(())
}

#[laravel::test]
async fn an_organization_has_only_so_many_repositories_duplicates_included(app: Application) -> laravel::Result<()> {
    let (organization, manager) = organization_and_manager().await?;
    let repository = create!(Repository::factory() { organization: &organization }).await?;

    Repository::factory()
        .for_(Repository::organization, &organization)
        .count(Repository::MAX_PER_ORGANIZATION as usize - 2)
        .create()
        .await?;

    let duplicate = |path: &str| app.post(store(&repository)).acting_as(&manager).json(sent(path, true));

    duplicate("last").await.assert_valid(&["name"]);
    duplicate("one-too-many").await.assert_invalid(&["name"]);

    Ok(())
}

#[laravel::test]
async fn only_managers_duplicate_a_repository(app: Application) -> laravel::Result<()> {
    let reviewer = User::factory().create().await?;
    let stranger = User::factory().create().await?;
    let repository = Repository::factory().with_form().published().create().await?;
    let team = create!(Team::factory().with_member(&reviewer) { organization_id: repository.organization_id }).await?;
    repository.assign(&team).await?;

    for user in [&reviewer, &stranger] {
        app.get(format!("{}/create", store(&repository)))
            .acting_as(user)
            .await
            .assert_not_found();
        app.post(store(&repository))
            .acting_as(user)
            .json(sent("copy", true))
            .await
            .assert_not_found();
    }

    app.assert_database_count("repositories", 1).await;

    Ok(())
}
