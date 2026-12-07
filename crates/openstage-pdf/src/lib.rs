// SPDX-License-Identifier: Apache-2.0
//! # openstage-pdf
//!
//! The suite's PDF writer. A tool hands it a document as a plain list of blocks (headings, paragraphs, lists, pictures, tables,
//! callouts, code and a list of contents; the format is PDF-DOC-1, `specs/pdf/PDF-DOC-1.md`) and gets back a PDF that is meant to
//! meet PDF/UA-1:
//!
//! - every heading, paragraph, list, picture, table and link is tagged, in reading order, and the running header, the page numbers
//!   and the boxes drawn behind text are marked as artifacts, so a screen reader reads the text and nothing else;
//! - every picture has its description (a decorative one is an artifact); every table's header cells say which columns they head;
//! - the language and the title are set, and the title is what a reader shows;
//! - every heading is a bookmark, every contents entry links to its page and shows the page number;
//! - the fonts (Source Sans 3) are embedded, with every character mapped to its Unicode value, so text can be searched and copied.
//!
//! krilla (MIT or Apache-2.0) writes the file and checks the PDF/UA-1 rules it can check while writing; an outside check (veraPDF)
//! confirms the rest. Nothing here needs a screen, a browser or the network, so it runs the same on Windows, a Mac and Linux.

mod fonts;
mod lines;
pub mod model;

use std::collections::HashMap;
use std::num::NonZeroU16;

use krilla::action::{Action, LinkAction};
use krilla::annotation::{Annotation, LinkAnnotation, Target};
use krilla::color::rgb;
use krilla::configure::{ConfigurationBuilder, Validator};
use krilla::destination::{Destination, XyzDestination};
use krilla::geom::{PathBuilder, Point, Rect, Size, Transform};
use krilla::image::Image;
use krilla::metadata::Metadata;
use krilla::num::NormalizedF32;
use krilla::outline::{Outline, OutlineNode};
use krilla::page::PageSettings;
use krilla::paint::{Fill, FillRule};
use krilla::tagging::{Artifact, ArtifactType, BBox, ContentTag, Identifier, ListNumbering, SpanTag, Tag, TableHeaderScope, TagGroup, TagKind, TagTree};
use krilla::text::TextDirection;
use krilla::{Document as PdfDocument, SerializeSettings};

use fonts::Style;
pub use model::{Block, ContentsEntry, Document, PageSetup, Run};

/// The format this writer reads.
pub const FORMAT: &str = "PDF-DOC-1";

/// What the writer made.
#[derive(Debug)]
pub struct Written {
    pub pdf: Vec<u8>,
    pub pages: usize,
    /// Things the caller should tell the author: a picture that could not be read, characters the built-in font cannot show.
    pub notes: Vec<String>,
}

/// Reads a document from its JSON and writes the PDF. `pictures` gives the bytes of a picture by its `src`.
pub fn write_json(json: &str, pictures: &dyn Fn(&str) -> Option<Vec<u8>>) -> Result<Written, String> {
    let doc: Document = serde_json::from_str(json).map_err(|e| format!("The document could not be read: {e}"))?;
    write(&doc, pictures)
}

/// Writes the PDF for a document. `pictures` gives the bytes of a picture by its `src`.
pub fn write(doc: &Document, pictures: &dyn Fn(&str) -> Option<Vec<u8>>) -> Result<Written, String> {
    if doc.format != FORMAT {
        return Err(format!("This writer reads {FORMAT} documents, and this one says it is \"{}\".", doc.format));
    }
    if doc.title.trim().is_empty() {
        return Err("The document has no title, and an accessible PDF needs one.".into());
    }
    if doc.lang.trim().is_empty() {
        return Err("The document does not say its language, and an accessible PDF needs it.".into());
    }
    let p = doc.page;
    if !(p.width > 2.0 * p.margin + 72.0 && p.height > 2.0 * p.margin + 144.0 && p.margin >= 18.0) {
        return Err("The page is too small for its margins.".into());
    }
    let mut images = Pictures::default();
    images.load(&doc.blocks, pictures);
    // Laid out once to learn the page of every heading, then again with those pages in the contents. The page numbers sit in a
    // column of their own, so the second pass breaks the pages in the same places.
    let first = Flow::run(doc, &images, None);
    let pages: HashMap<String, usize> = first.anchors.iter().map(|(k, (page, _))| (k.clone(), *page)).collect();
    let flow = Flow::run(doc, &images, Some(&pages));
    let mut notes = images.notes.clone();
    notes.extend(flow.notes.iter().cloned());
    let count = flow.pages.len();
    let pdf = render(doc, flow)?;
    Ok(Written { pdf, pages: count, notes })
}

// ---- Sizes and colours ---------------------------------------------------------------------------------------------------

const BODY: f32 = 11.0;
const LEADING: f32 = 1.4;
const SMALL: f32 = 9.0;
const PARA_GAP: f32 = 7.0;
const INDENT: f32 = 20.0;
const TEXT: [u8; 3] = [0x1A, 0x1A, 0x1A];
/// Grey for the header, the page numbers and captions: 7.4 to 1 on white.
const MUTED: [u8; 3] = [0x4D, 0x4D, 0x4D];
const SHADE: [u8; 3] = [0xF1, 0xF3, 0xF6];
/// Table rules: 4.5 to 1 on white, so the grid can be seen.
const RULE: [u8; 3] = [0x76, 0x76, 0x76];
const NUMBER_COLUMN: f32 = 40.0;

fn heading_size(level: u8) -> f32 {
    match level {
        1 => 22.0,
        2 => 17.0,
        3 => 14.0,
        4 => 12.5,
        _ => 11.5,
    }
}

fn parse_colour(s: &Option<String>) -> [u8; 3] {
    let Some(s) = s else { return TEXT };
    let h = s.trim().trim_start_matches('#');
    if h.len() != 6 {
        return TEXT;
    }
    let byte = |i: usize| u8::from_str_radix(&h[i..i + 2], 16).ok();
    match (byte(0), byte(2), byte(4)) {
        (Some(r), Some(g), Some(b)) => [r, g, b],
        _ => TEXT,
    }
}

// ---- Pictures ------------------------------------------------------------------------------------------------------------

#[derive(Default)]
struct Pictures {
    by_src: HashMap<String, Image>,
    notes: Vec<String>,
}

impl Pictures {
    fn load(&mut self, blocks: &[Block], get: &dyn Fn(&str) -> Option<Vec<u8>>) {
        for b in blocks {
            match b {
                Block::Figure { src, .. } if !self.by_src.contains_key(src) => match get(src) {
                    None => self.notes.push(format!("The picture {src} was not found, so it is not in the PDF.")),
                    Some(bytes) => {
                        let data: krilla::Data = std::sync::Arc::new(bytes.clone()).into();
                        let image = if bytes.starts_with(&[0x89, b'P', b'N', b'G']) {
                            Image::from_png(data, true)
                        } else if bytes.starts_with(&[0xFF, 0xD8]) {
                            Image::from_jpeg(data, true)
                        } else {
                            Err("not a PNG or JPEG picture".into())
                        };
                        match image {
                            Ok(i) => {
                                self.by_src.insert(src.clone(), i);
                            }
                            Err(e) => self.notes.push(format!("The picture {src} could not be read ({e}), so it is not in the PDF.")),
                        }
                    }
                },
                Block::List { items, .. } => items.iter().for_each(|i| self.load(i, get)),
                Block::Callout { blocks, .. } => self.load(blocks, get),
                _ => {}
            }
        }
    }
}

// ---- Laying out the pages ------------------------------------------------------------------------------------------------

type NodeId = usize;

enum Child {
    Node(NodeId),
    Content(Identifier),
}

struct Node {
    tag: TagKind,
    children: Vec<Child>,
    /// For a link: its words, said by the link annotation.
    words: String,
}

#[derive(Clone)]
enum LinkTo {
    Url(String),
    Anchor(String),
}

enum Draw {
    Text { x: f32, baseline: f32, text: String, style: Style, size: f32, colour: [u8; 3], node: NodeId, link: Option<(LinkTo, NodeId)>, width: f32 },
    /// An artifact: a box drawn behind text, or a table's rule.
    Fill { rect: Rect, colour: [u8; 3] },
    Image { rect: Rect, image: Image, node: Option<NodeId> },
}

struct Flow<'a> {
    doc: &'a Document,
    pictures: &'a Pictures,
    contents_pages: Option<&'a HashMap<String, usize>>,
    pages: Vec<Vec<Draw>>,
    y: f32,
    nodes: Vec<Node>,
    roots: Vec<NodeId>,
    anchors: HashMap<String, (usize, f32)>,
    headings: Vec<(u8, String, usize, f32)>,
    notes: Vec<String>,
    heading_colour: [u8; 3],
}

impl<'a> Flow<'a> {
    fn run(doc: &'a Document, pictures: &'a Pictures, contents_pages: Option<&'a HashMap<String, usize>>) -> Flow<'a> {
        let mut f = Flow {
            doc,
            pictures,
            contents_pages,
            pages: vec![Vec::new()],
            y: doc.page.margin,
            nodes: Vec::new(),
            roots: Vec::new(),
            anchors: HashMap::new(),
            headings: Vec::new(),
            notes: Vec::new(),
            heading_colour: parse_colour(&doc.accent),
        };
        let missing: String = {
            let mut seen = Vec::new();
            collect_text(&doc.blocks, &mut |t: &str| {
                for c in t.chars() {
                    if !fonts::covers(c) && !seen.contains(&c) {
                        seen.push(c);
                    }
                }
            });
            seen.into_iter().take(12).collect()
        };
        if !missing.is_empty() {
            f.notes.push(format!("Some characters cannot be shown by the PDF's font and will look like empty boxes, though a screen reader still reads them: {missing}"));
        }
        let left = doc.page.margin;
        let width = doc.page.width - 2.0 * doc.page.margin;
        for b in &doc.blocks {
            f.block(b, None, left, width);
        }
        f
    }

    fn top(&self) -> f32 {
        self.doc.page.margin
    }
    fn bottom(&self) -> f32 {
        self.doc.page.height - self.doc.page.margin
    }
    fn page(&self) -> usize {
        self.pages.len() - 1
    }
    fn new_page(&mut self) {
        self.pages.push(Vec::new());
        self.y = self.top();
    }
    /// Starts a new page if `height` more does not fit, unless this page is still empty.
    fn ensure(&mut self, height: f32) {
        if self.y + height > self.bottom() && self.y > self.top() + 0.5 {
            self.new_page();
        }
    }
    fn draw(&mut self, d: Draw) {
        self.pages.last_mut().expect("a page").push(d);
    }

    fn node(&mut self, tag: impl Into<TagKind>, parent: Option<NodeId>) -> NodeId {
        let id = self.nodes.len();
        self.nodes.push(Node { tag: tag.into(), children: Vec::new(), words: String::new() });
        match parent {
            Some(p) => self.nodes[p].children.push(Child::Node(id)),
            None => self.roots.push(id),
        }
        id
    }

    /// Lays out runs of text, line by line, breaking pages between lines. Links and code marks get their own tags inside `node`.
    #[allow(clippy::too_many_arguments)]
    fn text(&mut self, runs: &[Run], base: Style, size: f32, colour: [u8; 3], node: NodeId, x: f32, width: f32) {
        let line_height = size * LEADING;
        let ascent = fonts::ascent(base, size);
        let mut inner: HashMap<usize, NodeId> = HashMap::new();
        for line in lines::break_lines(runs, base, size, width) {
            self.ensure(line_height);
            let baseline = self.y + ascent + (line_height - size * 1.2) / 2.0;
            for frag in line.frags {
                let run = &runs[frag.run];
                let link = run.link.as_ref().map(|l| if let Some(a) = l.strip_prefix('#') { LinkTo::Anchor(a.to_string()) } else { LinkTo::Url(l.clone()) });
                let (into, link_node) = match (&link, run.code) {
                    (Some(_), _) => {
                        let ln = *inner.entry(frag.run).or_insert_with(|| {
                            let id = self.node(Tag::Link, Some(node));
                            self.nodes[id].words = model::words(std::slice::from_ref(run));
                            id
                        });
                        (ln, Some(ln))
                    }
                    (None, true) => (*inner.entry(frag.run).or_insert_with(|| self.node(Tag::Code, Some(node))), None),
                    (None, false) => (node, None),
                };
                let link = link.zip(link_node);
                let colour = if link.is_some() { [0x0B, 0x4F, 0x9C] } else { colour };
                self.draw(Draw::Text { x: x + frag.x, baseline, text: frag.text, style: frag.style, size, colour, node: into, link, width: frag.width });
            }
            self.y += line_height;
        }
    }

    fn mark_anchor(&mut self, id: &Option<String>) {
        if let Some(id) = id {
            let at = (self.page(), self.y);
            self.anchors.insert(id.clone(), at);
        }
    }

    fn block(&mut self, b: &Block, parent: Option<NodeId>, x: f32, width: f32) {
        match b {
            Block::Title { runs } => {
                let size = 28.0;
                self.ensure(size * LEADING * 2.0);
                let n = self.node(Tag::P, parent);
                self.text(runs, Style::BOLD, size, self.heading_colour, n, x, width);
                self.y += size * 0.8;
            }
            Block::Heading { level, runs, id, new_page } => {
                let level = (*level).clamp(1, 6);
                let size = heading_size(level);
                if *new_page && self.y > self.top() + 0.5 {
                    self.new_page();
                }
                if self.y > self.top() + 0.5 {
                    self.y += size * 0.9;
                }
                // A heading is never left alone at the foot of a page: room for it and three lines of what follows.
                self.ensure(size * LEADING * 2.0 + BODY * LEADING * 3.0);
                if self.y > self.bottom() {
                    self.new_page();
                }
                let words = model::words(runs);
                let n = self.node(Tag::Hn(NonZeroU16::new(level as u16).expect("1 to 6"), Some(words.clone())), parent);
                self.mark_anchor(id);
                self.headings.push((level, words, self.page(), self.y));
                self.text(runs, Style::BOLD, size, self.heading_colour, n, x, width);
                self.y += size * 0.35;
            }
            Block::Paragraph { runs, id } => {
                self.mark_anchor(id);
                let n = self.node(Tag::P, parent);
                self.text(runs, Style::PLAIN, BODY, TEXT, n, x, width);
                self.y += PARA_GAP;
            }
            Block::List { ordered, start, items } => {
                let numbering = if *ordered { ListNumbering::Decimal } else { ListNumbering::Disc };
                let list = self.node(Tag::L(numbering), parent);
                for (i, item) in items.iter().enumerate() {
                    let li = self.node(Tag::LI, Some(list));
                    let label = if *ordered { format!("{}.", *start as usize + i) } else { "\u{2022}".to_string() };
                    self.ensure(BODY * LEADING);
                    let lbl = self.node(Tag::Lbl, Some(li));
                    let label_x = x + INDENT - fonts::width(Style::PLAIN, BODY, &label) - 6.0;
                    let at = self.y;
                    self.text(&[Run::plain(&label)], Style::PLAIN, BODY, TEXT, lbl, label_x.max(x), INDENT);
                    self.y = at;
                    let body = self.node(Tag::LBody, Some(li));
                    for (k, inner) in item.iter().enumerate() {
                        self.block(inner, Some(body), x + INDENT, width - INDENT);
                        if k + 1 == item.len() {
                            self.y -= PARA_GAP * 0.6;
                        }
                    }
                }
                self.y += PARA_GAP;
            }
            Block::Figure { src, alt, decorative, width: wanted, caption } => self.figure(src, alt, *decorative, *wanted, caption, parent, x, width),
            Block::Table { header_rows, rows, caption } => self.table(*header_rows, rows, caption, parent, x, width),
            Block::Callout { label, blocks } => {
                let div = self.node(Tag::Div, parent);
                let pad = 10.0;
                let start_page = self.page();
                self.ensure(BODY * LEADING * 3.0);
                let top = self.y;
                let first = self.pages.last().map(|p| p.len()).unwrap_or(0);
                self.y += pad;
                let p = self.node(Tag::P, Some(div));
                self.text(&[Run { text: label.clone(), bold: true, ..Run::default() }], Style::BOLD, BODY, self.heading_colour, p, x + pad + 4.0, width - 2.0 * pad - 4.0);
                self.y += 2.0;
                for inner in blocks {
                    self.block(inner, Some(div), x + pad + 4.0, width - 2.0 * pad - 4.0);
                }
                self.y += pad - PARA_GAP;
                // The shaded box and its bar, behind the text, on the page it started on if it did not break; one box a page if it did.
                let bar = self.heading_colour;
                if self.page() == start_page {
                    let rect = Rect::from_xywh(x, top, width, self.y - top);
                    let bar_rect = Rect::from_xywh(x, top, 4.0, self.y - top);
                    let page = self.pages.last_mut().expect("a page");
                    if let Some(r) = rect {
                        page.insert(first, Draw::Fill { rect: r, colour: SHADE });
                    }
                    if let Some(r) = bar_rect {
                        page.insert(first + 1, Draw::Fill { rect: r, colour: bar });
                    }
                } else {
                    for pi in start_page..=self.page() {
                        let from = if pi == start_page { top } else { self.top() };
                        let to = if pi == self.page() { self.y } else { self.bottom() };
                        let at = if pi == start_page { first } else { 0 };
                        if let Some(r) = Rect::from_xywh(x, from, 4.0, to - from) {
                            self.pages[pi].insert(at, Draw::Fill { rect: r, colour: bar });
                        }
                    }
                }
                self.y += PARA_GAP;
            }
            Block::Code { text } => {
                let p = self.node(Tag::P, parent);
                let code = self.node(Tag::Code, Some(p));
                let pad = 6.0;
                self.ensure(BODY * LEADING + 2.0 * pad);
                let top = self.y;
                let first = self.pages.last().map(|p| p.len()).unwrap_or(0);
                let start_page = self.page();
                self.y += pad;
                self.text(&[Run::plain(text)], Style::PLAIN, BODY - 1.0, TEXT, code, x + pad, width - 2.0 * pad);
                self.y += pad;
                if self.page() == start_page {
                    if let Some(r) = Rect::from_xywh(x, top, width, self.y - top) {
                        self.pages[start_page].insert(first, Draw::Fill { rect: r, colour: SHADE });
                    }
                }
                self.y += PARA_GAP;
            }
            Block::Contents { title, entries } => {
                let size = heading_size(1);
                if self.y > self.top() + 0.5 {
                    self.y += size * 0.9;
                }
                self.ensure(size * LEADING * 3.0);
                let h = self.node(Tag::Hn(NonZeroU16::MIN, Some(title.clone())), parent);
                self.headings.push((1, title.clone(), self.page(), self.y));
                self.text(&[Run::plain(title)], Style::BOLD, size, self.heading_colour, h, x, width);
                self.y += size * 0.35;
                let toc = self.node(Tag::TOC, parent);
                for e in entries {
                    let indent = (e.level.clamp(1, 6) as f32 - 1.0) * INDENT;
                    let item = self.node(Tag::TOCI, Some(toc));
                    let link = self.node(Tag::Link, Some(item));
                    let number = match self.contents_pages.and_then(|m| m.get(&e.target)) {
                        Some(p) => (p + 1).to_string(),
                        None if self.contents_pages.is_some() => String::new(),
                        None => "000".into(),
                    };
                    if self.contents_pages.is_some() && number.is_empty() {
                        self.notes.push(format!("The contents entry \"{}\" goes to a part that is not in the document, so it has no page number.", e.words));
                    }
                    self.nodes[link].words = if number.is_empty() { e.words.clone() } else { format!("{}, page {number}", e.words) };
                    let runs = [Run { text: format!("{} ", e.words), link: Some(format!("#{}", e.target)), ..Run::default() }];
                    // The words, then the page number in its own column at the right, on the entry's last line.
                    let text_width = width - indent - NUMBER_COLUMN;
                    let style = if e.level <= 1 { Style::BOLD } else { Style::PLAIN };
                    let lines = lines::break_lines(&runs, style, BODY, text_width);
                    let line_height = BODY * LEADING;
                    self.ensure(line_height * lines.len() as f32);
                    let ascent = fonts::ascent(style, BODY);
                    for (li, line) in lines.iter().enumerate() {
                        self.ensure(line_height);
                        let baseline = self.y + ascent + (line_height - BODY * 1.2) / 2.0;
                        for frag in &line.frags {
                            let to = Some((LinkTo::Anchor(e.target.clone()), link));
                            self.draw(Draw::Text { x: x + indent + frag.x, baseline, text: frag.text.clone(), style: frag.style, size: BODY, colour: TEXT, node: link, link: to, width: frag.width });
                        }
                        if li + 1 == lines.len() && !number.is_empty() {
                            let w = fonts::width(Style::PLAIN, BODY, &number);
                            let to = Some((LinkTo::Anchor(e.target.clone()), link));
                            self.draw(Draw::Text { x: x + width - w, baseline, text: number.clone(), style: Style::PLAIN, size: BODY, colour: TEXT, node: link, link: to, width: w });
                        }
                        self.y += line_height;
                    }
                    self.y += 2.0;
                }
                self.y += PARA_GAP;
            }
            Block::PageBreak {} => {
                if self.y > self.top() + 0.5 {
                    self.new_page();
                }
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn figure(&mut self, src: &str, alt: &Option<String>, decorative: bool, wanted: Option<f32>, caption: &Option<Vec<Run>>, parent: Option<NodeId>, x: f32, width: f32) {
        let Some(image) = self.pictures.by_src.get(src).cloned() else { return };
        let alt = alt.as_ref().map(|a| a.trim().to_string()).filter(|a| !a.is_empty());
        if alt.is_none() && !decorative {
            self.notes.push(format!("The picture {src} has no description, so it is marked decorative and a screen reader passes over it."));
        }
        let (px_w, px_h) = image.size();
        let natural = px_w as f32 * 0.75;
        let mut w = wanted.unwrap_or(natural).min(natural).min(width).max(1.0);
        let mut h = w * px_h as f32 / px_w.max(1) as f32;
        let room = self.bottom() - self.top() - if caption.is_some() { BODY * LEADING * 2.0 } else { 0.0 };
        if h > room {
            w *= room / h;
            h = room;
        }
        self.ensure(h + 4.0);
        let rect = Rect::from_xywh(x, self.y, w, h).expect("a picture has a size");
        let node = match (&alt, decorative) {
            (Some(a), false) => Some(self.node(Tag::Figure(Some(a.clone())).with_bbox(Some(BBox::new(self.page(), rect))), parent)),
            _ => None,
        };
        self.draw(Draw::Image { rect, image, node });
        self.y += h + 4.0;
        if let Some(c) = caption {
            let cap = self.node(Tag::Caption, node.or(parent));
            self.text(c, Style::ITALIC, SMALL + 0.5, MUTED, cap, x, width);
        }
        self.y += PARA_GAP;
    }

    fn table(&mut self, header_rows: usize, rows: &[Vec<Vec<Run>>], caption: &Option<Vec<Run>>, parent: Option<NodeId>, x: f32, width: f32) {
        let columns = rows.iter().map(|r| r.len()).max().unwrap_or(0);
        if columns == 0 {
            return;
        }
        let table = self.node(Tag::Table, parent);
        if let Some(c) = caption {
            let cap = self.node(Tag::Caption, Some(table));
            self.text(c, Style::BOLD, BODY, TEXT, cap, x, width);
            self.y += 3.0;
        }
        // Columns share the width in proportion to their longest words, each at least a fifth of an even share.
        let pad = 4.0;
        let mut want = vec![0.0f32; columns];
        for row in rows {
            for (c, cell) in row.iter().enumerate() {
                let w = fonts::width(Style::PLAIN, BODY, &model::words(cell)).min(width);
                want[c] = want[c].max(w + 2.0 * pad);
            }
        }
        let even = width / columns as f32;
        let total: f32 = want.iter().sum();
        let widths: Vec<f32> = if total <= width {
            want.iter().map(|w| w + (width - total) / columns as f32).collect()
        } else {
            let floor = even * 0.2;
            let scaled: Vec<f32> = want.iter().map(|w| (w / total * width).max(floor)).collect();
            let s: f32 = scaled.iter().sum();
            scaled.iter().map(|w| w * width / s).collect()
        };
        for (ri, row) in rows.iter().enumerate() {
            let header = ri < header_rows;
            let style = if header { Style::BOLD } else { Style::PLAIN };
            let heights: Vec<f32> = (0..columns)
                .map(|c| {
                    let cell: &[Run] = row.get(c).map(|v| v.as_slice()).unwrap_or(&[]);
                    lines::break_lines(cell, style, BODY, widths[c] - 2.0 * pad).len() as f32 * BODY * LEADING
                })
                .collect();
            let row_height = heights.iter().cloned().fold(0.0, f32::max) + 2.0 * pad;
            self.ensure(row_height);
            let tr = self.node(Tag::TR, Some(table));
            let top = self.y;
            let mut cx = x;
            if header {
                if let Some(r) = Rect::from_xywh(x, top, width, row_height) {
                    self.draw(Draw::Fill { rect: r, colour: SHADE });
                }
            }
            for c in 0..columns {
                let cell = if header { self.node(Tag::TH(TableHeaderScope::Column), Some(tr)) } else { self.node(Tag::TD, Some(tr)) };
                let runs: &[Run] = row.get(c).map(|v| v.as_slice()).unwrap_or(&[]);
                self.y = top + pad;
                self.text(runs, style, BODY, TEXT, cell, cx + pad, widths[c] - 2.0 * pad);
                cx += widths[c];
            }
            self.y = top + row_height;
            // The grid: a rule under every row and between the columns.
            if let Some(r) = Rect::from_xywh(x, self.y - 0.5, width, 0.75) {
                self.draw(Draw::Fill { rect: r, colour: RULE });
            }
            if ri == 0 {
                if let Some(r) = Rect::from_xywh(x, top, width, 0.75) {
                    self.draw(Draw::Fill { rect: r, colour: RULE });
                }
            }
            let mut cx = x;
            for w in widths.iter().take(columns) {
                if let Some(r) = Rect::from_xywh(cx, top, 0.75, row_height) {
                    self.draw(Draw::Fill { rect: r, colour: RULE });
                }
                cx += w;
            }
            if let Some(r) = Rect::from_xywh(x + width - 0.75, top, 0.75, row_height) {
                self.draw(Draw::Fill { rect: r, colour: RULE });
            }
        }
        self.y += PARA_GAP + 4.0;
    }
}

/// Calls `f` with every piece of text in the blocks.
fn collect_text(blocks: &[Block], f: &mut dyn FnMut(&str)) {
    let runs = |rs: &[Run], f: &mut dyn FnMut(&str)| rs.iter().for_each(|r| f(&r.text));
    for b in blocks {
        match b {
            Block::Title { runs: r } | Block::Heading { runs: r, .. } | Block::Paragraph { runs: r, .. } => runs(r, f),
            Block::List { items, .. } => items.iter().for_each(|i| collect_text(i, f)),
            Block::Figure { caption, .. } => {
                if let Some(c) = caption {
                    runs(c, f)
                }
            }
            Block::Table { rows, caption, .. } => {
                rows.iter().flatten().for_each(|c| runs(c, f));
                if let Some(c) = caption {
                    runs(c, f)
                }
            }
            Block::Callout { label, blocks } => {
                f(label);
                collect_text(blocks, f)
            }
            Block::Code { text } => f(text),
            Block::Contents { title, entries } => {
                f(title);
                entries.iter().for_each(|e| f(&e.words))
            }
            Block::PageBreak {} => {}
        }
    }
}

// ---- Writing the file ----------------------------------------------------------------------------------------------------

fn fill(colour: [u8; 3]) -> Fill {
    Fill { paint: rgb::Color::new(colour[0], colour[1], colour[2]).into(), opacity: NormalizedF32::ONE, rule: FillRule::NonZero }
}

fn render(doc: &Document, mut flow: Flow) -> Result<Vec<u8>, String> {
    let configuration = ConfigurationBuilder::new()
        .with_accessibility_validator(krilla::configure::Accessibility::UA1)
        .finish()
        .map_err(|e| format!("The PDF settings could not be made: {e:?}"))?;
    let settings = SerializeSettings { configuration, enable_tagging: true, ..SerializeSettings::default() };
    let _ = Validator::Ua; // The settings above ask krilla to check PDF/UA-1 while it writes.
    let mut pdf = PdfDocument::new_with(settings);
    let page_size = (doc.page.width, doc.page.height);
    let left = doc.page.margin;
    let pages = std::mem::take(&mut flow.pages);
    let count = pages.len();
    for (pi, draws) in pages.into_iter().enumerate() {
        let mut page = pdf.start_page_with(PageSettings::from_wh(page_size.0, page_size.1).ok_or("The page size is not usable.")?);
        let mut links: Vec<(Rect, LinkTo, NodeId)> = Vec::new();
        {
            let mut surface = page.surface();
            let bare = pi == 0 && doc.bare_first_page;
            if !bare {
                if let Some(header) = doc.header.as_ref().filter(|h| !h.trim().is_empty()) {
                    surface.start_tagged(ContentTag::Artifact(Artifact::with_kind(ArtifactType::Header)));
                    surface.set_fill(Some(fill(MUTED)));
                    let y = doc.page.margin / 2.0 + fonts::ascent(Style::PLAIN, SMALL) / 2.0;
                    surface.draw_text(Point::from_xy(left, y), fonts::font(Style::PLAIN), SMALL, header, false, TextDirection::Auto);
                    surface.end_tagged();
                }
                if let Some(footer) = doc.footer.as_ref().filter(|f| !f.trim().is_empty()) {
                    surface.start_tagged(ContentTag::Artifact(Artifact::with_kind(ArtifactType::Footer)));
                    surface.set_fill(Some(fill(MUTED)));
                    let y = doc.page.height - doc.page.margin / 2.0;
                    surface.draw_text(Point::from_xy(left, y), fonts::font(Style::PLAIN), SMALL, footer, false, TextDirection::Auto);
                    surface.end_tagged();
                }
                if doc.page_numbers {
                    let n = (pi + 1).to_string();
                    let w = fonts::width(Style::PLAIN, SMALL, &n);
                    surface.start_tagged(ContentTag::Artifact(Artifact::with_kind(ArtifactType::PageNumber)));
                    surface.set_fill(Some(fill(MUTED)));
                    let y = doc.page.height - doc.page.margin / 2.0;
                    surface.draw_text(Point::from_xy((doc.page.width - w) / 2.0, y), fonts::font(Style::PLAIN), SMALL, &n, false, TextDirection::Auto);
                    surface.end_tagged();
                }
            }
            for d in draws {
                match d {
                    Draw::Fill { rect, colour } => {
                        let mut pb = PathBuilder::new();
                        pb.push_rect(rect);
                        if let Some(path) = pb.finish() {
                            surface.start_tagged(ContentTag::Artifact(Artifact::with_kind(ArtifactType::Layout)));
                            surface.set_fill(Some(fill(colour)));
                            surface.draw_path(&path);
                            surface.end_tagged();
                        }
                    }
                    Draw::Text { x, baseline, text, style, size, colour, node, link, width } => {
                        let id = surface.start_tagged(ContentTag::Span(SpanTag::empty()));
                        surface.set_fill(Some(fill(colour)));
                        surface.draw_text(Point::from_xy(x, baseline), fonts::font(style), size, &text, false, TextDirection::Auto);
                        surface.end_tagged();
                        flow.nodes[node].children.push(Child::Content(id));
                        if let Some((to, link_node)) = link {
                            let top = baseline - fonts::ascent(style, size);
                            let height = fonts::ascent(style, size) + fonts::descent(style, size);
                            if let Some(r) = Rect::from_xywh(x, top, width.max(1.0), height) {
                                links.push((r, to, link_node));
                            }
                        }
                    }
                    Draw::Image { rect, image, node } => {
                        let id = match node {
                            Some(_) => Some(surface.start_tagged(ContentTag::Other)),
                            None => {
                                surface.start_tagged(ContentTag::Artifact(Artifact::with_kind(ArtifactType::Other)));
                                None
                            }
                        };
                        surface.push_transform(&Transform::from_translate(rect.left(), rect.top()));
                        surface.draw_image(image, Size::from_wh(rect.width(), rect.height()).ok_or("A picture has no size.")?);
                        surface.pop();
                        surface.end_tagged();
                        if let (Some(id), Some(n)) = (id, node) {
                            flow.nodes[n].children.push(Child::Content(id));
                        }
                    }
                }
            }
            surface.finish();
        }
        for (rect, to, node) in links {
            let target = match &to {
                LinkTo::Url(u) => Some(Target::Action(Action::Link(LinkAction::new(u.clone())))),
                LinkTo::Anchor(a) => flow.anchors.get(a).map(|(p, y)| Target::Destination(Destination::Xyz(XyzDestination::new(*p, Point::from_xy(left, *y))))),
            };
            let Some(target) = target else { continue };
            let words = flow.nodes[node].words.clone();
            let id = page.add_tagged_annotation(Annotation::new_link(LinkAnnotation::new(rect, target), Some(words)));
            flow.nodes[node].children.push(Child::Content(id));
        }
        page.finish();
    }
    let _ = count;

    // The bookmarks: one for each heading, nested by level.
    let mut outline = Outline::new();
    let mut stack: Vec<(u8, OutlineNode)> = Vec::new();
    let close = |stack: &mut Vec<(u8, OutlineNode)>, outline: &mut Outline, level: u8| {
        while stack.last().is_some_and(|(l, _)| *l >= level) {
            let (_, node) = stack.pop().expect("checked");
            match stack.last_mut() {
                Some((_, parent)) => parent.push_child(node),
                None => outline.push_child(node),
            }
        }
    };
    for (level, words, page, y) in &flow.headings {
        close(&mut stack, &mut outline, *level);
        stack.push((*level, OutlineNode::new(words.clone(), XyzDestination::new(*page, Point::from_xy(left, *y)))));
    }
    close(&mut stack, &mut outline, 0);
    pdf.set_outline(outline);

    let mut tree = TagTree::new();
    let roots = std::mem::take(&mut flow.roots);
    let mut nodes: Vec<Option<Node>> = flow.nodes.into_iter().map(Some).collect();
    for r in roots {
        if let Some(g) = group(&mut nodes, r) {
            tree.push(g);
        }
    }
    pdf.set_tag_tree(tree);

    let mut metadata = Metadata::new().title(doc.title.clone()).language(doc.lang.clone()).producer(format!("openstage-pdf {}", env!("CARGO_PKG_VERSION")));
    if let Some(a) = doc.author.as_ref().filter(|a| !a.trim().is_empty()) {
        metadata = metadata.authors(vec![a.clone()]);
    }
    if let Some(c) = doc.creator.as_ref().filter(|c| !c.trim().is_empty()) {
        metadata = metadata.creator(c.clone());
    }
    pdf.set_metadata(metadata);
    pdf.finish().map_err(|e| format!("The PDF could not be finished: {e:?}"))
}

/// A node and everything under it as a tag group. A group with nothing in it is left out.
fn group(nodes: &mut [Option<Node>], id: NodeId) -> Option<TagGroup> {
    let node = nodes[id].take()?;
    let mut g = TagGroup::new(node.tag);
    let mut any = false;
    for c in node.children {
        match c {
            Child::Node(n) => {
                if let Some(child) = group(nodes, n) {
                    g.push(child);
                    any = true;
                }
            }
            Child::Content(i) => {
                g.push(i);
                any = true;
            }
        }
    }
    any.then_some(g)
}
