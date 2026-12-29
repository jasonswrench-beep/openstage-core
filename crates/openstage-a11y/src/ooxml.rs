//! The checks of a Word file (.docx) and a PowerPoint file (.pptx).

use crate::contrast::{hex, minimum_words, parse_css_color, ratio_words, text_contrast, Rgb, Weight};
use crate::dom::{squash, Dom};
use crate::html::{lang_tag_ok, outline_rules, placeholder_alt, placeholder_title, Heading};
use crate::paths::{dir, resolve};
use crate::report::{Collector, Finding, Status, Where};
use crate::zip::Zip;
use std::collections::BTreeMap;

const VAGUE: &[&str] = &["here", "click here", "click", "more", "read more", "learn more", "more info", "info", "link", "this link", "this", "details", "go"];

pub(crate) fn xml(zip: &Zip, name: &str) -> Option<Dom> {
    zip.text(name).ok().map(|t| Dom::parse_xml(&t))
}

/// Where a relationship of type `kind` in a `.rels` part points, as a path in the archive.
pub(crate) fn rel_target(zip: &Zip, rels: &str, source_dir: &str, kind_suffix: &str) -> Option<String> {
    let d = xml(zip, rels)?;
    d.find_all("relationship")
        .into_iter()
        .find(|&r| d.attr(r, "type").map_or(false, |t| t.ends_with(kind_suffix)))
        .and_then(|r| d.attr(r, "target"))
        .and_then(|t| resolve(source_dir, t))
}

pub(crate) fn rels_map(zip: &Zip, rels: &str, source_dir: &str) -> BTreeMap<String, String> {
    let mut m = BTreeMap::new();
    if let Some(d) = xml(zip, rels) {
        for r in d.find_all("relationship") {
            if let (Some(id), Some(t)) = (d.attr(r, "id"), d.attr(r, "target")) {
                if let Some(p) = resolve(source_dir, t) {
                    m.insert(id.to_string(), p);
                }
            }
        }
    }
    m
}

fn core_title(zip: &Zip, c: &mut Collector, what: &str) {
    c.check("page-title");
    let at = Where::file("docProps/core.xml");
    let title = xml(zip, "docProps/core.xml").and_then(|d| d.find("dc:title").map(|t| d.text(t))).unwrap_or_default();
    if title.is_empty() {
        c.found(Finding::new("page-title", Status::Fail, None, at, &[("what", what.into())]));
    } else if placeholder_title(&title) {
        c.found(Finding::new("page-title", Status::Fail, Some("placeholder"), at, &[("what", what.into()), ("title", title)]));
    }
}

fn lang_finding(c: &mut Collector, lang: Option<String>, at: Where, what: &str) {
    c.check("page-lang");
    match lang {
        None => c.found(Finding::new("page-lang", Status::Fail, None, at, &[("what", what.into())])),
        Some(l) if !lang_tag_ok(&l) => c.found(Finding::new("page-lang", Status::Fail, Some("invalid"), at, &[("what", what.into()), ("lang", l)])),
        _ => {}
    }
}

fn true_flag(d: &Dom, n: usize) -> bool {
    d.attr_local(n, "val").map_or(true, |v| !matches!(v, "0" | "false" | "off"))
}

pub(crate) fn ooxml_hex(v: &str) -> Option<Rgb> {
    if v.len() == 6 && v.chars().all(|c| c.is_ascii_hexdigit()) {
        parse_css_color(&format!("#{v}")).map(|c| c.rgb)
    } else {
        None
    }
}

/// A picture, chart or diagram's description, by its `docPr` (Word) or `cNvPr` (PowerPoint) element.
fn picture_alt(d: &Dom, pr: usize, file: &str, slide: Option<u32>, c: &mut Collector) -> bool {
    let decorative = d.descendants(pr).into_iter().any(|e| d.local(e) == Some("decorative") && d.attr_local(e, "val").map_or(false, |v| v == "1" || v == "true"));
    let at = Where { file: Some(file.into()), id: d.attr(pr, "id").map(str::to_string), object: d.attr(pr, "name").map(str::to_string), slide, ..Where::default() };
    if decorative {
        return false;
    }
    c.check("alt-missing");
    let alt = squash(d.attr(pr, "descr").unwrap_or(""));
    let alt = if alt.is_empty() { squash(d.attr(pr, "title").unwrap_or("")) } else { alt };
    if alt.is_empty() {
        c.found(Finding::new("alt-missing", Status::Fail, None, at, &[]));
        c.mark(pr);
        return false;
    }
    c.check("alt-weak");
    let lower = alt.to_lowercase();
    if placeholder_alt(&alt, d.attr(pr, "name")) {
        c.found(Finding::new("alt-weak", Status::Fail, None, at, &[("alt", alt)]));
        c.mark(pr);
    } else if lower.contains("description automatically generated") {
        c.found(Finding::new("alt-weak", Status::NeedsReview, None, at, &[("alt", alt)]));
        c.mark(pr);
    }
    true
}

#[derive(Debug, Clone, Default)]
pub(crate) struct WStyle {
    pub(crate) name: String,
    based_on: Option<String>,
    outline: Option<u8>,
    pub(crate) color: Option<String>,
    /// In half-points.
    pub(crate) size: Option<u32>,
    pub(crate) bold: Option<bool>,
    shading: Option<Rgb>,
    /// In a real list (`numPr`), or taken out of one (`numId` 0).
    pub(crate) numbered: Option<bool>,
    pub(crate) justified: Option<bool>,
    pub(crate) centred: Option<bool>,
    pub(crate) align: Option<String>,
    pub(crate) italic: Option<bool>,
    /// Its font for ordinary letters, as `w:rFonts` names it: `ascii`, or `asciiTheme` for one of the theme's.
    pub(crate) font: Option<(&'static str, String)>,
    /// Where its lines start, and its first line from there (less than 0 for a hanging one), in twentieths of a point.
    pub(crate) left: Option<i32>,
    pub(crate) first: Option<i32>,
    /// The height of its lines and the rule for it.
    pub(crate) line: Option<(u32, String)>,
    /// The space before and after, in twentieths of a point.
    pub(crate) before: Option<u32>,
    pub(crate) after: Option<u32>,
    /// The space is left to Word, whatever `before` and `after` say.
    pub(crate) before_auto: Option<bool>,
    pub(crate) after_auto: Option<bool>,
    /// No space between paragraphs of one style.
    pub(crate) close: Option<bool>,
}

/// What a paragraph's properties (its own or its style's) say about lists and alignment.
pub(crate) fn para_props(d: &Dom, ppr: usize, s: &mut WStyle) {
    for p in d.element_children(ppr) {
        match d.local(p) {
            Some("numpr") => {
                let id = d.element_children(p).find(|&x| d.local(x) == Some("numid")).and_then(|x| d.attr_local(x, "val"));
                s.numbered = Some(id != Some("0"));
            }
            Some("jc") => {
                let v = d.attr_local(p, "val");
                s.justified = v.map(|v| matches!(v, "both" | "distribute" | "lowKashida" | "mediumKashida" | "highKashida" | "thaiDistribute"));
                s.centred = v.map(|v| v == "center");
                s.align = v.map(str::to_string);
            }
            Some("spacing") => {
                let space = |k: &str| d.attr_local(p, k).and_then(|v| v.parse().ok());
                s.before = space("before").or(s.before);
                s.after = space("after").or(s.after);
                let auto = |k: &str| d.attr_local(p, k).map(|v| matches!(v, "1" | "true" | "on"));
                s.before_auto = auto("beforeautospacing").or(s.before_auto);
                s.after_auto = auto("afterautospacing").or(s.after_auto);
                if let Some(l) = space("line") {
                    s.line = Some((l, d.attr_local(p, "linerule").unwrap_or("auto").to_string()));
                }
            }
            Some("ind") => {
                let size = |k: &str| d.attr_local(p, k).and_then(|v| v.parse::<i32>().ok());
                s.left = size("start").or(size("left")).or(s.left);
                s.first = size("hanging").map(|h| -h).or(size("firstline")).or(s.first);
            }
            Some("contextualspacing") => s.close = Some(true_flag(d, p)),
            _ => {}
        }
    }
}

fn run_props(d: &Dom, rpr: usize, s: &mut WStyle) {
    for p in d.element_children(rpr) {
        match d.local(p) {
            Some("color") => s.color = d.attr_local(p, "val").map(str::to_string),
            Some("sz") => s.size = d.attr_local(p, "val").and_then(|v| v.parse().ok()),
            Some("b") => s.bold = Some(true_flag(d, p)),
            Some("i") => s.italic = Some(true_flag(d, p)),
            Some("rfonts") => s.font = d.attr_local(p, "asciitheme").map(|v| ("asciiTheme", v.to_string())).or(d.attr_local(p, "ascii").map(|v| ("ascii", v.to_string()))).or(s.font.take()),
            Some("shd") => s.shading = d.attr_local(p, "fill").and_then(ooxml_hex),
            Some("highlight") => s.shading = d.attr_local(p, "val").and_then(highlight),
            _ => {}
        }
    }
}

fn highlight(v: &str) -> Option<Rgb> {
    Some(match v {
        "yellow" => [255, 255, 0],
        "green" => [0, 255, 0],
        "cyan" => [0, 255, 255],
        "magenta" => [255, 0, 255],
        "blue" => [0, 0, 255],
        "red" => [255, 0, 0],
        "darkBlue" => [0, 0, 128],
        "darkCyan" => [0, 128, 128],
        "darkGreen" => [0, 128, 0],
        "darkMagenta" => [128, 0, 128],
        "darkRed" => [128, 0, 0],
        "darkYellow" => [128, 128, 0],
        "darkGray" => [128, 128, 128],
        "lightGray" => [192, 192, 192],
        "black" => [0, 0, 0],
        "white" => [255, 255, 255],
        _ => return None,
    })
}

pub(crate) struct Styles {
    map: BTreeMap<String, WStyle>,
    pub(crate) defaults: WStyle,
    /// The style of a paragraph that names none (Normal).
    default_paragraph: Option<String>,
    /// How far apart the tab stops are that nobody set.
    pub(crate) tab: i32,
}

impl Styles {
    /// What a paragraph says of its place, or its style, or the defaults.
    pub(crate) fn said<T>(&self, own: &WStyle, style: Option<&str>, of: impl Fn(&WStyle) -> Option<T>) -> Option<T> {
        of(own).or_else(|| self.chain(style).into_iter().find_map(&of)).or_else(|| of(&self.defaults))
    }

    /// The style a paragraph has: the one it names, else the default one.
    pub(crate) fn paragraph<'a>(&'a self, named: Option<&'a str>) -> Option<&'a str> {
        named.or(self.default_paragraph.as_deref())
    }

    /// A run's look: the defaults, then the paragraph's style, the run's style and the run's own properties.
    pub(crate) fn run_look(&self, d: &Dom, pstyle: Option<&str>, rpr: Option<usize>) -> WStyle {
        let mut eff = self.defaults.clone();
        let mut layers: Vec<&WStyle> = self.chain(pstyle);
        layers.reverse();
        let mut rlayers = self.chain(style_id(d, rpr, "rstyle"));
        rlayers.reverse();
        let mut own = WStyle::default();
        if let Some(rp) = rpr {
            run_props(d, rp, &mut own);
        }
        for s in layers.into_iter().chain(rlayers).chain(std::iter::once(&own)) {
            if s.color.is_some() { eff.color = s.color.clone(); }
            if s.size.is_some() { eff.size = s.size; }
            if s.bold.is_some() { eff.bold = s.bold; }
            if s.italic.is_some() { eff.italic = s.italic; }
            if s.font.is_some() { eff.font = s.font.clone(); }
            if s.shading.is_some() { eff.shading = s.shading; }
        }
        eff
    }

    pub(crate) fn chain(&self, id: Option<&str>) -> Vec<&WStyle> {
        let mut out = Vec::new();
        let mut cur = id.map(str::to_string);
        while let Some(i) = cur {
            let Some(s) = self.map.get(&i) else { break };
            if out.len() > 12 {
                break;
            }
            out.push(s);
            cur = s.based_on.clone();
        }
        out
    }

    pub(crate) fn heading_level(&self, id: Option<&str>) -> Option<u8> {
        for s in self.chain(id) {
            if let Some(l) = s.outline {
                return if l < 9 { Some(l + 1) } else { None };
            }
            let n = s.name.to_ascii_lowercase();
            if n == "title" {
                return Some(1);
            }
            if let Some(k) = n.strip_prefix("heading ").and_then(|k| k.parse::<u8>().ok()) {
                return Some(k);
            }
        }
        None
    }
}

fn read_styles(zip: &Zip, path: &str) -> Styles {
    let mut map = BTreeMap::new();
    let mut defaults = WStyle::default();
    let mut default_paragraph = None;
    if let Some(d) = xml(zip, path) {
        for s in d.find_all("w:style") {
            let Some(id) = d.attr_local(s, "styleid") else { continue };
            let mut st = WStyle::default();
            for p in d.element_children(s) {
                match d.local(p) {
                    Some("name") => st.name = d.attr_local(p, "val").unwrap_or("").to_string(),
                    Some("basedon") => st.based_on = d.attr_local(p, "val").map(str::to_string),
                    Some("ppr") => {
                        para_props(&d, p, &mut st);
                        if let Some(o) = d.element_children(p).find(|&x| d.local(x) == Some("outlinelvl")) {
                            st.outline = d.attr_local(o, "val").and_then(|v| v.parse().ok());
                        }
                    }
                    Some("rpr") => run_props(&d, p, &mut st),
                    _ => {}
                }
            }
            if d.attr_local(s, "type") == Some("paragraph") && d.attr_local(s, "default").map_or(false, |v| v == "1" || v == "true") {
                default_paragraph = Some(id.to_string());
            }
            map.insert(id.to_string(), st);
        }
        if let Some(rpr) = d.find("w:rprdefault").and_then(|r| d.element_children(r).find(|&x| d.local(x) == Some("rpr"))) {
            run_props(&d, rpr, &mut defaults);
        }
        if let Some(ppr) = d.find("w:pprdefault").and_then(|r| d.element_children(r).find(|&x| d.local(x) == Some("ppr"))) {
            para_props(&d, ppr, &mut defaults);
        }
    }
    let settings = path.rsplit_once('/').map_or("settings.xml".into(), |x| format!("{}/settings.xml", x.0));
    let tab = xml(zip, &settings).and_then(|d| d.attr_local(d.find("w:defaulttabstop")?, "val")?.parse().ok()).filter(|t| *t > 0).unwrap_or(720);
    Styles { map, defaults, default_paragraph, tab }
}

pub(crate) fn style_id<'a>(d: &'a Dom, pr: Option<usize>, tag: &str) -> Option<&'a str> {
    pr.and_then(|p| d.element_children(p).find(|&x| d.local(x) == Some(tag))).and_then(|s| d.attr_local(s, "val"))
}

/// A Word file's main part as the checks read it.
pub(crate) struct WordFile {
    pub(crate) main: String,
    pub(crate) d: Dom,
    pub(crate) styles: Styles,
}

/// The level of a paragraph that is a heading, by its own outline level or its style.
pub(crate) fn heading_of(d: &Dom, styles: &Styles, p: usize) -> Option<u8> {
    let ppr = d.element_children(p).find(|&x| d.local(x) == Some("ppr"));
    let direct = ppr.and_then(|pp| d.element_children(pp).find(|&x| d.local(x) == Some("outlinelvl"))).and_then(|o| d.attr_local(o, "val")).and_then(|v| v.parse::<u8>().ok());
    match direct {
        Some(l) if l < 9 => Some(l + 1),
        Some(_) => None,
        None => styles.heading_level(styles.paragraph(style_id(d, ppr, "pstyle"))),
    }
}

pub fn check_docx(bytes: &[u8], c: &mut Collector) -> Result<u32, String> {
    read_docx(bytes, c).map(|_| 1)
}

/// Checks a Word file, and gives what was read for the repairs.
pub(crate) fn read_docx(bytes: &[u8], c: &mut Collector) -> Result<WordFile, String> {
    let zip = Zip::open(bytes)?;
    let main = rel_target(&zip, "_rels/.rels", "", "/officeDocument").unwrap_or_else(|| "word/document.xml".to_string());
    let doc_text = zip.text(&main).map_err(|_| "it has no main document part, so it is not a Word file".to_string())?;
    let d = Dom::parse_xml(&doc_text);
    let word = dir(&main);
    let styles = read_styles(&zip, &format!("{word}/styles.xml"));
    core_title(&zip, c, "Word file");

    // 3.1.1: the document's language, from the default run properties or the settings.
    let lang = xml(&zip, &format!("{word}/styles.xml"))
        .and_then(|s| s.find("w:rprdefault").and_then(|r| s.find_in(r, "w:lang")).and_then(|l| s.attr_local(l, "val").map(str::to_string)))
        .or_else(|| xml(&zip, &format!("{word}/settings.xml")).and_then(|s| s.find("w:themefontlang").and_then(|l| s.attr_local(l, "val").map(str::to_string))));
    lang_finding(c, lang.clone(), Where::file(&format!("{word}/styles.xml")), "Word file");

    let page_bg = d.find("w:background").and_then(|b| d.attr_local(b, "color")).and_then(ooxml_hex).unwrap_or([255, 255, 255]);
    let mut outline: Vec<Heading> = Vec::new();
    let mut pictures = false;
    let paragraphs = d.find_all("w:p");
    for (pi, &p) in paragraphs.iter().enumerate() {
        let ppr = d.element_children(p).find(|&x| d.local(x) == Some("ppr"));
        let pstyle = styles.paragraph(style_id(&d, ppr, "pstyle"));
        let level = heading_of(&d, &styles, p);
        let at = Where { file: Some(main.clone()), object: Some(format!("paragraph {}", pi + 1)), ..Where::default() };
        let text = squash(&d.find_all_in(p, "w:t").into_iter().map(|t| d.text_raw(t)).collect::<String>());
        if let Some(level) = level {
            c.check("heading-empty");
            if text.is_empty() {
                c.found(Finding::new("heading-empty", Status::Fail, None, at.clone(), &[]));
            } else {
                // An empty one is not part of the outline: its own finding says to take it out.
                outline.push(Heading { level, at: at.clone() });
            }
        }
        // 1.4.3: each run with a colour of its own.
        let para_shd = ppr.and_then(|pp| d.element_children(pp).find(|&x| d.local(x) == Some("shd"))).and_then(|s| d.attr_local(s, "fill")).and_then(ooxml_hex);
        let cell_shd = d.ancestors(p).find(|&a| d.local(a) == Some("tc")).and_then(|tc| d.element_children(tc).find(|&x| d.local(x) == Some("tcpr"))).and_then(|pr| d.element_children(pr).find(|&x| d.local(x) == Some("shd"))).and_then(|s| d.attr_local(s, "fill")).and_then(ooxml_hex);
        for r in d.element_children(p).flat_map(|x| if d.local(x) == Some("hyperlink") { d.element_children(x).collect::<Vec<_>>() } else { vec![x] }).filter(|&x| d.local(x) == Some("r")) {
            let run_text: String = d.element_children(r).filter(|&t| d.local(t) == Some("t")).map(|t| d.text_raw(t)).collect();
            if run_text.trim().is_empty() {
                continue;
            }
            let rpr = d.element_children(r).find(|&x| d.local(x) == Some("rpr"));
            let eff = styles.run_look(&d, pstyle, rpr);
            let Some(fg) = eff.color.as_deref().and_then(ooxml_hex) else { continue };
            let bg = eff.shading.or(para_shd).or(cell_shd).unwrap_or(page_bg);
            c.check("contrast-text");
            let size_pt = eff.size.unwrap_or(22) as f64 / 2.0;
            let w = if eff.bold == Some(true) { Weight::Bold } else { Weight::Normal };
            let res = text_contrast(fg, bg, size_pt, w);
            if res.status != Status::Pass {
                let size = if res.large { "large" } else { "normal" };
                let params = [("foreground", hex(fg)), ("background", hex(bg)), ("ratio", ratio_words(res.ratio)), ("minimum", minimum_words(res.minimum)), ("size", size.to_string())];
                c.found_grouped(format!("docx {} {} {size}", hex(fg), hex(bg)), Finding::new("contrast-text", res.status, res.variant, at.clone(), &params));
                c.mark(r);
            }
        }
    }
    outline_rules(&outline, c);

    // 1.1.1: pictures, charts and diagrams.
    for pr in d.find_all("wp:docpr") {
        let holder = d.parent(pr);
        let uri = holder.and_then(|h| d.find_in(h, "a:graphicdata")).and_then(|g| d.attr(g, "uri")).unwrap_or("");
        if uri.ends_with("/picture") || uri.ends_with("/chart") || uri.ends_with("/diagram") || uri.contains("chartex") {
            pictures |= picture_alt(&d, pr, &main, None, c);
        } else if uri.ends_with("/wordprocessingGroup") || uri.ends_with("/wordprocessingCanvas") || (uri.ends_with("/wordprocessingShape") && holder.map_or(false, |h| !crate::word::has_words(&d, h))) {
            // A shape with words in it is read by its words; a group is one picture.
            pictures |= picture_alt(&d, pr, &main, None, c);
        }
    }
    for shape in d.find_all("v:shape") {
        // Word keeps an old-style copy of a new shape in mc:Fallback; the new one has been checked.
        if d.find_in(shape, "v:imagedata").is_some() && !d.has_ancestor(shape, "mc:fallback") {
            c.check("alt-missing");
            let alt = d.attr(shape, "alt").map(squash).unwrap_or_default();
            if alt.is_empty() {
                c.found(Finding::new("alt-missing", Status::Fail, None, Where { file: Some(main.clone()), id: d.attr(shape, "id").map(str::to_string), ..Where::default() }, &[]));
                c.mark(shape);
            } else {
                pictures = true;
            }
        }
    }

    // 1.3.1: tables.
    for (ti, t) in d.find_all("w:tbl").into_iter().enumerate() {
        let rows: Vec<usize> = d.element_children(t).filter(|&r| d.local(r) == Some("tr")).collect();
        let cols = rows.iter().map(|&r| d.element_children(r).filter(|&x| d.local(x) == Some("tc")).count()).max().unwrap_or(0);
        if rows.len() < 2 || cols < 2 {
            continue;
        }
        c.check("table-headers");
        let header = d.element_children(rows[0]).find(|&x| d.local(x) == Some("trpr")).and_then(|pr| d.element_children(pr).find(|&x| d.local(x) == Some("tblheader"))).map_or(false, |h| true_flag(&d, h));
        if !header {
            c.found(Finding::new("table-headers", Status::Fail, None, Where { file: Some(main.clone()), object: Some(format!("table {}", ti + 1)), ..Where::default() }, &[]));
        }
    }

    // 2.4.4: links.
    for (li, h) in d.find_all("w:hyperlink").into_iter().enumerate() {
        let text = squash(&d.find_all_in(h, "w:t").into_iter().map(|t| d.text_raw(t)).collect::<String>());
        let alt = d.find_in(h, "wp:docpr").and_then(|p| d.attr(p, "descr")).map(squash).unwrap_or_default();
        let at = Where { file: Some(main.clone()), object: Some(format!("link {}", li + 1)), ..Where::default() };
        c.check("link-name");
        if text.is_empty() && alt.is_empty() {
            c.found(Finding::new("link-name", Status::Fail, None, at, &[]));
        } else if !text.is_empty() {
            c.check("link-vague");
            let plain: String = text.to_lowercase().chars().filter(|ch| ch.is_alphanumeric() || ch.is_whitespace()).collect();
            if VAGUE.contains(&squash(&plain).as_str()) {
                c.found(Finding::new("link-vague", Status::NeedsReview, None, at, &[("text", text)]));
            }
        }
    }

    crate::word::check(&crate::word::Word { zip: &zip, d: &d, styles: &styles, main: &main, folder: &word, lang: lang.as_deref(), has_headings: !outline.is_empty() }, c);
    for h in &outline {
        c.check("heading-deep");
        if h.level > 6 {
            c.found(Finding::new("heading-deep", Status::Fail, None, h.at.clone(), &[("level", h.level.to_string())]));
        }
    }

    c.ask("reading-order");
    c.ask("color-only");
    if pictures {
        c.ask("alt-meaning");
    }
    Ok(WordFile { main, d, styles })
}

/// A presentation as the checks read it.
pub(crate) struct SlidesFile {
    /// The part with the list of slides.
    pub(crate) main: String,
    /// The slides' parts, in order.
    pub(crate) slides: Vec<String>,
}

pub(crate) fn read_pptx(bytes: &[u8], c: &mut Collector) -> Result<SlidesFile, String> {
    let zip = Zip::open(bytes)?;
    let main = rel_target(&zip, "_rels/.rels", "", "/officeDocument").unwrap_or_else(|| "ppt/presentation.xml".to_string());
    let pres = xml(&zip, &main).ok_or("it has no presentation part, so it is not a PowerPoint file")?;
    let ppt = dir(&main);
    let rels = rels_map(&zip, &format!("{ppt}/_rels/{}.rels", main.rsplit('/').next().unwrap_or("presentation.xml")), &ppt);
    core_title(&zip, c, "presentation");
    let slides: Vec<String> = pres.find_all("p:sldid").into_iter().filter_map(|s| pres.attr(s, "r:id").and_then(|id| rels.get(id)).cloned()).collect();
    let mut lang = pres.find_all("a:defrpr").into_iter().find_map(|r| pres.attr(r, "lang").map(str::to_string));
    let mut pictures = false;
    let mut video = false;
    let mut deck = crate::slides::Deck::default();
    let seen = crate::picture::Pictures::of(&zip);
    for (si, path) in slides.iter().enumerate() {
        let n = si as u32 + 1;
        let Some(d) = xml(&zip, path) else {
            c.limit(&format!("Slide {n} could not be read."));
            continue;
        };
        if lang.is_none() {
            lang = d.elements().into_iter().find_map(|e| if matches!(d.local(e), Some("rpr") | Some("endpararpr") | Some("defrpr")) { d.attr(e, "lang").map(str::to_string) } else { None });
        }
        c.check("slide-title");
        if crate::slides::title(&d).is_none() {
            c.found(Finding::new("slide-title", Status::Fail, None, Where { file: Some(path.clone()), slide: Some(n), ..Where::default() }, &[("slide", n.to_string())]));
        }
        // Pictures and shapes with nothing said about them, by the outermost group they are in: a drawing made of many
        // shapes is one picture to describe, not one for each shape.
        let mut grouped: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
        for pic in d.find_all("p:pic") {
            let Some(pr) = d.find_in(pic, "p:cnvpr") else { continue };
            if d.has_ancestor(pic, "mc:fallback") {
                continue;
            }
            if d.find_in(pic, "a:videofile").is_some() || d.descendants(pic).into_iter().any(|e| d.local(e) == Some("media")) {
                video = true;
                c.check("captions-missing");
                c.found(Finding::new("captions-missing", Status::NeedsReview, Some("unknown"), Where { file: Some(path.clone()), slide: Some(n), id: d.attr(pr, "id").map(str::to_string), ..Where::default() }, &[]));
            }
            // A group's own description covers what is in it.
            if !crate::slides::passed_over(&d, pic) {
                match crate::slides::group_of(&d, pic, pr) {
                    Some(g) => grouped.entry(g).or_default().push(pr),
                    None => pictures |= picture_alt(&d, pr, path, Some(n), c),
                }
            }
        }
        // Shapes with no words, and lines: a shape with words is read by its words.
        for sp in d.find_all("p:sp").into_iter().chain(d.find_all("p:cxnsp")) {
            let text_box = d.find_in(sp, "p:cnvsppr").and_then(|p| d.attr(p, "txbox")).map_or(false, |v| v == "1" || v == "true");
            let words = d.find_all_in(sp, "a:t").into_iter().any(|t| !d.text_raw(t).trim().is_empty());
            if words || text_box || d.find_in(sp, "p:ph").is_some() || crate::slides::passed_over(&d, sp) {
                continue;
            }
            if let Some(pr) = d.find_in(sp, "p:cnvpr") {
                match crate::slides::group_of(&d, sp, pr) {
                    Some(g) => grouped.entry(g).or_default().push(pr),
                    None => pictures |= picture_alt(&d, pr, path, Some(n), c),
                }
            }
        }
        for (group, inside) in grouped {
            pictures |= picture_alt(&d, if inside.len() > 1 { group } else { inside[0] }, path, Some(n), c);
        }
        for gf in d.find_all("p:graphicframe") {
            let uri = d.find_in(gf, "a:graphicdata").and_then(|g| d.attr(g, "uri")).unwrap_or("");
            if uri.ends_with("/chart") || uri.ends_with("/diagram") || uri.contains("chartex") {
                if let Some(pr) = d.find_in(gf, "p:cnvpr") {
                    pictures |= picture_alt(&d, pr, path, Some(n), c);
                }
            }
            if let Some(tbl) = d.find_in(gf, "a:tbl") {
                let rows = d.find_all_in(tbl, "a:tr");
                let cols = rows.iter().map(|&r| d.element_children(r).filter(|&x| d.local(x) == Some("tc")).count()).max().unwrap_or(0);
                if rows.len() >= 2 && cols >= 2 {
                    c.check("table-headers");
                    let first = d.find_in(tbl, "a:tblpr").map_or(false, |p| matches!(d.attr(p, "firstrow"), Some("1") | Some("true")));
                    if !first {
                        let id = d.find_in(gf, "p:cnvpr").and_then(|p| d.attr(p, "id")).map(str::to_string);
                        c.found(Finding::new("table-headers", Status::Fail, None, Where { file: Some(path.clone()), slide: Some(n), id, ..Where::default() }, &[]));
                        c.mark(tbl);
                    }
                }
            }
        }
        // 2.4.4, run by run.
        for sp in d.find_all("p:sp") {
            for r in d.find_all_in(sp, "a:r") {
                let text: String = d.find_all_in(r, "a:t").into_iter().map(|t| d.text_raw(t)).collect();
                let rpr = d.element_children(r).find(|&x| d.local(x) == Some("rpr"));
                if text.trim().is_empty() || rpr.map_or(true, |rp| d.find_in(rp, "a:hlinkclick").is_none()) {
                    continue;
                }
                let id = d.find_in(sp, "p:cnvpr").and_then(|p| d.attr(p, "id")).map(str::to_string);
                c.check("link-name");
                c.check("link-vague");
                let plain: String = text.to_lowercase().chars().filter(|ch| ch.is_alphanumeric() || ch.is_whitespace()).collect();
                if VAGUE.contains(&squash(&plain).as_str()) {
                    c.found(Finding::new("link-vague", Status::NeedsReview, None, Where { file: Some(path.clone()), slide: Some(n), id, ..Where::default() }, &[("text", squash(&text))]));
                    c.mark(r);
                }
            }
        }
        let look = crate::slides::Look::of(&zip, path, &main);
        crate::slides::Slide { d: &d, path, number: n }.check(&look, &seen, &mut deck, c);
    }
    lang_finding(c, lang.clone(), Where::file(&main), "presentation");
    deck.finish(lang.as_deref(), &main, c);
    c.ask("reading-order");
    c.ask("color-only");
    if pictures {
        c.ask("alt-meaning");
    }
    if video {
        c.ask("captions-accuracy");
        c.ask("flashing");
    }
    Ok(SlidesFile { main, slides })
}
