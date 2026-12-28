//! The checks of how a Word file is built (A11Y-1 section 6.3): text made to look like headings and lists, links that
//! show an address, tables a screen reader loses its way in, things that float, spacing, small and justified text, and
//! the language the text is really in.

use crate::dom::{squash, Dom};
use crate::ooxml::{para_props, style_id, xml, Styles, WStyle};
use crate::outline::{outlines, Item, Line};
use crate::text::{follows, marker, other_language, short, Marker, SMALL_POINTS};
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
pub(crate) fn runs(d: &Dom, p: usize, out: &mut Vec<usize>) {
    for x in d.element_children(p) {
        match d.local(x) {
            Some("r") => out.push(x),
            Some("hyperlink" | "ins" | "moveto" | "sdt" | "sdtcontent" | "smarttag" | "customxml" | "fldsimple") => runs(d, x, out),
            _ => {}
        }
    }
}

/// A run's text, with its tabs and line breaks, and a symbol font's bullets as bullets.
pub(crate) fn run_text(d: &Dom, r: usize) -> String {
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
    centred: bool,
    style: String,
    /// The smallest size of its words, in half-points, when it is known.
    size: Option<u32>,
    bold: bool,
}

fn para(d: &Dom, styles: &Styles, node: usize, number: usize) -> Para {
    let ppr = d.element_children(node).find(|&x| d.local(x) == Some("ppr"));
    let pstyle = styles.paragraph(style_id(d, ppr, "pstyle"));
    let mut own = WStyle::default();
    if let Some(pp) = ppr {
        para_props(d, pp, &mut own);
    }
    let chain = styles.chain(pstyle);
    let direct = ppr.and_then(|pp| d.element_children(pp).find(|&x| d.local(x) == Some("outlinelvl"))).and_then(|o| d.attr_local(o, "val")).and_then(|v| v.parse::<u8>().ok());
    let heading = match direct {
        Some(l) => l < 9,
        None => styles.heading_level(pstyle).is_some(),
    };
    let mut rs = Vec::new();
    runs(d, node, &mut rs);
    let (mut text, mut size, mut bold, mut sized) = (String::new(), None::<u32>, true, true);
    for r in rs {
        let t = run_text(d, r);
        if !t.trim().is_empty() {
            let look = styles.run_look(d, pstyle, d.element_children(r).find(|&x| d.local(x) == Some("rpr")));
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
        justified: own.justified.or_else(|| chain.iter().find_map(|s| s.justified)).or(styles.defaults.justified).unwrap_or(false),
        centred: own.centred.or_else(|| chain.iter().find_map(|s| s.centred)).or(styles.defaults.centred).unwrap_or(false),
        style: chain.first().map(|s| s.name.to_ascii_lowercase()).unwrap_or_default(),
        size: if sized { size } else { None },
        bold: bold && words,
        text,
    }
}

/// Where a paragraph's first word stands, in twentieths of a point from the margin, counting tabs and spaces typed before
/// it; and where its lines start.
pub(crate) struct Stand {
    pub(crate) at: i32,
    pub(crate) left: i32,
    pub(crate) hangs: bool,
    /// Tabs or spaces stand before the first word.
    pub(crate) pushed: bool,
    stops: Vec<i32>,
    tab: i32,
}

impl Stand {
    /// The next place a tab goes to.
    pub(crate) fn stop(&self, from: i32) -> i32 {
        let own = self.stops.iter().copied().chain((self.hangs).then_some(self.left)).filter(|&s| s > from).min();
        own.unwrap_or((from.div_euclid(self.tab) + 1) * self.tab)
    }
}

pub(crate) fn stand(d: &Dom, styles: &Styles, node: usize) -> Stand {
    let ppr = d.element_children(node).find(|&x| d.local(x) == Some("ppr"));
    let style = styles.paragraph(style_id(d, ppr, "pstyle"));
    let mut own = WStyle::default();
    let mut stops = Vec::new();
    if let Some(pp) = ppr {
        para_props(d, pp, &mut own);
        for t in d.element_children(pp).filter(|&x| d.local(x) == Some("tabs")).flat_map(|t| d.element_children(t).collect::<Vec<_>>()) {
            if d.attr_local(t, "val") != Some("clear") {
                stops.extend(d.attr_local(t, "pos").and_then(|v| v.parse::<i32>().ok()));
            }
        }
    }
    let left = styles.said(&own, style, |s| s.left).unwrap_or(0);
    let first = styles.said(&own, style, |s| s.first).unwrap_or(0);
    let mut s = Stand { at: left + first, left, hangs: first < 0, pushed: false, stops, tab: styles.tab };
    let mut rs = Vec::new();
    runs(d, node, &mut rs);
    for r in rs {
        for ch in run_text(d, r).chars() {
            if !ch.is_whitespace() {
                return s;
            }
            s.pushed = true;
            // A space is a quarter of the size of the letters, 12 points or near it.
            s.at = if ch == '\t' { s.stop(s.at) } else { s.at + 60 };
        }
    }
    s
}

/// A line as an outline sees it.
pub(crate) fn typed_line(d: &Dom, styles: &Styles, node: usize) -> Line {
    let mut rs = Vec::new();
    runs(d, node, &mut rs);
    Line::Text { text: rs.into_iter().map(|r| run_text(d, r)).collect(), at: stand(d, styles, node).at }
}

impl Para {
    /// Whether a mark at its start can be a typed one.
    fn can_be_typed(&self) -> bool {
        !self.heading && !self.listed && !self.style.starts_with("toc ") && self.style != "table of figures"
    }

    fn words(&self) -> bool {
        !self.text.trim().is_empty()
    }
}

pub(crate) fn check(w: &Word, c: &mut Collector) {
    let d = w.d;
    let at = |object: String| Where { file: Some(w.main.to_string()), object: Some(object), ..Where::default() };
    let numbers: BTreeMap<usize, usize> = d.find_all("w:p").into_iter().enumerate().map(|(i, p)| (p, i + 1)).collect();
    let paras: BTreeMap<usize, Para> = numbers.iter().filter(|(&p, _)| !in_fallback(d, p)).map(|(&p, &n)| (p, para(d, w.styles, p, n))).collect();
    let place = |p: &Para| at(format!("paragraph {}", p.number));

    let mut body = Vec::new();
    if let Some(b) = d.find("w:body") {
        blocks(d, b, &mut body);
    }

    // Lines whose typed marks follow each other with nothing between them: a list, not headings.
    let mut typed: BTreeSet<usize> = BTreeSet::new();
    let mut last: Option<(usize, Marker)> = None;
    for b in &body {
        let p = if let Block::Para(n) = b { paras.get(n) } else { None };
        if p.map_or(false, |p| !p.words()) {
            continue;
        }
        let next = p.filter(|p| p.can_be_typed()).and_then(|p| Some((p.node, marker(&p.text)?.0)));
        if let (Some(a), Some(b)) = (&last, &next) {
            if follows(&a.1, &b.1) {
                typed.extend([a.0, b.0]);
            }
        }
        last = next;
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
    let mut named = false;
    // Lines that are headings but for their length, by their place here: a number, and how they are set.
    let mut long: Vec<(usize, u32, Look)> = Vec::new();
    let mut numbers: Vec<(u32, Look)> = Vec::new();
    let mut looks: Vec<bool> = with_words
        .iter()
        .enumerate()
        .map(|(at, b)| {
            let Block::Para(n) = b else {
                named = false;
                return false;
            };
            let p = &paras[n];
            // The number of a table or figure, with its title on the same line or on the next one.
            let number = numbered_caption(&p.text);
            let title = std::mem::replace(&mut named, number == Some(false));
            if number.is_some() || title {
                return false;
            }
            if !p.heading {
                c.check("heading-unmarked");
            }
            let is = looks_like_heading(p, usual, 12, 100) && !typed.contains(n);
            if let Some(number) = typed_number(&p.text) {
                let look = Look { centred: p.centred, size: p.size, bold: p.bold };
                if is {
                    numbers.push((number, look));
                } else if looks_like_heading(p, usual, 40, 250) && !typed.contains(n) {
                    long.push((at, number, look));
                }
            }
            is
        })
        .collect();
    // A centred line right above a table with no caption is the table's title, except the document's own first line.
    for at in 1..with_words.len().saturating_sub(1) {
        if let (Block::Para(n), Block::Table(t)) = (with_words[at], with_words[at + 1]) {
            looks[at] &= !(paras[&n].centred && wants_caption(d, &paras, &body, t));
        }
    }
    // A long numbered line belongs with the ones before and after it: "4." is a heading when "3." or "5." is.
    while let Some(k) = long.iter().position(|(_, n, l)| numbers.iter().any(|(m, o)| o == l && m.abs_diff(*n) == 1)) {
        let (at, number, look) = long.remove(k);
        looks[at] = true;
        numbers.push((number, look));
    }
    let mut heads: BTreeSet<usize> = BTreeSet::new();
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
                    heads.insert(*n);
                    c.found(Finding::new("heading-unmarked", Status::NeedsReview, None, place(&paras[n]), &[("text", short(&paras[n].text, 80))]));
                }
            }
        }
        i = end.max(i) + 1;
    }

    // Lists and outlines typed by hand, in the body, in each cell and in each text box.
    let mut containers = vec![body.clone()];
    for x in d.find_all("w:tc").into_iter().chain(d.find_all("w:txbxcontent")).filter(|&x| !in_fallback(d, x)) {
        let mut b = Vec::new();
        blocks(d, x, &mut b);
        containers.push(b);
    }
    for list in &containers {
        let mut nodes = Vec::new();
        let mut lines = Vec::new();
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
            nodes.push(p);
            lines.push(match p {
                Some(p) if p.listed && !p.heading => Line::Between,
                Some(p) if p.can_be_typed() && !heads.contains(&p.node) && !(p.centred && marker(&p.text).is_none()) => typed_line(d, w.styles, p.node),
                _ => Line::End,
            });
        }
        for o in outlines(&lines) {
            let at = |i: &Item| nodes[i.line].expect("only a paragraph has a mark");
            let status = if o.iter().all(|i| matches!(i.marker, Marker::Bullet { sure: false })) { Status::NeedsReview } else { Status::Fail };
            c.found(Finding::new("list-unmarked", status, None, place(at(&o[0])), &[("items", o.len().to_string()), ("marker", o[0].mark.clone())]));
            o.iter().for_each(|i| c.mark(at(i).node));
        }
    }

    // Empty paragraphs between things. Word needs one between two tables, and one at the end.
    for (i, b) in body.iter().enumerate() {
        let Block::Para(n) = b else { continue };
        c.check("spacing-empty");
        let p = &paras[n];
        let between_tables = i > 0 && matches!(body[i - 1], Block::Table(_)) && matches!(body.get(i + 1), Some(Block::Table(_)));
        if !p.heading && i + 1 < body.len() && !between_tables && is_blank(d, *n) {
            c.found_grouped("docx spacing-empty".into(), Finding::new("spacing-empty", Status::NeedsReview, None, place(p), &[]));
            c.mark(*n);
        }
    }

    // Justified text, and very small text, wherever it is.
    for p in paras.values().filter(|p| p.words()) {
        c.check("text-justified");
        if p.justified {
            c.found_grouped("docx text-justified".into(), Finding::new("text-justified", Status::NeedsReview, None, place(p), &[]));
            c.mark(p.node);
        }
        if let Some(z) = p.size {
            c.check("text-small");
            if (z as f64) < SMALL_POINTS * 2.0 {
                let points = if z % 2 == 0 { (z / 2).to_string() } else { format!("{}.5", z / 2) };
                c.found_grouped(format!("docx text-small {z}"), Finding::new("text-small", Status::NeedsReview, None, place(p), &[("size", points)]));
                c.mark(p.node);
            }
        }
    }

    links(w, &at, c);
    tables(w, &paras, &containers, &at, c);
    objects(w, c);
    language(w, &paras, c);
    settings(w, c);
}

/// Whether a line begins as a caption does, "Table 1" or "Figure 4.2.", and whether its title is on it too.
fn numbered_caption(text: &str) -> Option<bool> {
    let t = squash(text);
    let mut words = t.split(' ');
    let what = words.next()?.to_lowercase();
    if !matches!(what.trim_end_matches('.'), "table" | "figure" | "fig") {
        return None;
    }
    let number = words.next()?;
    // "1", "4.2.", "A1" or "S3:", and not "Table of Contents".
    let digits = number.strip_prefix(|c: char| c.is_ascii_uppercase()).unwrap_or(number);
    (digits.starts_with(|c: char| c.is_ascii_digit()) && digits.chars().all(|c| c.is_ascii_digit() || ".-:)".contains(c))).then(|| words.next().is_some())
}

/// How a paragraph is set, to tell which of a file's lines are headings of the same level.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Look {
    pub(crate) centred: bool,
    /// In half-points, when it is known.
    pub(crate) size: Option<u32>,
    pub(crate) bold: bool,
}

pub(crate) fn look(d: &Dom, styles: &Styles, node: usize) -> Look {
    let p = para(d, styles, node, 0);
    Look { centred: p.centred, size: p.size, bold: p.bold }
}

/// The number a line begins with, as in "4. Which of these?" or "4) Which of these?".
fn typed_number(text: &str) -> Option<u32> {
    let (first, rest) = text.trim_start().split_once(char::is_whitespace)?;
    let digits = first.strip_suffix(['.', ')'])?;
    (digits.len() <= 2 && !rest.trim().is_empty()).then(|| digits.parse().ok())?
}

/// Whether a line of up to so many words and characters is set as a heading is.
fn looks_like_heading(p: &Para, usual: Option<u32>, words: usize, chars: usize) -> bool {
    let t = squash(&p.text);
    let named = |s: &str| p.style.contains(s);
    if p.heading || p.listed || named("caption") || named("toc ") || named("subtitle") || named("quote") || named("list") {
        return false;
    }
    if t.chars().count() > chars || t.split(' ').count() > words || !t.chars().any(char::is_alphabetic) || t.ends_with(['.', ',', ';']) || t.contains("__") {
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

/// Whether a table of two rows and columns or more has no title in its properties, and no caption above or below it in the
/// list of blocks it is in.
fn wants_caption(d: &Dom, paras: &BTreeMap<usize, Para>, list: &[Block], t: usize) -> bool {
    let child = |n: usize, name: &str| d.element_children(n).find(|&x| d.local(x) == Some(name));
    let rows: Vec<usize> = d.element_children(t).filter(|&r| d.local(r) == Some("tr")).collect();
    if rows.len() < 2 || rows.iter().all(|&r| d.element_children(r).filter(|&x| d.local(x) == Some("tc")).count() < 2) {
        return false;
    }
    let titled = child(t, "tblpr").map_or(false, |p| ["tblcaption", "tbldescription"].iter().any(|n| child(p, n).and_then(|x| d.attr_local(x, "val")).map_or(false, |v| !v.trim().is_empty())));
    let is_caption = |b: Option<&Block>| matches!(b, Some(Block::Para(n)) if paras.get(n).map_or(false, |p| p.style == "caption" && p.words()));
    let k = list.iter().position(|b| *b == Block::Table(t));
    !titled && !k.map_or(false, |k| (k > 0 && is_caption(list.get(k - 1))) || is_caption(list.get(k + 1)))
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
        if containers.iter().filter(|l| l.contains(&Block::Table(t))).all(|l| wants_caption(d, paras, l, t)) {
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
            c.mark(x);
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
