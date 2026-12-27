use std::io::{BufReader, Cursor, Read};

use calamine::{DataRef, ExcelDateTime, Reader as _, Xlsx};
use laravel::time::{Span, civil};
use quick_xml::escape::{resolve_xml_entity, unescape};
use quick_xml::events::{BytesStart, Event};
use zip::ZipArchive;

use super::{ReadError, Table};
use crate::models::schema;

/// What a spreadsheet is at most once it is unpacked, and what is kept of its cells: a file
/// packs far more than it weighs.
const MAX_UNPACKED: usize = 64 * 1024 * 1024;

/// How much of a cell is kept: more than a label, a value or what a field is filled in from has,
/// so that one that is too long is still told to be.
const MAX_CELL: usize = schema::MAX_CELL + 50;

/// How many bytes of a cell are read: as many as the characters that are kept of it take at most.
const MAX_CELL_READ: usize = 4 * MAX_CELL;

/// What the styles of an Excel file are at most: how many bytes, how many formats of a cell, and how
/// many characters the name of a font or the format of a number has, which Excel holds to 255. Each
/// format of a cell is read with a copy of both.
const MAX_STYLES: u64 = 8 * 1024 * 1024;
const MAX_CELL_FORMATS: usize = 65_490;
const MAX_STYLE_NAME: usize = 255;

/// What an Excel file keeps at least one thing for once it is opened, before any cell is read, how
/// many of each it has at most, and whether only its styles have some: the strings its cells
/// share, of which a file of `MAX_UNPACKED` has no more cells to refer to, its sheets, its names,
/// and what its styles are made of.
const KEPT: [(&str, usize, bool); 9] = [
    ("si", 2_000_000, false),
    ("sheet", MAX_CELL_FORMATS, false),
    ("definedName", MAX_CELL_FORMATS, false),
    ("Relationship", MAX_CELL_FORMATS, false),
    ("xf", MAX_CELL_FORMATS, true),
    ("font", MAX_CELL_FORMATS, true),
    ("fill", MAX_CELL_FORMATS, true),
    ("border", MAX_CELL_FORMATS, true),
    ("numFmt", MAX_CELL_FORMATS, true),
];

/// What a part of an Excel file weighs at most for what it holds not to be counted.
const MAX_UNCOUNTED: u64 = 1024 * 1024;

const ODS: &[u8] = b"application/vnd.oasis.opendocument.spreadsheet";

type Row = (u64, Vec<String>);

/// Whether the file is packed the way spreadsheets are, rather than written as text.
pub(super) fn is_packed(bytes: &[u8]) -> bool {
    bytes.starts_with(b"PK\x03\x04")
}

/// The first rows of the first sheet of an Excel or OpenDocument spreadsheet that have
/// something in them, with their numbers in the sheet. The cells read as they are shown, as far
/// as the file tells: a date of an Excel file is written the same way whatever its format.
pub(super) fn rows(bytes: &[u8], limit: usize) -> Result<Vec<Row>, ReadError> {
    let mut archive = ZipArchive::new(Cursor::new(bytes)).map_err(|_| ReadError::Unreadable)?;

    // What a file says it unpacks to is as much as is read of it.
    let mut unpacked: u64 = 0;

    for index in 0..archive.len() {
        let file = archive.by_index_raw(index).map_err(|_| ReadError::Unreadable)?;

        unpacked = unpacked.saturating_add(file.size());
    }

    if unpacked > MAX_UNPACKED as u64 {
        return Err(ReadError::TooLarge);
    }

    let mut kind = Vec::new();

    if let Ok(mimetype) = archive.by_name("mimetype") {
        mimetype
            .take(ODS.len() as u64 + 1)
            .read_to_end(&mut kind)
            .map_err(|_| ReadError::Unreadable)?;
    }

    let mut rows = Rows::new(limit);

    if kind == ODS {
        let content = archive.by_name("content.xml").map_err(|_| ReadError::Unreadable)?;

        read_ods(BufReader::new(content), &mut rows)?;
    } else if archive.index_for_name("xl/workbook.xml").is_some() {
        check_parts(&mut archive)?;
        read_xlsx(bytes, &mut rows)?;
    } else {
        return Err(ReadError::NotATable);
    }

    Ok(rows.rows)
}

/// The rows of a sheet as they are read, a cell at a time, within what is kept of a sheet.
struct Rows {
    rows: Vec<Row>,
    limit: usize,
    /// How much more can be kept, counting the room each cell takes whatever it has.
    left: usize,
}

impl Rows {
    fn new(limit: usize) -> Self {
        Rows {
            rows: Vec::new(),
            limit,
            left: MAX_UNPACKED,
        }
    }

    /// Whether as many rows were read as were asked for, so that a cell of another is one too
    /// many.
    fn is_full_before(&self, row: u64) -> bool {
        self.rows.len() >= self.limit && self.rows.last().is_none_or(|(last, _)| *last != row)
    }

    /// Keeps a cell, given the number of its row in the sheet and its column from 0. The cells
    /// come in the order of the rows. One that has nothing makes no row.
    fn put(&mut self, row: u64, column: usize, text: &str) -> Result<(), ReadError> {
        let text = text.trim();

        if text.is_empty() || column >= Table::MAX_COLUMNS || self.is_full_before(row) {
            return Ok(());
        }

        match self.rows.last() {
            Some((last, _)) if *last > row => return Err(ReadError::Unreadable),
            Some((last, _)) if *last == row => (),
            _ => self.rows.push((row, Vec::new())),
        }

        let Some((_, cells)) = self.rows.last_mut() else {
            return Ok(());
        };
        // The database holds no null character, and neither does anything else that is sent.
        let text: String = text
            .chars()
            .filter(|character| *character != '\0')
            .take(MAX_CELL)
            .collect();
        let added = (column + 1).saturating_sub(cells.len());
        let room = added * size_of::<String>() + text.len();

        self.left = self.left.checked_sub(room).ok_or(ReadError::TooLarge)?;

        if cells.len() <= column {
            cells.resize(column + 1, String::new());
        }
        cells[column] = text;

        Ok(())
    }
}

/// Refuses an Excel file that would take far more room once it is opened than it does in the file:
/// a few bytes of it are enough for one of what is `KEPT`. The file says itself which of its parts
/// the workbook is, so every part of some weight is counted, whatever its name.
fn check_parts(archive: &mut ZipArchive<Cursor<&[u8]>>) -> Result<(), ReadError> {
    for index in 0..archive.len() {
        // What cannot be unpacked is not opened either.
        let Ok(part) = archive.by_index(index) else {
            continue;
        };
        let is_styles = part.name_raw().to_ascii_lowercase().ends_with(b"styles.xml");

        if is_styles && part.size() > MAX_STYLES {
            return Err(ReadError::TooLarge);
        }

        if !is_styles && part.size() <= MAX_UNCOUNTED {
            continue;
        }

        let mut xml = quick_xml::Reader::from_reader(BufReader::new(part));
        // As the part is opened, for what is counted to be what is kept.
        xml.config_mut().check_end_names = false;

        let mut buffer = Vec::new();
        let mut kept = [0; KEPT.len()];

        loop {
            buffer.clear();

            let (Event::Start(element) | Event::Empty(element)) = (match xml.read_event_into(&mut buffer) {
                // No more of a part is opened than is well formed.
                Ok(Event::Eof) | Err(_) => break,
                Ok(event) => event,
            }) else {
                continue;
            };
            let name = element.local_name();

            let kind = KEPT
                .iter()
                .position(|(kept, _, of_styles)| *kept == name.as_ref() && (is_styles || !of_styles));

            if let Some(kind) = kind {
                kept[kind] += 1;

                if kept[kind] > KEPT[kind].1 {
                    return Err(ReadError::TooLarge);
                }
            }

            let named = match name.as_ref() {
                "numFmt" if is_styles => Some("formatCode"),
                "name" if is_styles => Some("val"),
                _ => None,
            };
            let named = named.and_then(|name| element.try_get_attribute(name).ok().flatten());

            if let Some(named) = named {
                let named = unescape(&named.value).map_err(|_| ReadError::Unreadable)?;

                if named.chars().nth(MAX_STYLE_NAME).is_some() {
                    return Err(ReadError::TooLarge);
                }
            }
        }
    }

    Ok(())
}

fn read_xlsx(bytes: &[u8], rows: &mut Rows) -> Result<(), ReadError> {
    let mut workbook: Xlsx<_> = Xlsx::new(Cursor::new(bytes)).map_err(|_| ReadError::Unreadable)?;
    let sheet = workbook.sheet_names().into_iter().next().ok_or(ReadError::NoOptions)?;
    let mut cells = workbook
        .worksheet_cells_reader(&sheet)
        .map_err(|_| ReadError::Unreadable)?;

    while let Some((cell, style)) = cells.next_cell_with_style_id().map_err(|_| ReadError::Unreadable)? {
        let (row, column) = cell.get_position();
        let row = u64::from(row) + 1;

        if rows.is_full_before(row) {
            break;
        }

        if column as usize >= Table::MAX_COLUMNS {
            continue;
        }

        let format = cells.styles().get(style).and_then(|style| style.number_format.as_ref());
        let format = format.and_then(|format| Digits::of(&format.format_code));

        rows.put(row, column as usize, &shown(cell.get_value(), format))?;
    }

    Ok(())
}

/// A cell of an Excel file as text. `format` is how many digits it shows of a number, when its
/// format says no more than that.
fn shown(value: &DataRef<'_>, format: Option<Digits>) -> String {
    match (value, format) {
        (DataRef::Int(number), Some(digits)) => digits.show(*number as f64),
        (DataRef::Float(number), Some(digits)) => digits.show(*number),
        (DataRef::Float(number), None) => kept(*number).to_string(),
        _ => text(value),
    }
}

/// How many digits a cell shows of a number: `00000` has a code keep the zeros it starts with,
/// and `0.00` an amount its decimals. Excel holds both as numbers, and the file with them.
#[derive(Clone, Copy)]
struct Digits {
    whole: usize,
    decimals: usize,
}

impl Digits {
    /// Those of a format that is made of nothing else: one with separators, a unit, colours or
    /// a part for negative numbers is not gone by, and its numbers are read as they are held.
    fn of(format: &str) -> Option<Self> {
        let (whole, decimals) = format.split_once('.').unwrap_or((format, ""));
        let is_digits = |part: &str| part.bytes().all(|character| character == b'0');

        (!whole.is_empty() && format.len() <= 30 && is_digits(whole) && is_digits(decimals)).then_some(Self {
            whole: whole.len(),
            decimals: decimals.len(),
        })
    }

    fn show(self, number: f64) -> String {
        let Self { whole, decimals } = self;
        // Excel rounds a half up, on the number as it is written rather than as it is held.
        let scale = 10f64.powi(decimals as i32);
        let number = kept(number * scale).round() / scale;
        let width = whole + decimals + usize::from(decimals > 0) + usize::from(number.is_sign_negative());

        format!("{number:0width$.decimals$}")
    }
}

/// A number to the fifteen digits Excel keeps of one: what it held as 0.1 + 0.2 is 0.3.
fn kept(number: f64) -> f64 {
    format!("{number:.14e}").parse().unwrap_or(number)
}

/// A cell of an Excel file as text, a number as it is held.
fn text(value: &DataRef<'_>) -> String {
    match value {
        DataRef::String(text) | DataRef::DateTimeIso(text) | DataRef::DurationIso(text) => cut(text).to_owned(),
        // Which any number of cells may refer to.
        DataRef::SharedString(text) => cut(text).to_owned(),
        DataRef::Int(number) => number.to_string(),
        DataRef::Float(number) => number.to_string(),
        DataRef::Bool(true) => "TRUE".to_owned(),
        DataRef::Bool(false) => "FALSE".to_owned(),
        DataRef::DateTime(moment) => written(moment),
        DataRef::Error(_) | DataRef::Empty => String::new(),
    }
}

/// A date as `2026-12-16`, with its time when it has one, a time alone as `14:30`, and a
/// duration as `36:00`.
fn written(moment: &ExcelDateTime) -> String {
    if moment.is_duration() {
        return elapsed(moment.as_f64());
    }

    // Excel has no day before 1900, and LibreOffice counts back from the one its days start at.
    if moment.as_f64() < 0.0 {
        let days = moment.as_f64().floor() as i64;
        let days = Span::new().try_days(days);
        let date = days.and_then(|days| civil::date(1899, 12, 30).checked_add(days));

        return date.map(|date| date.to_string()).unwrap_or_default();
    }

    let (year, month, day, hour, minute, second, _) = moment.to_ymd_hms_milli();
    let date = format!("{year:04}-{month:02}-{day:02}");
    let time = match second {
        0 => format!("{hour:02}:{minute:02}"),
        _ => format!("{hour:02}:{minute:02}:{second:02}"),
    };

    if moment.as_f64() < 1.0 {
        time
    } else if (hour, minute, second) == (0, 0, 0) {
        date
    } else {
        format!("{date} {time}")
    }
}

/// A duration counted in days, as Excel shows it: in hours, however many days they make.
fn elapsed(days: f64) -> String {
    let seconds = (days * 86_400.0).round() as i64;
    let sign = if seconds < 0 { "-" } else { "" };
    let seconds = seconds.unsigned_abs();
    let (hours, minutes, seconds) = (seconds / 3_600, seconds / 60 % 60, seconds % 60);

    match seconds {
        0 => format!("{sign}{hours:02}:{minutes:02}"),
        _ => format!("{sign}{hours:02}:{minutes:02}:{seconds:02}"),
    }
}

/// A cell of an OpenDocument sheet as it is read: what it shows, and how many columns have it.
struct OdsCell {
    repeated: usize,
    text: String,
    paragraphs: usize,
    /// What the cell holds, for one that doesn't say how it is shown.
    value: Option<String>,
}

impl OdsCell {
    /// Whether what is read is what the cell shows, rather than what comes around it.
    fn is_shown(&self) -> bool {
        self.paragraphs > 0
    }

    fn has_room(&self) -> bool {
        self.text.len() < MAX_CELL_READ
    }

    /// Adds to what the cell shows, as far as a cell is read: a file may have a cell show far
    /// more than is kept of it, and as many columns the same.
    fn show(&mut self, text: &str) {
        let room = MAX_CELL_READ.saturating_sub(self.text.len());

        self.text.push_str(&text[..text.floor_char_boundary(room)]);
    }
}

/// What is read of a text that a cell holds.
fn cut(text: &str) -> &str {
    &text[..text.floor_char_boundary(MAX_CELL_READ)]
}

/// Reads the first sheet of the content of an OpenDocument spreadsheet. A row or a cell stands
/// for as many as it says it is repeated: those that have nothing are only counted.
fn read_ods(content: impl std::io::BufRead, rows: &mut Rows) -> Result<(), ReadError> {
    let mut xml = quick_xml::Reader::from_reader(content);
    xml.config_mut().expand_empty_elements = true;

    let mut buffer = Vec::new();
    let mut skipped = Vec::new();
    let mut row: u64 = 0;
    let mut row_repeated: u64 = 1;
    let mut row_cells: Vec<(usize, String)> = Vec::new();
    let mut column: usize = 0;
    let mut cell: Option<OdsCell> = None;
    let mut is_in_sheet = false;

    loop {
        buffer.clear();

        match xml.read_event_into(&mut buffer).map_err(|_| ReadError::Unreadable)? {
            // A sheet that is cut short may lack options that nothing would tell of.
            Event::Eof if is_in_sheet => return Err(ReadError::Unreadable),
            Event::Eof => break,
            Event::Start(start) => match (start.name().as_ref(), &mut cell) {
                ("table:table", _) => is_in_sheet = true,
                ("table:table-row", _) => {
                    row_repeated = repeated(&start, "table:number-rows-repeated")? as u64;
                    row_cells.clear();
                    column = 0;
                }
                ("table:table-cell" | "table:covered-table-cell", _) => {
                    cell = Some(OdsCell {
                        repeated: repeated(&start, "table:number-columns-repeated")?,
                        text: String::new(),
                        paragraphs: 0,
                        value: value(&start)?,
                    });
                }
                ("office:annotation", _) => {
                    xml.read_to_end_into(start.name(), &mut skipped)
                        .map_err(|_| ReadError::Unreadable)?;
                    skipped.clear();
                }
                ("text:p", Some(cell)) => {
                    if cell.paragraphs > 0 {
                        cell.show("\n");
                    }
                    cell.paragraphs += 1;
                }
                ("text:s", Some(cell)) => {
                    let spaces = repeated(&start, "text:c")?.min(MAX_CELL);

                    cell.show(&" ".repeat(spaces));
                }
                ("text:tab", Some(cell)) => cell.show(" "),
                ("text:line-break", Some(cell)) => cell.show("\n"),
                _ => (),
            },
            Event::Text(text) => {
                if let Some(cell) = cell.as_mut().filter(|cell| cell.is_shown() && cell.has_room()) {
                    cell.show(&text.xml10_content());
                }
            }
            Event::GeneralRef(reference) => {
                if let Some(cell) = cell.as_mut().filter(|cell| cell.is_shown()) {
                    match resolve_xml_entity(&reference) {
                        Some(resolved) => cell.show(resolved),
                        None => {
                            let character = reference.resolve_char_ref().map_err(|_| ReadError::Unreadable)?;

                            if let Some(character) = character {
                                cell.show(character.encode_utf8(&mut [0; 4]));
                            }
                        }
                    }
                }
            }
            Event::End(end) => match end.name().as_ref() {
                "table:table-cell" | "table:covered-table-cell" => {
                    if let Some(OdsCell {
                        repeated, text, value, ..
                    }) = cell.take()
                    {
                        // A row of blank cells has to be told from others here: `Rows::put` keeps
                        // none of them, and the row may be repeated without end.
                        let is_filled = |text: &String| !text.trim().is_empty();
                        let text = Some(text).filter(is_filled).or(value).filter(is_filled);

                        if let Some(text) = text {
                            let last = column.saturating_add(repeated).min(Table::MAX_COLUMNS);

                            row_cells.extend((column..last).map(|column| (column, text.clone())));
                        }

                        column = column.saturating_add(repeated);
                    }
                }
                "table:table-row" => {
                    for copy in 0..row_repeated {
                        let number = row.saturating_add(copy).saturating_add(1);

                        if row_cells.is_empty() || rows.is_full_before(number) {
                            break;
                        }

                        for (column, text) in &row_cells {
                            rows.put(number, *column, text)?;
                        }
                    }

                    row = row.saturating_add(row_repeated);

                    if rows.rows.len() >= rows.limit {
                        break;
                    }
                }
                // The first sheet is the one that is read.
                "table:table" => break,
                _ => (),
            },
            _ => (),
        }
    }

    Ok(())
}

/// How many times a row, a cell or a space stands for itself: once, unless it says otherwise.
fn repeated(element: &BytesStart<'_>, name: &str) -> Result<usize, ReadError> {
    let attribute = element.try_get_attribute(name).map_err(|_| ReadError::Unreadable)?;

    match attribute {
        Some(attribute) => attribute.value.parse().map_err(|_| ReadError::Unreadable),
        None => Ok(1),
    }
}

/// What a cell of an OpenDocument sheet holds, apart from how it shows it.
fn value(cell: &BytesStart<'_>) -> Result<Option<String>, ReadError> {
    for name in [
        "office:string-value",
        "office:value",
        "office:date-value",
        "office:time-value",
        "office:boolean-value",
    ] {
        let attribute = cell.try_get_attribute(name).map_err(|_| ReadError::Unreadable)?;

        if let Some(attribute) = attribute {
            let value = unescape(&attribute.value).map_err(|_| ReadError::Unreadable)?;

            // As many columns as the cell is repeated for each keep it.
            return Ok(Some(cut(value.trim()).to_owned()));
        }
    }

    Ok(None)
}
