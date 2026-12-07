// SPDX-License-Identifier: Apache-2.0
//! The document a tool hands to the writer: a plain list of blocks, in reading order, as JSON (PDF-DOC-1, `specs/pdf/PDF-DOC-1.md`).
//! It says what each part is (a heading, a paragraph, a list, a picture, a table), never where it goes on the page: the writer lays
//! the pages out, so every tool gets the same tags, bookmarks and page numbers.

use serde::Deserialize;

/// A whole document.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Document {
    /// The format's name and revision: always "PDF-DOC-1".
    pub format: String,
    /// The title, which a PDF reader shows in its title bar (PDF/UA asks for one).
    pub title: String,
    /// The language of the text, as a BCP 47 tag such as "en" or "fr-CA".
    pub lang: String,
    /// Who made it, for the file's properties. Optional.
    #[serde(default)]
    pub author: Option<String>,
    /// The program that made the document, for the file's properties ("OpenStage Capture 1.2"). Optional.
    #[serde(default)]
    pub creator: Option<String>,
    #[serde(default)]
    pub page: PageSetup,
    /// The words at the top of each page, such as the book's title. None for no running header.
    #[serde(default)]
    pub header: Option<String>,
    /// The words at the bottom left of each page, beside the page number (revision 1.1). None for none.
    #[serde(default)]
    pub footer: Option<String>,
    /// Page numbers at the foot of each page.
    #[serde(default = "yes")]
    pub page_numbers: bool,
    /// The first page has no running header and no page number (a title page).
    #[serde(default)]
    pub bare_first_page: bool,
    /// The colour of headings, as "#RRGGBB". It must be dark enough on white for its size; the caller checks that. Default near-black.
    #[serde(default)]
    pub accent: Option<String>,
    pub blocks: Vec<Block>,
}

fn yes() -> bool {
    true
}

/// The paper and its margins, in points (1/72 inch).
#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PageSetup {
    pub width: f32,
    pub height: f32,
    pub margin: f32,
}

impl Default for PageSetup {
    /// A4 with 2 cm margins.
    fn default() -> Self {
        PageSetup { width: 595.28, height: 841.89, margin: 56.69 }
    }
}

/// One block, in reading order.
#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "kind", rename_all = "kebab-case", deny_unknown_fields)]
pub enum Block {
    /// The document's own title, in large type (tagged as a paragraph, since PDF 1.7 has no title tag; the file's title is in its
    /// properties).
    Title { runs: Vec<Run> },
    /// A heading, level 1 to 6. `id` lets links and contents entries go to it; every heading becomes a bookmark.
    Heading {
        level: u8,
        runs: Vec<Run>,
        #[serde(default)]
        id: Option<String>,
        /// Start a new page before it.
        #[serde(default)]
        new_page: bool,
    },
    Paragraph {
        runs: Vec<Run>,
        #[serde(default)]
        id: Option<String>,
    },
    /// A numbered or bulleted list. Each item is a list of blocks (usually one paragraph).
    List {
        ordered: bool,
        #[serde(default = "one")]
        start: u32,
        items: Vec<Vec<Block>>,
    },
    /// A picture. `src` names a picture the caller supplies (PNG or JPEG). `alt` says what it shows; a decorative picture has none and
    /// is left out of what a screen reader reads.
    Figure {
        src: String,
        #[serde(default)]
        alt: Option<String>,
        #[serde(default)]
        decorative: bool,
        /// How wide to show it, in points; it never grows past the text's width or its own size at 96 pixels to the inch.
        #[serde(default)]
        width: Option<f32>,
        #[serde(default)]
        caption: Option<Vec<Run>>,
    },
    /// A table. The first `header_rows` rows are column headers. Each cell is a list of runs.
    Table {
        #[serde(default = "one_usize")]
        header_rows: usize,
        rows: Vec<Vec<Vec<Run>>>,
        #[serde(default)]
        caption: Option<Vec<Run>>,
    },
    /// A box set apart from the text (a note, a tip, a warning), with its kind said in words first ("Note"), so it is never told by
    /// colour alone.
    Callout { label: String, blocks: Vec<Block> },
    /// Lines of code or other text to be kept as written.
    Code { text: String },
    /// A list of contents. Each entry links to a heading's `id`, and the writer puts in the page it is on.
    Contents { title: String, entries: Vec<ContentsEntry> },
    /// Start a new page.
    PageBreak {},
}

fn one() -> u32 {
    1
}
fn one_usize() -> usize {
    1
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ContentsEntry {
    /// The `id` of the heading it goes to.
    pub target: String,
    pub words: String,
    /// 1 for a top-level entry, 2 under it, and so on; it sets the indent.
    #[serde(default = "one_u8")]
    pub level: u8,
}

fn one_u8() -> u8 {
    1
}

/// A stretch of text in one style.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Run {
    pub text: String,
    #[serde(default)]
    pub bold: bool,
    #[serde(default)]
    pub italic: bool,
    /// A name of something on the screen, a key or code, set apart in its own tag.
    #[serde(default)]
    pub code: bool,
    /// Where it goes: "https://..." or "mailto:..." for a web address, "#id" for a heading or paragraph in this document.
    #[serde(default)]
    pub link: Option<String>,
}

impl Run {
    pub fn plain(text: &str) -> Run {
        Run { text: text.to_string(), ..Run::default() }
    }
}

/// The plain words of some runs, for a bookmark or a tag's title.
pub fn words(runs: &[Run]) -> String {
    runs.iter().map(|r| r.text.as_str()).collect::<String>().split_whitespace().collect::<Vec<_>>().join(" ")
}
