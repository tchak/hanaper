use app::models::schema::{Audience, Condition, NodeAttributes, NodeId, NodeKind, NoticeLevel, Position};
use app::models::{
    Application as Submission, ApplicationChangeset, ApplicationDocument, Decision, FieldKey, LabelColor, Reader,
    Repository, RepositoryLabel, RowRef, Team, User, UserAgent,
};
use laravel::model::create;
use laravel::process;
use laravel::str;
use laravel::testing::prelude::*;
use serde_json::{Value, json};

use crate::support;

/// A repository with an application submitted to the team the reviewer is a member of.
async fn submitted_application() -> laravel::Result<(Repository, Submission, User, User)> {
    submitted_with("Ada").await
}

/// The same, with the `Name` it was submitted with.
async fn submitted_with(name: &str) -> laravel::Result<(Repository, Submission, User, User)> {
    let reviewer = User::factory().create().await?;
    let team = Team::factory().with_member(&reviewer).create().await?;
    let repository = create!(Repository::factory().with_form() { organization_id: team.organization_id }).await?;
    repository.assign(&team).await?;

    let applicant = User::factory().create().await?;
    let mut application = Submission::start(&repository, &applicant).await?;
    let field = support::labelled(&application.schema().await?, "Name");
    support::write_answer(&application, &applicant, &field, json!(name)).await?;
    application.submit(&applicant, &UserAgent::new("Firefox")).await?;

    Ok((repository, application, applicant, reviewer))
}

fn applicants_pdf(application: &Submission) -> String {
    format!("/applications/{}/pdf", application.id)
}

fn reviewers_pdf(repository: &Repository, application: &Submission) -> String {
    format!("/repositories/{}/applications/{}/pdf", repository.id, application.id)
}

fn file_name(repository: &Repository, application: &Submission) -> String {
    format!("{} {}.pdf", repository.name, &application.id.to_string()[..8])
}

#[laravel::test]
async fn owners_download_their_submitted_application(app: Application) -> laravel::Result<()> {
    let (repository, application, applicant, _) = submitted_application().await?;

    let response = app.get(applicants_pdf(&application)).acting_as(&applicant).await;

    response
        .assert_ok()
        .assert_header("content-type", "application/pdf")
        .assert_download(&file_name(&repository, &application));
    assert!(response.bytes().starts_with(b"%PDF-"));

    Ok(())
}

#[laravel::test]
async fn reviewers_download_the_applications_submitted_to_their_team(app: Application) -> laravel::Result<()> {
    let (repository, application, _, reviewer) = submitted_application().await?;

    let response = app
        .get(reviewers_pdf(&repository, &application))
        .acting_as(&reviewer)
        .await;

    response
        .assert_ok()
        .assert_header("content-type", "application/pdf")
        .assert_download(&file_name(&repository, &application));
    assert!(response.bytes().starts_with(b"%PDF-"));

    Ok(())
}

#[laravel::test]
async fn a_draft_has_no_pdf(app: Application) -> laravel::Result<()> {
    let applicant = User::factory().create().await?;
    let repository = Repository::factory().with_reviewers().with_form().create().await?;
    let draft = Submission::start(&repository, &applicant).await?;

    app.get(applicants_pdf(&draft))
        .acting_as(&applicant)
        .await
        .assert_not_found();

    Ok(())
}

#[laravel::test]
async fn each_pdf_is_for_its_readers_only(app: Application) -> laravel::Result<()> {
    let (repository, application, applicant, reviewer) = submitted_application().await?;
    let stranger = User::factory().create().await?;
    let elsewhere = Repository::factory().create().await?;

    for user in [&stranger, &reviewer] {
        app.get(applicants_pdf(&application))
            .acting_as(user)
            .await
            .assert_not_found();
    }
    for user in [&stranger, &applicant] {
        app.get(reviewers_pdf(&repository, &application))
            .acting_as(user)
            .await
            .assert_not_found();
    }
    app.get(reviewers_pdf(&elsewhere, &application))
        .acting_as(&reviewer)
        .await
        .assert_not_found();

    Ok(())
}

/// The fields of the form the document is made of.
struct Fields {
    name: NodeId,
    inside: NodeId,
    children: NodeId,
    child: NodeId,
}

/// A form with a section, a notice, a repetition, then a field and a section for the reviewers
/// only, besides the `Name` of `with_form()`, published.
async fn repository_with_a_whole_form(team: &Team) -> laravel::Result<(Repository, Fields)> {
    let mut repository = create!(Repository::factory().with_form() { organization_id: team.organization_id }).await?;
    repository.assign(team).await?;

    let fields = repository
        .edit_schema(|schema| {
            let page = schema.nodes()[0].id.clone();
            let name = support::labelled(schema, "Name");
            let after = |sibling: &NodeId| Position {
                parent: Some(page.clone()),
                after: Some(sibling.clone()),
            };
            let within = |parent: &NodeId| Position {
                parent: Some(parent.clone()),
                after: None,
            };

            let notice = schema.add_node(
                NodeAttributes {
                    description: Some("Answer truthfully.".to_owned()),
                    ..attributes(
                        "Read this",
                        NodeKind::Notice {
                            level: NoticeLevel::Info,
                        },
                    )
                },
                after(&name),
            )?;
            let section = schema.add_node(attributes("Address", NodeKind::Section), after(&notice))?;
            let street = NodeKind::TextLong {
                required: false,
                max_length: None,
            };
            let inside = schema.add_node(attributes("Street", street), within(&section))?;
            let town = attributes("Town", NodeKind::FieldSet);
            let town = schema.add_node(town, after_in(&section, &inside))?;
            schema.add_node(text("City"), within(&town))?;
            let children = schema.add_node(attributes("Children", NodeKind::Repetition), after(&section))?;
            let child = schema.add_node(text("Child"), within(&children))?;
            let note = schema.add_node(for_reviewers(text("Note")), after(&children))?;
            let assessment = for_reviewers(attributes("Assessment", NodeKind::Section));
            let assessment = schema.add_node(assessment, after(&note))?;
            schema.add_node(text("Verdict"), within(&assessment))?;

            Ok::<_, app::models::schema::SchemaError>(Fields {
                name,
                inside,
                children,
                child,
            })
        })
        .await?;

    repository
        .publish(&User::factory().create().await?, &UserAgent::new("Firefox"))
        .await?;

    Ok((repository, fields))
}

fn after_in(parent: &NodeId, sibling: &NodeId) -> Position {
    Position {
        parent: Some(parent.clone()),
        after: Some(sibling.clone()),
    }
}

fn attributes(label: &str, kind: NodeKind) -> NodeAttributes {
    NodeAttributes {
        label: label.to_owned(),
        description: None,
        audience: Audience::Everyone,
        read_only: false,
        condition: None,
        kind,
    }
}

fn for_reviewers(attributes: NodeAttributes) -> NodeAttributes {
    NodeAttributes {
        audience: Audience::Reviewers,
        ..attributes
    }
}

fn text(label: &str) -> NodeAttributes {
    attributes(
        label,
        NodeKind::Text {
            required: false,
            max_length: None,
        },
    )
}

/// An application to the whole form, with two children, submitted and rejected for a reason.
async fn decided_application() -> laravel::Result<(Submission, User)> {
    let reviewer = User::factory().create().await?;
    let team = Team::factory().with_member(&reviewer).create().await?;
    let (repository, fields) = repository_with_a_whole_form(&team).await?;

    let applicant = User::factory().create().await?;
    let mut application = Submission::start(&repository, &applicant).await?;
    let draft = ApplicationChangeset::draft_of(&application).await?;
    for (field, value) in [(&fields.name, "Ada"), (&fields.inside, "1 Analytical Row\nLondon")] {
        draft
            .write_answer(&applicant, &key(field, None), Some(json!(value)), 0)
            .await?;
    }
    for (position, child) in [("a0", "Byron"), ("a1", "Anne")] {
        let row = draft
            .add_row(&applicant, &fields.children, str::uuid(), position.to_owned(), 0)
            .await?;
        let key = key(&fields.child, Some(RowRef::Id(row)));

        draft.write_answer(&applicant, &key, Some(json!(child)), 0).await?;
    }

    application.submit(&applicant, &UserAgent::new("Firefox")).await?;

    let label =
        create!(RepositoryLabel::factory() { repository: &repository, name: "Shortlisted", color: LabelColor::Teal })
            .await?;
    application.labels().attach(&label).await?;

    application.start_review(&reviewer, &UserAgent::new("Safari")).await?;
    application
        .decide(
            Decision::Rejected,
            Some("The budget is spent."),
            &reviewer,
            &UserAgent::new("Safari"),
        )
        .await?;

    Ok((application, reviewer))
}

fn key(field: &NodeId, row: Option<RowRef>) -> FieldKey {
    FieldKey {
        node: field.clone(),
        row,
    }
}

#[laravel::test]
async fn the_document_writes_the_answers_out_under_their_questions(_app: Application) -> laravel::Result<()> {
    let (application, _) = decided_application().await?;

    let document = ApplicationDocument::of(&application, Reader::Applicant).await?;
    let data = serde_json::to_value(&document)?;

    // The notice was said to whoever filled the form in, and the note is for the reviewers.
    assert_eq!(
        data["pages"][0]["blocks"],
        json!([
            { "type": "field", "label": "Name", "answer": "Ada" },
            { "type": "section", "number": "1.", "label": "Address", "blocks": [
                { "type": "field", "label": "Street", "answer": "1 Analytical Row\nLondon" },
                { "type": "field_set", "label": "Town", "blocks": [
                    { "type": "field", "label": "City", "answer": null },
                ] },
            ] },
            { "type": "repetition", "label": "Children", "entries": [
                [{ "type": "field", "label": "Child", "answer": "Byron" }],
                [{ "type": "field", "label": "Child", "answer": "Anne" }],
            ] },
        ])
    );
    assert_eq!(data["state"], "rejected");
    assert_eq!(data["decision"]["reason"], "The budget is spent.");
    assert!(document.render().await?.starts_with(b"%PDF-"));

    Ok(())
}

/// The number and the label of each section, in their order, with those they hold.
fn numbered(blocks: &Value) -> Vec<String> {
    let blocks = blocks.as_array().expect("a list of blocks");

    blocks
        .iter()
        .flat_map(|block| match block["type"].as_str() {
            Some("section") => {
                let number = block["number"].as_str().unwrap_or("-");
                let own = format!("{number} {}", block["label"].as_str().expect("a label"));

                std::iter::once(own).chain(numbered(&block["blocks"])).collect()
            }
            Some("repetition") => block["entries"]
                .as_array()
                .expect("the entries")
                .iter()
                .flat_map(numbered)
                .collect(),
            _ => Vec::new(),
        })
        .collect()
}

#[laravel::test]
async fn the_document_numbers_the_sections_it_shows(_app: Application) -> laravel::Result<()> {
    let mut repository = Repository::factory().with_reviewers().with_form().create().await?;
    let children = repository
        .edit_schema(|schema| {
            let page = schema.nodes()[0].id.clone();
            let name = support::labelled(schema, "Name");
            let section = |label: &str| attributes(label, NodeKind::Section);
            let within = |parent: &NodeId| Position {
                parent: Some(parent.clone()),
                after: None,
            };

            let hidden = NodeAttributes {
                condition: Condition::parse(&json!(["blank?", format!("node:{name}")])).ok(),
                ..section("Anonymous")
            };
            let hidden = schema.add_node(hidden, after_in(&page, &name))?;
            schema.add_node(text("Why"), within(&hidden))?;
            let contact = schema.add_node(section("Contact"), after_in(&page, &hidden))?;
            let address = schema.add_node(section("Address"), within(&contact))?;
            schema.add_node(text("Street"), within(&address))?;
            let children = schema.add_node(
                attributes("Children", NodeKind::Repetition),
                after_in(&contact, &address),
            )?;
            let school = schema.add_node(section("School"), within(&children))?;
            schema.add_node(text("Class"), within(&school))?;

            let next = Position {
                parent: None,
                after: Some(page.clone()),
            };
            let next = schema.add_node(attributes("Next", NodeKind::Page), next)?;
            let project = schema.add_node(section("Project"), within(&next))?;
            schema.add_node(text("Title"), within(&project))?;

            Ok::<_, app::models::schema::SchemaError>(children)
        })
        .await?;
    repository
        .publish(&User::factory().create().await?, &UserAgent::new("Firefox"))
        .await?;

    let applicant = User::factory().create().await?;
    let mut application = Submission::start(&repository, &applicant).await?;
    support::answer_name(&application, &applicant).await?;
    let draft = ApplicationChangeset::draft_of(&application).await?;
    for position in ["a0", "a1"] {
        draft
            .add_row(&applicant, &children, str::uuid(), position.to_owned(), 0)
            .await?;
    }
    application.submit(&applicant, &UserAgent::new("Firefox")).await?;

    let data = serde_json::to_value(ApplicationDocument::of(&application, Reader::Applicant).await?)?;

    // The section the name hides isn't counted, and each child starts again from 1.
    assert_eq!(
        numbered(&data["pages"][0]["blocks"]),
        ["1. Contact", "1.1. Address", "1. School", "1. School"]
    );
    assert_eq!(numbered(&data["pages"][1]["blocks"]), ["2. Project"]);

    Ok(())
}

#[laravel::test]
async fn the_document_groups_the_fields_for_the_reviewers_only_for_them(_app: Application) -> laravel::Result<()> {
    let (application, _) = decided_application().await?;

    let data = serde_json::to_value(ApplicationDocument::of(&application, Reader::Reviewer).await?)?;
    let blocks = data["pages"][0]["blocks"].as_array().expect("the blocks of the page");

    // After what the applicant is shown too, and once: the section in the group makes no other.
    assert_eq!(blocks.len(), 4);
    assert_eq!(
        blocks[3],
        json!({ "type": "reviewers", "blocks": [
            { "type": "field", "label": "Note", "answer": null },
            { "type": "section", "number": null, "label": "Assessment", "blocks": [
                { "type": "field", "label": "Verdict", "answer": null },
            ] },
        ] })
    );

    Ok(())
}

#[laravel::test]
async fn an_applicant_is_not_told_who_reviewed_the_application(_app: Application) -> laravel::Result<()> {
    let (application, reviewer) = decided_application().await?;

    let for_applicant = serde_json::to_value(ApplicationDocument::of(&application, Reader::Applicant).await?)?;
    let for_reviewer = serde_json::to_value(ApplicationDocument::of(&application, Reader::Reviewer).await?)?;

    let by = |data: &Value| -> Vec<Value> {
        data["history"]
            .as_array()
            .expect("a history")
            .iter()
            .map(|transition| transition["by"].clone())
            .collect()
    };
    let submitted_by = application.submitted_by().first_or_fail().await?.email;

    assert_eq!(for_applicant["submitted_by"], Value::Null);
    assert_eq!(for_applicant["labels"], json!([]));
    assert_eq!(by(&for_applicant), vec![Value::Null; 3]);
    // Every reason is told to the applicant all the same.
    assert_eq!(for_applicant["history"][2]["reason"], "The budget is spent.");

    assert_eq!(for_reviewer["submitted_by"], submitted_by.as_str());
    assert_eq!(for_reviewer["labels"], json!(["Shortlisted"]));
    assert_eq!(
        by(&for_reviewer),
        vec![json!(submitted_by), json!(reviewer.email), json!(reviewer.email)]
    );
    assert!(
        ApplicationDocument::of(&application, Reader::Reviewer)
            .await?
            .render()
            .await?
            .starts_with(b"%PDF-")
    );

    Ok(())
}

/// The PDF of an application whose `Name` is answered with the text.
async fn pdf_answering(name: &str) -> laravel::Result<Vec<u8>> {
    let (_, application, _, _) = submitted_with(name).await?;

    ApplicationDocument::of(&application, Reader::Applicant)
        .await?
        .render()
        .await
}

fn pages_of(pdf: &[u8]) -> usize {
    let pdf = String::from_utf8_lossy(pdf);

    pdf.matches("/Type/Page").count() - pdf.matches("/Type/Pages").count()
}

/// Whether the PDF says of itself what PDF/UA-1 has it say.
fn is_accessible(pdf: &[u8]) -> bool {
    String::from_utf8_lossy(pdf).contains("pdfuaid")
}

#[laravel::test]
async fn a_long_answer_runs_over_several_pages(_app: Application) -> laravel::Result<()> {
    let short = pages_of(&pdf_answering("Ada").await?);
    let long = pages_of(&pdf_answering(&"word ".repeat(4000)).await?);

    assert!(short >= 1);
    assert!(long >= short + 2, "{long} pages for 4000 words, {short} for one");

    Ok(())
}

#[laravel::test]
async fn an_application_too_long_to_typeset_has_no_pdf(app: Application) -> laravel::Result<()> {
    let reviewer = User::factory().create().await?;
    let team = Team::factory().with_member(&reviewer).create().await?;
    let (repository, fields) = repository_with_a_whole_form(&team).await?;

    let applicant = User::factory().create().await?;
    let mut application = Submission::start(&repository, &applicant).await?;
    let draft = ApplicationChangeset::draft_of(&application).await?;
    draft
        .write_answer(&applicant, &key(&fields.name, None), Some(json!("Ada")), 0)
        .await?;
    // Eleven children of 100,000 characters each: more than a megabyte.
    let child = "word ".repeat(20_000);
    for position in "0123456789A".chars() {
        let row = draft
            .add_row(&applicant, &fields.children, str::uuid(), format!("a{position}"), 0)
            .await?;
        let key = key(&fields.child, Some(RowRef::Id(row)));

        draft
            .write_answer(&applicant, &key, Some(json!(child.trim_end())), 0)
            .await?;
    }
    application.submit(&applicant, &UserAgent::new("Firefox")).await?;

    app.get(applicants_pdf(&application))
        .acting_as(&applicant)
        .await
        .assert_status(413);
    app.get(reviewers_pdf(&repository, &application))
        .acting_as(&reviewer)
        .await
        .assert_status(413);

    Ok(())
}

#[laravel::test]
async fn a_word_longer_than_a_line_still_makes_an_accessible_pdf(_app: Application) -> laravel::Result<()> {
    let address = format!("https://example.org/{}", "a-long-path/".repeat(30));

    // Neither has a space to break the line at: the template breaks them itself.
    for word in ["a".repeat(400), address] {
        let pdf = pdf_answering(&word).await?;

        assert!(pdf.starts_with(b"%PDF-"));
        assert!(is_accessible(&pdf), "{word}");
    }

    Ok(())
}

#[laravel::test]
async fn an_answer_in_cyrillic_or_greek_makes_an_accessible_pdf(_app: Application) -> laravel::Result<()> {
    // The fonts of the themes write neither: Typst refuses to export what it has no glyph for.
    for name in ["Ада Лавлейс, Київ", "Άντα Λάβλεϊς, Ἀθῆναι"] {
        assert!(is_accessible(&pdf_answering(name).await?), "{name}");
    }

    Ok(())
}

#[laravel::test]
async fn an_answer_the_fonts_cannot_show_still_makes_a_pdf(_app: Application) -> laravel::Result<()> {
    assert!(is_accessible(&pdf_answering("Zoë").await?));

    let pdf = pdf_answering("Great 🎉 王").await?;
    assert!(pdf.starts_with(b"%PDF-"));
    assert!(!is_accessible(&pdf));

    Ok(())
}

#[laravel::test]
async fn both_pdfs_are_accessible(_app: Application) -> laravel::Result<()> {
    let (application, _) = decided_application().await?;
    let mut pdfs = Vec::new();

    for reader in [Reader::Applicant, Reader::Reviewer] {
        let pdf = ApplicationDocument::of(&application, reader).await?.render().await?;

        // Typst refuses to export what breaks PDF/UA-1, and a PDF that says nothing of it is made
        // in its place, wherever the tests run...
        assert!(is_accessible(&pdf), "the PDF for the {reader:?} is not PDF/UA-1");
        pdfs.push((reader, pdf));
    }

    // ... and veraPDF checks what it exported, where it is installed, as it has to be on CI.
    if let Err(error) = process::run(["verapdf", "--version"]).await {
        assert!(std::env::var_os("CI").is_none(), "veraPDF does not run on CI: {error}");
        eprintln!("veraPDF is not installed: the PDFs were not checked against PDF/UA-1.");

        return Ok(());
    }

    for (reader, pdf) in pdfs {
        let path = std::env::temp_dir().join(format!("{}.pdf", str::uuid()));
        std::fs::write(&path, pdf)?;

        let checked = process::run([
            "verapdf",
            "--flavour",
            "ua1",
            "--format",
            "text",
            "--verbose",
            &path.to_string_lossy(),
        ])
        .await;
        std::fs::remove_file(&path)?;
        let checked = checked?;

        assert!(
            checked.successful(),
            "the PDF for the {reader:?} breaks PDF/UA-1:\n{}",
            checked.output()
        );
    }

    Ok(())
}
