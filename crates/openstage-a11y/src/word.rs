//! The checks of how a Word file is built (A11Y-1 section 6.3): text made to look like headings and lists, links that
//! show an address, tables a screen reader loses its way in, things that float, spacing, small and justified text, and
//! the language the text is really in.

use crate::dom::{squash, Dom};
use crate::ooxml::{para_props, style_id, xml, Styles, WStyle};
use crate::report::{Collector, Finding, Status, Where};
use crate::zip::Zip;
use std::collections::{BTreeMap, BTreeSet};

pub(crate) struct Word<'a> {
    pub zip: &'a Zip<'a>,
    pub d: &'a Dom,
    pub styles: &'a Styles,
    /// The main document part, such as `word/document.xml`, and its folder.
    pub main: &'a str,
    pub folder: &'a str,
    pub lang: Option<&'a str>,
    pub has_headings: bool,
}

/// Fewer paragraphs than this with no heading needs review; this many or more fails.
const HEADINGS_EXPECTED: usize = 12;
/// In half-points: text under 9 points is very small.
const SMALL: u32 = 18;

/// One thing in the body (or in a cell or a text box), in order.
#[derive(Clone, Copy, PartialEq)]
enum Block {
    Para(usize),
    Table(usize),
}

/// The paragraphs and tables directly in `container`, looking through content controls and tracked insertions.
fn blocks(d: &Dom, container: usize, out: &mut Vec<Block>) {
    for x in d.element_children(container) {
        match d.local(x) {
            Some("p") => out.push(Block::Para(x)),
            Some("tbl") => out.push(Block::Table(x)),
            Some("sdt" | "sdtcontent" | "ins" | "moveto" | "customxml") => blocks(d, x, out),
            _ => {}
        }
    }
}

/// A paragraph's own runs: not those of a text box in it, nor deleted ones.
fn runs(d: &Dom, p: usize, out: &mut Vec<usize>) {
    for x in d.element_children(p) {
        match d.local(x) {
            Some("r") => out.push(x),
            Some("hyperlink" | "ins" | "moveto" | "sdt" | "sdtcontent" | "smarttag" | "customxml" | "fldsimple") => runs(d, x, out),
            _ => {}
        }
    }
}

/// A run's text, with its tabs and line breaks, and a symbol font's bullets as bullets.
fn run_text(d: &Dom, r: usize) -> String {
    let mut s = String::new();
    for x in d.element_children(r) {
        match d.local(x) {
            Some("t") => s.push_str(&d.text_raw(x)),
            Some("tab") => s.push('\t'),
            Some("br" | "cr") => s.push('\n'),
            Some("nobreakhyphen") => s.push('-'),
            Some("sym") => {
                let code = d.attr_local(x, "char").and_then(|v| u32::from_str_radix(v, 16).ok()).unwrap_or(0);
                s.push(if matches!(code, 0xF0B7 | 0xF0A7 | 0xF076 | 0xF0D8 | 0xF0FC) { '•' } else { '\u{FFFD}' });
            }
            _ => {}
        }
    }
    s
}

/// Whether there is any text under `n`.
pub(crate) fn has_words(d: &Dom, n: usize) -> bool {
    d.find_all_in(n, "w:t").into_iter().any(|t| !d.text_raw(t).trim().is_empty())
}

fn in_fallback(d: &Dom, n: usize) -> bool {
    d.has_ancestor(n, "mc:fallback")
}

/// A paragraph as the checks see it.
struct Para {
    node: usize,
    /// "paragraph N", counted as the heading rules count.
    number: usize,
    text: String,
    heading: bool,
    /// In a real list.
    listed: bool,
    justified: bool,
    style: String,
    /// The smallest size of its words, in half-points, when it is known.
    size: Option<u32>,
    bold: bool,
}

fn para(w: &Word, node: usize, number: usize) -> Para {
    let d = w.d;
    let ppr = d.element_children(node).find(|&x| d.local(x) == Some("ppr"));
    let pstyle = w.styles.paragraph(style_id(d, ppr, "pstyle"));
    let mut own = WStyle::default();
    if let Some(pp) = ppr {
        para_props(d, pp, &mut own);
    }
    let chain = w.styles.chain(pstyle);
    let direct = ppr.and_then(|pp| d.element_children(pp).find(|&x| d.local(x) == Some("outlinelvl"))).and_then(|o| d.attr_local(o, "val")).and_then(|v| v.parse::<u8>().ok());
    let heading = match direct {
        Some(l) => l < 9,
        None => w.styles.heading_level(pstyle).is_some(),
    };
    let mut rs = Vec::new();
    runs(d, node, &mut rs);
    let (mut text, mut size, mut bold, mut sized) = (String::new(), None::<u32>, true, true);
    for r in rs {
        let t = run_text(d, r);
        if !t.trim().is_empty() {
            let look = w.styles.run_look(d, pstyle, d.element_children(r).find(|&x| d.local(x) == Some("rpr")));
            bold &= look.bold == Some(true);
            match look.size {
                Some(z) => size = Some(size.map_or(z, |s| s.min(z))),
                None => sized = false,
            }
        }
        text.push_str(&t);
    }
    let words = !text.trim().is_empty();
    Para {
        node,
        number,
        heading,
        listed: own.numbered.or_else(|| chain.iter().find_map(|s| s.numbered)).unwrap_or(false),
        justified: own.justified.or_else(|| chain.iter().find_map(|s| s.justified)).or(w.styles.defaults.justified).unwrap_or(false),
        style: chain.first().map(|s| s.name.to_ascii_lowercase()).unwrap_or_default(),
        size: if sized { size } else { None },
        bold: bold && words,
        text,
    }
}

impl Para {
    fn words(&self) -> bool {
        !self.text.trim().is_empty()
    }
}

#[derive(Debug, Clone, PartialEq)]
enum Marker {
    /// A typed bullet; `sure` when it is a bullet character, not a hyphen or an asterisk that may be something else.
    Bullet { sure: bool },
    /// A number or a letter, with what is around it (`1.`, `(a)`), so that 1. and 2) are not one list.
    Count { value: u32, shape: String },
}

/// The list mark a line starts with, and the mark as it is written.
fn marker(text: &str) -> Option<(Marker, String)> {
    let t = text.trim_start();
    let first = t.chars().next()?;
    let rest = &t[first.len_utf8()..];
    let spaced = |r: &str| r.starts_with(char::is_whitespace) && !r.trim().is_empty();
    if "•·▪▫◦‣⁃●○■□➢➤✓✔\u{F0B7}\u{F0A7}\u{F076}\u{F0D8}\u{F0FC}".contains(first) && !rest.trim().is_empty() {
        return Some((Marker::Bullet { sure: true }, if ('\u{F000}'..='\u{F0FF}').contains(&first) { "•".into() } else { first.to_string() }));
    }
    if (matches!(first, '-' | '–' | '*') && spaced(rest)) || (first == 'o' && rest.starts_with('\t') && spaced(rest)) {
        return Some((Marker::Bullet { sure: false }, first.to_string()));
    }
    let open = first == '(';
    let body = if open { rest } else { t };
    let end = body.find([')', '.'])?;
    let (name, close) = (&body[..end], &body[end..end + 1]);
    if (open && close != ")") || !spaced(&body[end + 1..]) {
        return None;
    }
    let (value, kind) = if !name.is_empty() && name.len() <= 2 && name.bytes().all(|b| b.is_ascii_digit()) {
        (name.parse().ok()?, "1")
    } else if name.len() == 1 && name.as_bytes()[0].is_ascii_alphabetic() {
        let b = name.as_bytes()[0];
        ((b.to_ascii_lowercase() - b'a') as u32 + 1, if b.is_ascii_lowercase() { "a" } else { "A" })
    } else {
        return None;
    };
    let shape = format!("{}{kind}{close}", if open { "(" } else { "" });
    Some((Marker::Count { value, shape }, format!("{}{name}{close}", if open { "(" } else { "" })))
}

fn follows(a: &Marker, b: &Marker) -> bool {
    match (a, b) {
        (Marker::Bullet { .. }, Marker::Bullet { .. }) => true,
        (Marker::Count { value: x, shape: s }, Marker::Count { value: y, shape: t }) => s == t && *y == x + 1,
        _ => false,
    }
}

/// Up to `max` characters of a text, for a message.
fn short(text: &str, max: usize) -> String {
    let t = squash(text);
    if t.chars().count() <= max {
        t
    } else {
        format!("{}...", t.chars().take(max).collect::<String>().trim_end())
    }
}

pub(crate) fn check(w: &Word, c: &mut Collector) {
    let d = w.d;
    let at = |object: String| Where { file: Some(w.main.to_string()), object: Some(object), ..Where::default() };
    let numbers: BTreeMap<usize, usize> = d.find_all("w:p").into_iter().enumerate().map(|(i, p)| (p, i + 1)).collect();
    let paras: BTreeMap<usize, Para> = numbers.iter().filter(|(&p, _)| !in_fallback(d, p)).map(|(&p, &n)| (p, para(w, p, n))).collect();
    let place = |p: &Para| at(format!("paragraph {}", p.number));

    let mut body = Vec::new();
    if let Some(b) = d.find("w:body") {
        blocks(d, b, &mut body);
    }

    // Lists typed by hand, in the body, in each cell and in each text box.
    let mut typed: BTreeSet<usize> = BTreeSet::new();
    let mut containers = vec![body.clone()];
    for x in d.find_all("w:tc").into_iter().chain(d.find_all("w:txbxcontent")).filter(|&x| !in_fallback(d, x)) {
        let mut b = Vec::new();
        blocks(d, x, &mut b);
        containers.push(b);
    }
    for list in &containers {
        let mut group: Vec<(&Para, Marker, String)> = Vec::new();
        let mut groups = Vec::new();
        for b in list {
            let p = match b {
                Block::Para(n) => paras.get(n),
                Block::Table(_) => None,
            };
            // An empty line between two items does not end the list.
            if p.map_or(false, |p| !p.words()) {
                continue;
            }
            if p.is_some() {
                c.check("list-unmarked");
            }
            let next = p.filter(|p| !p.heading && !p.listed).and_then(|p| marker(&p.text).map(|(m, s)| (p, m, s)));
            match next {
                Some(n) if group.last().map_or(true, |g| follows(&g.1, &n.1)) => group.push(n),
                other => {
                    groups.push(std::mem::take(&mut group));
                    group.extend(other);
                }
            }
        }
        groups.push(group);
        for g in groups.into_iter().filter(|g| g.len() > 1) {
            typed.extend(g.iter().map(|x| x.0.node));
            let status = if matches!(g[0].1, Marker::Bullet { sure: false }) { Status::NeedsReview } else { Status::Fail };
            c.found(Finding::new("list-unmarked", status, None, place(g[0].0), &[("items", g.len().to_string()), ("marker", g[0].2.clone())]));
        }
    }

    // Headings: none at all, and ordinary text made to look like one.
    let with_words: Vec<Block> = body.iter().copied().filter(|b| matches!(b, Block::Table(_)) || matches!(b, Block::Para(n) if paras.get(n).map_or(false, Para::words))).collect();
    let text_paras = with_words.iter().filter(|b| matches!(b, Block::Para(_))).count();
    if text_paras > 0 {
        c.check("headings-none");
        if !w.has_headings {
            let (status, variant) = if text_paras >= HEADINGS_EXPECTED { (Status::Fail, None) } else { (Status::NeedsReview, Some("short")) };
            c.found(Finding::new("headings-none", status, variant, Where::file(w.main), &[("paragraphs", text_paras.to_string())]));
        }
    }
    let mut sizes: BTreeMap<u32, usize> = BTreeMap::new();
    for b in &with_words {
        if let Block::Para(n) = b {
            if let Some(z) = paras[n].size {
                *sizes.entry(z).or_insert(0) += paras[n].text.chars().count();
            }
        }
    }
    let usual = sizes.iter().max_by_key(|(_, n)| **n).map(|(z, _)| *z);
    let looks: Vec<bool> = with_words
        .iter()
        .map(|b| {
            let Block::Para(n) = b else { return false };
            let p = &paras[n];
            if !p.heading {
                c.check("heading-unmarked");
            }
            looks_like_heading(p, usual) && !typed.contains(n)
        })
        .collect();
    let mut i = 0;
    while i < looks.len() {
        let mut end = i;
        while end < looks.len() && looks[end] {
            end += 1;
        }
        // One or two such lines with something after them: more in a row is an address or a passage in bold.
        if end > i && end - i <= 2 && end < looks.len() {
            for b in &with_words[i..end] {
                if let Block::Para(n) = b {
                    c.found(Finding::new("heading-unmarked", Status::NeedsReview, None, place(&paras[n]), &[("text", short(&paras[n].text, 80))]));
                }
            }
        }
        i = end.max(i) + 1;
    }

    // Empty paragraphs between things. Word needs one between two tables, and one at the end.
    for (i, b) in body.iter().enumerate() {
        let Block::Para(n) = b else { continue };
        c.check("spacing-empty");
        let p = &paras[n];
        let between_tables = i > 0 && matches!(body[i - 1], Block::Table(_)) && matches!(body.get(i + 1), Some(Block::Table(_)));
        if !p.heading && i + 1 < body.len() && !between_tables && is_blank(d, *n) {
            c.found_grouped("docx spacing-empty".into(), Finding::new("spacing-empty", Status::NeedsReview, None, place(p), &[]));
        }
    }

    // Justified text, and very small text, wherever it is.
    for p in paras.values().filter(|p| p.words()) {
        c.check("text-justified");
        if p.justified {
            c.found_grouped("docx text-justified".into(), Finding::new("text-justified", Status::NeedsReview, None, place(p), &[]));
        }
        if let Some(z) = p.size {
            c.check("text-small");
            if z < SMALL {
                let points = if z % 2 == 0 { (z / 2).to_string() } else { format!("{}.5", z / 2) };
                c.found_grouped(format!("docx text-small {z}"), Finding::new("text-small", Status::NeedsReview, None, place(p), &[("size", points)]));
            }
        }
    }

    links(w, &at, c);
    tables(w, &paras, &containers, &at, c);
    objects(w, c);
    language(w, &paras, c);
    settings(w, c);
}

fn looks_like_heading(p: &Para, usual: Option<u32>) -> bool {
    let t = squash(&p.text);
    let named = |s: &str| p.style.contains(s);
    if p.heading || p.listed || named("caption") || named("toc ") || named("subtitle") || named("quote") || named("list") {
        return false;
    }
    if t.chars().count() > 100 || t.split(' ').count() > 12 || !t.chars().any(char::is_alphabetic) || t.ends_with(['.', ',', ';']) || t.contains("__") {
        return false;
    }
    let large = matches!((p.size, usual), (Some(z), Some(u)) if z >= u + 4);
    p.bold || large
}

/// Nothing in the paragraph at all: no words, picture, page break, field, deleted text or section end.
fn is_blank(d: &Dom, p: usize) -> bool {
    !d.descendants(p).into_iter().any(|x| match d.local(x) {
        Some("t" | "deltext" | "instrtext") => !d.text_raw(x).trim().is_empty(),
        Some("br") => matches!(d.attr_local(x, "type"), Some("page" | "column")),
        Some("drawing" | "pict" | "object" | "sectpr" | "fldchar" | "fldsimple" | "sym" | "omath" | "footnotereference" | "endnotereference" | "lastrenderedpagebreak" | "pagebreakbefore" | "sdt" | "ptab") => true,
        _ => false,
    })
}

fn links(w: &Word, at: &dyn Fn(String) -> Where, c: &mut Collector) {
    let d = w.d;
    let name = w.main.rsplit('/').next().unwrap_or("document.xml");
    let mut targets: BTreeMap<String, String> = BTreeMap::new();
    if let Some(r) = xml(w.zip, &format!("{}/_rels/{name}.rels", w.folder)) {
        for x in r.find_all("relationship") {
            if let (Some(id), Some(t)) = (r.attr(x, "id"), r.attr(x, "target")) {
                targets.insert(id.to_string(), t.trim_end_matches('/').to_string());
            }
        }
    }
    let mut same: BTreeMap<String, Vec<(String, usize, String)>> = BTreeMap::new();
    for (i, h) in d.find_all("w:hyperlink").into_iter().enumerate() {
        let text = squash(&d.find_all_in(h, "w:t").into_iter().map(|t| d.text_raw(t)).collect::<String>());
        if text.is_empty() || in_fallback(d, h) {
            continue;
        }
        c.check("link-address");
        let lower = text.to_lowercase();
        if !text.contains(' ') && ["http://", "https://", "ftp://", "www."].iter().any(|s| lower.starts_with(s)) {
            c.found(Finding::new("link-address", Status::NeedsReview, None, at(format!("link {}", i + 1)), &[("text", short(&text, 120))]));
        }
        let page = d.attr(h, "r:id").and_then(|id| targets.get(id)).cloned();
        let anchor = d.attr(h, "w:anchor").map(|a| format!("#{a}"));
        if page.is_some() || anchor.is_some() {
            c.check("link-same-words");
            same.entry(lower).or_default().push((format!("{}{}", page.unwrap_or_default(), anchor.unwrap_or_default()), i + 1, text));
        }
    }
    for found in same.values() {
        let places: BTreeSet<&str> = found.iter().map(|x| x.0.as_str()).collect();
        if let Some(other) = found.iter().find(|x| x.0 != found[0].0) {
            c.found(Finding::new("link-same-words", Status::NeedsReview, None, at(format!("link {}", other.1)), &[("text", other.2.clone()), ("places", places.len().to_string())]));
        }
    }
    if d.find_all("w:instrtext").into_iter().any(|x| d.text_raw(x).trim_start().starts_with("HYPERLINK")) {
        c.limit("Some links are written as Word fields, which this check does not read.");
    }
}

fn tables(w: &Word, paras: &BTreeMap<usize, Para>, containers: &[Vec<Block>], at: &dyn Fn(String) -> Where, c: &mut Collector) {
    let d = w.d;
    let child = |n: usize, name: &str| d.element_children(n).find(|&x| d.local(x) == Some(name));
    for (i, t) in d.find_all("w:tbl").into_iter().enumerate() {
        if in_fallback(d, t) {
            continue;
        }
        let here = || at(format!("table {}", i + 1));
        c.check("table-nested");
        if d.has_ancestor(t, "w:tc") {
            c.found(Finding::new("table-nested", Status::NeedsReview, None, here(), &[]));
        }
        // Each cell with its columns, whether it carries on a cell above, and whether it is empty.
        let mut merged = false;
        let mut rows: Vec<Vec<(usize, bool)>> = Vec::new();
        for r in d.element_children(t).filter(|&r| d.local(r) == Some("tr")) {
            let mut row = Vec::new();
            for cell in d.element_children(r).filter(|&x| d.local(x) == Some("tc")) {
                let pr = child(cell, "tcpr");
                let span = pr.and_then(|p| child(p, "gridspan")).and_then(|s| d.attr_local(s, "val")).and_then(|v| v.parse::<usize>().ok()).unwrap_or(1).clamp(1, 63);
                let down = pr.and_then(|p| child(p, "vmerge"));
                merged |= span > 1 || down.is_some();
                let carries_on = down.map_or(false, |v| d.attr_local(v, "val") != Some("restart"));
                let empty = !carries_on && d.find_all_in(cell, "w:p").into_iter().all(|p| is_blank(d, p));
                row.push((span, empty));
            }
            rows.push(row);
        }
        c.check("table-merged");
        if merged {
            c.found(Finding::new("table-merged", Status::NeedsReview, None, here(), &[]));
        }
        let columns = rows.iter().map(|r| r.iter().map(|x| x.0).sum::<usize>()).max().unwrap_or(0);
        if rows.len() < 2 || columns < 2 {
            continue;
        }
        c.check("table-blank");
        let blank_rows = rows.iter().filter(|r| !r.is_empty() && r.iter().all(|x| x.1)).count();
        let mut filled = vec![false; columns];
        for r in &rows {
            let mut col = 0;
            for &(span, empty) in r {
                for f in &mut filled[col..col + span] {
                    *f |= !empty;
                }
                col += span;
            }
        }
        let blank_columns = filled.iter().filter(|f| !**f).count();
        if blank_rows > 0 || blank_columns > 0 {
            let say = |n: usize, one: &str| if n == 1 { format!("an empty {one}") } else { format!("{n} empty {one}s") };
            let blank = match (blank_rows, blank_columns) {
                (r, 0) => say(r, "row"),
                (0, k) => say(k, "column"),
                (r, k) => format!("{} and {}", say(r, "row"), say(k, "column")),
            };
            c.found(Finding::new("table-blank", Status::NeedsReview, None, here(), &[("blank", blank)]));
        }
        c.check("table-caption");
        let titled = child(t, "tblpr").map_or(false, |p| ["tblcaption", "tbldescription"].iter().any(|n| child(p, n).and_then(|x| d.attr_local(x, "val")).map_or(false, |v| !v.trim().is_empty())));
        let captioned = containers.iter().any(|list| {
            let k = list.iter().position(|b| *b == Block::Table(t));
            let is_caption = |b: Option<&Block>| matches!(b, Some(Block::Para(n)) if paras.get(n).map_or(false, |p| p.style == "caption" && p.words()));
            k.map_or(false, |k| (k > 0 && is_caption(list.get(k - 1))) || is_caption(list.get(k + 1)))
        });
        if !titled && !captioned {
            c.found(Finding::new("table-caption", Status::NeedsReview, None, here(), &[]));
        }
    }
}

/// Things that float, text boxes, videos and form controls.
fn objects(w: &Word, c: &mut Collector) {
    let d = w.d;
    let place = |id: Option<&str>, object: Option<&str>| Where { file: Some(w.main.to_string()), id: id.map(str::to_string), object: object.map(str::to_string), ..Where::default() };
    let decorative = |n: usize| d.descendants(n).into_iter().any(|e| d.local(e) == Some("decorative") && matches!(d.attr_local(e, "val"), Some("1" | "true")));
    for x in d.elements() {
        if !matches!(d.name(x), Some("wp:anchor" | "wp:inline")) || in_fallback(d, x) {
            continue;
        }
        let pr = d.element_children(x).find(|&p| d.local(p) == Some("docpr"));
        let here = place(pr.and_then(|p| d.attr(p, "id")), pr.and_then(|p| d.attr(p, "name")));
        let words = squash(&d.find_all_in(x, "w:t").into_iter().map(|t| d.text_raw(t)).collect::<Vec<_>>().join(" "));
        c.check("text-box");
        c.check("object-floating");
        if !words.is_empty() {
            c.found(Finding::new("text-box", Status::NeedsReview, None, here, &[("text", short(&words, 80))]));
        } else if d.is(x, "wp:anchor") && !decorative(x) {
            c.found(Finding::new("object-floating", Status::NeedsReview, None, here, &[]));
        }
        if d.descendants(x).into_iter().any(|e| d.local(e) == Some("webvideopr")) {
            c.check("captions-missing");
            c.found(Finding::new("captions-missing", Status::NeedsReview, Some("embedded"), place(pr.and_then(|p| d.attr(p, "id")), None), &[]));
            c.ask("captions-accuracy");
            c.ask("flashing");
        }
    }
    // Text boxes from older versions of Word.
    for x in d.find_all("v:textbox").into_iter().filter(|&x| !in_fallback(d, x)) {
        let words = squash(&d.find_all_in(x, "w:t").into_iter().map(|t| d.text_raw(t)).collect::<Vec<_>>().join(" "));
        c.check("text-box");
        if !words.is_empty() {
            c.found(Finding::new("text-box", Status::NeedsReview, None, place(d.parent(x).and_then(|s| d.attr(s, "id")), None), &[("text", short(&words, 80))]));
        }
    }
    for (i, s) in d.find_all("w:sdt").into_iter().enumerate() {
        let Some(pr) = d.element_children(s).find(|&x| d.local(x) == Some("sdtpr")) else { continue };
        let role = d.element_children(pr).find_map(|x| match d.local(x) {
            Some("text" | "richtext") => Some("text field"),
            Some("dropdownlist") => Some("drop-down list"),
            Some("combobox") => Some("combo box"),
            Some("date") => Some("date field"),
            Some("checkbox") => Some("check box"),
            _ => None,
        });
        let Some(role) = role else { continue };
        c.check("control-name");
        let named = d.element_children(pr).any(|x| d.local(x) == Some("alias") && d.attr_local(x, "val").map_or(false, |v| !v.trim().is_empty()));
        if !named {
            c.found(Finding::new("control-name", Status::Fail, None, place(None, Some(&format!("control {}", i + 1))), &[("role", role.into())]));
        }
    }
}

/// The most common short words of the languages the check can tell apart.
const COMMON: &[(&str, &str, &[&str])] = &[
    ("en", "English", &["the", "of", "and", "to", "in", "is", "that", "for", "with", "are", "this", "be", "it", "you", "your"]),
    ("es", "Spanish", &["el", "la", "los", "las", "de", "que", "y", "en", "un", "una", "por", "con", "para", "es", "del"]),
    ("fr", "French", &["le", "la", "les", "des", "et", "est", "une", "dans", "pour", "que", "qui", "du", "au", "un", "de"]),
    ("de", "German", &["der", "die", "das", "und", "ist", "nicht", "ein", "eine", "mit", "für", "von", "den", "zu", "im", "auf"]),
    ("it", "Italian", &["il", "di", "che", "e", "la", "per", "un", "una", "sono", "non", "con", "del", "della", "le", "gli"]),
    ("pt", "Portuguese", &["o", "a", "os", "as", "de", "que", "e", "do", "da", "em", "um", "uma", "para", "com", "não"]),
];

/// The language most of the text reads as, when that is clear and is not the one the document says.
fn other_language(text: &str, lang: &str) -> Option<&'static str> {
    let words: Vec<String> = text.split(|ch: char| !ch.is_alphabetic()).filter(|x| !x.is_empty()).map(str::to_lowercase).collect();
    if words.len() < 50 {
        return None;
    }
    let count = |list: &[&str]| words.iter().filter(|x| list.contains(&x.as_str())).count();
    let said = lang.split('-').next().unwrap_or("").to_ascii_lowercase();
    let own = COMMON.iter().find(|x| x.0 == said).map_or(0, |x| count(x.2));
    let (id, name, n) = COMMON.iter().map(|x| (x.0, x.1, count(x.2))).max_by_key(|x| x.2)?;
    (id != said && n * 100 >= words.len() * 18 && n >= own * 2).then_some(name)
}

fn language(w: &Word, paras: &BTreeMap<usize, Para>, c: &mut Collector) {
    let d = w.d;
    let Some(lang) = w.lang else { return };
    let said = lang.split('-').next().unwrap_or("").to_ascii_lowercase();
    let mut text = String::new();
    for p in paras.values() {
        let mut rs = Vec::new();
        runs(d, p.node, &mut rs);
        for r in rs {
            // Text marked as being in another language is right already.
            let own = d.element_children(r).find(|&x| d.local(x) == Some("rpr")).and_then(|x| d.element_children(x).find(|&l| d.local(l) == Some("lang"))).and_then(|l| d.attr_local(l, "val"));
            if own.map_or(true, |l| l.split('-').next().unwrap_or("").eq_ignore_ascii_case(&said)) {
                text.push_str(&run_text(d, r));
            }
        }
        text.push('\n');
    }
    if text.trim().is_empty() {
        return;
    }
    c.check("lang-mismatch");
    if let Some(found) = other_language(&text, lang) {
        c.found(Finding::new("lang-mismatch", Status::NeedsReview, None, Where::file(&format!("{}/styles.xml", w.folder)), &[("lang", lang.to_string()), ("found", found.to_string())]));
    }
}

fn settings(w: &Word, c: &mut Collector) {
    let file = format!("{}/settings.xml", w.folder);
    c.check("access-restricted");
    if let Some(s) = xml(w.zip, &file) {
        let on = s.find("w:documentprotection").map_or(false, |p| s.attr_local(p, "enforcement").map_or(false, |v| matches!(v, "1" | "true" | "on")));
        if on {
            c.found(Finding::new("access-restricted", Status::NeedsReview, None, Where::file(&file), &[]));
        }
    }
    let other = w.zip.names().iter().any(|n| {
        let part = n.strip_prefix(&format!("{}/", w.folder)).unwrap_or("");
        ["header", "footer", "footnotes", "endnotes"].iter().any(|p| part.starts_with(p)) && part.ends_with(".xml") && xml(w.zip, n).map_or(false, |x| has_words(&x, x.root()) || x.find("w:drawing").is_some())
    });
    if other {
        c.limit("Headers, footers, footnotes and endnotes were not checked.");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn typed_marks() {
        let mark = |t: &str| marker(t).map(|m| m.1);
        assert_eq!(mark("• Paper").as_deref(), Some("•"));
        assert_eq!(mark("- Paper").as_deref(), Some("-"));
        assert_eq!(mark("(a) Paper").as_deref(), Some("(a)"));
        assert_eq!(mark("12) Paper").as_deref(), Some("12)"));
        for not in ["-5 degrees", "2019. A year", "1.5 litres", "e.g. paper", "on time", "3.", "", "•"] {
            assert_eq!(mark(not), None, "{not}");
        }
        let m = |t: &str| marker(t).unwrap().0;
        assert!(follows(&m("1. a"), &m("2. b")));
        assert!(!follows(&m("1. a"), &m("3. b")));
        assert!(!follows(&m("1. a"), &m("2) b")));
    }

    #[test]
    fn the_language_of_a_text() {
        let es = "La biblioteca de la universidad es un lugar para los estudiantes que buscan libros y artículos. ".repeat(4);
        let en = "The library of the university is a place for the students that look for books and articles. ".repeat(4);
        assert_eq!(other_language(&es, "en-US"), Some("Spanish"));
        assert_eq!(other_language(&es, "es-MX"), None);
        assert_eq!(other_language(&en, "en"), None);
        assert_eq!(other_language(&en, "fr"), Some("English"));
        assert_eq!(other_language("La casa es de los estudiantes", "en"), None);
    }
}
