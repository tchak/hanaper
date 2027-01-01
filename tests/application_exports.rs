use std::io::Cursor;

use app::models::schema::{Children, NodeAttributes, NodeKind, Unit};
use app::models::{
    Application as Submission, LabelColor, Locale, Repository, RepositoryLabel, RepositoryView, Team, TeamMembership,
    User, ViewColumn, ViewColumns,
};
use calamine::{Data, DataType as _, Reader, Xlsx};
use laravel::db;
use laravel::model::{create, update};
use laravel::testing::prelude::*;
use laravel::time::Timestamp;
use serde_json::json;

use crate::application_table::{add_row, browser, field, inside, publish, reviewed_repository, shown_if, source, text};
use crate::support::{self, labelled, write_answer};

fn paris() -> Application {
    app::testing::configure()
        .with_env("APP_TIMEZONE", "Europe/Paris")
        .create()
}

fn export(view: &RepositoryView, format: &str) -> String {
    format!(
        "/repositories/{}/views/{}/export?format={format}",
        view.repository_id, view.id
    )
}

/// A view of the repository's applications that shows the columns, besides their ids.
async fn showing(repository: &Repository, reviewer: &User, columns: &[String]) -> laravel::Result<RepositoryView> {
    let mut view = RepositoryView::add(repository, reviewer, "Answers").await?;
    let available = ViewColumn::available(&repository.aggregate_schema().await?);
    let columns = ViewColumns::chosen(columns, &available).expect("the table has the columns");

    update!(view { columns }).await?;

    Ok(view)
}

/// The lines of the CSV of the view, as its reviewer downloads it.
async fn exported(app: &Application, view: &RepositoryView, reviewer: &User) -> Vec<Vec<String>> {
    let response = app.get(export(view, "csv")).acting_as(reviewer).await;
    response.assert_ok();

    let file = String::from_utf8(response.bytes().to_vec()).expect("a CSV is a text");

    csv::ReaderBuilder::new()
        .has_headers(false)
        .from_reader(file.trim_start_matches('\u{feff}').as_bytes())
        .records()
        .map(|row| {
            row.expect("every line has as many cells")
                .iter()
                .map(ToOwned::to_owned)
                .collect()
        })
        .collect()
}

/// An application submitted by a new user, under the name.
async fn submitted(repository: &Repository, name: &str) -> laravel::Result<Submission> {
    let applicant = User::factory().create().await?;
    let mut application = Submission::start(repository, &applicant).await?;
    let field = labelled(&application.schema().await?, "Name");

    write_answer(&application, &applicant, &field, json!(name)).await?;
    application.submit(&applicant, &browser()).await?;

    Ok(application)
}

#[laravel::test(app = paris)]
async fn reviewers_export_a_view_as_a_spreadsheet(app: Application) -> laravel::Result<()> {
    // No file tells the time further than the second.
    app.travel_to("2026-12-19T23:30:00.987654Z".parse::<Timestamp>()?);

    let (mut repository, reviewer) = reviewed_repository().await?;
    update!(repository { name: "Grants: 2026" }).await?;
    let name = labelled(&repository.draft_revision().first_or_fail().await?.schema, "Name");

    let (distance, member, number, children, child) = repository
        .edit_schema(|schema| {
            let travel = schema.add_node(
                field("Travel", NodeKind::Section),
                inside(&support::page(), Some(&name)),
            )?;
            let distance = NodeKind::Integer {
                required: false,
                positive: false,
                min: None,
                max: None,
                unit: Some(Unit::Kilometre),
            };
            let distance = schema.add_node(field("Distance", distance), inside(&travel, None))?;
            let member = schema.add_node(
                field("Member", NodeKind::Boolean { required: false }),
                inside(&support::page(), Some(&travel)),
            )?;
            let number = schema.add_node(
                NodeAttributes {
                    condition: shown_if(json!(["=", source(&member), true])),
                    ..field("Member number", text())
                },
                inside(&support::page(), Some(&member)),
            )?;
            let children = schema.add_node(
                field("Children", NodeKind::Repetition),
                inside(&support::page(), Some(&number)),
            )?;
            let child = schema.add_node(field("First name", text()), inside(&children, None))?;

            Ok((distance, member, number, children, child))
        })
        .await?;
    publish(&mut repository).await?;

    let applicant = create!(User::factory() { email: "ada@example.com" }).await?;
    let mut application = Submission::start(&repository, &applicant).await?;
    write_answer(&application, &applicant, &name, json!("=Ada")).await?;
    write_answer(&application, &applicant, &distance, json!(1200)).await?;
    add_row(&application, &applicant, &children, "a1", &[(&child, json!("Bob"))]).await?;
    add_row(&application, &applicant, &children, "a0", &[(&child, json!("Alice"))]).await?;
    application.submit(&applicant, &browser()).await?;
    let id = application.short_id.to_string();

    let columns = [
        "state".to_owned(),
        "submitted_at".to_owned(),
        "submitted_by".to_owned(),
        source(&name),
        source(&distance),
        source(&member),
        source(&number),
        source(&child),
    ];
    let view = showing(&repository, &reviewer, &columns).await?;

    assert_eq!(
        exported(&app, &view, &reviewer).await,
        [
            vec![
                "ID",
                "Repetition",
                "Entry",
                "State",
                "Submitted at (Europe/Paris)",
                "Submitted by",
                "Page › Name",
                "Page › Travel › Distance (km)",
                "Page › Member",
                "Page › Member number",
                "Page › Children › First name",
            ],
            vec![
                &id,
                "",
                "",
                "Submitted",
                "2026-12-20T00:30:00",
                "ada@example.com",
                "'=Ada",
                "1200",
                "false",
                "",
                "",
            ],
            vec![&id, "Children", "1", "", "", "", "", "", "", "", "Alice"],
            vec![&id, "Children", "2", "", "", "", "", "", "", "", "Bob"],
        ]
    );

    for (format, content_type) in [
        ("csv", "text/csv"),
        (
            "xlsx",
            "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
        ),
        ("ods", "application/vnd.oasis.opendocument.spreadsheet"),
    ] {
        let response = app.get(export(&view, format)).acting_as(&reviewer).await;

        response
            .assert_ok()
            .assert_header("content-type", content_type)
            // It is whole before it is sent, and says how long it is.
            .assert_header("content-length", &response.bytes().len().to_string())
            // The day is that of the time zone, and the name one that every system takes.
            .assert_download(&format!("Grants- 2026 Answers 2026-12-20.{format}"));
    }

    let response = app.get(export(&view, "xlsx")).acting_as(&reviewer).await;
    let sheet = Xlsx::new(Cursor::new(response.bytes().to_vec()))
        .expect("the file is one of Excel")
        .worksheet_range("Applications")
        .expect("the sheet is named");
    assert_eq!(sheet.get_value((1, 6)), Some(&Data::String("=Ada".to_owned())));
    assert_eq!(sheet.get_value((1, 7)), Some(&Data::Float(1200.0)));
    assert_eq!(sheet.get_value((1, 8)), Some(&Data::Bool(false)));
    assert!(sheet.get_value((1, 4)).is_some_and(|cell| cell.is_datetime()));

    Ok(())
}

#[laravel::test]
async fn an_export_has_what_the_view_shows_of_the_reviewers_teams(app: Application) -> laravel::Result<()> {
    let (mut repository, reviewer) = reviewed_repository().await?;
    let name = labelled(&repository.draft_revision().first_or_fail().await?.schema, "Name");
    let nickname = repository
        .edit_schema(|schema| schema.add_node(field("Nickname", text()), inside(&support::page(), Some(&name))))
        .await?;
    publish(&mut repository).await?;

    let ours = submitted(&repository, "Ada").await?;
    let marks = [("Urgent", LabelColor::Red), ("To call", LabelColor::Blue)];
    for (name, color) in marks {
        let label = create!(RepositoryLabel {
            repository: &repository,
            name,
            color
        })
        .await?;
        ours.labels().attach(&label).await?;
    }

    // Submitted to a team the reviewer isn't in.
    let elsewhere = create!(Team::factory().with_member(&User::factory().create().await?) {
        organization_id: repository.organization_id
    })
    .await?;
    repository.assign(&elsewhere).await?;
    repository.make_default(&elsewhere).await?;
    submitted(&repository, "Grace").await?;

    // Neither is a draft submitted yet.
    Submission::start(&repository, &User::factory().create().await?).await?;

    repository
        .edit_schema_against_published(|schema, _| schema.remove_node(&nickname, Children::Restrict))
        .await?;
    publish(&mut repository).await?;

    let columns = ["team".to_owned(), "labels".to_owned(), source(&nickname)];
    let view = showing(&repository, &reviewer, &columns).await?;
    let team = ours
        .team()
        .first()
        .await?
        .expect("the application was submitted to a team");

    assert_eq!(
        exported(&app, &view, &reviewer).await,
        [
            // Without a column in a repetition, none tells the rows apart.
            vec!["ID", "Team", "Labels", "Page › Nickname (removed)"],
            vec![ours.short_id.as_str(), &team.name, "Urgent, To call", ""],
        ]
    );

    Ok(())
}

#[laravel::test]
async fn an_export_has_every_application_once(app: Application) -> laravel::Result<()> {
    let (mut repository, reviewer) = reviewed_repository().await?;
    publish(&mut repository).await?;
    submitted(&repository, "Ada").await?;

    // On several of the pages they are read in, of which the first ends among those submitted at the
    // same time, and the second between two times.
    db::query!(
        "INSERT INTO applications
         SELECT (jsonb_populate_record(application, jsonb_build_object(
             'id', gen_random_uuid(),
             'short_id', 'copy-' || n,
             'submitted_at', submitted_at - CASE WHEN n < 100 THEN 0 WHEN n < 400 THEN 1 ELSE 2 END * interval '1 hour'
         ))).*
         FROM applications AS application, generate_series(1, 449) AS n"
    )
    .statement()
    .await?;

    let view = showing(&repository, &reviewer, &[]).await?;
    let ids: Vec<String> = exported(&app, &view, &reviewer)
        .await
        .into_iter()
        .skip(1)
        .map(|line| line[0].clone())
        .collect();

    let in_order = repository
        .applications()
        .order_by(Submission::submitted_at.desc())
        .order_by(Submission::id.desc())
        .pluck(Submission::short_id)
        .await?;
    assert_eq!(in_order.len(), 450);
    assert_eq!(ids, in_order.iter().map(ToString::to_string).collect::<Vec<_>>());

    Ok(())
}

#[laravel::test]
async fn an_export_is_in_the_language_of_its_reviewer(app: Application) -> laravel::Result<()> {
    let (mut repository, mut reviewer) = reviewed_repository().await?;
    publish(&mut repository).await?;
    submitted(&repository, "Ada").await?;
    update!(reviewer { locale: Locale::Fr }).await?;

    let columns = ["state".to_owned(), "submitted_at".to_owned()];
    let view = showing(&repository, &reviewer, &columns).await?;

    let lines = exported(&app, &view, &reviewer).await;
    assert_eq!(lines[0], ["ID", "État", "Déposé le (UTC)"]);
    assert_eq!(lines[1][1], "Déposé");

    Ok(())
}

#[laravel::test]
async fn reviewers_export_their_own_views_only(app: Application) -> laravel::Result<()> {
    let (repository, reviewer) = reviewed_repository().await?;
    let view = showing(&repository, &reviewer, &[]).await?;

    let colleague = User::factory().create().await?;
    let team = create!(Team::factory().with_member(&colleague) { organization_id: repository.organization_id }).await?;
    repository.assign(&team).await?;
    let stranger = User::factory().create().await?;

    for user in [&colleague, &stranger] {
        app.get(export(&view, "csv")).acting_as(user).await.assert_not_found();
    }

    // Through the repository it is of.
    let (elsewhere, _) = reviewed_repository().await?;
    app.get(format!(
        "/repositories/{}/views/{}/export?format=csv",
        elsewhere.id, view.id
    ))
    .acting_as(&reviewer)
    .await
    .assert_not_found();

    // A reviewer who no longer is one keeps nothing.
    app.get(export(&view, "csv")).acting_as(&reviewer).await.assert_ok();
    TeamMembership::query()
        .filter(TeamMembership::user_id.eq(reviewer.id))
        .delete()
        .await?;
    app.get(export(&view, "csv"))
        .acting_as(&reviewer)
        .await
        .assert_not_found();

    Ok(())
}

#[laravel::test]
async fn exports_are_throttled(app: Application) -> laravel::Result<()> {
    let (repository, reviewer) = reviewed_repository().await?;
    let view = showing(&repository, &reviewer, &[]).await?;

    for _ in 0..10 {
        app.get(export(&view, "csv")).acting_as(&reviewer).await.assert_ok();
    }

    app.get(export(&view, "csv"))
        .acting_as(&reviewer)
        .await
        .assert_too_many_requests();

    Ok(())
}
