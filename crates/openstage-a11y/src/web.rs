//! More checks of a web page (A11Y-1 section 6.1, revision 1.2), most of them asked for by campus checkers: long
//! headings and descriptions, how lists and tables are put together, zoom, frames, ARIA attributes and labels. They run
//! on web pages, not on an e-book's pages.

use crate::dom::{squash, Dom, Kind};
use crate::html::{lang_tag_ok, what_of, Ctx, Heading};
use crate::report::{Collector, Finding, Status, Where};
use crate::text::{short, typed_lists, SMALL_POINTS};
use std::collections::BTreeMap;

const LONG: usize = 120;
const LONG_PAGE: usize = 3000;

const OUTDATED: &[&str] = &["acronym", "applet", "basefont", "big", "center", "dir", "font", "frame", "frameset", "noframes", "strike", "tt"];

/// The ARIA 1.2 attributes, and those of 1.3 that browsers know.
const ARIA: &str = "activedescendant atomic autocomplete braillelabel brailleroledescription busy checked colcount colindex colindextext colspan controls current describedby description details disabled dropeffect errormessage expanded flowto grabbed haspopup hidden invalid keyshortcuts label labelledby level live modal multiline multiselectable orientation owns placeholder posinset pressed readonly relevant required roledescription rowcount rowindex rowindextext rowspan selected setsize sort valuemax valuemin valuenow valuetext";

/// What a role needs when it is put on an element that does not have it by itself.
const REQUIRED: &[(&str, &str)] = &[
    ("checkbox", "aria-checked"), ("combobox", "aria-expanded"), ("heading", "aria-level"), ("menuitemcheckbox", "aria-checked"), ("menuitemradio", "aria-checked"),
    ("meter", "aria-valuenow"), ("radio", "aria-checked"), ("scrollbar", "aria-valuenow"), ("slider", "aria-valuenow"), ("switch", "aria-checked"),
];

fn role(dom: &Dom, n: usize) -> String {
    dom.attr(n, "role").and_then(|r| r.split_whitespace().next()).unwrap_or("").to_ascii_lowercase()
}

pub(crate) fn check(cx: &Ctx, ids: &BTreeMap<String, usize>, outline: &[Heading], c: &mut Collector) {
    let dom = cx.dom;
    let elements = dom.elements();
    let shown: Vec<usize> = elements.iter().copied().filter(|&n| !cx.hidden(n)).collect();
    let body = dom.find("body").unwrap_or(dom.root());
    let page = dom.find("body").map_or_else(|| Where::file(cx.file), |b| cx.at(b));

    let words = cx.content_text(body, 0).split_whitespace().count();
    if words > 0 {
        c.check("headings-none");
        if outline.is_empty() {
            c.found(Finding::new("headings-none", Status::Fail, Some("page"), page.clone(), &[]));
        }
        c.check("page-long");
        if words > LONG_PAGE {
            c.found(Finding::new("page-long", Status::NeedsReview, None, page.clone(), &[("words", words.to_string())]));
        }
    }
    for h in outline {
        c.check("heading-deep");
        if h.level > 6 {
            c.found(Finding::new("heading-deep", Status::Fail, None, h.at.clone(), &[("level", h.level.to_string())]));
        }
    }

    // 1.4.4: the viewport setting is in the head, which is never shown.
    for &n in elements.iter().filter(|&&n| dom.is(n, "meta") && dom.attr(n, "name").map_or(false, |v| v.trim().eq_ignore_ascii_case("viewport"))) {
        c.check("zoom-blocked");
        let content = dom.attr(n, "content").unwrap_or("").to_ascii_lowercase();
        let value = |key: &str| content.split([',', ';']).filter_map(|p| p.split_once('=')).find(|(k, _)| k.trim() == key).map(|(_, v)| v.trim().to_string());
        let scale = value("maximum-scale").and_then(|v| v.parse::<f64>().ok()).filter(|s| *s >= 0.0);
        if matches!(value("user-scalable").as_deref(), Some("no" | "0")) || scale.map_or(false, |s| s < 2.0) {
            c.found(Finding::new("zoom-blocked", Status::Fail, None, cx.at(n), &[]));
        } else if let Some(s) = scale.filter(|s| *s < 5.0) {
            c.found(Finding::new("zoom-blocked", Status::NeedsReview, Some("limited"), cx.at(n), &[("scale", format!("{s}"))]));
        }
    }

    let mut frames: BTreeMap<String, Vec<usize>> = BTreeMap::new();
    let mut keys: BTreeMap<String, Vec<usize>> = BTreeMap::new();
    let mut choices: BTreeMap<String, Vec<usize>> = BTreeMap::new();
    for &n in &shown {
        let name = dom.name(n).unwrap_or("");
        let role = role(dom, n);
        let read = !cx.aria_hidden(n);

        if OUTDATED.contains(&name) {
            c.found_grouped(format!("html tag-outdated {name}"), Finding::new("tag-outdated", Status::NeedsReview, None, cx.at(n), &[("element", name.to_string())]));
        }
        c.check("tag-outdated");
        if name != "html" {
            if let Some(l) = dom.attr(n, "lang").map(str::trim).filter(|l| !l.is_empty()) {
                c.check("lang-part");
                if !lang_tag_ok(l) {
                    c.found(Finding::new("lang-part", Status::Fail, None, cx.at(n), &[("lang", l.to_string())]));
                }
            }
        }
        if let Some(k) = dom.attr(n, "accesskey").map(|k| k.trim().to_lowercase()).filter(|k| !k.is_empty()) {
            keys.entry(k).or_default().push(n);
        }
        for (a, _) in dom.attrs(n).iter().filter(|(a, _)| a.starts_with("aria-")) {
            c.check("aria-unknown");
            if !ARIA.split(' ').any(|k| k == &a[5..]) {
                let mut at = cx.at(n);
                at.object = Some(a.clone());
                c.found(Finding::new("aria-unknown", Status::Fail, None, at, &[("attribute", a.clone())]));
            }
        }
        if !read {
            continue;
        }

        if let Some((_, needed)) = REQUIRED.iter().find(|(r, _)| *r == role) {
            // A real check box, heading or list box has the state by itself.
            let own = matches!(name, "input" | "select" | "meter" | "h1" | "h2" | "h3" | "h4" | "h5" | "h6");
            c.check("aria-required");
            if !own && !dom.has_attr(n, needed) {
                c.found(Finding::new("aria-required", Status::Fail, None, cx.at(n), &[("role", role.clone()), ("attribute", needed.to_string())]));
            }
        }

        let heading = matches!(name, "h1" | "h2" | "h3" | "h4" | "h5" | "h6") || role == "heading";
        if heading {
            c.check("heading-long");
            let length = cx.name(n, ids).chars().count();
            if length > LONG {
                c.found(Finding::new("heading-long", Status::NeedsReview, None, cx.at(n), &[("length", length.to_string())]));
            }
        }

        if name == "img" {
            let alt = squash(dom.attr(n, "alt").unwrap_or(""));
            if !alt.is_empty() {
                c.check("alt-long");
                let length = alt.chars().count();
                if length > LONG {
                    c.found(Finding::new("alt-long", Status::NeedsReview, None, cx.at(n), &[("length", length.to_string())]));
                }
                if let Some(holder) = dom.ancestors(n).find(|&a| matches!(dom.name(a), Some("a" | "button"))) {
                    c.check("alt-repeats");
                    if squash(&dom.text(holder)).to_lowercase() == alt.to_lowercase() {
                        c.found(Finding::new("alt-repeats", Status::NeedsReview, None, cx.at(n), &[("alt", alt)]));
                    }
                }
            }
        }
        if name == "object" {
            c.check("alt-missing");
            if cx.name(n, ids).is_empty() && cx.content_text(n, 0).is_empty() {
                c.found(Finding::new("alt-missing", Status::Fail, None, cx.at(n), &[]));
            }
        }

        if name == "a" && dom.has_attr(n, "href") {
            let text = cx.name(n, ids);
            let lower = text.to_lowercase();
            c.check("link-address");
            if !text.contains(' ') && ["http://", "https://", "ftp://", "www."].iter().any(|s| lower.starts_with(s)) {
                c.found(Finding::new("link-address", Status::NeedsReview, None, cx.at(n), &[("text", short(&text, 120))]));
            }
            let href = dom.attr(n, "href").unwrap_or("").trim();
            c.check("link-adjacent");
            if !href.is_empty() && href != "#" && before(dom, n).map_or(false, |b| dom.is(b, "a") && dom.attr(b, "href").map(str::trim) == Some(href)) {
                c.found(Finding::new("link-adjacent", Status::NeedsReview, None, cx.at(n), &[]));
            }
        }

        if matches!(name, "iframe" | "frame") {
            c.check("frame-title");
            let title = cx.name(n, ids);
            if title.is_empty() {
                c.found(Finding::new("frame-title", Status::Fail, None, cx.at(n), &[]));
            } else {
                frames.entry(title.to_lowercase()).or_default().push(n);
            }
        }

        let ty = dom.attr(n, "type").unwrap_or("text").to_ascii_lowercase();
        if matches!(name, "select" | "textarea") || (name == "input" && !matches!(ty.as_str(), "hidden" | "image" | "button" | "submit" | "reset")) {
            c.check("control-label");
            let named = |a: &str| dom.attr(n, a).map_or(false, |v| !v.trim().is_empty());
            if !named("aria-label") && !named("aria-labelledby") && cx.labels_of(n, ids).is_empty() && !cx.name(n, ids).is_empty() {
                c.found(Finding::new("control-label", Status::NeedsReview, None, cx.at(n), &[("role", what_of(dom, n))]));
            }
            if matches!(ty.as_str(), "radio" | "checkbox") && name == "input" {
                if let Some(group) = dom.attr(n, "name").filter(|g| !g.trim().is_empty()) {
                    choices.entry(format!("{ty} {group}")).or_default().push(n);
                }
            }
        }

        lists(cx, n, name, &role, c);
        if name == "table" && !matches!(role.as_str(), "presentation" | "none") {
            table(cx, n, c);
        }
    }

    for (key, at) in &keys {
        c.check("accesskey-duplicate");
        if at.len() > 1 {
            c.found(Finding::new("accesskey-duplicate", Status::NeedsReview, None, cx.at(at[1]), &[("key", key.clone()), ("count", at.len().to_string())]));
        }
    }
    for at in frames.values().filter(|v| v.len() > 1) {
        c.found(Finding::new("frame-title", Status::NeedsReview, Some("same"), cx.at(at[1]), &[("count", at.len().to_string()), ("title", cx.name(at[0], ids))]));
    }
    for (key, at) in choices.iter().filter(|(_, v)| v.len() > 1) {
        c.check("group-unnamed");
        let grouped = |n: usize| dom.ancestors(n).any(|a| dom.is(a, "fieldset") || matches!(role(dom, a).as_str(), "group" | "radiogroup"));
        if !at.iter().all(|&n| grouped(n)) {
            let name = key.split_once(' ').map_or("", |x| x.1).to_string();
            c.found(Finding::new("group-unnamed", Status::NeedsReview, None, cx.at(at[0]), &[("count", at.len().to_string()), ("name", name)]));
        }
    }
    typed(cx, &shown, c);
    small(cx, &shown, c);
}

/// The element just before `n` with nothing but white space between them.
fn before(dom: &Dom, n: usize) -> Option<usize> {
    let siblings = dom.children(dom.parent(n)?);
    let i = siblings.iter().position(|&x| x == n)?;
    siblings[..i].iter().rev().find(|&&x| !matches!(&dom.nodes[x].kind, Kind::Text(t) if t.trim().is_empty())).copied()
}

fn lists(cx: &Ctx, n: usize, name: &str, own_role: &str, c: &mut Collector) {
    let dom = cx.dom;
    let parent = dom.parent(n);
    let parent_name = parent.and_then(|p| dom.name(p)).unwrap_or("");
    let element = || [("element", name.to_string())];
    match name {
        "li" if own_role.is_empty() || own_role == "listitem" => {
            c.check("list-structure");
            let ok = matches!(parent_name, "ul" | "ol" | "menu") || parent.map_or(false, |p| role(dom, p) == "list");
            if !ok {
                c.found(Finding::new("list-structure", Status::Fail, None, cx.at(n), &[]));
            }
        }
        "ul" | "ol" if own_role.is_empty() || own_role == "list" => {
            c.check("list-structure");
            let wrong = dom.element_children(n).find(|&x| !matches!(dom.name(x), Some("li" | "script" | "template")) && role(dom, x) != "listitem" && !cx.hidden(x));
            if let Some(w) = wrong {
                c.found(Finding::new("list-structure", Status::Fail, Some("child"), cx.at(n), &[("element", dom.name(w).unwrap_or("").to_string())]));
            }
        }
        "dt" | "dd" => {
            c.check("list-structure");
            let ok = parent_name == "dl" || (parent_name == "div" && parent.and_then(|p| dom.parent(p)).map_or(false, |g| dom.is(g, "dl")));
            if !ok {
                c.found(Finding::new("list-structure", Status::Fail, Some("term"), cx.at(n), &element()));
            }
        }
        _ => {}
    }
}

fn table(cx: &Ctx, n: usize, c: &mut Collector) {
    let dom = cx.dom;
    let mine = |x: usize| dom.ancestors(x).find(|&a| dom.is(a, "table")) == Some(n);
    let cells: Vec<usize> = dom.descendants(n).into_iter().filter(|&x| matches!(dom.name(x), Some("td" | "th")) && mine(x)).collect();
    c.check("table-empty");
    let full = |x: usize| !cx.content_text(x, 0).is_empty() || dom.descendants(x).into_iter().any(|e| matches!(dom.name(e), Some("img" | "svg" | "input" | "select" | "textarea" | "button" | "video" | "audio" | "iframe" | "object" | "canvas" | "math")));
    if !cells.iter().any(|&x| full(x)) {
        c.found(Finding::new("table-empty", Status::Fail, None, cx.at(n), &[]));
        return;
    }
    let rows: Vec<Vec<usize>> = dom
        .descendants(n)
        .into_iter()
        .filter(|&r| dom.is(r, "tr") && mine(r))
        .map(|r| dom.element_children(r).filter(|&x| matches!(dom.name(x), Some("td" | "th"))).collect())
        .collect();
    let columns = rows.iter().map(Vec::len).max().unwrap_or(0);
    if rows.len() < 2 || columns < 2 {
        return;
    }
    c.check("table-caption");
    let named = |a: &str| dom.attr(n, a).map_or(false, |v| !v.trim().is_empty());
    let caption = dom.element_children(n).any(|x| dom.is(x, "caption") && !cx.content_text(x, 0).is_empty());
    if !caption && !named("aria-label") && !named("aria-labelledby") {
        let wide = rows[0].len() == 1 && dom.attr(rows[0][0], "colspan").and_then(|v| v.trim().parse::<usize>().ok()).map_or(false, |s| s >= columns);
        c.found(Finding::new("table-caption", Status::NeedsReview, wide.then_some("cell"), cx.at(n), &[]));
    }
    let headers: Vec<usize> = cells.iter().copied().filter(|&x| dom.is(x, "th")).collect();
    if !headers.is_empty() {
        c.check("table-scope");
        // Cells that name their headers need no scope.
        let by_id = cells.iter().any(|&x| dom.has_attr(x, "headers"));
        let bare = headers.iter().filter(|&&x| !dom.has_attr(x, "scope") && !matches!(role(dom, x).as_str(), "columnheader" | "rowheader") && !cx.content_text(x, 0).is_empty()).count();
        if bare > 0 && !by_id {
            c.found(Finding::new("table-scope", Status::NeedsReview, None, cx.at(n), &[("cells", bare.to_string())]));
        }
    }
}

/// Lists typed by hand: paragraphs in a row, or the lines of one element with line breaks between them.
fn typed(cx: &Ctx, shown: &[usize], c: &mut Collector) {
    let dom = cx.dom;
    let mut report = |lines: Vec<Option<String>>, at: &dyn Fn(usize) -> Where| {
        for t in typed_lists(&lines) {
            let status = if t.sure { Status::Fail } else { Status::NeedsReview };
            c.found(Finding::new("list-unmarked", status, None, at(t.first), &[("items", t.items.to_string()), ("marker", t.mark)]));
        }
    };
    for &n in shown {
        if matches!(dom.name(n), Some("pre" | "script" | "style" | "textarea" | "select" | "svg")) || cx.aria_hidden(n) {
            continue;
        }
        let kids: Vec<usize> = dom.element_children(n).filter(|&x| !cx.hidden(x)).collect();
        if kids.iter().filter(|&&x| dom.is(x, "p")).count() > 1 {
            let lines = kids.iter().map(|&x| dom.is(x, "p").then(|| cx.content_text(x, 0))).collect();
            report(lines, &|i| cx.at(kids[i]));
        }
        if kids.iter().any(|&x| dom.is(x, "br")) {
            let mut lines = vec![String::new()];
            for &x in dom.children(n) {
                match &dom.nodes[x].kind {
                    Kind::Text(t) => lines.last_mut().unwrap().push_str(t),
                    _ if dom.is(x, "br") => lines.push(String::new()),
                    _ => lines.last_mut().unwrap().push_str(&cx.content_text(x, 0)),
                }
            }
            report(lines.into_iter().map(Some).collect(), &|_| cx.at(n));
        }
    }
    for _ in shown.iter().filter(|&&n| dom.is(n, "p")) {
        c.check("list-unmarked");
    }
}

/// Text under 9 points (12 CSS pixels), one finding a size.
fn small(cx: &Ctx, shown: &[usize], c: &mut Collector) {
    let dom = cx.dom;
    for &n in shown {
        let words = dom.children(n).iter().any(|&x| matches!(&dom.nodes[x].kind, Kind::Text(t) if !t.trim().is_empty()));
        let Some(style) = cx.light.get(n).and_then(|s| s.as_ref()) else { continue };
        if !words || style.visually_hidden || matches!(dom.name(n), Some("sup" | "sub" | "script" | "style" | "title" | "option")) || dom.has_ancestor(n, "svg") {
            continue;
        }
        c.check("text-small");
        // A level 6 heading left at the browser's own size (0.67 of the text around it) is not the author's choice.
        let around = dom.parent(n).and_then(|p| cx.light.get(p)).and_then(|s| s.as_ref()).map_or(16.0, |s| s.font_px);
        if dom.is(n, "h6") && (style.font_px - around * 0.67).abs() < 0.01 {
            continue;
        }
        let points = style.font_px * 0.75;
        if points < SMALL_POINTS - 0.01 {
            // Rounded down, so that 8.96 does not read as 9.
            let size = format!("{}", (points * 10.0 + 0.001).floor() / 10.0);
            c.found_grouped(format!("html text-small {size}"), Finding::new("text-small", Status::NeedsReview, None, cx.at(n), &[("size", size)]));
        }
    }
}
