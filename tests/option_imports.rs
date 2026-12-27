use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread;
use std::time::Duration;

use app::http::handlers::repositories::schema;
use app::models::schema::{Cells, Node};
use app::models::{
    Columns, ImportedOption, LineProblem, OptionSet, Organization, READERS, ReadError, Repository, Table, User, listed,
    read_apart,
};
use laravel::http::client::Attachment;
use laravel::model::create;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use serde_json::json;

use crate::support;

use support::{PAGE, on_page};

struct Fixture {
    manager: User,
    repository: Repository,
}

/// A draft repository of an organization that `manager` belongs to.
async fn fixture() -> laravel::Result<Fixture> {
    let manager = User::factory().create().await?;
    let organization = Organization::factory().with_member(&manager).create().await?;
    let repository =
        create!(Repository::factory().with_reviewers().with_page() { organization: &organization }).await?;

    Ok(Fixture { manager, repository })
}

fn option(label: &str, value: Option<&str>) -> ImportedOption {
    ImportedOption {
        label: label.to_owned(),
        value: value.map(str::to_owned),
        cells: Cells::default(),
    }
}

/// Where the options are in a table whose first row names its columns.
fn columns(label: usize, value: Option<usize>) -> Columns {
    Columns {
        label,
        value,
        has_header: true,
        fills: Vec::new(),
    }
}

fn imports(repository: &Repository) -> String {
    format!("/repositories/{}/option-imports", repository.id)
}

fn preview(repository: &Repository) -> String {
    format!("/repositories/{}/option-import-preview", repository.id)
}

fn nodes(repository: &Repository) -> String {
    format!("/repositories/{}/nodes", repository.id)
}

/// Where a node is added first on the page.
fn on_the_page(repository: &Repository) -> String {
    format!("{}?parent={PAGE}", nodes(repository))
}

/// Imports the text as a file of the name, as the page that asks for it does.
async fn import_file(
    app: &Application,
    fixture: &Fixture,
    name: &str,
    text: &str,
    fields: &[(&str, &str)],
) -> TestResponse {
    app.post(imports(&fixture.repository))
        .acting_as(&fixture.manager)
        .header("accept", "application/json")
        .attach("file", Attachment::from_data(text.as_bytes().to_vec(), name))
        .form(fields.to_vec())
        .await
}

/// Imports the list, a label to a line.
async fn import_text(app: &Application, fixture: &Fixture, fields: &[(&str, &str)]) -> TestResponse {
    app.post(imports(&fixture.repository))
        .acting_as(&fixture.manager)
        .header("accept", "application/json")
        .form(fields.to_vec())
        .await
}

async fn first_node(repository: &Repository) -> laravel::Result<Node> {
    let draft = repository.draft_revision().first_or_fail().await?;

    Ok(on_page(&draft.schema)[0].clone())
}

/// The options the first node lists itself, as `(label, value)`.
async fn listed_by_first_node(repository: &Repository) -> laravel::Result<Vec<(String, Option<String>)>> {
    let node = first_node(repository).await?;
    let options = node
        .attributes
        .kind
        .inline_options()
        .expect("a choice that lists its options");

    Ok(options
        .iter()
        .map(|item| (item.option.label.clone(), item.option.value.clone()))
        .collect())
}

#[test]
fn a_table_is_cut_by_what_cuts_its_rows_alike() {
    let table = Table::read("Code;Town\n75;Paris, France\n69;\"Lyon; Rhône\"\n".as_bytes()).unwrap();

    assert_eq!(table.width(), 2);
    assert_eq!(
        table.options(columns(1, Some(0))).unwrap(),
        [option("Paris, France", Some("75")), option("Lyon; Rhône", Some("69"))]
    );

    let tabbed = Table::read(b"Town\tCode\nParis\t75\n").unwrap();

    assert_eq!(
        tabbed.options(columns(0, Some(1))).unwrap(),
        [option("Paris", Some("75"))]
    );
}

#[test]
fn a_file_is_read_in_the_encoding_a_spreadsheet_saved_it_in() {
    let marked = Table::read("\u{feff}Town\nOrléans\n".as_bytes()).unwrap();
    let latin = Table::read(b"Town\nOrl\xe9ans\n").unwrap();
    let wide: Vec<u8> = [0xff, 0xfe]
        .into_iter()
        .chain("Town\nOrléans\n".encode_utf16().flat_map(u16::to_le_bytes))
        .collect();

    for table in [marked, latin, Table::read(&wide).unwrap()] {
        assert_eq!(table.options(columns(0, None)).unwrap(), [option("Orléans", None)]);
    }

    // An older Excel file is neither text nor one of the spreadsheets that are read.
    assert_eq!(
        Table::read(b"\xD0\xCF\x11\xE0\xA1\xB1\x1A\xE1\x00\x00"),
        Err(ReadError::NotText)
    );
}

#[test]
fn the_rows_that_say_nothing_are_no_options() {
    let table = Table::read(b"Town,Code\n\nParis,75\n,\nLyon,\n").unwrap();
    let without_header = Columns {
        has_header: false,
        ..columns(0, None)
    };

    assert_eq!(
        table.options(columns(0, Some(1))).unwrap(),
        [option("Paris", Some("75")), option("Lyon", None)]
    );
    assert_eq!(
        table.options(without_header).unwrap(),
        [option("Town", None), option("Paris", None), option("Lyon", None)]
    );
    assert_eq!(table.options(columns(2, None)), Err(ReadError::NoSuchColumn(2)));
    assert_eq!(
        Table::read(b"Town\n").unwrap().options(columns(0, None)),
        Err(ReadError::NoOptions)
    );
}

#[test]
fn the_lines_that_cant_be_options_are_told_by_where_they_are() {
    let table = Table::read(b"Town,Code\nParis,75\n,69\nParis,13\nNice,75\n").unwrap();

    assert_eq!(
        table.options(columns(0, Some(1))),
        Err(ReadError::Lines {
            problems: vec![
                LineProblem::NoLabel { line: 3 },
                LineProblem::SameLabel {
                    line: 4,
                    first: 2,
                    label: "Paris".to_owned()
                },
                LineProblem::SameValue {
                    line: 5,
                    first: 2,
                    value: "75".to_owned()
                },
            ],
            others: 0,
        })
    );

    let long = "a".repeat(201);
    let many: String = (0..8).map(|_| format!("{long}\n")).collect();

    assert_eq!(
        listed(&many),
        Err(ReadError::Lines {
            problems: (1..=5).map(|line| LineProblem::TooLong { line }).collect(),
            others: 3,
        })
    );
}

#[test]
fn an_import_takes_no_label_that_the_form_of_a_choice_refuses() {
    // What turns the text around, ends a line without being one, or can't be seen.
    let table = Table::read("Town,Code\nPa\u{202e}ris,75\nLyon,6\u{2028}9\n\u{200b},13\n".as_bytes()).unwrap();

    assert_eq!(
        table.options(columns(0, Some(1))),
        Err(ReadError::Lines {
            problems: vec![
                LineProblem::Unreadable { line: 2 },
                LineProblem::Unreadable { line: 3 },
                LineProblem::NoLabel { line: 4 },
            ],
            others: 0,
        })
    );

    // A line or a value that shows nothing is blank.
    let table = Table::read("Town,Code\nNice,\u{200b}\n\u{200b},\u{feff}\n".as_bytes()).unwrap();

    assert_eq!(table.options(columns(0, Some(1))), Ok(vec![option("Nice", None)]));
    assert_eq!(listed("\u{200b}\n\u{2060}"), Err(ReadError::NoOptions));
}

#[test]
fn a_list_has_a_label_to_a_line_whatever_the_label_has() {
    assert_eq!(
        listed("Paris, France\n\n  Lyon; Rhône \r\nNice"),
        Ok(vec![
            option("Paris, France", None),
            option("Lyon; Rhône", None),
            option("Nice", None)
        ])
    );
    assert_eq!(listed(" \n"), Err(ReadError::NoOptions));
}

#[test]
fn a_choice_only_has_so_many_options() {
    let list = |count: usize| (0..count).map(|town| format!("Town {town}\n")).collect::<String>();

    assert_eq!(
        listed(&list(OptionSet::MAX_OPTIONS)).map(|options| options.len()),
        Ok(OptionSet::MAX_OPTIONS)
    );
    assert_eq!(
        listed(&list(OptionSet::MAX_OPTIONS + 1)),
        Err(ReadError::TooManyOptions)
    );
}

/// A spreadsheet LibreOffice saved, in the format of the extension: a row that names the columns,
/// four towns, and a row left empty among them.
fn spreadsheet(extension: &str) -> Vec<u8> {
    std::fs::read(format!("tests/fixtures/towns.{extension}")).expect("a spreadsheet")
}

/// What packs the files the way a spreadsheet does.
fn packed(files: &[(&str, &str)]) -> Vec<u8> {
    use std::io::Write;

    let mut archive = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));

    for (name, content) in files {
        archive
            .start_file(*name, zip::write::SimpleFileOptions::default())
            .expect("a file");
        archive.write_all(content.as_bytes()).expect("its content");
    }

    archive.finish().expect("an archive").into_inner()
}

/// An OpenDocument spreadsheet whose first sheet has the rows.
fn open_document(rows: &str) -> Vec<u8> {
    let content = format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<office:document-content xmlns:office="urn:oasis:names:tc:opendocument:xmlns:office:1.0"
    xmlns:table="urn:oasis:names:tc:opendocument:xmlns:table:1.0"
    xmlns:text="urn:oasis:names:tc:opendocument:xmlns:text:1.0">
<office:body><office:spreadsheet>
<table:table table:name="Towns">{rows}</table:table>
<table:table table:name="Other"><table:table-row><table:table-cell><text:p>Elsewhere</text:p></table:table-cell></table:table-row></table:table>
</office:spreadsheet></office:body></office:document-content>"#
    );

    packed(&[
        ("mimetype", "application/vnd.oasis.opendocument.spreadsheet"),
        ("content.xml", &content),
    ])
}

#[test]
fn a_spreadsheet_is_read_for_the_rows_of_its_first_sheet() {
    for extension in ["xlsx", "ods"] {
        let table = Table::read(&spreadsheet(extension)).expect("a table");
        let rows: Vec<&[String]> = table.rows().collect();

        assert_eq!(table.width(), 4, "{extension}");
        assert_eq!(rows.len(), 5, "{extension}");
        assert_eq!(rows[0], ["Town", "Code", "Founded", "Open"], "{extension}");
        assert_eq!(rows[1], ["Paris", "75001", "1850-03-01", "TRUE"], "{extension}");
        assert_eq!(rows[2], ["Saint-Denis, La Réunion", "97400"], "{extension}");
        assert_eq!(rows[3], ["Orléans", "45000", "2001-12-31", "FALSE"], "{extension}");
        assert_eq!(rows[4], ["Lyon", "69001"], "{extension}");

        assert_eq!(
            table.options(columns(0, Some(1))),
            Ok(vec![
                option("Paris", Some("75001")),
                option("Saint-Denis, La Réunion", Some("97400")),
                option("Orléans", Some("45000")),
                option("Lyon", Some("69001")),
            ]),
            "{extension}"
        );

        // The lines are the rows of the sheet, of which the fourth is empty.
        let Err(ReadError::Lines { problems, .. }) = table.options(columns(2, Some(1))) else {
            panic!("expected the rows without a date to be refused");
        };

        assert_eq!(
            problems,
            [LineProblem::NoLabel { line: 3 }, LineProblem::NoLabel { line: 6 }],
            "{extension}"
        );
    }
}

/// An Excel file whose only sheet has one row of numbers, each with the format of its place
/// among those given.
fn excel_numbers(cells: &[(&str, &str)]) -> Vec<u8> {
    let formats: Vec<&str> = cells.iter().map(|(format, _)| *format).collect();
    let row: String = (1..)
        .zip(cells)
        .map(|(style, (_, number))| format!(r#"<c s="{style}"><v>{number}</v></c>"#))
        .collect();

    excel(&formats, &row)
}

/// An Excel file whose only sheet has the row, written as its cells are, whose `s="1"`, `s="2"`…
/// are the formats given, in their order.
fn excel(formats: &[&str], row: &str) -> Vec<u8> {
    let formats_by_id: String = (164..)
        .zip(formats)
        .map(|(id, format)| format!(r#"<numFmt numFmtId="{id}" formatCode="{format}"/>"#))
        .collect();
    let styles: String = (164..)
        .zip(formats)
        .map(|(id, _)| format!(r#"<xf numFmtId="{id}" applyNumberFormat="1"/>"#))
        .collect();
    let main = "http://schemas.openxmlformats.org/spreadsheetml/2006/main";
    let relationships = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
    let package = "http://schemas.openxmlformats.org/package/2006/relationships";

    packed(&[
        (
            "_rels/.rels",
            &format!(
                r#"<Relationships xmlns="{package}"><Relationship Id="rId1" Type="{relationships}/officeDocument" Target="xl/workbook.xml"/></Relationships>"#
            ),
        ),
        (
            "xl/workbook.xml",
            &format!(
                r#"<workbook xmlns="{main}" xmlns:r="{relationships}"><sheets><sheet name="Towns" sheetId="1" r:id="rId1"/></sheets></workbook>"#
            ),
        ),
        (
            "xl/_rels/workbook.xml.rels",
            &format!(
                r#"<Relationships xmlns="{package}"><Relationship Id="rId1" Type="{relationships}/worksheet" Target="worksheets/sheet1.xml"/><Relationship Id="rId2" Type="{relationships}/styles" Target="styles.xml"/></Relationships>"#
            ),
        ),
        (
            "xl/styles.xml",
            &format!(
                r#"<styleSheet xmlns="{main}"><numFmts>{formats_by_id}</numFmts><cellXfs><xf numFmtId="0"/>{styles}</cellXfs></styleSheet>"#
            ),
        ),
        (
            "xl/worksheets/sheet1.xml",
            &format!(r#"<worksheet xmlns="{main}"><sheetData><row>{row}</row></sheetData></worksheet>"#),
        ),
    ])
}

#[test]
fn an_excel_sheet_reads_a_moment_as_it_is_written() {
    let sheet = excel(
        &[
            "yyyy-mm-dd hh:mm",
            "yyyy-mm-dd hh:mm:ss",
            "hh:mm",
            "[h]:mm",
            "[h]:mm:ss",
        ],
        concat!(
            // 15 March 2023, at 18:00 and at 18:00:30.
            r#"<c s="1"><v>45000.75</v></c>"#,
            r#"<c s="2"><v>45000.75034722222</v></c>"#,
            // Half a day, then a day and a half, and as long again and 5 seconds.
            r#"<c s="3"><v>0.5</v></c>"#,
            r#"<c s="4"><v>1.5</v></c>"#,
            r#"<c s="5"><v>1.5000578703703704</v></c>"#,
        ),
    );

    let table = Table::read(&sheet).expect("a table");

    assert_eq!(
        table.rows().next().expect("a row"),
        ["2023-03-15 18:00", "2023-03-15 18:00:30", "12:00", "36:00", "36:00:05"]
    );
}

#[test]
fn an_excel_sheet_reads_each_type_of_cell_excel_writes() {
    let sheet = excel(
        &[],
        concat!(
            r#"<c t="b"><v>1</v></c>"#,
            r#"<c t="b"><v>0</v></c>"#,
            r#"<c t="str"><f>"Par"&amp;"is"</f><v>Paris</v></c>"#,
            r#"<c t="inlineStr"><is><t>Lyon</t></is></c>"#,
            r#"<c t="e"><v>#DIV/0!</v></c>"#,
            r#"<c><v>7</v></c>"#,
        ),
    );

    let table = Table::read(&sheet).expect("a table");

    assert_eq!(
        table.rows().next().expect("a row"),
        ["TRUE", "FALSE", "Paris", "Lyon", "", "7"]
    );
}

#[test]
fn an_excel_sheet_reads_a_number_as_it_shows() {
    let sheet = excel_numbers(&[
        ("00000", "1000"),
        ("00000", "97400"),
        ("0.00", "12.5"),
        ("0.00", "1.005"),
        ("000", "-7"),
        ("0", "2.5"),
        ("General", "0.30000000000000004"),
        ("General", "1000"),
        ("General", "1.5"),
        // Not one that only says how many digits: the number is read as it is held.
        ("#,##0.00", "1234.5"),
        ("0.00;[Red]0.00", "0.1"),
    ]);

    let table = Table::read(&sheet).expect("a table");

    assert_eq!(
        table.rows().next().expect("a row"),
        [
            "01000", "97400", "12.50", "1.01", "-007", "3", "0.3", "1000", "1.5", "1234.5", "0.1"
        ]
    );
}

#[test]
fn an_open_document_sheet_reads_as_it_shows() {
    let sheet = open_document(
        r#"<table:table-row table:number-rows-repeated="2"><table:table-cell table:number-columns-repeated="3"/></table:table-row>
<table:table-row>
  <table:table-cell office:value-type="string"><text:p>Saint<text:s text:c="2"/>Malo &amp; <text:span>C&#233;zembre</text:span></text:p><office:annotation><text:p>A note</text:p></office:annotation></table:table-cell>
  <table:covered-table-cell/>
  <table:table-cell office:value-type="float" office:value="35.288"><text:p>35,29 €</text:p></table:table-cell>
  <table:table-cell office:value-type="float" office:value="12"/>
</table:table-row>"#,
    );
    let table = Table::read(&sheet).expect("a table");

    assert_eq!(
        table.rows().collect::<Vec<_>>(),
        [["Saint  Malo & Cézembre", "", "35,29 €", "12"]]
    );

    // The two rows that have nothing ahead of it are counted.
    let no_label = Columns {
        label: 1,
        value: Some(0),
        has_header: false,
        fills: Vec::new(),
    };

    assert_eq!(
        table.options(no_label),
        Err(ReadError::Lines {
            problems: vec![LineProblem::NoLabel { line: 3 }],
            others: 0
        })
    );
}

#[test]
fn a_sheet_that_says_it_goes_on_and_on_is_only_read_so_far() {
    let endless = open_document(
        r#"<table:table-row table:number-rows-repeated="1000000"><table:table-cell table:number-columns-repeated="16000"><text:p>Paris</text:p></table:table-cell></table:table-row>"#,
    );
    let first = Table::first(&endless, 6).expect("its first rows");

    assert_eq!(first.rows().count(), 6);
    assert_eq!(first.width(), 100);
    assert_eq!(Table::read(&endless), Err(ReadError::TooLarge));

    let long = open_document(
        r#"<table:table-row table:number-rows-repeated="1000000"><table:table-cell><text:p>Paris</text:p></table:table-cell></table:table-row>"#,
    );

    assert_eq!(Table::read(&long), Err(ReadError::TooManyOptions));

    // Each row keeps room for its columns, however little it has in them.
    let wide = open_document(
        r#"<table:table-row table:number-rows-repeated="90000"><table:table-cell table:number-columns-repeated="99"/><table:table-cell><text:p>Paris</text:p></table:table-cell></table:table-row>"#,
    );

    assert_eq!(Table::read(&wide), Err(ReadError::TooLarge));
}

#[test]
fn only_the_first_columns_of_a_file_are_read() {
    let towns: Vec<String> = (0..500).map(|town| format!("Town {town}")).collect();

    for delimiter in [",", ";", "\t", "|"] {
        let row = towns.join(delimiter);
        let table = Table::first(format!("{row}\n{row}\n").as_bytes(), 6).expect("a table");

        assert_eq!(table.rows().collect::<Vec<_>>(), [&towns[..100], &towns[..100]]);
        assert_eq!(table.column_types().first.len(), 100);
    }
}

#[test]
fn what_is_packed_and_is_no_spreadsheet_is_refused() {
    let text = packed(&[
        ("mimetype", "application/vnd.oasis.opendocument.text"),
        ("content.xml", "<office:document-content/>"),
    ]);
    let mut cut = spreadsheet("xlsx");
    cut.truncate(cut.len() / 2);

    assert_eq!(Table::read(&text), Err(ReadError::NotATable));
    assert_eq!(
        Table::read(&packed(&[("notes.txt", "Paris")])),
        Err(ReadError::NotATable)
    );
    assert_eq!(Table::read(&cut), Err(ReadError::Unreadable));
    assert_eq!(
        Table::read(&packed(&[
            ("mimetype", "application/vnd.oasis.opendocument.spreadsheet"),
            ("content.xml", "<table:table><table:table-row><table:table-cell>"),
        ])),
        Err(ReadError::Unreadable)
    );
}

#[test]
fn a_file_that_says_it_unpacks_to_more_than_a_sheet_takes_is_refused() {
    let mut bomb = spreadsheet("xlsx");
    // The directory of an archive says what each file unpacks to, which is refused before any is.
    let directory = bomb
        .windows(4)
        .position(|bytes| bytes == b"PK\x01\x02")
        .expect("the directory of the archive");
    let unpacked = directory + 24;
    bomb[unpacked..unpacked + 4].copy_from_slice(&(100 * 1024 * 1024_u32).to_le_bytes());

    assert_eq!(Table::read(&bomb), Err(ReadError::TooLarge));
}

#[laravel::test]
async fn files_are_read_a_few_at_a_time_and_away_from_what_asks_for_them(_app: Application) -> laravel::Result<()> {
    static READING: AtomicUsize = AtomicUsize::new(0);
    static MOST: AtomicUsize = AtomicUsize::new(0);

    let read = || {
        read_apart(|| {
            MOST.fetch_max(READING.fetch_add(1, Ordering::SeqCst) + 1, Ordering::SeqCst);
            thread::sleep(Duration::from_millis(50));
            READING.fetch_sub(1, Ordering::SeqCst);
        })
    };

    // Whatever asks for them here has one thread: no two would be read at once on it.
    laravel::task::try_join!(read(), read(), read(), read(), read(), read())?;

    assert_eq!(MOST.load(Ordering::SeqCst), READERS);

    Ok(())
}

#[laravel::test]
async fn managers_import_the_options_of_a_spreadsheet(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;

    app.post(preview(&fixture.repository))
        .acting_as(&fixture.manager)
        .header("accept", "application/json")
        .attach("file", Attachment::from_data(spreadsheet("xlsx"), "towns.xlsx"))
        .await
        .assert_ok()
        .assert_json_path("columns", 4)
        .assert_json_count_at("rows", 5)
        .assert_json_path("rows.0", json!(["Town", "Code", "Founded", "Open"]))
        .assert_json_path("rows.4", json!(["Lyon", "69001"]));

    app.post(imports(&fixture.repository))
        .acting_as(&fixture.manager)
        .header("accept", "application/json")
        .attach("file", Attachment::from_data(spreadsheet("ods"), "towns.ods"))
        .form(vec![
            ("label_column", "0"),
            ("value_column", "1"),
            ("has_header", "true"),
        ])
        .await
        .assert_ok()
        .assert_json_path("count", 4)
        .assert_json_path("first", json!(["Paris", "Saint-Denis, La Réunion", "Orléans"]));

    // A spreadsheet of another kind says what it has to be saved as.
    app.post(preview(&fixture.repository))
        .acting_as(&fixture.manager)
        .header("accept", "application/json")
        .attach(
            "file",
            Attachment::from_data(packed(&[("notes.txt", "Paris")]), "towns.xlsx"),
        )
        .await
        .assert_invalid(&["file"]);

    Ok(())
}

#[laravel::test]
async fn managers_see_what_a_file_is_made_of_before_they_import_it(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let towns: String = (1..=10).map(|town| format!("{town};Town {town}\n")).collect();

    app.post(preview(&fixture.repository))
        .acting_as(&fixture.manager)
        .header("accept", "application/json")
        .attach(
            "file",
            Attachment::from_data(format!("Code;Town\n{towns}").into_bytes(), "towns.csv"),
        )
        .await
        .assert_exact_json(json!({
            "columns": 2,
            "rows": [
                ["Code", "Town"],
                ["1", "Town 1"],
                ["2", "Town 2"],
                ["3", "Town 3"],
                ["4", "Town 4"],
                ["5", "Town 5"],
            ],
            "types": {
                "first": [["text", "text_long", "choice"], ["text", "text_long", "choice"]],
                "others": [["text", "text_long", "integer", "float", "choice"], ["text", "text_long", "choice"]],
            },
        }));

    assert_eq!(OptionSet::query().count().await?, 0);

    Ok(())
}

#[laravel::test]
async fn a_choice_takes_the_options_imported_from_a_file(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let file = "Code;Town\n75;Paris\n69;Lyon\n;Nice\n";

    let imported = import_file(
        &app,
        &fixture,
        "towns.csv",
        file,
        &[("label_column", "1"), ("value_column", "0"), ("has_header", "true")],
    )
    .await;
    imported
        .assert_json_path("count", 3)
        .assert_json_path("first", json!(["Paris", "Lyon", "Nice"]))
        .assert_json_path("replace", json!({ "kept": 0, "added": 3, "removed": 0 }))
        .assert_json_path("add", json!({ "added": 3, "skipped": 0 }));
    let import = imported.json()["id"].as_str().expect("the id of the import").to_owned();

    app.post(on_the_page(&fixture.repository))
        .acting_as(&fixture.manager)
        .json(json!({ "kind": "choice", "label": "Town", "import": import }))
        .await
        .assert_redirect_to_route(schema::show, &fixture.repository);

    assert_eq!(
        listed_by_first_node(&fixture.repository).await?,
        [
            ("Paris".to_owned(), Some("75".to_owned())),
            ("Lyon".to_owned(), Some("69".to_owned())),
            ("Nice".to_owned(), None),
        ]
    );

    Ok(())
}

#[laravel::test]
async fn a_choice_takes_the_options_of_a_pasted_list(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;

    let imported = import_text(&app, &fixture, &[("text", "Paris, France\nLyon\n\nNice")]).await;
    imported
        .assert_json_path("count", 3)
        .assert_json_path("first", json!(["Paris, France", "Lyon", "Nice"]));
    let import = imported.json()["id"].as_str().expect("the id of the import").to_owned();

    app.post(on_the_page(&fixture.repository))
        .acting_as(&fixture.manager)
        .json(json!({ "kind": "choice", "label": "Town", "import": import }))
        .await
        .assert_redirect_to_route(schema::show, &fixture.repository);

    assert_eq!(
        listed_by_first_node(&fixture.repository).await?,
        [
            ("Paris, France".to_owned(), None),
            ("Lyon".to_owned(), None),
            ("Nice".to_owned(), None)
        ]
    );

    Ok(())
}

#[laravel::test]
async fn an_import_tells_what_a_choice_would_make_of_it(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let file = "Town,Code\nParis,75\nLyons,69\nNice,06\n";
    let located = [("label_column", "0"), ("value_column", "1"), ("has_header", "1")];

    // Against the options the form lists, saved or not: one under its label, one under its value.
    let listed = [
        ("listed[0][label]", "Paris"),
        ("listed[1][label]", "Lyon"),
        ("listed[1][value]", "69"),
        ("listed[2][label]", "Lille"),
    ];
    import_file(
        &app,
        &fixture,
        "towns.csv",
        file,
        &[located.as_slice(), &listed].concat(),
    )
    .await
    .assert_json_path("replace", json!({ "kept": 2, "added": 1, "removed": 1 }))
    .assert_json_path("add", json!({ "added": 1, "skipped": 2 }));

    // Against the options of a choice of the draft, which an option set keeps.
    let towns: Vec<ImportedOption> = (1..=101).map(|town| option(&format!("Town {town}"), None)).collect();
    let towns = OptionSet::import(&fixture.repository, &towns, Vec::new()).await?;
    app.post(on_the_page(&fixture.repository))
        .acting_as(&fixture.manager)
        .json(json!({ "kind": "choice", "label": "Town", "import": towns.id }))
        .await
        .assert_redirect();
    let town = first_node(&fixture.repository).await?.id;

    import_text(
        &app,
        &fixture,
        &[("text", "Town 1\nTown 2\nParis"), ("node", town.as_str())],
    )
    .await
    .assert_json_path("replace", json!({ "kept": 2, "added": 1, "removed": 99 }))
    .assert_json_path("add", json!({ "added": 1, "skipped": 2 }));

    // A list that is pasted comes without a file, however long it is.
    let long: String = (1..=OptionSet::MAX_OPTIONS)
        .map(|town| format!("The town that is numbered {town}\n"))
        .collect();
    app.post(imports(&fixture.repository))
        .acting_as(&fixture.manager)
        .json(json!({ "text": long, "listed": [{ "label": "The town that is numbered 7", "value": "" }] }))
        .await
        .assert_json_path("count", OptionSet::MAX_OPTIONS)
        .assert_json_path(
            "replace",
            json!({ "kept": 1, "added": OptionSet::MAX_OPTIONS - 1, "removed": 0 }),
        );

    Ok(())
}

#[laravel::test]
async fn what_cant_be_imported_is_told_on_the_field_it_came_from(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;

    import_file(&app, &fixture, "towns.csv", "Paris\nLyon\nParis\n\"Ni\nce\"\n", &[])
        .await
        .assert_status(422)
        .assert_json_path(
            "errors.file",
            json!([
                "Lines 1 and 3 have the same label, `Paris`.",
                "Line 4 has a line break or a character that can't be shown.",
            ]),
        );
    import_file(&app, &fixture, "towns.csv", "Town\n", &[("has_header", "true")])
        .await
        .assert_status(422)
        .assert_json_path("errors.file", json!(["There is no option to import."]));
    import_file(&app, &fixture, "towns.csv", "Town\nParis\n", &[("label_column", "3")])
        .await
        .assert_status(422)
        .assert_json_path("errors.file", json!(["The file has 1 column."]));
    import_file(&app, &fixture, "towns.pdf", "Paris\n", &[])
        .await
        .assert_invalid(&["file"]);

    import_text(&app, &fixture, &[("text", "Paris\nParis")])
        .await
        .assert_status(422)
        .assert_json_path("errors.text", json!(["Lines 1 and 2 have the same label, `Paris`."]));
    import_text(&app, &fixture, &[]).await.assert_invalid(&["text"]);

    assert_eq!(OptionSet::query().count().await?, 0);

    Ok(())
}

#[laravel::test]
async fn only_managers_import_options(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let outsider = User::factory().create().await?;
    let file = || Attachment::from_data(b"Paris\n".to_vec(), "towns.csv");

    for page in [imports(&fixture.repository), preview(&fixture.repository)] {
        app.post(&page).attach("file", file()).await.assert_redirect();
        app.post(&page)
            .acting_as(&outsider)
            .attach("file", file())
            .await
            .assert_not_found();
    }

    assert_eq!(OptionSet::query().count().await?, 0);

    Ok(())
}

#[test]
fn a_blank_row_repeated_without_end_is_passed_over() {
    for blank in ["", " "] {
        let file = open_document(&format!(
            r#"<table:table-row table:number-rows-repeated="18446744073709551615"><table:table-cell office:string-value="{blank}"/></table:table-row>
<table:table-row><table:table-cell><text:p>Paris</text:p></table:table-cell></table:table-row>"#
        ));

        let table = Table::read(&file).expect("a table");
        assert_eq!(table.rows().collect::<Vec<_>>(), [["Paris"]]);
    }
}

#[test]
fn a_line_is_told_by_its_number_whatever_ends_the_others() {
    for (text, line) in [
        ("Paris\nLyon\nParis", 3),
        ("Paris\r\nLyon\r\nParis\r\n", 3),
        ("Paris\n\n\nParis", 4),
        ("Paris\r\n\r\n\r\nParis", 4),
    ] {
        let table = Table::read(text.as_bytes()).expect("a table");
        let columns = Columns {
            has_header: false,
            ..columns(0, None)
        };

        assert_eq!(
            table.options(columns),
            Err(ReadError::Lines {
                problems: vec![LineProblem::SameLabel {
                    line,
                    first: 1,
                    label: "Paris".to_owned(),
                }],
                others: 0,
            }),
            "{text:?}"
        );
    }
}

#[test]
fn the_null_characters_of_a_cell_are_left_out() {
    let sheet = excel(&[], r#"<c t="inlineStr"><is><t>Par_x0000_is</t></is></c>"#);

    let table = Table::read(&sheet).expect("a table");
    assert_eq!(table.rows().next().expect("a row"), ["Paris"]);
}

#[test]
fn a_moment_out_of_reach_is_no_panic() {
    let sheet = excel(
        &["yyyy-mm-dd", "[h]:mm"],
        concat!(
            r#"<c t="inlineStr"><is><t>Paris</t></is></c>"#,
            r#"<c s="1"><v>-99999999</v></c>"#,
            r#"<c s="1"><v>-1e300</v></c>"#,
            r#"<c s="2"><v>-1e300</v></c>"#,
        ),
    );

    let table = Table::read(&sheet).expect("a table");
    assert_eq!(table.rows().next().expect("a row")[..1], ["Paris"]);
}

#[test]
fn an_empty_file_has_no_option() {
    let table = Table::read(b"").expect("a table");

    assert_eq!(table.options(columns(0, None)), Err(ReadError::NoOptions));
}

#[test]
fn a_quote_that_nothing_closes_is_told_rather_than_the_lines_it_takes_lost() {
    // The note of Paris runs to the end of the file, Lyon and Nice with it.
    let table = Table::read(b"Town,Code,Note\nParis,75,\"capital\nLyon,69,\nNice,06,\n").unwrap();

    assert_eq!(
        table.options(columns(0, Some(1))),
        Err(ReadError::Lines {
            problems: vec![LineProblem::LeftOpen { line: 2 }],
            others: 0,
        })
    );

    // A cell of several lines that is closed is one, on the last row as on any other, and one
    // that is left open on its own line takes nothing.
    for text in [
        "Town,Code,Note\nLyon,69,\nParis,75,\"the\ncapital\"\n",
        "Town,Code,Note\nLyon,69,\nParis,75,\"the \"\"capital\"\"\nof France\"",
        "Town,Code,Note\nParis,75,\"the\ncapital\"\nLyon,69,\"of the Rhône",
    ] {
        let table = Table::read(text.as_bytes()).unwrap();
        let options = table.options(columns(0, Some(1))).expect("the options");
        let mut labels: Vec<&str> = options.iter().map(|option| option.label.as_str()).collect();
        labels.sort_unstable();

        assert_eq!(labels, ["Lyon", "Paris"], "{text}");
    }
}
