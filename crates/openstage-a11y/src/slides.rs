//! How a slide's text looks, and the checks of slides that need it (A11Y-1 section 6.4): colours and sizes written on
//! the slide or taken from its layout, its master and the theme, and what lies behind the text.

use crate::contrast::{hex, luminance, minimum_words, ratio, ratio_words, text_contrast, Rgb, Weight};
use crate::dom::{squash, Dom};
use crate::ooxml::{ooxml_hex, rel_target, rels_map, xml};
use crate::paths::dir;
use crate::picture::Pictures;
use crate::report::{Collector, Finding, Status, Where};
use crate::outline::{outlines, Item, Line};
use crate::text::{marker, other_language, short, Marker, SMALL_POINTS};
use crate::zip::Zip;
use std::collections::BTreeMap;

pub(crate) fn child(d: &Dom, n: usize, name: &str) -> Option<usize> {
    d.element_children(n).find(|&x| d.local(x) == Some(name))
}

/// A part of the file and the parts it is built on.
struct Part {
    path: String,
    d: Dom,
}

/// A slide's layout, master and theme.
#[derive(Default)]
pub(crate) struct Look {
    layout: Option<Part>,
    master: Option<Part>,
    theme: Option<Part>,
    defaults: Option<Part>,
    colours: BTreeMap<String, Rgb>,
}

pub(crate) fn rels_of(path: &str) -> String {
    format!("{}/_rels/{}.rels", dir(path), path.rsplit('/').next().unwrap_or(path))
}

impl Look {
    pub(crate) fn of(zip: &Zip, slide: &str, presentation: &str) -> Look {
        let next = |path: &str, kind: &str| rel_target(zip, &rels_of(path), &dir(path), kind);
        let part = |path: &Option<String>| path.as_ref().and_then(|p| xml(zip, p)).map(|d| Part { path: path.clone().unwrap_or_default(), d });
        let layout = next(slide, "/slideLayout");
        let master = layout.as_ref().and_then(|l| next(l, "/slideMaster"));
        let theme = master.as_ref().and_then(|m| next(m, "/theme"));
        let mut look = Look { layout: part(&layout), master: part(&master), theme: part(&theme), defaults: part(&Some(presentation.to_string())), colours: BTreeMap::new() };
        if let Some(t) = &look.theme {
            let d = &t.d;
            if let Some(scheme) = d.find("a:clrscheme") {
                for x in d.element_children(scheme) {
                    let rgb = d.element_children(x).next().and_then(|v| match d.local(v) {
                        Some("srgbclr") => d.attr(v, "val").and_then(ooxml_hex),
                        Some("sysclr") => d.attr(v, "lastclr").and_then(ooxml_hex),
                        _ => None,
                    });
                    if let (Some(name), Some(rgb)) = (d.local(x), rgb) {
                        look.colours.insert(name.to_string(), rgb);
                    }
                }
            }
        }
        look
    }

    /// The names a slide uses (`tx1`, `bg1`) as the theme's (`dk1`, `lt1`), by the slide's own map or its master's.
    fn theme_name(&self, slide: &Dom, name: &str) -> String {
        let name = name.to_ascii_lowercase();
        // Asked for every shape and piece of text, so it is looked for only where it stands.
        let map = slide.element_children(slide.root()).find_map(|s| child(slide, s, "clrmapovr")).and_then(|o| child(slide, o, "overrideclrmapping"));
        let own = map.and_then(|m| slide.attr(m, &name));
        let from_master = || self.master.as_ref().and_then(|m| m.d.find("p:clrmap").and_then(|n| m.d.attr(n, &name)));
        own.or_else(from_master).map(str::to_ascii_lowercase).unwrap_or_else(|| {
            match name.as_str() {
                "tx1" => "dk1",
                "bg1" => "lt1",
                "tx2" => "dk2",
                "bg2" => "lt2",
                n => n,
            }
            .to_string()
        })
    }

    /// The colour an element such as `a:srgbClr` or `a:schemeClr` stands for; `ph` is what `phClr` means here. `None` when
    /// it cannot be worked out, or can be seen through.
    fn colour(&self, slide: &Dom, d: &Dom, n: usize, ph: Option<Rgb>) -> Option<Rgb> {
        let val = d.attr(n, "val").unwrap_or("");
        let mut rgb = match d.local(n)? {
            "srgbclr" => ooxml_hex(val)?,
            "sysclr" => d.attr(n, "lastclr").and_then(ooxml_hex)?,
            "schemeclr" if val.eq_ignore_ascii_case("phClr") => ph?,
            "schemeclr" => *self.colours.get(&self.theme_name(slide, val))?,
            "prstclr" => match val {
                "black" => [0, 0, 0],
                "white" => [255, 255, 255],
                _ => return None,
            },
            _ => return None,
        };
        for m in d.element_children(n) {
            let v = d.attr(m, "val").and_then(|v| v.parse::<f64>().ok()).unwrap_or(100_000.0) / 100_000.0;
            match d.local(m) {
                Some("lummod") => rgb = lightness(rgb, |l| l * v),
                Some("lumoff") => rgb = lightness(rgb, |l| l + v),
                Some("shade") => rgb = linear(rgb, |x| x * v),
                Some("tint") => rgb = linear(rgb, |x| x * v + 1.0 - v),
                Some("alpha") if v >= 1.0 => {}
                Some("satmod" | "satoff") => {}
                _ => return None,
            }
        }
        Some(rgb)
    }

    /// What a shape or a background is filled with, by the fill element in `pr`.
    fn fill(&self, slide: &Dom, d: &Dom, pr: usize, ph: Option<Rgb>) -> Fill {
        for x in d.element_children(pr) {
            match d.local(x) {
                Some("solidfill") => return d.element_children(x).next().and_then(|v| self.colour(slide, d, v, ph)).map_or(Fill::Unknown, Fill::Colour),
                Some("nofill") => return Fill::None,
                Some("gradfill" | "blipfill" | "pattfill" | "grpfill") => return Fill::Unknown,
                _ => {}
            }
        }
        Fill::Unset
    }

    /// The theme's `index`th fill of a list (`a:fillstylelst`, `a:bgfillstylelst`), in the colour that goes with it.
    fn theme_fill(&self, slide: &Dom, list: &str, index: usize, ph: Option<Rgb>) -> Fill {
        let Some(t) = &self.theme else { return Fill::Unknown };
        let Some(style) = t.d.find(list).and_then(|l| t.d.element_children(l).nth(index)) else { return Fill::Unknown };
        if t.d.local(style) != Some("solidfill") {
            return Fill::Unknown;
        }
        t.d.element_children(style).next().and_then(|v| self.colour(slide, &t.d, v, ph)).map_or(Fill::Unknown, Fill::Colour)
    }

    /// Black or white, whichever is read more easily on the slide's background.
    pub(crate) fn plain_text(&self, slide: &Dom) -> Rgb {
        match self.background(slide) {
            Fill::Colour(bg) if crate::contrast::ratio([255; 3], bg) > crate::contrast::ratio([0; 3], bg) => [255; 3],
            _ => [0; 3],
        }
    }

    fn background(&self, slide: &Dom) -> Fill {
        let layers = [Some(slide), self.layout.as_ref().map(|p| &p.d), self.master.as_ref().map(|p| &p.d)];
        for d in layers.into_iter().flatten() {
            let Some(bg) = d.find("p:bg") else { continue };
            if let Some(pr) = child(d, bg, "bgpr") {
                return self.fill(slide, d, pr, None);
            }
            if let Some(r) = child(d, bg, "bgref") {
                let ph = d.element_children(r).next().and_then(|v| self.colour(slide, d, v, None));
                let index = d.attr(r, "idx").and_then(|v| v.parse::<usize>().ok()).unwrap_or(0);
                return if index > 1000 { self.theme_fill(slide, "a:bgfillstylelst", index - 1001, ph) } else { Fill::Unknown };
            }
        }
        Fill::Unset
    }

    /// The same placeholder on the layout and on the master, nearest first.
    pub(crate) fn placeholders(&self, slide: &Dom, sp: usize) -> Vec<(&Dom, usize)> {
        let Some(ph) = slide.find_in(sp, "p:ph") else { return Vec::new() };
        let kind = |d: &Dom, p: usize| match d.attr(p, "type").unwrap_or("obj") {
            "ctrTitle" => "title".to_string(),
            "subTitle" | "obj" => "body".to_string(),
            k => k.to_string(),
        };
        let (index, mut wanted) = (slide.attr(ph, "idx"), kind(slide, ph));
        let mut out = Vec::new();
        for (part, by_index) in [(&self.layout, true), (&self.master, false)] {
            let Some(part) = part else { continue };
            let d = &part.d;
            let all: Vec<(usize, usize)> = d.find_all("p:sp").into_iter().filter_map(|s| d.find_in(s, "p:ph").map(|p| (s, p))).collect();
            let hit = all.iter().find(|(_, p)| by_index && index.is_some() && d.attr(*p, "idx") == index).or_else(|| all.iter().find(|(_, p)| kind(d, *p) == wanted));
            if let Some(&(s, p)) = hit {
                wanted = kind(d, p);
                out.push((d, s));
            }
        }
        out
    }
}

/// A picture that fills something: the part it is in, its fill (`a:blipFill`), and what `phClr` means there.
type Painted<'s> = (&'s Dom, &'s str, usize, Option<Rgb>);

impl Look {
    /// How large a slide is.
    fn size(&self) -> Option<(f64, f64)> {
        let d = &self.defaults.as_ref()?.d;
        let s = d.find("p:sldsz")?;
        Some((d.attr(s, "cx")?.parse().ok()?, d.attr(s, "cy")?.parse().ok()?))
    }

    /// The picture that is the slide's background, when it is one.
    fn background_picture<'s>(&'s self, slide: &'s Dom, path: &'s str) -> Option<Painted<'s>> {
        let part = |p: &'s Option<Part>| p.as_ref().map(|p| (&p.d, p.path.as_str()));
        let (d, path, bg) = [Some((slide, path)), part(&self.layout), part(&self.master)].into_iter().flatten().find_map(|(d, p)| d.find("p:bg").map(|b| (d, p, b)))?;
        if let Some(pr) = child(d, bg, "bgpr") {
            return child(d, pr, "blipfill").map(|f| (d, path, f, None));
        }
        let r = child(d, bg, "bgref")?;
        let index = d.attr(r, "idx").and_then(|v| v.parse::<usize>().ok())?.checked_sub(1001)?;
        let t = self.theme.as_ref()?;
        let fill = t.d.element_children(t.d.find("a:bgfillstylelst")?).nth(index).filter(|&f| t.d.local(f) == Some("blipfill"))?;
        Some((&t.d, &t.path, fill, d.element_children(r).next().and_then(|v| self.colour(slide, d, v, None))))
    }

    /// The darkest and the lightest colour of a picture under `area`, when it fills `frame`.
    fn under(&self, slide: &Dom, pictures: &Pictures, (d, path, fill, ph): Painted, frame: Rect, area: Rect) -> Option<(Rgb, Rgb)> {
        let blip = child(d, fill, "blip")?;
        let grid = pictures.get(rels_map(pictures.zip(), &rels_of(path), &dir(path)).get(d.attr(blip, "r:embed")?)?)?;
        let mut two = None;
        for x in d.element_children(blip) {
            match d.local(x)? {
                "extlst" => {}
                "alphamodfix" if d.attr(x, "amt").map_or(true, |v| v == "100000") => {}
                "grayscl" => two = Some(([0; 3], [255; 3])),
                "duotone" => {
                    let c: Vec<Rgb> = d.element_children(x).map(|c| self.colour(slide, d, c, ph)).collect::<Option<_>>()?;
                    two = Some((*c.first()?, *c.get(1)?));
                }
                _ => return None,
            }
        }
        // Shown in two colours: how light each point is says how much of each.
        let change = |c: Rgb| match two {
            Some((dark, light)) => {
                let l = (0.299 * c[0] as f64 + 0.587 * c[1] as f64 + 0.114 * c[2] as f64) / 255.0;
                std::array::from_fn(|i| (dark[i] as f64 * (1.0 - l) + light[i] as f64 * l).round() as u8)
            }
            None => c,
        };
        if child(d, fill, "tile").is_some() {
            return grid.ends([0.0, 0.0, 1.0, 1.0], change);
        }
        // How far something is set in from each side: left, top, right, bottom.
        let sides = |n: Option<usize>| ["l", "t", "r", "b"].map(|a| n.and_then(|n| d.attr(n, a)).and_then(|v| v.parse::<f64>().ok()).unwrap_or(0.0) / 100_000.0);
        let (to, from) = (sides(child(d, fill, "stretch").and_then(|s| child(d, s, "fillrect"))), sides(child(d, fill, "srcrect")));
        let part: [f64; 4] = std::array::from_fn(|i| {
            let k = i % 2;
            let long = frame[k + 2] - frame[k];
            let (start, end) = (frame[k] + long * to[k], frame[k + 2] - long * to[k + 2]);
            from[k] + (area[i] - start) / (end - start) * (1.0 - from[k] - from[k + 2])
        });
        part.iter().all(|v| v.is_finite()).then(|| grid.ends(part, change)).flatten()
    }
}

/// What is behind some words.
#[derive(Clone, Copy)]
enum Behind {
    Colour(Rgb),
    /// A picture: its darkest and its lightest colour there.
    Picture(Rgb, Rgb),
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Fill {
    Colour(Rgb),
    /// Nothing: what is behind shows.
    None,
    /// Not said here; what this is built on may say.
    Unset,
    /// A picture, a gradient, or a colour that cannot be worked out.
    Unknown,
}

fn linear(rgb: Rgb, f: impl Fn(f64) -> f64) -> Rgb {
    rgb.map(|v| {
        let s = v as f64 / 255.0;
        let l = f(if s <= 0.04045 { s / 12.92 } else { ((s + 0.055) / 1.055).powf(2.4) }).clamp(0.0, 1.0);
        ((if l <= 0.0031308 { l * 12.92 } else { 1.055 * l.powf(1.0 / 2.4) - 0.055 }) * 255.0).round() as u8
    })
}

/// Changes a colour's lightness (in hue, saturation and lightness), as `lumMod` and `lumOff` do.
fn lightness(rgb: Rgb, f: impl Fn(f64) -> f64) -> Rgb {
    let [r, g, b] = rgb.map(|v| v as f64 / 255.0);
    let (max, min) = (r.max(g).max(b), r.min(g).min(b));
    let (l, spread) = ((max + min) / 2.0, max - min);
    let s = if spread == 0.0 { 0.0 } else { spread / (1.0 - (2.0 * l - 1.0).abs()) };
    let h = if spread == 0.0 {
        0.0
    } else if max == r {
        ((g - b) / spread).rem_euclid(6.0)
    } else if max == g {
        (b - r) / spread + 2.0
    } else {
        (r - g) / spread + 4.0
    };
    let l = f(l).clamp(0.0, 1.0);
    let c = (1.0 - (2.0 * l - 1.0).abs()) * s;
    let x = c * (1.0 - (h.rem_euclid(2.0) - 1.0).abs());
    let m = l - c / 2.0;
    let (r, g, b) = match h as u32 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    [r, g, b].map(|v| ((v + m) * 255.0).round() as u8)
}

/// Left, top, right and bottom, in the slide's units.
pub(crate) type Rect = [f64; 4];

/// How something is measured: in its own properties, or, for a table or a chart, on its frame.
fn frame_of(d: &Dom, n: usize) -> Option<usize> {
    let own = ["sppr", "grpsppr"].iter().find_map(|p| child(d, n, p));
    child(d, own.unwrap_or(n), "xfrm")
}

/// Where a part of something is once the whole, in the frame `outer`, is turned as `xfrm` says.
fn turned(d: &Dom, xfrm: usize, r: Rect, outer: Rect) -> Rect {
    let angle = d.attr(xfrm, "rot").and_then(|v| v.parse::<f64>().ok()).unwrap_or(0.0) / 60_000.0;
    if angle == 0.0 {
        return r;
    }
    let (sin, cos) = angle.to_radians().sin_cos();
    let (x, y) = ((outer[0] + outer[2]) / 2.0, (outer[1] + outer[3]) / 2.0);
    let (a, b) = ((r[0] + r[2]) / 2.0 - x, (r[1] + r[3]) / 2.0 - y);
    let (x, y) = (x + a * cos - b * sin, y + a * sin + b * cos);
    let (w, h) = ((r[2] - r[0]) / 2.0, (r[3] - r[1]) / 2.0);
    let (w, h) = (w * cos.abs() + h * sin.abs(), w * sin.abs() + h * cos.abs());
    [x - w, y - h, x + w, y + h]
}

fn flat(d: &Dom, xfrm: usize) -> Option<Rect> {
    let num = |e: usize, a: &str| d.attr(e, a).and_then(|v| v.parse::<f64>().ok());
    let (off, ext) = (child(d, xfrm, "off")?, child(d, xfrm, "ext")?);
    let (l, t) = (num(off, "x")?, num(off, "y")?);
    Some([l, t, l + num(ext, "cx")?, t + num(ext, "cy")?])
}

pub(crate) fn rect(d: &Dom, n: usize) -> Option<Rect> {
    let x = frame_of(d, n)?;
    let r = flat(d, x)?;
    Some(turned(d, x, r, r))
}

/// Where a shape is on the slide, with the groups it is in worked through: a group has its own measure inside.
pub(crate) fn placed(d: &Dom, n: usize) -> Option<Rect> {
    let mut r = rect(d, n)?;
    for g in d.ancestors(n).filter(|&a| d.is(a, "p:grpsp")) {
        let Some(xfrm) = frame_of(d, g) else { continue };
        let Some(outer) = flat(d, xfrm) else { continue };
        let num = |e: &str, a: &str| child(d, xfrm, e).and_then(|e| d.attr(e, a)).and_then(|v| v.parse::<f64>().ok());
        let (x, y, w, h) = (num("choff", "x")?, num("choff", "y")?, num("chext", "cx")?, num("chext", "cy")?);
        if w <= 0.0 || h <= 0.0 {
            return None;
        }
        let (sx, sy) = ((outer[2] - outer[0]) / w, (outer[3] - outer[1]) / h);
        r = turned(d, xfrm, [outer[0] + (r[0] - x) * sx, outer[1] + (r[1] - y) * sy, outer[0] + (r[2] - x) * sx, outer[1] + (r[3] - y) * sy], outer);
    }
    Some(r)
}

/// Whether a shape fills its whole frame: a rectangle that is not turned.
fn fills_frame(d: &Dom, n: usize) -> bool {
    let Some(pr) = child(d, n, "sppr") else { return true };
    let turned = child(d, pr, "xfrm").and_then(|x| d.attr(x, "rot")).map_or(false, |v| v != "0");
    let shape = child(d, pr, "prstgeom").and_then(|g| d.attr(g, "prst")).unwrap_or("rect");
    !turned && shape == "rect" && child(d, pr, "custgeom").is_none()
}

pub(crate) fn meets(a: Rect, b: Rect) -> bool {
    a[0] < b[2] && b[0] < a[2] && a[1] < b[3] && b[1] < a[3]
}

fn holds(a: Rect, b: Rect) -> bool {
    a[0] <= b[0] && a[1] <= b[1] && a[2] >= b[2] && a[3] >= b[3]
}

/// Whether a node is in the copy kept for older programs, or in a group whose own description covers it.
pub(crate) fn passed_over(d: &Dom, n: usize) -> bool {
    d.has_ancestor(n, "mc:fallback") || d.ancestors(n).filter(|&a| d.is(a, "p:grpsp")).any(|g| child(d, g, "nvgrpsppr").and_then(|x| child(d, x, "cnvpr")).map_or(false, |p| described(d, p)))
}

/// The properties of the outermost group a picture or shape is in, when nothing is said about the thing itself.
pub(crate) fn group_of(d: &Dom, n: usize, pr: usize) -> Option<usize> {
    if described(d, pr) || !d.attr(pr, "title").unwrap_or("").trim().is_empty() {
        return None;
    }
    let group = d.ancestors(n).filter(|&a| d.is(a, "p:grpsp")).last()?;
    child(d, group, "nvgrpsppr").and_then(|x| child(d, x, "cnvpr"))
}

fn described(d: &Dom, pr: usize) -> bool {
    !d.attr(pr, "descr").unwrap_or("").trim().is_empty() || d.descendants(pr).into_iter().any(|e| d.local(e) == Some("decorative") && matches!(d.attr(e, "val"), Some("1" | "true")))
}

/// The words in something, with a space where a line or a paragraph ends.
pub(crate) fn words(d: &Dom, n: usize) -> String {
    let mut out = String::new();
    for x in d.descendants(n) {
        match d.local(x) {
            Some("t") => out.push_str(&d.text_raw(x)),
            Some("br" | "p") => out.push(' '),
            _ => {}
        }
    }
    squash(&out)
}

/// The slide's title boxes, with words in them or not.
pub(crate) fn title_boxes(d: &Dom) -> Vec<usize> {
    d.find_all("p:sp").into_iter().filter(|&sp| d.find_in(sp, "p:ph").map_or(false, |ph| matches!(d.attr(ph, "type"), Some("title" | "ctrTitle")))).collect()
}

/// A slide's title, when it has one with words.
pub(crate) fn title(d: &Dom) -> Option<String> {
    title_boxes(d).into_iter().map(|sp| words(d, sp)).find(|t| !t.is_empty())
}

/// Where the look of a shape's text is set, beside the text itself.
pub(crate) struct Sources<'s> {
    /// List styles, nearest first: the shape's own, its placeholder's on the layout and the master, the master's text
    /// styles, and the presentation's.
    lists: Vec<(&'s Dom, usize)>,
    /// How many of them are the shape's own or its placeholder's.
    own: usize,
}

impl<'s> Sources<'s> {
    /// What is said about a level (from 1), nearest first.
    fn level(&self, level: u32) -> Vec<(&'s Dom, usize)> {
        let name = format!("lvl{level}ppr");
        self.lists.iter().filter_map(|&(q, l)| child(q, l, &name).map(|x| (q, x))).collect()
    }

    /// Whether two levels look the same but for where they start and their bullets.
    pub(crate) fn alike(&self, a: u32, b: u32) -> bool {
        fn same(p: (&Dom, usize), q: (&Dom, usize), top: bool) -> bool {
            let attrs = |(d, n): (&Dom, usize)| -> Vec<(String, String)> { d.attrs(n).iter().filter(|x| !top || !matches!(x.0.as_str(), "marl" | "indent")).cloned().collect() };
            let kids = |(d, n): (&Dom, usize)| -> Vec<usize> { d.element_children(n).filter(|&x| !top || !d.local(x).unwrap_or("").starts_with("bu")).collect() };
            let (x, y) = (kids(p), kids(q));
            attrs(p) == attrs(q) && x.len() == y.len() && x.iter().zip(&y).all(|(&x, &y)| p.0.name(x) == q.0.name(y) && same((p.0, x), (q.0, y), false))
        }
        self.lists.iter().all(|&(d, l)| match (child(d, l, &format!("lvl{a}ppr")), child(d, l, &format!("lvl{b}ppr"))) {
            (Some(x), Some(y)) => same((d, x), (d, y), true),
            (x, y) => x.is_none() && y.is_none(),
        })
    }
}

pub(crate) fn sources<'s>(d: &'s Dom, look: &'s Look, sp: usize) -> Sources<'s> {
    let mut lists: Vec<(&Dom, usize)> = Vec::new();
    lists.extend(child(d, sp, "txbody").and_then(|b| child(d, b, "lststyle")).map(|l| (d, l)));
    for (p, s) in look.placeholders(d, sp) {
        lists.extend(child(p, s, "txbody").and_then(|b| child(p, b, "lststyle")).map(|l| (p, l)));
    }
    let own = lists.len();
    if let Some(m) = &look.master {
        let list = match d.find_in(sp, "p:ph").map(|p| d.attr(p, "type").unwrap_or("obj")) {
            Some("title" | "ctrTitle") => "p:titlestyle",
            Some("body" | "subTitle" | "obj") => "p:bodystyle",
            _ => "p:otherstyle",
        };
        lists.extend(m.d.find(list).map(|l| (&m.d, l)));
    }
    if let Some(p) = &look.defaults {
        lists.extend(p.d.find("p:defaulttextstyle").map(|l| (&p.d, l)));
    }
    Sources { lists, own }
}

/// How much of their size PowerPoint shows a shape's words at, to make them fit.
pub(crate) fn shrunk(d: &Dom, sp: usize) -> f64 {
    let fit = child(d, sp, "txbody").and_then(|b| child(d, b, "bodypr")).and_then(|b| child(d, b, "normautofit"));
    let scale = fit.and_then(|f| d.attr(f, "fontscale")).and_then(|v| v.trim_end_matches('%').parse::<f64>().ok());
    scale.map_or(1.0, |v| if v > 1000.0 { v / 100_000.0 } else { v / 100.0 })
}

/// The level of a paragraph, from 1.
pub(crate) fn level(d: &Dom, p: usize) -> u32 {
    child(d, p, "ppr").and_then(|x| d.attr(x, "lvl")).and_then(|v| v.parse::<u32>().ok()).unwrap_or(0) + 1
}

/// Something said about a run by itself (`sz`, `b`), or about the text of its level. The names are in small letters.
pub(crate) fn run_said(d: &Dom, from: &Sources, p: usize, r: usize, name: &str) -> Option<String> {
    let own = child(d, r, "rpr").and_then(|x| d.attr(x, name));
    let paragraph = || child(d, p, "ppr").and_then(|x| child(d, x, "defrpr")).and_then(|x| d.attr(x, name));
    let level = || from.level(level(d, p)).into_iter().find_map(|(q, l)| child(q, l, "defrpr").and_then(|x| q.attr(x, name)));
    own.or_else(paragraph).or_else(level).map(str::to_string)
}

/// The size of a run in points, before PowerPoint shrinks it. With nothing said anywhere, PowerPoint uses 18.
pub(crate) fn run_points(d: &Dom, from: &Sources, p: usize, r: usize) -> f64 {
    run_said(d, from, p, r, "sz").and_then(|v| v.parse::<f64>().ok()).map_or(18.0, |v| v / 100.0)
}

/// Where a paragraph's words start, and its first line from there, in the slide's units.
pub(crate) fn stand(d: &Dom, from: &Sources, p: usize) -> (i64, i64) {
    let said = |name: &str| {
        let own = child(d, p, "ppr").and_then(|x| d.attr(x, name));
        own.or_else(|| from.level(level(d, p)).into_iter().find_map(|(q, l)| q.attr(l, name))).and_then(|v| v.parse::<i64>().ok()).unwrap_or(0)
    };
    (said("marl"), said("indent"))
}

/// The paragraphs of a shape.
pub(crate) fn paragraphs(d: &Dom, sp: usize) -> Vec<usize> {
    child(d, sp, "txbody").map_or_else(Vec::new, |b| d.element_children(b).filter(|&p| d.local(p) == Some("p")).collect())
}

/// The words of a paragraph as they are typed.
fn typed(d: &Dom, p: usize) -> String {
    d.descendants(p).into_iter().map(|x| match d.local(x) { Some("t") => d.text_raw(x), Some("br") => "\n".into(), _ => String::new() }).collect()
}

/// The lists typed by hand in a shape: each line's paragraph, and what it is.
pub(crate) fn typed_lists(d: &Dom, from: &Sources, sp: usize) -> Vec<Vec<(usize, Item)>> {
    // Empty lines are passed over.
    let lines: Vec<(usize, String)> = paragraphs(d, sp).into_iter().map(|p| (p, typed(d, p))).filter(|l| !l.1.trim().is_empty()).collect();
    let given: Vec<Line> = lines
        .iter()
        .map(|(p, text)| {
            let numbered = child(d, *p, "ppr").map_or(false, |x| child(d, x, "buautonum").is_some());
            let (left, first) = stand(d, from, *p);
            // Tabs and spaces before the mark set it in too: a tab an inch, a space about an eighteenth.
            let before: i64 = text.chars().take_while(|c| c.is_whitespace()).map(|c| if c == '\t' { 914_400 } else { 50_800 }).sum();
            if numbered { Line::Between } else { Line::Text { text: text.clone(), at: ((left + first + before) / 635) as i32 } }
        })
        .collect();
    outlines(&given).into_iter().map(|o| o.into_iter().map(|i| (lines[i.line].0, i)).collect()).collect()
}

/// Whether PowerPoint shows a link in the colour of its text, not in the theme's colour for links.
pub(crate) fn link_keeps_colour(d: &Dom, link: usize) -> bool {
    d.descendants(link).into_iter().any(|x| d.local(x) == Some("hlinkclr") && d.attr(x, "val") == Some("tx"))
}

/// A text box of one line that starts with a typed number, which can be one item of a list made of separate boxes.
#[derive(Clone)]
pub(crate) struct BoxLine {
    pub slide: u32,
    /// The line's paragraph.
    pub p: usize,
    text: String,
    at: i32,
    path: String,
    id: Option<String>,
}

fn kind_of_box(d: &Dom, sp: usize) -> Option<&str> {
    d.find_in(sp, "p:ph").map(|p| d.attr(p, "type").unwrap_or("obj"))
}

fn small_print(d: &Dom, sp: usize) -> bool {
    matches!(kind_of_box(d, sp), Some("sldNum" | "dt" | "ftr"))
}

fn place_of(d: &Dom, look: &Look, n: usize) -> Option<Rect> {
    placed(d, n).or_else(|| look.placeholders(d, n).into_iter().find_map(|(p, s)| rect(p, s)))
}

/// The boxes of a slide with one line that starts with a typed number, from the top down.
pub(crate) fn box_lines(d: &Dom, look: &Look, slide: u32, path: &str) -> Vec<BoxLine> {
    let mut out: Vec<(Rect, BoxLine)> = Vec::new();
    for sp in d.find_all("p:sp") {
        if small_print(d, sp) || matches!(kind_of_box(d, sp), Some("title" | "ctrTitle")) {
            continue;
        }
        let mut lines = paragraphs(d, sp).into_iter().map(|p| (p, typed(d, p))).filter(|l| !l.1.trim().is_empty());
        let (Some((p, text)), None) = (lines.next(), lines.next()) else { continue };
        if !matches!(marker(&text), Some((Marker::Count { .. }, _))) || child(d, p, "ppr").map_or(false, |x| child(d, x, "buautonum").is_some()) || d.has_ancestor(sp, "mc:fallback") {
            continue;
        }
        let Some(place) = place_of(d, look, sp) else { continue };
        let (left, first) = stand(d, &sources(d, look, sp), p);
        let id = d.find_in(sp, "p:cnvpr").and_then(|x| d.attr(x, "id")).map(str::to_string);
        out.push((place, BoxLine { slide, p, text, at: ((place[0] as i64 + left + first) / 635) as i32, path: path.to_string(), id }));
    }
    out.sort_by(|a, b| a.0[1].total_cmp(&b.0[1]).then(a.0[0].total_cmp(&b.0[0])));
    out.into_iter().map(|x| x.1).collect()
}

/// The lists made of separate boxes, also over slides that follow each other: each line by its place among those given.
pub(crate) fn box_lists(lines: &[BoxLine]) -> Vec<Vec<(usize, Item)>> {
    let (mut given, mut which) = (Vec::new(), Vec::new());
    for (i, l) in lines.iter().enumerate() {
        if i > 0 && l.slide > lines[i - 1].slide + 1 {
            given.push(Line::End);
            which.push(i);
        }
        given.push(Line::Text { text: l.text.clone(), at: l.at });
        which.push(i);
    }
    outlines(&given).into_iter().map(|o| o.into_iter().map(|i| (which[i.line], i)).collect()).collect()
}

/// What has to move for a slide to be read in the order it is seen.
pub(crate) struct Order {
    /// Each thing that moves, and the one it goes before.
    pub moves: Vec<(usize, usize)>,
    /// Whether nothing on the slide looks different after it.
    pub safe: bool,
}

/// The title when it is read after something else, and things read after what stands under them. `soon` is a box that is
/// about to be the title.
pub(crate) fn orders(d: &Dom, look: &Look, soon: Option<usize>) -> (Option<Order>, Option<Order>) {
    #[derive(Clone, Copy)]
    struct Thing {
        n: usize,
        place: Option<Rect>,
        /// It can cover what is under it.
        solid: bool,
        /// There is something in it to read.
        read: bool,
        title: bool,
        small: bool,
    }
    let Some(tree) = d.find("p:sptree") else { return (None, None) };
    let mut all: Vec<Thing> = Vec::new();
    for n in d.element_children(tree) {
        let sp = match d.name(n) {
            Some("p:sp") => true,
            Some("p:pic" | "p:graphicframe" | "p:grpsp" | "p:cxnsp" | "mc:alternatecontent") => false,
            _ => continue,
        };
        let filled = |q: &Dom, s: usize| child(q, s, "sppr").and_then(|p| q.element_children(p).find_map(|x| match q.local(x) { Some("nofill") => Some(false), Some("solidfill" | "gradfill" | "blipfill" | "pattfill" | "grpfill") => Some(true), _ => None }));
        let solid = !sp || filled(d, n).or_else(|| look.placeholders(d, n).into_iter().find_map(|(q, s)| filled(q, s))).unwrap_or_else(|| child(d, n, "style").and_then(|s| child(d, s, "fillref")).map_or(false, |f| d.attr(f, "idx") != Some("0")));
        let has_words = sp && !words(d, n).is_empty();
        all.push(Thing { n, place: place_of(d, look, n), solid, read: has_words || (!sp && !d.is(n, "p:cxnsp")), title: soon.map_or_else(|| has_words && matches!(kind_of_box(d, n), Some("title" | "ctrTitle")), |s| s == n), small: sp && small_print(d, n) });
    }
    // Moves one thing to an earlier place, and says whether everything still looks the same.
    fn shift(all: &mut Vec<Thing>, from: usize, to: usize) -> bool {
        let t = all.remove(from);
        let same = all[to..from].iter().all(|o| !(o.solid || t.solid) || matches!((o.place, t.place), (Some(a), Some(b)) if !meets(a, b)));
        all.insert(to, t);
        same
    }
    let title = all.iter().position(|t| t.title).and_then(|t| {
        let first = all[..t].iter().position(|o| o.read)?;
        let moves = vec![(all[t].n, all[first].n)];
        let safe = shift(&mut all, t, first);
        Some(Order { moves, safe })
    });
    // A slide with so many things is a drawing, and has no order to be sure of.
    if all.iter().filter(|t| t.read).count() > 60 {
        return (title, None);
    }
    // A little over each other still counts as one above the other: a box is higher than its words.
    let slack = 76_200.0;
    let above = |a: &Thing, b: &Thing| match (a.place, b.place) {
        (Some(x), Some(y)) => a.read && b.read && !(a.title || b.title || a.small || b.small) && x[3] <= y[1] + slack && x[1] < y[1] && x[0] < y[2] && y[0] < x[2],
        _ => false,
    };
    let mut other = Order { moves: Vec::new(), safe: true };
    for j in 1..all.len() {
        if let Some(i) = (0..j).find(|&i| above(&all[j], &all[i])) {
            other.moves.push((all[j].n, all[i].n));
            other.safe &= shift(&mut all, j, i);
        }
    }
    (title, Some(other).filter(|o| !o.moves.is_empty()))
}

pub(crate) struct Slide<'a> {
    pub d: &'a Dom,
    pub path: &'a str,
    pub number: u32,
}

/// What the check of a whole presentation gathers from its slides.
#[derive(Default)]
pub(crate) struct Deck {
    titles: BTreeMap<String, u32>,
    /// The lines of text boxes that start with a typed number, by slide.
    lines: Vec<BoxLine>,
    /// The text in each run's language.
    text: BTreeMap<String, String>,
    unknown_colours: bool,
    other_text: bool,
}

impl Slide<'_> {
    fn at(&self, holder: Option<usize>) -> Where {
        let id = holder.and_then(|h| self.d.find_in(h, "p:cnvpr")).and_then(|p| self.d.attr(p, "id")).map(str::to_string);
        Where { file: Some(self.path.to_string()), slide: Some(self.number), id, ..Where::default() }
    }

    pub(crate) fn check(&self, look: &Look, pictures: &Pictures, deck: &mut Deck, c: &mut Collector) {
        let d = self.d;
        deck.lines.extend(box_lines(d, look, self.number, self.path));
        c.check("slide-order");
        let (late, above) = orders(d, look, None);
        let what = |n: usize| Some(words(d, n)).filter(|w| !w.is_empty()).or_else(|| d.find_in(n, "p:cnvpr").and_then(|p| d.attr(p, "name")).map(str::to_string)).unwrap_or_default();
        for (o, variant) in [(late, None), (above, Some("above"))].into_iter().filter_map(|(o, v)| Some((o?, v))) {
            let (first, after) = o.moves[0];
            let params = [("slide", self.number.to_string()), ("text", short(&what(first), 60)), ("after", short(&what(after), 60))];
            c.found(Finding::new("slide-order", Status::NeedsReview, variant, self.at(variant.map(|_| first)), &params));
            o.moves.iter().for_each(|m| c.mark(m.0));
        }
        if let Some(t) = title(d) {
            c.check("slide-title-same");
            let first = *deck.titles.entry(t.to_lowercase()).or_insert(self.number);
            if first != self.number {
                c.found(Finding::new("slide-title-same", Status::NeedsReview, None, self.at(None), &[("slide", self.number.to_string()), ("first", first.to_string()), ("title", t)]));
            }
        }
        c.check("slide-transition");
        if let Some(t) = d.find("p:transition") {
            let timed = d.attr(t, "advtm").and_then(|v| v.parse::<f64>().ok());
            let effect = d.element_children(t).any(|x| !matches!(d.local(x), Some("sndac" | "extlst")));
            let slide = ("slide", self.number.to_string());
            if let Some(ms) = timed {
                c.found(Finding::new("slide-transition", Status::NeedsReview, Some("timed"), self.at(None), &[slide, ("seconds", format!("{}", ms / 1000.0))]));
            } else if effect {
                c.found(Finding::new("slide-transition", Status::NeedsReview, None, self.at(None), &[slide]));
            }
        }
        for t in d.find_all("a:tbl") {
            c.check("table-merged");
            let merged = d.find_all_in(t, "a:tc").into_iter().any(|x| ["gridspan", "rowspan", "hmerge", "vmerge"].iter().any(|a| d.attr(x, a).map_or(false, |v| !matches!(v, "0" | "1" | "false") || (a.ends_with("merge") && v == "1"))));
            if merged {
                c.found(Finding::new("table-merged", Status::NeedsReview, None, self.at(d.ancestors(t).find(|&a| d.is(a, "p:graphicframe"))), &[]));
                c.mark(t);
            }
        }
        deck.other_text |= d.find_all("p:graphicframe").into_iter().any(|g| !passed_over(d, g));
        for r in d.find_all("a:r") {
            let lang = child(d, r, "rpr").and_then(|p| d.attr(p, "lang")).unwrap_or("").to_string();
            let text = deck.text.entry(lang).or_default();
            text.extend(d.find_all_in(r, "a:t").into_iter().map(|t| d.text_raw(t)));
            text.push(' ');
        }
        // Shapes in the order they are drawn, each over the ones before it.
        let mut under: Vec<(Rect, Fill, Option<Painted>)> = Vec::new();
        let blip = |q: &Dom, x: usize| if q.is(x, "p:pic") { child(q, x, "blipfill") } else { child(q, x, "sppr").and_then(|p| child(q, p, "blipfill")) }.filter(|_| fills_frame(q, x));
        let whole = look.size().map(|(w, h)| [0.0, 0.0, w, h]);
        let shows = |p: &Dom| p.element_children(p.root()).next().and_then(|e| p.attr(e, "showmastersp")).map_or(true, |v| v != "0" && v != "false");
        let layout = look.layout.as_ref().filter(|_| shows(d));
        let master = look.master.as_ref().filter(|_| shows(d) && layout.map_or(true, |l| shows(&l.d)));
        // A shape that is not a plain rectangle leaves part of its frame open, so what is behind its words is not sure.
        let covers = |q: &Dom, x: usize, fill: Fill| match fill {
            Fill::Colour(_) if !fills_frame(q, x) => Fill::Unknown,
            f => f,
        };
        for part in [master, layout].into_iter().flatten() {
            let p = &part.d;
            for x in p.elements() {
                if matches!(p.name(x), Some("p:sp" | "p:pic")) && p.find_in(x, "p:ph").is_none() {
                    if let Some(r) = placed(p, x) {
                        let fill = if p.is(x, "p:pic") { Fill::Unknown } else { self.shape_fill(look, p, x) };
                        under.push((r, covers(p, x, fill), blip(p, x).map(|f| (p, part.path.as_str(), f, None))));
                    }
                }
            }
        }
        for x in d.elements() {
            if !matches!(d.name(x), Some("p:sp" | "p:pic" | "p:graphicframe")) || d.has_ancestor(x, "mc:fallback") {
                continue;
            }
            let place = placed(d, x).or_else(|| look.placeholders(d, x).into_iter().find_map(|(p, s)| rect(p, s)));
            let fill = if d.is(x, "p:sp") { self.shape_fill(look, d, x) } else { Fill::Unknown };
            if d.is(x, "p:sp") {
                let seen = |painted: Painted, frame: Rect| place.and_then(|p| look.under(d, pictures, painted, frame, p)).map_or(Behind::Unknown, |(dark, light)| Behind::Picture(dark, light));
                let behind = match (fill, place) {
                    (Fill::Colour(rgb), _) => Behind::Colour(rgb),
                    (Fill::Unknown, Some(p)) => blip(d, x).map_or(Behind::Unknown, |f| seen((d, self.path, f, None), p)),
                    (Fill::Unknown, None) | (_, None) => Behind::Unknown,
                    (_, Some(p)) => match under.iter().rev().find(|(r, f, _)| meets(*r, p) && !matches!(f, Fill::None | Fill::Unset)) {
                        Some((r, _, _)) if !holds(*r, p) => Behind::Unknown,
                        Some((_, Fill::Colour(rgb), _)) => Behind::Colour(*rgb),
                        Some((r, _, painted)) => painted.map_or(Behind::Unknown, |x| seen(x, *r)),
                        None => match look.background(d) {
                            Fill::Colour(rgb) => Behind::Colour(rgb),
                            _ => look.background_picture(d, self.path).zip(whole).map_or(Behind::Unknown, |(x, r)| seen(x, r)),
                        },
                    },
                };
                self.text(look, x, behind, deck, c);
            }
            if let Some(p) = place {
                under.push((p, covers(d, x, fill), blip(d, x).map(|f| (d, self.path, f, None))));
            }
        }
    }

    fn shape_fill(&self, look: &Look, d: &Dom, sp: usize) -> Fill {
        let own = child(d, sp, "sppr").map_or(Fill::Unset, |p| look.fill(self.d, d, p, None));
        if own != Fill::Unset {
            return own;
        }
        if std::ptr::eq(d, self.d) {
            for (p, s) in look.placeholders(d, sp) {
                let f = child(p, s, "sppr").map_or(Fill::Unset, |x| look.fill(self.d, p, x, None));
                if f != Fill::Unset {
                    return f;
                }
            }
        }
        let Some(r) = child(d, sp, "style").and_then(|s| child(d, s, "fillref")) else { return Fill::Unset };
        match d.attr(r, "idx").and_then(|v| v.parse::<usize>().ok()).unwrap_or(0) {
            0 => Fill::None,
            i if i < 1000 => look.theme_fill(self.d, "a:fillstylelst", i - 1, d.element_children(r).next().and_then(|v| look.colour(self.d, d, v, None))),
            _ => Fill::Unknown,
        }
    }

    /// The text of one shape: contrast, size, links that show an address, and lists typed by hand.
    fn text(&self, look: &Look, sp: usize, behind: Behind, deck: &mut Deck, c: &mut Collector) {
        let d = self.d;
        let paragraphs = paragraphs(d, sp);
        let from = sources(d, look, sp);
        paragraphs.iter().for_each(|_| c.check("list-unmarked"));
        for t in typed_lists(d, &from, sp) {
            let status = if t.iter().all(|(_, i)| matches!(i.marker, Marker::Bullet { sure: false })) { Status::NeedsReview } else { Status::Fail };
            c.found(Finding::new("list-unmarked", status, None, self.at(Some(sp)), &[("items", t.len().to_string()), ("marker", t[0].1.mark.clone())]));
            t.iter().for_each(|(p, _)| c.mark(*p));
        }
        let scale = shrunk(d, sp);
        let font = child(d, sp, "style").and_then(|s| child(d, s, "fontref")).and_then(|f| d.element_children(f).next());

        for &p in &paragraphs {
            let name = format!("lvl{}ppr", level(d, p));
            let own = child(d, p, "ppr").and_then(|x| child(d, x, "defrpr")).map(|x| (d, x));
            let in_list = |&(q, l): &(_, usize)| child(q, l, &name).and_then(|x| child(q, x, "defrpr")).map(|x| (q, x));
            let near: Vec<(&Dom, usize)> = own.into_iter().chain(from.lists[..from.own].iter().filter_map(in_list)).collect();
            let far: Vec<(&Dom, usize)> = from.lists[from.own..].iter().filter_map(in_list).collect();
            for r in d.element_children(p).filter(|&r| d.local(r) == Some("r")) {
                let text: String = d.find_all_in(r, "a:t").into_iter().map(|t| d.text_raw(t)).collect();
                if text.trim().is_empty() {
                    continue;
                }
                let own = child(d, r, "rpr");
                let link = own.and_then(|x| child(d, x, "hlinkclick"));
                if link.is_some() {
                    c.check("link-address");
                    let (plain, lower) = (squash(&text), text.trim().to_lowercase());
                    if !plain.contains(' ') && ["http://", "https://", "ftp://", "www."].iter().any(|s| lower.starts_with(s)) {
                        c.found(Finding::new("link-address", Status::NeedsReview, None, self.at(Some(sp)), &[("text", short(&plain, 120))]));
                        c.mark(r);
                    }
                }
                let points = run_points(d, &from, p, r) * scale;
                let raised = run_said(d, &from, p, r, "baseline").and_then(|v| v.parse::<f64>().ok()).map_or(false, |v| v != 0.0);
                if !raised {
                    c.check("text-small");
                    if points < SMALL_POINTS - 0.01 {
                        let size = format!("{}", (points * 10.0 + 0.001).floor() / 10.0);
                        c.found_grouped(format!("pptx text-small {} {size}", self.number), Finding::new("text-small", Status::NeedsReview, None, self.at(Some(sp)), &[("size", size)]));
                        c.mark(r);
                    }
                }

                let mine = own.map_or(Fill::Unset, |x| look.fill(d, d, x, None));
                let first = |list: &[(&Dom, usize)]| list.iter().map(|(q, x)| look.fill(d, q, *x, None)).find(|f| *f != Fill::Unset);
                let front = match mine {
                    // PowerPoint shows a link in the theme's colour, also when the text has one of its own.
                    _ if link.map_or(false, |l| !link_keeps_colour(d, l)) => look.colours.get(&look.theme_name(d, "hlink")).map_or(Fill::Unknown, |x| Fill::Colour(*x)),
                    Fill::Unset => first(&near)
                        .or_else(|| font.map(|f| look.colour(d, d, f, None).map_or(Fill::Unknown, Fill::Colour)))
                        .or_else(|| first(&far))
                        .or_else(|| look.colours.get(&look.theme_name(d, "tx1")).map(|x| Fill::Colour(*x)))
                        .unwrap_or(Fill::Unknown),
                    f => f,
                };
                let bold = matches!(run_said(d, &from, p, r, "b").as_deref(), Some("1" | "true"));
                let test = |fg: Rgb, bg: Rgb| text_contrast(fg, bg, points, if bold { Weight::Bold } else { Weight::Normal });
                // Over a picture, the end of its colours that is nearest to the text's is what makes it hard to read.
                let pair = match (front, behind) {
                    (Fill::Colour(fg), Behind::Colour(bg)) => Some((fg, bg, None)),
                    (Fill::Colour(fg), Behind::Picture(dark, light)) => {
                        let l = luminance(fg);
                        let far = if ratio(fg, dark) > ratio(fg, light) { (dark, light) } else { (light, dark) };
                        match () {
                            _ if l >= luminance(light) => Some((fg, light, Some(dark))),
                            _ if l <= luminance(dark) => Some((fg, dark, Some(light))),
                            // Between the two it is too close to both, or it cannot be told.
                            _ if test(fg, far.0).status != Status::Pass => Some((fg, far.0, Some(far.1))),
                            _ => None,
                        }
                    }
                    _ => None,
                };
                let Some((fg, bg, other)) = pair else {
                    deck.unknown_colours = true;
                    continue;
                };
                c.check("contrast-text");
                let res = test(fg, bg);
                if res.status != Status::Pass {
                    let size = if res.large { "large" } else { "normal" };
                    let mut params = vec![("foreground", hex(fg)), ("background", hex(bg)), ("ratio", ratio_words(res.ratio)), ("minimum", minimum_words(res.minimum)), ("size", size.to_string())];
                    let (status, variant) = if other.is_some() { (Status::NeedsReview, Some("picture")) } else { (res.status, res.variant) };
                    params.extend(other.map(|o| ("other", hex(o))));
                    c.found_grouped(format!("pptx {} {} {} {size} {variant:?}", self.number, hex(fg), hex(bg)), Finding::new("contrast-text", status, variant, self.at(Some(sp)), &params));
                    c.mark(r);
                }
            }
        }
    }
}

impl Deck {
    pub(crate) fn finish(&self, lang: Option<&str>, main: &str, c: &mut Collector) {
        for list in box_lists(&self.lines) {
            let mut last = None;
            for (i, item) in &list {
                let l = &self.lines[*i];
                if last != Some(l.slide) {
                    let on_slide = list.iter().filter(|x| self.lines[x.0].slide == l.slide).count();
                    let at = Where { file: Some(l.path.clone()), slide: Some(l.slide), id: l.id.clone(), ..Where::default() };
                    c.found(Finding::new("list-unmarked", Status::NeedsReview, Some("boxes"), at, &[("items", on_slide.to_string()), ("marker", item.mark.clone())]));
                    last = Some(l.slide);
                }
                c.mark(l.p);
            }
        }
        if let Some(lang) = lang {
            let first = |l: &str| l.split('-').next().unwrap_or("").to_ascii_lowercase();
            let text: String = self.text.iter().filter(|(l, _)| l.is_empty() || first(l) == first(lang)).map(|(_, t)| t.as_str()).collect::<Vec<_>>().join(" ");
            if !text.trim().is_empty() {
                c.check("lang-mismatch");
                if let Some(found) = other_language(&text, lang) {
                    c.found(Finding::new("lang-mismatch", Status::NeedsReview, None, Where::file(main), &[("lang", lang.to_string()), ("found", found.to_string())]));
                }
            }
        }
        if self.unknown_colours {
            c.limit("The colours of some text, or of what is behind it (a picture, a gradient), could not be worked out, so its contrast was not checked.");
        }
        if self.other_text {
            c.limit("Text in tables, charts and diagrams was not checked for contrast or size.");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn theme_colours_made_lighter_and_darker() {
        // PowerPoint's own names for the Office theme: "Blue, Accent 1, Darker 25%", "Text 1, Lighter 50%".
        assert_eq!(lightness([0x44, 0x72, 0xC4], |l| l * 0.75), [0x2F, 0x55, 0x97]);
        assert_eq!(lightness(lightness([0, 0, 0], |l| l * 0.5), |l| l + 0.5), [128, 128, 128]);
        assert_eq!(lightness([0x12, 0x34, 0x56], |l| l), [0x12, 0x34, 0x56]);
        assert_eq!(linear([255, 255, 255], |x| x * 0.5), [188, 188, 188]);
    }
}
