//! Spreadsheets of one sheet, written a row at a time, so that a long one takes no more memory than
//! a short one. Nothing in them is ever read as a formula.

use std::borrow::Cow;
use std::fmt::Write as _;
use std::io::{self, BufWriter, Seek, Write};

use laravel::Enum;
use laravel::time::{Unit, civil};
use quick_xml::escape::escape;
use serde::{Deserialize, Serialize};
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipWriter};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum Format {
    Csv,
    Xlsx,
    Ods,
}

impl Format {
    pub fn extension(self) -> &'static str {
        match self {
            Format::Csv => "csv",
            Format::Xlsx => "xlsx",
            Format::Ods => "ods",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Cell {
    Empty,
    Text(String),
    Number(f64),
    Boolean(bool),
    Date(civil::Date),
    DateTime(civil::DateTime),
}

#[derive(Debug, thiserror::Error)]
pub enum WriteError {
    /// Excel and LibreOffice open no more than `MAX_ROWS`. A CSV has no such limit.
    #[error("the sheet has more rows than spreadsheets hold")]
    TooLarge,
    #[error(transparent)]
    Io(#[from] io::Error),
    #[error(transparent)]
    Zip(#[from] zip::result::ZipError),
    #[error(transparent)]
    Csv(#[from] csv::Error),
}

/// How many rows a sheet of an Excel or OpenDocument spreadsheet has at most, its header included.
pub const MAX_ROWS: u32 = 1_048_576;

/// What a sheet takes at most once it is unpacked. More would need the ZIP64 extensions, which
/// Excel doesn't read everywhere.
const MAX_UNPACKED: u64 = u32::MAX as u64;

/// How many UTF-16 units a cell of an Excel file has at most: Excel calls one with more damaged.
const MAX_XLSX_TEXT: usize = 32_767;

/// The first day Excel counts right: it takes 1900 for a leap year, and has no day before it.
const FIRST_XLSX_DATE: civil::Date = civil::date(1900, 3, 1);
/// The day Excel's days are counted from, for those from `FIRST_XLSX_DATE` on.
const XLSX_EPOCH: civil::Date = civil::date(1899, 12, 30);

/// Writes a spreadsheet to a file.
pub struct Writer<W: Write + Seek>(Sheet<W>);

enum Sheet<W: Write + Seek> {
    Csv(csv::Writer<BufWriter<W>>),
    Xlsx(Packed<W>),
    Ods(Packed<W>),
}

impl<W: Write + Seek> Writer<W> {
    /// Starts the spreadsheet with its header. The title names the sheet where the format has it
    /// named: it has at most 31 characters, and none of `[]:*?/\`.
    pub fn new(format: Format, title: &str, header: &[String], file: W) -> Result<Self, WriteError> {
        let file = BufWriter::new(file);

        Ok(Self(match format {
            Format::Csv => Sheet::Csv(csv_with(header, file)?),
            Format::Xlsx => Sheet::Xlsx(xlsx_with(title, header, file)?),
            Format::Ods => Sheet::Ods(ods_with(title, header, file)?),
        }))
    }

    pub fn row(&mut self, cells: &[Cell]) -> Result<(), WriteError> {
        match &mut self.0 {
            Sheet::Csv(csv) => Ok(csv.write_record(cells.iter().map(csv_cell))?),
            Sheet::Xlsx(sheet) => sheet.write_row(|xml, row| xlsx_row(xml, row, cells)),
            Sheet::Ods(sheet) => sheet.write_row(|xml, _| ods_row(xml, cells)),
        }
    }

    /// Ends the spreadsheet, and gives back its file with everything written to it.
    pub fn finish(self) -> Result<W, WriteError> {
        let file = match self.0 {
            Sheet::Csv(csv) => csv.into_inner().map_err(|error| error.into_error())?,
            Sheet::Xlsx(sheet) => sheet.finish("</sheetData></worksheet>")?,
            Sheet::Ods(sheet) => {
                sheet.finish("</table:table></office:spreadsheet></office:body></office:document-content>")?
            }
        };

        Ok(file.into_inner().map_err(|error| error.into_error())?)
    }
}

// CSV

/// The byte order mark has Excel read the file as UTF-8.
fn csv_with<W: Write>(header: &[String], mut file: BufWriter<W>) -> Result<csv::Writer<BufWriter<W>>, WriteError> {
    file.write_all("\u{feff}".as_bytes())?;

    let mut csv = csv::WriterBuilder::new()
        .terminator(csv::Terminator::CRLF)
        .from_writer(file);

    csv.write_record(header.iter().map(|text| disarmed(text)))?;

    Ok(csv)
}

fn csv_cell(cell: &Cell) -> String {
    match cell {
        Cell::Text(text) => disarmed(text),
        _ => plain(cell),
    }
}

/// The text with an apostrophe ahead of what a spreadsheet would read as a formula. That is at the
/// start of a cell, and also past a semicolon, a tab or the end of a line: where Excel expects
/// semicolons, as it does in French, it doesn't see the quotes of the cell and splits it there.
fn disarmed(text: &str) -> String {
    let mut disarmed = String::with_capacity(text.len());
    let mut starts_a_cell = true;

    for character in text.chars() {
        if starts_a_cell && matches!(character, '=' | '+' | '-' | '@' | '\t' | '\r') {
            disarmed.push('\'');
        }

        disarmed.push(character);
        // A quote is doubled once written, which reads as an empty text ahead of what follows it.
        starts_a_cell =
            matches!(character, ';' | '\t' | '\n' | '\r') || (starts_a_cell && matches!(character, '"' | ' '));
    }

    disarmed
}

/// The cell in a form that is the same in every language.
fn plain(cell: &Cell) -> String {
    match cell {
        Cell::Empty => String::new(),
        Cell::Text(text) => text.clone(),
        Cell::Number(number) => number.to_string(),
        Cell::Boolean(boolean) => boolean.to_string(),
        Cell::Date(date) => date.to_string(),
        Cell::DateTime(moment) => moment.to_string(),
    }
}

// What Excel and OpenDocument files share

/// The archive a spreadsheet is, whose last file is the sheet being written.
struct Packed<W: Write + Seek> {
    archive: ZipWriter<BufWriter<W>>,
    rows: u32,
    unpacked: u64,
    /// The row being written, which is packed in one go.
    row: String,
}

impl<W: Write + Seek> Packed<W> {
    fn new(archive: ZipWriter<BufWriter<W>>) -> Self {
        Self {
            archive,
            rows: 0,
            unpacked: 0,
            row: String::new(),
        }
    }

    /// Writes what the closure makes of the number of the row, from 1.
    fn write_row(&mut self, write: impl FnOnce(&mut String, u32)) -> Result<(), WriteError> {
        if self.rows == MAX_ROWS {
            return Err(WriteError::TooLarge);
        }

        self.rows += 1;
        self.row.clear();
        write(&mut self.row, self.rows);
        self.unpacked += self.row.len() as u64;

        // What surrounds the rows takes a few kilobytes.
        if self.unpacked > MAX_UNPACKED - 64 * 1024 {
            return Err(WriteError::TooLarge);
        }

        Ok(self.archive.write_all(self.row.as_bytes())?)
    }

    fn finish(mut self, end: &str) -> Result<BufWriter<W>, WriteError> {
        self.archive.write_all(end.as_bytes())?;

        Ok(self.archive.finish()?)
    }
}

fn add_file<W: Write + Seek>(archive: &mut ZipWriter<W>, name: &str, content: &str) -> Result<(), WriteError> {
    archive.start_file(name, SimpleFileOptions::default())?;

    Ok(archive.write_all(content.as_bytes())?)
}

/// The text without the characters XML can't have, even escaped, and with its lines ended the way
/// XML reads them.
fn readable(text: &str) -> Cow<'_, str> {
    let is_left_out =
        |character: char| matches!(character, '\0'..='\u{8}' | '\u{b}'..='\u{1f}' | '\u{fffe}' | '\u{ffff}');

    match text.contains(is_left_out) {
        true => text
            .replace("\r\n", "\n")
            .replace('\r', "\n")
            .replace(is_left_out, "")
            .into(),
        false => text.into(),
    }
}

// Excel

const XLSX_CONTENT_TYPES: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/xl/workbook.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml"/><Override PartName="/xl/styles.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.styles+xml"/><Override PartName="/xl/worksheets/sheet1.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml"/></Types>"#;

const XLSX_RELATIONSHIPS: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="xl/workbook.xml"/></Relationships>"#;

const XLSX_WORKBOOK_RELATIONSHIPS: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet" Target="worksheets/sheet1.xml"/><Relationship Id="rId2" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles" Target="styles.xml"/></Relationships>"#;

/// The styles a cell names by their place in `cellXfs`: none, then `XLSX_DATE`, `XLSX_DATE_TIME`
/// and `XLSX_HEADER`. The formats 14 and 22 write a date the way the reader's Excel does.
const XLSX_STYLES: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<styleSheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><fonts count="2"><font><sz val="11"/><name val="Calibri"/></font><font><b/><sz val="11"/><name val="Calibri"/></font></fonts><fills count="2"><fill><patternFill patternType="none"/></fill><fill><patternFill patternType="gray125"/></fill></fills><borders count="1"><border><left/><right/><top/><bottom/><diagonal/></border></borders><cellStyleXfs count="1"><xf numFmtId="0" fontId="0" fillId="0" borderId="0"/></cellStyleXfs><cellXfs count="4"><xf numFmtId="0" fontId="0" fillId="0" borderId="0" xfId="0"/><xf numFmtId="14" fontId="0" fillId="0" borderId="0" xfId="0" applyNumberFormat="1"/><xf numFmtId="22" fontId="0" fillId="0" borderId="0" xfId="0" applyNumberFormat="1"/><xf numFmtId="0" fontId="1" fillId="0" borderId="0" xfId="0" applyFont="1"/></cellXfs><cellStyles count="1"><cellStyle name="Normal" xfId="0" builtinId="0"/></cellStyles></styleSheet>"#;

const XLSX_DATE: u8 = 1;
const XLSX_DATE_TIME: u8 = 2;
const XLSX_HEADER: u8 = 3;

fn xlsx_with<W: Write + Seek>(title: &str, header: &[String], file: BufWriter<W>) -> Result<Packed<W>, WriteError> {
    let mut archive = ZipWriter::new(file);
    let workbook = format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<workbook xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><sheets><sheet name="{}" sheetId="1" r:id="rId1"/></sheets></workbook>"#,
        escape(title)
    );

    add_file(&mut archive, "[Content_Types].xml", XLSX_CONTENT_TYPES)?;
    add_file(&mut archive, "_rels/.rels", XLSX_RELATIONSHIPS)?;
    add_file(&mut archive, "xl/workbook.xml", &workbook)?;
    add_file(&mut archive, "xl/_rels/workbook.xml.rels", XLSX_WORKBOOK_RELATIONSHIPS)?;
    add_file(&mut archive, "xl/styles.xml", XLSX_STYLES)?;

    // The header stays in sight, and the columns are wide enough for a date, which Excel shows as
    // `####` otherwise.
    add_file(
        &mut archive,
        "xl/worksheets/sheet1.xml",
        &format!(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><sheetViews><sheetView workbookViewId="0"><pane ySplit="1" topLeftCell="A2" activePane="bottomLeft" state="frozen"/></sheetView></sheetViews><cols><col min="1" max="{}" width="20" customWidth="1"/></cols><sheetData>"#,
            header.len().max(1)
        ),
    )?;

    let mut sheet = Packed::new(archive);

    sheet.write_row(|xml, row| {
        push(xml, format_args!(r#"<row r="{row}">"#));
        for (column, text) in header.iter().enumerate() {
            xlsx_text(xml, &xlsx_place(column, row), Some(XLSX_HEADER), text);
        }
        xml.push_str("</row>");
    })?;

    Ok(sheet)
}

fn xlsx_row(xml: &mut String, row: u32, cells: &[Cell]) {
    push(xml, format_args!(r#"<row r="{row}">"#));

    for (column, cell) in cells.iter().enumerate() {
        let place = xlsx_place(column, row);

        match cell {
            Cell::Empty => {}
            Cell::Text(text) => xlsx_text(xml, &place, None, text),
            Cell::Number(number) => push(xml, format_args!(r#"<c r="{place}"><v>{number}</v></c>"#)),
            Cell::Boolean(boolean) => push(
                xml,
                format_args!(r#"<c r="{place}" t="b"><v>{}</v></c>"#, u8::from(*boolean)),
            ),
            Cell::Date(date) if *date >= FIRST_XLSX_DATE => push(
                xml,
                format_args!(r#"<c r="{place}" s="{XLSX_DATE}"><v>{}</v></c>"#, xlsx_day(*date)),
            ),
            Cell::DateTime(moment) if moment.date() >= FIRST_XLSX_DATE => push(
                xml,
                format_args!(
                    r#"<c r="{place}" s="{XLSX_DATE_TIME}"><v>{}</v></c>"#,
                    f64::from(xlsx_day(moment.date())) + day_fraction(moment.time())
                ),
            ),
            Cell::Date(_) | Cell::DateTime(_) => xlsx_text(xml, &place, None, &plain(cell)),
        }
    }

    xml.push_str("</row>");
}

fn xlsx_text(xml: &mut String, place: &str, style: Option<u8>, text: &str) {
    let text = readable(text);
    // Excel reads `_x000D_` as the character of that number: the underscore is written as one.
    let text = shortened(&text).replace("_x", "_x005F_x");
    let style = style.map(|style| format!(r#" s="{style}""#)).unwrap_or_default();

    push(
        xml,
        format_args!(
            r#"<c r="{place}"{style} t="inlineStr"><is><t xml:space="preserve">{}</t></is></c>"#,
            escape(text)
        ),
    );
}

/// The text as far as a cell of an Excel file holds it, ending with `…` when it is cut.
fn shortened(text: &str) -> Cow<'_, str> {
    if text.len() <= MAX_XLSX_TEXT || text.encode_utf16().count() <= MAX_XLSX_TEXT {
        return text.into();
    }

    let mut units = 0;
    let kept = text
        .char_indices()
        .find(|(_, character)| {
            units += character.len_utf16();
            units > MAX_XLSX_TEXT - 1
        })
        .map_or(text.len(), |(index, _)| index);

    format!("{}…", &text[..kept]).into()
}

/// Where a cell is, such as `AB12`.
fn xlsx_place(column: usize, row: u32) -> String {
    let mut letters = Vec::new();
    let mut left = column + 1;

    while left > 0 {
        letters.push(char::from(b'A' + ((left - 1) % 26) as u8));
        left = (left - 1) / 26;
    }

    let letters: String = letters.into_iter().rev().collect();

    format!("{letters}{row}")
}

fn xlsx_day(date: civil::Date) -> i32 {
    XLSX_EPOCH
        .until((Unit::Day, date))
        .expect("two dates are a number of days apart")
        .get_days()
}

fn day_fraction(time: civil::Time) -> f64 {
    let seconds = i32::from(time.hour()) * 3600 + i32::from(time.minute()) * 60 + i32::from(time.second());

    f64::from(seconds) / 86_400.0
}

// OpenDocument

const ODS_TYPE: &str = "application/vnd.oasis.opendocument.spreadsheet";

const ODS_MANIFEST: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<manifest:manifest xmlns:manifest="urn:oasis:names:tc:opendocument:xmlns:manifest:1.0" manifest:version="1.3"><manifest:file-entry manifest:full-path="/" manifest:version="1.3" manifest:media-type="application/vnd.oasis.opendocument.spreadsheet"/><manifest:file-entry manifest:full-path="content.xml" manifest:media-type="text/xml"/></manifest:manifest>"#;

/// The styles of the columns, whose width fits a date, of the cells and of the header.
const ODS_CONTENT: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<office:document-content xmlns:office="urn:oasis:names:tc:opendocument:xmlns:office:1.0" xmlns:table="urn:oasis:names:tc:opendocument:xmlns:table:1.0" xmlns:text="urn:oasis:names:tc:opendocument:xmlns:text:1.0" xmlns:style="urn:oasis:names:tc:opendocument:xmlns:style:1.0" xmlns:number="urn:oasis:names:tc:opendocument:xmlns:datastyle:1.0" xmlns:fo="urn:oasis:names:tc:opendocument:xmlns:xsl-fo-compatible:1.0" office:version="1.3"><office:automatic-styles><style:style style:name="column" style:family="table-column"><style:table-column-properties style:column-width="4cm"/></style:style><number:date-style style:name="day" number:automatic-order="true"><number:day number:style="long"/><number:text>/</number:text><number:month number:style="long"/><number:text>/</number:text><number:year number:style="long"/></number:date-style><number:date-style style:name="moment" number:automatic-order="true"><number:day number:style="long"/><number:text>/</number:text><number:month number:style="long"/><number:text>/</number:text><number:year number:style="long"/><number:text> </number:text><number:hours number:style="long"/><number:text>:</number:text><number:minutes number:style="long"/></number:date-style><style:style style:name="date" style:family="table-cell" style:data-style-name="day"/><style:style style:name="date-time" style:family="table-cell" style:data-style-name="moment"/><style:style style:name="header" style:family="table-cell"><style:text-properties fo:font-weight="bold"/></style:style></office:automatic-styles><office:body><office:spreadsheet>"#;

fn ods_with<W: Write + Seek>(title: &str, header: &[String], file: BufWriter<W>) -> Result<Packed<W>, WriteError> {
    let mut archive = ZipWriter::new(file);

    // The type comes first and as it is, for the file to be told by its first bytes.
    archive.start_file(
        "mimetype",
        SimpleFileOptions::default().compression_method(CompressionMethod::Stored),
    )?;
    archive.write_all(ODS_TYPE.as_bytes())?;
    add_file(&mut archive, "META-INF/manifest.xml", ODS_MANIFEST)?;
    add_file(&mut archive, "content.xml", ODS_CONTENT)?;

    write!(
        archive,
        r#"<table:table table:name="{}"><table:table-column table:style-name="column" table:number-columns-repeated="{}"/>"#,
        escape(title),
        header.len().max(1)
    )?;

    let mut sheet = Packed::new(archive);

    sheet.write_row(|xml, _| {
        xml.push_str("<table:table-row>");
        for text in header {
            xml.push_str(r#"<table:table-cell table:style-name="header" office:value-type="string">"#);
            ods_text(xml, text);
            xml.push_str("</table:table-cell>");
        }
        xml.push_str("</table:table-row>");
    })?;

    Ok(sheet)
}

/// The empty cells that a filled one follows are written as one, and those that end the row are
/// left out: the line of a row of a repetition is mostly empty, in as many columns as the sheet has.
fn ods_row(xml: &mut String, cells: &[Cell]) {
    xml.push_str("<table:table-row>");

    let mut empty = 0;

    for cell in cells {
        if *cell == Cell::Empty {
            empty += 1;
            continue;
        }

        match std::mem::take(&mut empty) {
            0 => {}
            1 => ods_cell(xml, &Cell::Empty),
            empty => push(
                xml,
                format_args!(r#"<table:table-cell table:number-columns-repeated="{empty}"/>"#),
            ),
        }

        ods_cell(xml, cell);
    }

    // A row has a cell at least.
    if empty == cells.len() {
        ods_cell(xml, &Cell::Empty);
    }

    xml.push_str("</table:table-row>");
}

fn ods_cell(xml: &mut String, cell: &Cell) {
    let value = plain(cell);

    match cell {
        Cell::Empty => return xml.push_str("<table:table-cell/>"),
        Cell::Text(_) => xml.push_str(r#"<table:table-cell office:value-type="string">"#),
        Cell::Number(_) => push(
            xml,
            format_args!(r#"<table:table-cell office:value-type="float" office:value="{value}">"#),
        ),
        Cell::Boolean(_) => push(
            xml,
            format_args!(r#"<table:table-cell office:value-type="boolean" office:boolean-value="{value}">"#),
        ),
        Cell::Date(_) => push(
            xml,
            format_args!(
                r#"<table:table-cell table:style-name="date" office:value-type="date" office:date-value="{value}">"#
            ),
        ),
        Cell::DateTime(_) => push(
            xml,
            format_args!(
                r#"<table:table-cell table:style-name="date-time" office:value-type="date" office:date-value="{value}">"#
            ),
        ),
    }

    ods_text(xml, &value);
    xml.push_str("</table:table-cell>");
}

/// The text, a paragraph for each of its lines. OpenDocument takes several spaces for one, and
/// none at either end of a line, unless they are written as elements.
fn ods_text(xml: &mut String, text: &str) {
    for line in readable(text).split('\n') {
        xml.push_str("<text:p>");

        let mut words = line.split(' ').peekable();

        while let Some(word) = words.next() {
            xml.push_str(&escape(word).replace('\t', "<text:tab/>"));

            if let Some(next) = words.peek() {
                match word.is_empty() || next.is_empty() {
                    true => xml.push_str("<text:s/>"),
                    false => xml.push(' '),
                }
            }
        }

        xml.push_str("</text:p>");
    }
}

fn push(xml: &mut String, arguments: std::fmt::Arguments<'_>) {
    xml.write_fmt(arguments).expect("a string can always be written to");
}
