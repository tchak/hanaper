//! How much room reading a spreadsheet takes. On its own, so that nothing else is counted: every
//! test of a file shares what the file allocates.

use std::alloc::{GlobalAlloc, Layout, System};
use std::io::Write;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError};

use app::models::{ReadError, Table};

/// Counts what is allocated, and the most that was at once.
struct Counted;

static ALLOCATED: AtomicUsize = AtomicUsize::new(0);
static MOST: AtomicUsize = AtomicUsize::new(0);

unsafe impl GlobalAlloc for Counted {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let allocated = ALLOCATED.fetch_add(layout.size(), Ordering::Relaxed) + layout.size();
        MOST.fetch_max(allocated, Ordering::Relaxed);

        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, pointer: *mut u8, layout: Layout) {
        ALLOCATED.fetch_sub(layout.size(), Ordering::Relaxed);

        unsafe { System.dealloc(pointer, layout) }
    }
}

#[global_allocator]
static ALLOCATOR: Counted = Counted;

/// An OpenDocument spreadsheet whose only sheet has the rows.
fn open_document(rows: &str) -> Vec<u8> {
    let content = format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<office:document-content xmlns:office="urn:oasis:names:tc:opendocument:xmlns:office:1.0"
    xmlns:table="urn:oasis:names:tc:opendocument:xmlns:table:1.0"
    xmlns:text="urn:oasis:names:tc:opendocument:xmlns:text:1.0">
<office:body><office:spreadsheet><table:table table:name="Towns">{rows}</table:table></office:spreadsheet></office:body>
</office:document-content>"#
    );

    packed(&[
        ("mimetype", "application/vnd.oasis.opendocument.spreadsheet"),
        ("content.xml", content.as_str()),
    ])
}

fn packed(files: &[(&str, &str)]) -> Vec<u8> {
    let mut archive = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));

    for (name, content) in files {
        archive
            .start_file(*name, zip::write::SimpleFileOptions::default())
            .expect("a file");
        archive.write_all(content.as_bytes()).expect("its content");
    }

    archive.finish().expect("an archive").into_inner()
}

/// The tests take turns, for each to count what it allocates alone: each takes its own before it
/// makes its file, which may take far more room than reading it is allowed.
static TURN: Mutex<()> = Mutex::new(());

fn turn() -> MutexGuard<'static, ()> {
    TURN.lock().unwrap_or_else(PoisonError::into_inner)
}

/// What the work gives, and the most room it took at once.
fn measured<T>(work: impl FnOnce() -> T) -> (T, usize) {
    let before = ALLOCATED.load(Ordering::Relaxed);
    MOST.store(before, Ordering::Relaxed);

    let result = work();

    (result, MOST.load(Ordering::Relaxed).saturating_sub(before))
}

#[test]
fn a_cell_takes_no_more_room_than_is_kept_of_it() {
    let _turn = turn();
    // A few kilobytes once packed: a cell of ten million spaces, which a hundred columns repeat.
    let spaces = r#"<text:s text:c="250"/>"#.repeat(40_000);
    let row = format!(
        r#"<table:table-row><table:table-cell table:number-columns-repeated="100"><text:p>Paris{spaces}&amp;{spaces}</text:p></table:table-cell></table:table-row>"#
    );
    let file = open_document(&row);

    assert!(file.len() < 16 * 1024);

    let (table, most) = measured(|| Table::first(&file, 6).expect("a table"));

    assert!(most < 8 * 1024 * 1024, "reading the file took {most} bytes");
    assert_eq!(table.width(), 100);
    assert!(table.rows().all(|cells| cells.iter().all(|cell| cell == "Paris")));
}

#[test]
fn nor_does_what_it_holds_without_showing_it() {
    let _turn = turn();
    let value = "A".repeat(4 * 1024 * 1024);
    let file = open_document(&format!(
        r#"<table:table-row><table:table-cell office:string-value="{value}" table:number-columns-repeated="100"/></table:table-row>"#
    ));

    let (table, most) = measured(|| Table::first(&file, 6).expect("a table"));

    assert!(most < 24 * 1024 * 1024, "reading the file took {most} bytes");
    assert_eq!(table.width(), 100);
}

#[test]
fn nor_do_the_styles_of_an_excel_file() {
    let _turn = turn();
    let long = "0".repeat(1024 * 1024);
    let formats = r#"<xf numFmtId="164" fontId="0"/>"#.repeat(1_000);

    for (format, font) in [(long.as_str(), "Arial"), ("0.00", long.as_str())] {
        let styles = format!(
            r#"<styleSheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main">
<numFmts><numFmt numFmtId="164" formatCode="{format}"/></numFmts>
<fonts><font><name val="{font}"/></font></fonts><cellXfs>{formats}</cellXfs></styleSheet>"#
        );
        let file = packed(&[("xl/workbook.xml", "<workbook/>"), ("xl/styles.xml", &styles)]);

        let (table, most) = measured(|| Table::first(&file, 6));

        assert_eq!(table, Err(ReadError::TooLarge));
        assert!(most < 8 * 1024 * 1024, "reading the file took {most} bytes");
    }
}

/// An Excel file with the parts, and the ones that tell where its workbook is.
fn excel(workbook: &str, parts: &[(&str, &str)]) -> Vec<u8> {
    let package = format!(
        r#"<Relationships><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="{workbook}"/></Relationships>"#
    );
    let sheets = r#"<Relationships><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet" Target="worksheets/sheet1.xml"/></Relationships>"#;
    let name = workbook.rsplit('/').next().expect("a name");

    packed(
        &[
            &[
                ("_rels/.rels", package.as_str()),
                (&format!("xl/_rels/{name}.rels"), sheets),
                ("xl/worksheets/sheet1.xml", "<worksheet><sheetData/></worksheet>"),
            ],
            parts,
        ]
        .concat(),
    )
}

#[test]
fn nor_do_the_strings_its_cells_share() {
    let _turn = turn();
    // Each takes five bytes of the file, and far more once it is read.
    let strings = format!("<sst>{}</sst>", "<si/>".repeat(12_000_000));
    let workbook = r#"<workbook><sheets><sheet name="Towns" r:id="rId1"/></sheets></workbook>"#;
    let file = excel(
        "xl/workbook.xml",
        &[("xl/workbook.xml", workbook), ("xl/sharedStrings.xml", &strings)],
    );

    assert!(file.len() < 512 * 1024);

    let (table, most) = measured(|| Table::first(&file, 6));

    assert_eq!(table, Err(ReadError::TooLarge));
    assert!(most < 8 * 1024 * 1024, "reading the file took {most} bytes");
}

#[test]
fn nor_do_its_sheets_wherever_it_lists_them() {
    let _turn = turn();
    let workbook = format!(
        "<workbook><sheets>{}</sheets></workbook>",
        r#"<sheet r:id="rId1"/>"#.repeat(3_000_000)
    );
    let file = excel(
        "xl/book.bin",
        &[("xl/workbook.xml", "<workbook/>"), ("xl/book.bin", &workbook)],
    );

    let (table, most) = measured(|| Table::first(&file, 6));

    assert_eq!(table, Err(ReadError::TooLarge));
    assert!(most < 8 * 1024 * 1024, "reading the file took {most} bytes");
}

#[test]
fn nor_do_fonts_fills_and_borders() {
    let _turn = turn();
    for part in ["font", "fill", "border"] {
        let styles = format!(
            "<styleSheet><{part}s>{}</{part}s></styleSheet>",
            format!("<{part}/>").repeat(800_000)
        );
        let workbook = r#"<workbook><sheets><sheet name="Towns" r:id="rId1"/></sheets></workbook>"#;
        let file = excel(
            "xl/workbook.xml",
            &[("xl/workbook.xml", workbook), ("xl/styles.xml", &styles)],
        );

        let (table, most) = measured(|| Table::first(&file, 6));

        assert_eq!(table, Err(ReadError::TooLarge));
        assert!(most < 8 * 1024 * 1024, "reading the file took {most} bytes");
    }
}

#[test]
fn a_file_unpacks_to_no_more_than_it_says() {
    let _turn = turn();
    let mut file = open_document(&"<table:table-row/>".repeat(50_000));
    let size = |file: &[u8], at: usize| u32::from_le_bytes(file[at..at + 4].try_into().expect("a size"));

    // The size of `content.xml`, ahead of the file and in the list the archive ends with.
    for (signature, offset, name) in [(b"PK\x03\x04", 22, 30), (b"PK\x01\x02", 24, 46)] {
        let at = (0..file.len())
            .find(|at| file[*at..].starts_with(signature) && file[at + name..].starts_with(b"content.xml"))
            .expect("the header of the content");

        assert!(size(&file, at + offset) > 500_000);
        file[at + offset..at + offset + 4].copy_from_slice(&600_u32.to_le_bytes());
    }

    assert_eq!(Table::first(&file, 6), Err(ReadError::Unreadable));
}
