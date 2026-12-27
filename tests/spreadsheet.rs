use std::io::{Cursor, Read};

use app::spreadsheet::{Cell, Format, MAX_ROWS, WriteError, Writer};
use calamine::{Data, DataType as _, Ods, Range, Reader, Xlsx};
use laravel::time::civil::{date, datetime};

fn text(text: &str) -> Cell {
    Cell::Text(text.to_owned())
}

/// The file of a sheet with the rows under a header.
fn written(format: Format, header: &[&str], rows: &[Vec<Cell>]) -> Vec<u8> {
    let header: Vec<String> = header.iter().map(ToString::to_string).collect();
    let mut writer = Writer::new(format, "Answers & more", &header, Cursor::new(Vec::new())).unwrap();

    for row in rows {
        writer.row(row).unwrap();
    }

    writer.finish().unwrap().into_inner()
}

/// The sheet an application reads in the file.
fn read(format: Format, file: Vec<u8>) -> Range<Data> {
    match format {
        Format::Xlsx => Xlsx::new(Cursor::new(file))
            .unwrap()
            .worksheet_range("Answers & more")
            .unwrap(),
        Format::Ods => Ods::new(Cursor::new(file))
            .unwrap()
            .worksheet_range("Answers & more")
            .unwrap(),
        Format::Csv => unreachable!("a CSV is read as text"),
    }
}

/// What Excel counts a date as: its days, and the part of a day that is past.
fn days(sheet: &Range<Data>, column: u32) -> f64 {
    sheet
        .get_value((1, column))
        .and_then(Data::get_datetime)
        .expect("the cell holds a date")
        .as_f64()
}

fn csv(header: &[&str], rows: &[Vec<Cell>]) -> String {
    let file = String::from_utf8(written(Format::Csv, header, rows)).unwrap();

    file.strip_prefix('\u{feff}')
        .expect("the file starts with a byte order mark")
        .to_owned()
}

/// One of the files the spreadsheet is made of.
fn unpacked(file: Vec<u8>, name: &str) -> String {
    let mut content = String::new();

    zip::ZipArchive::new(Cursor::new(file))
        .unwrap()
        .by_name(name)
        .unwrap()
        .read_to_string(&mut content)
        .unwrap();

    content
}

#[test]
fn cells_keep_their_type() {
    let rows = [vec![
        text("Ada <Lovelace> & co"),
        Cell::Number(12_345.125),
        Cell::Boolean(true),
        Cell::Date(date(2026, 12, 19)),
        Cell::DateTime(datetime(2026, 12, 19, 15, 30, 0, 0)),
        Cell::Empty,
        text("Last"),
    ]];
    let header = ["Name", "Number", "Member", "Day", "Moment", "Nothing", "End"];

    for format in [Format::Xlsx, Format::Ods] {
        let sheet = read(format, written(format, &header, &rows));
        let cell = |column| sheet.get_value((1, column)).unwrap();

        assert_eq!(
            sheet.get_value((0, 0)),
            Some(&Data::String("Name".to_owned())),
            "{format:?}"
        );
        assert_eq!(cell(0), &Data::String("Ada <Lovelace> & co".to_owned()), "{format:?}");
        assert_eq!(cell(1), &Data::Float(12_345.125), "{format:?}");
        assert_eq!(cell(2), &Data::Bool(true), "{format:?}");
        assert_eq!(cell(5), &Data::Empty, "{format:?}");
        assert_eq!(cell(6), &Data::String("Last".to_owned()), "{format:?}");
    }

    let sheet = read(Format::Xlsx, written(Format::Xlsx, &header, &rows));
    assert_eq!(days(&sheet, 3), 46_375.0);
    assert_eq!(days(&sheet, 4), 46_375.0 + 15.5 / 24.0);

    let sheet = read(Format::Ods, written(Format::Ods, &header, &rows));
    assert_eq!(
        sheet.get_value((1, 3)),
        Some(&Data::DateTimeIso("2026-12-19".to_owned()))
    );
    assert_eq!(
        sheet.get_value((1, 4)),
        Some(&Data::DateTimeIso("2026-12-19T15:30:00".to_owned()))
    );

    assert_eq!(
        csv(&header, &rows),
        "Name,Number,Member,Day,Moment,Nothing,End\r\n\
         Ada <Lovelace> & co,12345.125,true,2026-12-19,2026-12-19T15:30:00,,Last\r\n"
    );
}

#[test]
fn a_date_excel_counts_wrong_is_a_text() {
    let rows = [vec![Cell::Date(date(1900, 2, 28)), Cell::Date(date(1900, 3, 1))]];
    let sheet = read(Format::Xlsx, written(Format::Xlsx, &["Before", "After"], &rows));

    assert_eq!(sheet.get_value((1, 0)), Some(&Data::String("1900-02-28".to_owned())));
    assert_eq!(days(&sheet, 1), 61.0);
}

#[test]
fn nothing_is_read_as_a_formula() {
    for formula in ["=1+1", "+1", "-1", "@SUM(A1)", "\t=1", "\r=1"] {
        let file = csv(&[formula], &[vec![text(formula)]]);
        let mut rows = csv::ReaderBuilder::new()
            .has_headers(false)
            .from_reader(file.as_bytes());

        for row in rows.records() {
            assert!(row.unwrap()[0].starts_with('\''), "{formula:?}");
        }
    }

    // A cell may be split where a spreadsheet goes by other separators than ours.
    assert_eq!(csv(&["Name"], &[vec![text("a;=1+1")]]), "Name\r\na;'=1+1\r\n");
    assert_eq!(csv(&["Name"], &[vec![text("a\n=1+1")]]), "Name\r\n\"a\n'=1+1\"\r\n");
    // Nor does a quote, which is doubled, or a space hide what follows it.
    assert_eq!(
        csv(&["Name"], &[vec![text("a;\"=1+1;b")]]),
        "Name\r\n\"a;\"\"'=1+1;b\"\r\n"
    );
    assert_eq!(
        csv(&["Name"], &[vec![text("a; \" =1+1")]]),
        "Name\r\n\"a; \"\" '=1+1\"\r\n"
    );
    // What isn't at the start of a cell is left as it is, and so is a number.
    assert_eq!(
        csv(&["Name"], &[vec![text("1+1=2")], vec![Cell::Number(-5.0)]]),
        "Name\r\n1+1=2\r\n-5\r\n"
    );

    for format in [Format::Xlsx, Format::Ods] {
        let sheet = read(format, written(format, &["Name"], &[vec![text("=1+1")]]));

        assert_eq!(
            sheet.get_value((1, 0)),
            Some(&Data::String("=1+1".to_owned())),
            "{format:?}"
        );
    }
}

#[test]
fn a_text_keeps_its_lines_and_loses_what_a_file_cannot_have() {
    let rows = [vec![text("One\r\nTwo\u{1}\u{ffff}"), text("_x000D_")]];

    for format in [Format::Xlsx, Format::Ods] {
        let sheet = read(format, written(format, &["Text", "Underscore"], &rows));

        assert_eq!(
            sheet.get_value((1, 0)),
            Some(&Data::String("One\nTwo".to_owned())),
            "{format:?}"
        );
        assert_eq!(
            sheet.get_value((1, 1)),
            Some(&Data::String("_x000D_".to_owned())),
            "{format:?}"
        );
    }

    let file = written(Format::Ods, &["Text"], &[vec![text(" a  b c\t")]]);
    assert!(
        unpacked(file, "content.xml").contains("<text:p><text:s/>a<text:s/><text:s/>b c<text:tab/></text:p>"),
        "the spaces of a text are all kept"
    );
}

#[test]
fn a_text_longer_than_excel_holds_is_cut_there() {
    // Each takes two of the units Excel counts.
    let long = "😀".repeat(20_000);
    let rows = [vec![text(&long)]];

    let sheet = read(Format::Xlsx, written(Format::Xlsx, &["Text"], &rows));
    let kept = sheet.get_value((1, 0)).unwrap().get_string().unwrap();
    assert!(kept.ends_with("😀…"));
    assert_eq!(kept.encode_utf16().count(), 32_767);

    let sheet = read(Format::Ods, written(Format::Ods, &["Text"], &rows));
    assert_eq!(sheet.get_value((1, 0)).unwrap().get_string(), Some(long.as_str()));
}

#[test]
fn columns_go_past_the_letters() {
    let header: Vec<String> = (0..703).map(|column| format!("Column {column}")).collect();
    let header: Vec<&str> = header.iter().map(String::as_str).collect();
    let sheet = read(Format::Xlsx, written(Format::Xlsx, &header, &[]));

    assert_eq!(sheet.get_value((0, 26)), Some(&Data::String("Column 26".to_owned())));
    assert_eq!(sheet.get_value((0, 702)), Some(&Data::String("Column 702".to_owned())));
}

#[test]
fn an_open_document_writes_the_empty_cells_of_a_row_at_once() {
    let rows = [
        vec![
            text("First"),
            Cell::Empty,
            Cell::Empty,
            Cell::Empty,
            text("Fifth"),
            Cell::Empty,
            Cell::Empty,
        ],
        vec![Cell::Empty, Cell::Empty],
        vec![Cell::Empty, text("Second")],
    ];
    let file = written(Format::Ods, &["A", "B", "C", "D", "E", "F", "G"], &rows);
    let content = unpacked(file.clone(), "content.xml");
    let string = |text: &str| {
        format!(r#"<table:table-cell office:value-type="string"><text:p>{text}</text:p></table:table-cell>"#)
    };

    // Those that end a row are left out, but for the one a row has to have.
    assert!(content.ends_with(&format!(
        "<table:table-row>{}{}{}</table:table-row>\
         <table:table-row><table:table-cell/></table:table-row>\
         <table:table-row><table:table-cell/>{}</table:table-row>\
         </table:table></office:spreadsheet></office:body></office:document-content>",
        string("First"),
        r#"<table:table-cell table:number-columns-repeated="3"/>"#,
        string("Fifth"),
        string("Second"),
    )));

    let sheet = read(Format::Ods, file);
    let cell = |row, column| sheet.get_value((row, column)).unwrap();

    assert_eq!(cell(1, 0), &Data::String("First".to_owned()));
    assert_eq!(cell(1, 3), &Data::Empty);
    assert_eq!(cell(1, 4), &Data::String("Fifth".to_owned()));
    assert_eq!(cell(2, 0), &Data::Empty);
    assert_eq!(cell(3, 1), &Data::String("Second".to_owned()));
}

#[test]
fn a_sheet_has_as_many_rows_as_spreadsheets_open() {
    let mut writer = Writer::new(Format::Xlsx, "Answers", &[], Cursor::new(Vec::new())).unwrap();

    // The header is one of them.
    for _ in 1..MAX_ROWS {
        writer.row(&[]).unwrap();
    }

    assert!(matches!(writer.row(&[]), Err(WriteError::TooLarge)));
}
