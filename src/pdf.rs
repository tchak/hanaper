//! PDFs typeset by Typst, from a template of `resources/pdf/` and the data it lays out.

use std::sync::LazyLock;

use laravel::{lang, task};
use serde::Serialize;
use tokio::sync::Semaphore;
use typst::diag::{FileError, FileResult, SourceDiagnostic};
use typst::foundations::{Bytes, Datetime};
use typst::syntax::{FileId, RootedPath, Source, VirtualPath, VirtualRoot};
use typst::text::{Font, FontBook};
use typst::utils::LazyHash;
use typst::{Library, LibraryExt, World};
use typst_layout::PagedDocument;
use typst_pdf::{PdfOptions, PdfStandard, PdfStandards};

/// The template of a PDF: its Typst source, which reads what it lays out from `data.json`.
pub struct Template(&'static str);

impl Template {
    pub const APPLICATION: Template = Template(include_str!("../resources/pdf/application.typ"));
}

/// The fonts of the themes, of which a template picks the one of the theme it is rendered in, and
/// Noto Sans for what they lack: they only write the Latin script, and it writes Cyrillic and Greek.
static FONTS: LazyLock<Vec<Font>> = LazyLock::new(|| {
    let files: [&'static [u8]; 3] = [
        include_bytes!("../resources/pdf/fonts/InstrumentSans.ttf"),
        include_bytes!("../resources/pdf/fonts/PublicSans.ttf"),
        include_bytes!("../resources/pdf/fonts/NotoSans.ttf"),
    ];

    files
        .into_iter()
        .flat_map(|file| Font::iter(Bytes::new(file)))
        .collect()
});

static BOOK: LazyLock<LazyHash<FontBook>> = LazyLock::new(|| LazyHash::new(FontBook::from_fonts(FONTS.iter())));

static LIBRARY: LazyLock<LazyHash<Library>> = LazyLock::new(|| LazyHash::new(Library::default()));

/// The paths the template and its data are read at, the same for every PDF: Typst never forgets
/// the id of a path.
static MAIN: LazyLock<FileId> = LazyLock::new(|| file_id("/main.typ"));
static DATA: LazyLock<FileId> = LazyLock::new(|| file_id("/data.json"));

/// How many compilations what Typst memoized outlives, unused. The data of each PDF differs, so
/// little of it is of use to the next, while a large application leaves hundreds of megabytes.
const MEMOIZED_FOR: usize = 1;

/// How much data a PDF is typeset from at most, as JSON. Typesetting takes up to 400 MB of memory
/// for each megabyte of it, and a second or so. An application with thirty answers of 5,000
/// characters and a hundred rows of ten short ones is a quarter of it.
pub const MAX_DATA: usize = 1024 * 1024;

/// How many PDFs are typeset at once: the largest takes 400 MB of memory. The others wait.
static TYPESETTING: Semaphore = Semaphore::const_new(2);

/// Typesets the data with the template, on a thread of its own: the template only ever reads it
/// as JSON, so what the data says is never read as Typst. More than `MAX_DATA` of it is refused.
pub async fn render(template: Template, data: &impl Serialize) -> laravel::Result<Vec<u8>> {
    let data = serde_json::to_vec(data)?;

    if data.len() > MAX_DATA {
        return Err(laravel::abort_with(
            413,
            lang::get!("This document is too long to be made into a PDF."),
        ));
    }

    let turn = TYPESETTING.acquire().await.expect("the semaphore is never closed");

    task::spawn_blocking(move || {
        // Kept by the thread: it goes on typesetting when nobody waits for it any more.
        let _turn = turn;
        let pdf = typeset(template, data);

        typst::comemo::evict(MEMOIZED_FOR);

        pdf
    })
    .await?
}

fn typeset(template: Template, data: Vec<u8>) -> laravel::Result<Vec<u8>> {
    let world = Sandbox {
        main: Source::new(*MAIN, template.0.to_owned()),
        data: Bytes::new(data),
    };

    let document = typst::compile::<PagedDocument>(&world).output.map_err(failure)?;

    // PDF/UA-1, which a screen reader reads: Typst refuses to export what breaks it...
    let standards = PdfStandards::new(&[PdfStandard::Ua_1]).expect("PDF/UA-1 alone is a valid choice of standards");
    let options = PdfOptions {
        standards,
        ..PdfOptions::default()
    };

    typst_pdf::pdf(&document, &options).or_else(|errors| {
        // ... such as a character that the fonts lack, an emoji for one, which anyone can type. It
        // is drawn as a box then, as a PDF that is less accessible is better than none. Nothing
        // failed, so it is a warning. The errors quote the text, so they are left out of the log.
        tracing::warn!(
            places = errors.len(),
            "a PDF breaks PDF/UA-1, likely for characters its fonts lack"
        );

        typst_pdf::pdf(&document, &PdfOptions::default()).map_err(failure)
    })
}

/// What a template can reach: itself, its data, and the fonts. No other file, no
/// package, and no clock: the data says when the PDF was made.
struct Sandbox {
    main: Source,
    data: Bytes,
}

impl World for Sandbox {
    fn library(&self) -> &LazyHash<Library> {
        &LIBRARY
    }

    fn book(&self) -> &LazyHash<FontBook> {
        &BOOK
    }

    fn main(&self) -> FileId {
        self.main.id()
    }

    fn source(&self, id: FileId) -> FileResult<Source> {
        match id == self.main.id() {
            true => Ok(self.main.clone()),
            false => Err(FileError::AccessDenied),
        }
    }

    fn file(&self, id: FileId) -> FileResult<Bytes> {
        match id {
            id if id == *DATA => Ok(self.data.clone()),
            id if id == self.main.id() => Ok(Bytes::from_string(self.main.text().to_owned())),
            _ => Err(FileError::AccessDenied),
        }
    }

    fn font(&self, index: usize) -> Option<Font> {
        FONTS.get(index).cloned()
    }

    fn today(&self, _offset: Option<typst::foundations::Duration>) -> Option<Datetime> {
        None
    }
}

fn file_id(path: &str) -> FileId {
    RootedPath::new(
        VirtualRoot::Project,
        VirtualPath::new(path).expect("the path of a template's file is valid"),
    )
    .intern()
}

/// A template that fails to compile is a bug of ours: its errors are told as they are.
fn failure(errors: impl IntoIterator<Item = SourceDiagnostic>) -> laravel::Error {
    let messages: Vec<String> = errors.into_iter().map(|error| error.message.to_string()).collect();

    laravel::Error::msg(format!("the PDF could not be typeset: {}", messages.join("; ")))
}
