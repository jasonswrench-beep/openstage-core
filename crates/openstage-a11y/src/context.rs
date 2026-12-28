//! What a finding is about, for a tool to show beside it: the words around the place, the picture that needs a
//! description, or the first rows of the table (`specs/a11y/REPAIRS.md`, "Showing a finding").

use crate::dom::{squash, Dom};
use crate::ooxml::{read_pptx, heading_of, read_docx, rels_map, xml, WordFile};
use crate::paths::dir;
use crate::report::{Collector, Finding, Input};
use crate::text::short;
use crate::zip::Zip;
use crate::{check_with, kind_of, text_of, Error, Options};
use serde::{Deserialize, Serialize};

/// The most rows and columns of a table that are shown, the lines before and after a place, and the longest line.
const ROWS: usize = 8;
const COLUMNS: usize = 8;
const AROUND: usize = 3;
const LONGEST: usize = 600;

/// What a finding is about. Every member can be empty: a finding about the whole file has nothing to show.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Context {
    /// The words at the place and around it, in reading order.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub lines: Vec<Line>,
    /// The first rows of the table a finding is about, as words.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub table: Vec<Vec<String>>,
    /// The rows and columns of the whole table.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub size: Option<(usize, usize)>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub picture: Option<Picture>,
    /// The tag as it is written, in a web page.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub code: Option<String>,
}

/// One line of words: a paragraph, or a line of a slide.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Line {
    pub text: String,
    /// The level, when it is a real heading.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub heading: Option<u8>,
    /// The finding is about this line.
    #[serde(default)]
    pub here: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Picture {
    /// The object's own name, such as "Picture 3".
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub name: String,
    /// What it is: `picture`, `chart`, `diagram` or `drawing`.
    pub kind: String,
    /// The kind of image, such as `image/png`. Empty when there is no image a web page can show.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub media: String,
    #[serde(skip)]
    pub bytes: Vec<u8>,
}

/// What the finding at `index` of the file's report is about. `load` reads a file that a web page names, by its path
/// from the page's folder; nothing is ever read from a network.
pub fn context(name: &str, bytes: &[u8], index: usize, options: &Options, load: &dyn Fn(&str) -> Option<Vec<u8>>) -> Result<Context, Error> {
    let gone = || Error::Read("it no longer has this finding".into());
    // The plain check says why, when the file cannot be read.
    let report = check_with(name, bytes, options, &|href| load(href).map(|b| text_of(&b)))?;
    match kind_of(name, bytes) {
        Some("docx") => {
            let mut c = Collector::new("docx");
            let file = read_docx(bytes, &mut c).map_err(Error::Damaged)?;
            let marks = c.marked().remove(&index).unwrap_or_default();
            let report = c.finish(Input { name: String::new(), kind: "docx".into(), files: 1 });
            let zip = Zip::open(bytes).map_err(Error::Damaged)?;
            Ok(word(&zip, &file, report.findings.get(index).ok_or_else(gone)?, &marks))
        }
        Some("pptx") => {
            let mut c = Collector::new("pptx");
            read_pptx(bytes, &mut c).map_err(Error::Damaged)?;
            let marks = c.marked().remove(&index).unwrap_or_default();
            let zip = Zip::open(bytes).map_err(Error::Damaged)?;
            Ok(slide(&zip, report.findings.get(index).ok_or_else(gone)?, &marks))
        }
        Some("html") => Ok(page(&text_of(bytes), report.findings.get(index).ok_or_else(gone)?, load)),
        _ => Ok(Context::default()),
    }
}

fn media_of(path: &str) -> &'static str {
    match path.rsplit('.').next().unwrap_or("").to_ascii_lowercase().as_str() {
        "png" => "image/png",
        "jpg" | "jpeg" | "jpe" | "jfif" => "image/jpeg",
        "gif" => "image/gif",
        "bmp" | "dib" => "image/bmp",
        "webp" => "image/webp",
        "svg" => "image/svg+xml",
        _ => "",
    }
}

fn words(d: &Dom, n: usize, tag: &str) -> String {
    // Word keeps a second copy of a text box's words in mc:Fallback, for older versions.
    squash(&d.find_all_in(n, tag).into_iter().filter(|&t| !d.has_ancestor(t, "mc:fallback")).map(|t| d.text_raw(t)).collect::<String>())
}

/// The picture in `holder`, by the relationships of the part it is in.
fn picture(zip: &Zip, d: &Dom, holder: usize, part: &str, name: &str) -> Picture {
    let uri = d.find_in(holder, "a:graphicdata").and_then(|g| d.attr(g, "uri")).unwrap_or("");
    let kind = if uri.contains("chart") {
        "chart"
    } else if uri.ends_with("/diagram") {
        "diagram"
    } else if d.find_in(holder, "a:blip").is_some() || d.find_in(holder, "v:imagedata").is_some() {
        "picture"
    } else {
        "drawing"
    };
    let mut p = Picture { name: name.into(), kind: kind.into(), ..Picture::default() };
    // A group is shown by nothing: its first picture alone would be only a part of it.
    let blips = d.find_all_in(holder, "a:blip");
    if kind != "picture" || blips.len() > 1 {
        return p;
    }
    let id = blips.first().and_then(|&b| d.attr_local(b, "embed")).or_else(|| d.find_in(holder, "v:imagedata").and_then(|i| d.attr_local(i, "id")));
    let folder = dir(part);
    let rels = rels_map(zip, &format!("{folder}/_rels/{}.rels", part.rsplit('/').next().unwrap_or("")), &folder);
    if let Some(path) = id.and_then(|i| rels.get(i)) {
        let media = media_of(path);
        if let (false, Ok(b)) = (media.is_empty(), zip.read(path)) {
            p.media = media.into();
            p.bytes = b;
        }
    }
    p
}

/// The places among `lines` a finding is about, with a few lines before and after.
fn around(lines: Vec<Line>) -> Vec<Line> {
    let Some(first) = lines.iter().position(|l| l.here) else { return Vec::new() };
    let last = lines.iter().rposition(|l| l.here).unwrap_or(first).min(first + 12);
    lines.into_iter().skip(first.saturating_sub(AROUND)).take(last - first + 1 + AROUND.min(first) + AROUND).collect()
}

// ---- Word ----

fn word(zip: &Zip, w: &WordFile, f: &Finding, marks: &[usize]) -> Context {
    let d = &w.d;
    let paragraphs = d.find_all("w:p");
    let mut out = Context::default();
    let numbered = f.at.object.as_deref().and_then(|o| o.rsplit_once(' ')).and_then(|(what, n)| Some((what, n.parse::<usize>().ok()?.checked_sub(1)?)));
    let mut node = match numbered {
        Some(("paragraph", n)) => paragraphs.get(n).copied(),
        Some(("table", n)) => d.find_all("w:tbl").get(n).copied(),
        Some(("link", n)) => d.find_all("w:hyperlink").get(n).copied(),
        Some(("control", n)) => d.find_all("w:sdt").get(n).copied(),
        _ => None,
    };
    // An object is named by its number, not by its place.
    if let Some(id) = &f.at.id {
        let is_object = |&n: &usize| matches!(d.name(n), Some("wp:docpr" | "v:shape" | "wp:anchor" | "wp:inline"));
        let by_id = || d.elements().into_iter().find(|n| matches!(d.name(*n), Some("wp:docpr" | "v:shape")) && d.attr(*n, "id") == Some(id));
        node = marks.iter().copied().find(is_object).or_else(by_id);
        if let Some(n) = node {
            let holder = if d.is(n, "wp:docpr") { d.parent(n).unwrap_or(n) } else { n };
            if d.find_in(holder, "w:t").is_none() {
                out.picture = Some(picture(zip, d, holder, &w.main, f.at.object.as_deref().unwrap_or("")));
            }
        }
    }
    let Some(node) = node else { return out };
    if d.is(node, "w:tbl") {
        let rows: Vec<usize> = d.element_children(node).filter(|&r| d.local(r) == Some("tr")).collect();
        let cells = |r: usize| d.element_children(r).filter(|&x| d.local(x) == Some("tc")).collect::<Vec<_>>();
        out.size = Some((rows.len(), rows.iter().map(|&r| cells(r).len()).max().unwrap_or(0)));
        out.table = rows.iter().take(ROWS).map(|&r| cells(r).into_iter().take(COLUMNS).map(|c| short(&words(d, c, "w:t"), 80)).collect()).collect();
        return out;
    }
    // The paragraph it is, or is in; a control can hold several.
    let here: Vec<usize> = if d.is(node, "w:p") {
        vec![node]
    } else {
        d.ancestors(node).filter(|&a| d.is(a, "w:p")).last().map_or_else(|| d.find_all_in(node, "w:p"), |p| vec![p])
    };
    let lines = paragraphs
        .iter()
        .filter(|&&p| here.contains(&p) || !d.ancestors(p).any(|a| d.is(a, "w:p")))
        .map(|&p| Line { text: short(&words(d, p, "w:t"), LONGEST), heading: heading_of(d, &w.styles, p), here: here.contains(&p) })
        .collect();
    out.lines = around(lines);
    out
}

// ---- slides ----

fn slide(zip: &Zip, f: &Finding, marks: &[usize]) -> Context {
    let mut out = Context::default();
    let Some(path) = f.at.file.as_deref().filter(|_| f.at.slide.is_some()) else { return out };
    let Some(d) = xml(zip, path) else { return out };
    let mut shape = None;
    if let Some(id) = &f.at.id {
        let named = |n: &usize| d.is(*n, "p:cnvpr") && d.attr(*n, "id") == Some(id);
        let pr = marks.iter().copied().find(|n| *n < d.nodes.len() && named(n)).or_else(|| d.elements().into_iter().find(named));
        // cNvPr is in nvPicPr (or nvSpPr and so on), which is in the shape.
        shape = pr.and_then(|p| d.parent(p)).and_then(|p| d.parent(p));
        if let Some(s) = shape {
            if d.find_in(s, "a:t").is_none() {
                out.picture = Some(picture(zip, &d, s, path, f.at.object.as_deref().unwrap_or("")));
            }
            if let Some(t) = d.find_in(s, "a:tbl") {
                let rows = d.find_all_in(t, "a:tr");
                let cells = |r: usize| d.find_all_in(r, "a:tc");
                out.size = Some((rows.len(), rows.iter().map(|&r| cells(r).len()).max().unwrap_or(0)));
                out.table = rows.iter().take(ROWS).map(|&r| cells(r).into_iter().take(COLUMNS).map(|c| short(&words(&d, c, "a:t"), 80)).collect()).collect();
                return out;
            }
        }
    }
    // The very lines the finding is about, when it says; else all those of the shape.
    let exact: Vec<usize> = marks.iter().copied().filter(|&m| m < d.nodes.len() && matches!(d.name(m), Some("a:p" | "a:r"))).map(|m| if d.is(m, "a:p") { m } else { d.parent(m).unwrap_or(m) }).collect();
    let title: Vec<usize> = d.find_all("p:sp").into_iter().filter(|&s| d.find_in(s, "p:ph").map_or(false, |p| matches!(d.attr(p, "type"), Some("title" | "ctrTitle")))).collect();
    for p in d.find_all("a:p").into_iter().filter(|&p| !d.has_ancestor(p, "mc:fallback")) {
        let text = short(&crate::slides::words(&d, p), LONGEST);
        if !text.is_empty() && out.lines.len() < 40 {
            let inside = |s: usize| d.ancestors(p).any(|a| a == s);
            out.lines.push(Line { text, heading: title.iter().any(|&t| inside(t)).then_some(1), here: if exact.is_empty() { shape.map_or(false, inside) } else { exact.contains(&p) } });
        }
    }
    out
}

// ---- web pages ----

fn page(text: &str, f: &Finding, load: &dyn Fn(&str) -> Option<Vec<u8>>) -> Context {
    let d = Dom::parse_html(text);
    let mut out = Context::default();
    let node = f.at.element.as_deref().and_then(|e| d.elements().into_iter().find(|&n| d.path(n) == e));
    let node = node.or_else(|| f.at.id.as_deref().and_then(|id| d.elements().into_iter().find(|&n| d.attr(n, "id") == Some(id))));
    let Some(n) = node else { return out };
    let tag = d.name(n).unwrap_or("").to_string();
    let mut code = format!("<{tag}");
    for (k, v) in d.attrs(n) {
        code.push_str(&if v.is_empty() { format!(" {k}") } else { format!(" {k}=\"{}\"", short(v, 200)) });
    }
    code.push('>');
    out.code = Some(short(&code, LONGEST));
    if tag == "img" {
        let src = d.attr(n, "src").unwrap_or("");
        let path = crate::paths::resolve("", src);
        let media = path.as_deref().map_or("", media_of);
        let bytes = if media.is_empty() { None } else { path.as_deref().and_then(load) };
        let kind = "picture".to_string();
        out.picture = Some(match bytes {
            Some(bytes) => Picture { name: src.into(), kind, media: media.into(), bytes },
            None => Picture { name: short(src, 200), kind, ..Picture::default() },
        });
    }
    if tag == "table" {
        let rows = d.find_all_in(n, "tr");
        let cells = |r: usize| d.element_children(r).filter(|&c| matches!(d.name(c), Some("td" | "th"))).collect::<Vec<_>>();
        out.size = Some((rows.len(), rows.iter().map(|&r| cells(r).len()).max().unwrap_or(0)));
        out.table = rows.iter().take(ROWS).map(|&r| cells(r).into_iter().take(COLUMNS).map(|c| short(&d.text(c), 80)).collect()).collect();
        return out;
    }
    if !matches!(tag.as_str(), "html" | "head" | "body" | "title" | "meta") {
        let own = short(&d.text(n), LONGEST);
        // The words of a link or a picture say little without the block they are in.
        let block = |a: usize| matches!(d.name(a), Some("p" | "li" | "td" | "th" | "figure" | "h1" | "h2" | "h3" | "h4" | "h5" | "h6" | "blockquote" | "dd" | "dt"));
        let heading = tag.strip_prefix('h').and_then(|l| l.parse::<u8>().ok()).filter(|l| (1..=6).contains(l));
        let wider = if block(n) { None } else { d.ancestors(n).find(|&a| block(a)).map(|a| short(&d.text(a), LONGEST)) };
        if !own.is_empty() {
            out.lines.push(Line { text: own.clone(), heading, here: true });
        }
        if let Some(w) = wider.filter(|w| !w.is_empty() && *w != own) {
            out.lines.push(Line { text: w, heading: None, here: false });
        }
    }
    out
}
