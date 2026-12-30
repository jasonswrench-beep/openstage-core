//! Repairs of a presentation (`specs/a11y/REPAIRS.md`): what can be done about each finding on its slides.

use crate::contrast::{hex, ratio, Rgb};
use crate::dom::{squash, Dom};
use crate::html::{lang_tag_ok, placeholder_alt, placeholder_title};
use crate::ooxml::{read_pptx, rel_target, xml};
use crate::package::{part, Outcome, Package};
use crate::paths::dir;
use crate::repair::{decorate, known_language, language, matched, offer_each, readable, rgb, width, Ask, Offer, Repairs, Tier};
use crate::report::{Collector, Finding, Input, Report};
use crate::outline::Item;
use crate::slides::{box_lines, box_lists, child, level, link_keeps_colour, meets, orders, paragraphs, Order, placed, rels_of, run_points, run_said, shrunk, sources, stand, title, title_boxes, typed_lists, words, Look};
use crate::text::{marker, other_language, short, tag_for, Marker, SMALL_POINTS};
use crate::tree::{escape, Tree};
use crate::{check_bytes, Error, Options};
use std::collections::{BTreeMap, BTreeSet};

const PPR: &[&str] = &[
    "a:lnSpc", "a:spcBef", "a:spcAft", "a:buClrTx", "a:buClr", "a:buSzTx", "a:buSzPct", "a:buSzPts", "a:buFontTx", "a:buFont", "a:buNone", "a:buAutoNum", "a:buChar", "a:buBlip", "a:tabLst", "a:defRPr", "a:extLst",
];
const RPR: &[&str] = &[
    "a:ln", "a:noFill", "a:solidFill", "a:gradFill", "a:blipFill", "a:pattFill", "a:grpFill", "a:effectLst", "a:effectDag", "a:highlight", "a:uLnTx", "a:uLn", "a:uFillTx", "a:uFill", "a:latin", "a:ea", "a:cs", "a:sym",
    "a:hlinkClick", "a:hlinkMouseOver", "a:rtl", "a:extLst",
];
const LEVELS: &[&str] = &["a:defPPr", "a:lvl1pPr", "a:lvl2pPr", "a:lvl3pPr", "a:lvl4pPr", "a:lvl5pPr", "a:lvl6pPr", "a:lvl7pPr", "a:lvl8pPr", "a:lvl9pPr", "a:extLst"];
const PRESENTATION: &[&str] = &[
    "p:sldMasterIdLst", "p:notesMasterIdLst", "p:handoutMasterIdLst", "p:sldIdLst", "p:sldSz", "p:notesSz", "p:smartTags", "p:embeddedFontLst", "p:custShowLst", "p:photoAlbum", "p:custDataLst", "p:kinsoku", "p:defaultTextStyle",
    "p:modifyVerifier", "p:extLst",
];
const FILLS: &[&str] = &["a:noFill", "a:solidFill", "a:gradFill", "a:blipFill", "a:pattFill", "a:grpFill"];
const FITS: &[&str] = &["a:noAutofit", "a:normAutofit", "a:spAutoFit"];

/// An inch, in the slide's units.
const INCH: f64 = 914_400.0;

/// A slide as the checks read it. As it is to be written, it is among the parts.
struct Page {
    path: String,
    number: u32,
    d: Dom,
    /// What each element the checks read is in the part.
    same: BTreeMap<usize, usize>,
}

/// One presentation being repaired.
pub(crate) struct Deck<'a> {
    pack: Package<'a>,
    /// The part with the list of slides.
    main: String,
    pages: Vec<Page>,
    /// The size of a slide.
    size: (f64, f64),
    report: Report,
    /// What each finding is about, on its slide as the checks read it.
    nodes: BTreeMap<usize, Vec<usize>>,
    name: String,
    lang: Option<String>,
    /// The title suggested for a slide that has none, by the slide's number.
    titles: BTreeMap<u32, String>,
    /// The items of lists made of separate boxes, by their slide and paragraph.
    boxes: BTreeMap<(u32, usize), Item>,
}

/// The first element of a name in a list of places, nearest first.
type Chain<'t> = Vec<(&'t Tree, usize)>;

/// An attribute, from the nearest place that says it.
fn said(chain: &Chain, name: &str) -> Option<String> {
    chain.iter().find_map(|(t, n)| t.attr(*n, name))
}

/// The first of some elements, as it is written, from the nearest place that has one.
fn written(chain: &Chain, names: &[&str]) -> Option<String> {
    chain.iter().find_map(|(t, n)| t.kids(*n).find(|&x| names.contains(&t.name(x))).map(|x| t.written(x)))
}

fn under<'t>(chain: &Chain<'t>, name: &str) -> Chain<'t> {
    chain.iter().filter_map(|&(t, n)| t.child(n, name).map(|x| (t, x))).collect()
}

/// Puts an element, given as XML, where its schema wants it.
fn put(t: &mut Tree, parent: usize, name: &str, xml: &str, order: &[&str]) {
    let place = t.ensure(parent, name, order);
    t.insert(parent, Some(place), xml);
    t.remove(place);
}

/// The properties of a run or a paragraph, which come first in it.
fn properties(t: &mut Tree, n: usize, name: &str) -> usize {
    t.child(n, name).unwrap_or_else(|| {
        let first = t.kids(n).next();
        t.insert(n, first, &format!("<{name}/>"))
    })
}

fn paint(t: &mut Tree, r: usize, colour: Rgb) {
    let pr = properties(t, r, "a:rPr");
    for x in t.kids(pr).filter(|&x| FILLS.contains(&t.name(x))).collect::<Vec<_>>() {
        t.remove(x);
    }
    put(t, pr, "a:solidFill", &format!("<a:solidFill><a:srgbClr val=\"{}\"/></a:solidFill>", hex(colour).trim_start_matches('#')), RPR);
}

/// Pieces of a paragraph's text, with what each reads as.
fn atoms(t: &Tree, p: usize) -> Vec<(usize, String)> {
    let mut out = Vec::new();
    for x in t.kids(p) {
        match t.name(x) {
            "a:r" | "a:fld" => out.extend(t.child(x, "a:t").map(|w| (w, t.text(w)))),
            "a:br" => out.push((x, "\n".into())),
            _ => {}
        }
    }
    out
}

/// Gives a paragraph other words, in the look of its first ones. More words after the old ones leave those as they are.
fn set_words(t: &mut Tree, p: usize, old: &str, new: &str) {
    let all: Vec<(usize, String)> = atoms(t, p).into_iter().filter(|a| t.name(a.0) == "a:t").collect();
    let used: Vec<&(usize, String)> = all.iter().filter(|a| !a.1.trim().is_empty()).collect();
    if let (Some(more), Some((last, text))) = (new.strip_prefix(old).filter(|_| !old.is_empty()), used.last()) {
        return t.set_text(*last, &format!("{}{more}", text.trim_end()));
    }
    let Some(&(first, _)) = used.first().copied().or(all.first()) else {
        let end = t.child(p, "a:endParaRPr");
        // The new words look as the box says its words will.
        let look = end.map(|e| t.written(e).replace("a:endParaRPr", "a:rPr")).unwrap_or_default();
        t.insert(p, end, &format!("<a:r>{look}<a:t>{}</a:t></a:r>", escape(new, false)));
        return;
    };
    t.set_text(first, new);
    let keep = t.parent(first);
    for x in t.kids(p).filter(|&x| matches!(t.name(x), "a:r" | "a:fld" | "a:br") && Some(x) != keep).collect::<Vec<_>>() {
        t.remove(x);
    }
}

/// PowerPoint's name for a kind of number, from the shape of its mark (`1.`, `(a)`).
fn counted(shape: &str) -> Option<String> {
    let kinds = [('1', "arabic"), ('a', "alphaLc"), ('A', "alphaUc"), ('i', "romanLc"), ('I', "romanUc")];
    let kind = kinds.iter().find(|k| shape.contains(k.0))?.1;
    let around = match (shape.starts_with('('), shape.ends_with(')')) {
        (true, _) => "ParenBoth",
        (_, true) => "ParenR",
        _ => "Period",
    };
    Some(format!("{kind}{around}"))
}

impl<'a> Deck<'a> {
    pub(crate) fn open(name: &str, bytes: &'a [u8], options: &Options) -> Result<Deck<'a>, Error> {
        // The plain check says why, when the file cannot be read.
        check_bytes(name, bytes, options)?;
        let mut pack = Package::open(bytes)?;
        let mut c = Collector::new("pptx");
        let file = read_pptx(bytes, &mut c).map_err(Error::Damaged)?;
        let nodes = c.marked();
        let name = name.rsplit(['/', '\\']).next().unwrap_or(name).to_string();
        let report = c.finish(Input { name: name.clone(), kind: "pptx".into(), files: file.slides.len() as u32 });
        let mut pages = Vec::new();
        for (i, path) in file.slides.iter().enumerate() {
            // A slide that cannot be read has no findings, and the report says so.
            let Some(d) = xml(&pack.zip, path) else { continue };
            let t = pack.part_to_change(path).map_err(Error::Damaged)?;
            let same = matched(&d, t).ok_or_else(|| Error::Damaged(format!("slide {} is too large, or is written in a way the repairs do not follow", i + 1)))?;
            pages.push(Page { path: path.clone(), number: i as u32 + 1, d, same });
        }
        let pres = pack.part_to_change(&file.main).map_err(Error::Damaged)?;
        let size = pres.all("p:sldSz").first().and_then(|&s| Some((pres.attr(s, "cx")?.parse().ok()?, pres.attr(s, "cy")?.parse().ok()?))).unwrap_or((10.0 * INCH, 7.5 * INCH));
        let lang = pres.all("a:defRPr").into_iter().find_map(|r| pres.attr(r, "lang"));
        let lang = lang.or_else(|| pages.iter().find_map(|p| p.d.elements().into_iter().find_map(|e| p.d.attr(e, "lang").map(str::to_string)))).filter(|l| lang_tag_ok(l));
        let mut deck = Deck { pack, main: file.main, pages, size, report, nodes, name, lang, titles: BTreeMap::new(), boxes: BTreeMap::new() };
        deck.titles = deck.suggested_titles();
        if deck.report.findings.iter().any(|f| f.rule == "list-unmarked" && f.variant.as_deref() == Some("boxes")) {
            let lines: Vec<_> = deck.pages.iter().flat_map(|p| box_lines(&p.d, &deck.look(p), p.number, &p.path)).collect();
            deck.boxes = box_lists(&lines).into_iter().flatten().map(|(i, item)| ((lines[i].slide, lines[i].p), item)).collect();
        }
        Ok(deck)
    }

    // ---- what is there ----

    fn marked(&self, i: usize) -> &[usize] {
        self.nodes.get(&i).map_or(&[], Vec::as_slice)
    }

    fn page(&self, f: &Finding) -> Option<&Page> {
        self.pages.iter().find(|p| Some(p.number) == f.at.slide)
    }

    fn look(&self, page: &Page) -> Look {
        Look::of(&self.pack.zip, &page.path, &self.main)
    }

    fn tree(&mut self, path: &str) -> Outcome<&mut Tree> {
        self.pack.part_to_change(path)
    }

    fn all_words(&self) -> String {
        self.pages.iter().map(|p| words(&p.d, p.d.root())).collect::<Vec<_>>().join("\n")
    }

    /// The line at the top of a slide with no title that looks like one: a text box of its own with one short line, above
    /// all the other text and larger, or as large and bold.
    fn title_line(&self, page: &Page, look: &Look) -> Option<usize> {
        let d = &page.d;
        let tree = d.find("p:sptree")?;
        // How large the words of a shape are, and whether all of them are bold.
        let size = |sp: usize| {
            let from = sources(d, look, sp);
            let runs = paragraphs(d, sp).into_iter().flat_map(|p| d.element_children(p).filter(|&r| d.is(r, "a:r") && !words(d, r).is_empty()).map(move |r| (p, r)).collect::<Vec<_>>());
            runs.fold((0.0f64, true), |(most, bold), (p, r)| (most.max(run_points(d, &from, p, r) * shrunk(d, sp)), bold && matches!(run_said(d, &from, p, r, "b").as_deref(), Some("1" | "true"))))
        };
        let top = |sp: usize| placed(d, sp).or_else(|| look.placeholders(d, sp).into_iter().find_map(|(p, s)| placed(p, s))).map(|r| r[1]);
        let small_print = |sp: usize| d.find_in(sp, "p:ph").map_or(false, |p| matches!(d.attr(p, "type"), Some("sldNum" | "dt" | "ftr")));
        let texts: Vec<usize> = d.find_all("p:sp").into_iter().filter(|&s| !words(d, s).is_empty() && !small_print(s) && !d.has_ancestor(s, "mc:fallback")).collect();
        let fits = |&sp: &usize| {
            let Some(r) = placed(d, sp).filter(|_| d.parent(sp) == Some(tree) && d.find_in(sp, "p:ph").is_none()) else { return false };
            let turned = child(d, sp, "sppr").and_then(|x| child(d, x, "xfrm")).and_then(|x| d.attr(x, "rot")).map_or(false, |v| v != "0");
            let said = words(d, sp);
            let lines = paragraphs(d, sp).into_iter().filter(|&p| !words(d, p).is_empty()).collect::<Vec<_>>();
            let bullet = lines.iter().any(|&p| child(d, p, "ppr").map_or(false, |x| ["buchar", "buautonum", "bublip"].iter().any(|b| child(d, x, b).is_some())));
            let short = said.chars().count() <= 100 && said.split(' ').count() <= 14 && !said.ends_with(['.', ',', ';']) && marker(&said).is_none() && !placeholder_title(&said) && !said.contains("://") && said.chars().any(char::is_alphabetic);
            let (points, bold) = size(sp);
            let on_slide = r[0] < self.size.0 && r[2] > 0.0 && r[3] > 0.0 && r[1] < self.size.1 * 0.25;
            let first = texts.iter().filter(|&&o| o != sp).all(|&o| {
                let (theirs, also_bold) = size(o);
                top(o).map_or(false, |t| t >= r[1]) && (points > theirs + 0.5 || (points >= theirs - 0.01 && bold && !also_bold))
            });
            !turned && lines.len() == 1 && !bullet && short && points >= 16.0 && on_slide && first && self.can_look_alike(page, sp)
        };
        texts.iter().copied().find(fits)
    }

    /// Whether a box with a shape style would stay as it is on a layout whose title box says how it is filled or outlined:
    /// it does when the box says the same things for itself.
    fn can_look_alike(&self, page: &Page, sp: usize) -> bool {
        let d = &page.d;
        if child(d, sp, "style").is_none() {
            return true;
        }
        let own = |names: &[&str]| child(d, sp, "sppr").map_or(false, |pr| names.iter().any(|n| child(d, pr, &n[2..].to_lowercase()).is_some()));
        self.title_places(page).iter().all(|(t, s)| {
            let says = |names: &[&str]| t.child(*s, "p:spPr").map_or(false, |pr| t.kids(pr).any(|x| names.contains(&t.name(x))));
            [FILLS, &["a:ln"], &["a:effectLst"]].into_iter().all(|names| !says(names) || own(names))
        })
    }

    /// The title boxes of a slide's layout and its master, nearest first.
    fn title_places(&self, page: &Page) -> Vec<(Tree, usize)> {
        let next = |path: &str, kind: &str| rel_target(&self.pack.zip, &rels_of(path), &dir(path), kind);
        let layout = next(&page.path, "/slideLayout");
        let master = layout.as_ref().and_then(|l| next(l, "/slideMaster"));
        let read = |p: Option<String>| p.and_then(|p| part(&self.pack.zip, &p).ok());
        [read(layout), read(master)].into_iter().flatten().filter_map(|t| {
            let sp = t.all("p:ph").into_iter().find(|&p| matches!(t.attr(p, "type").as_deref(), Some("title" | "ctrTitle"))).and_then(|p| t.parent(p)).and_then(|p| t.parent(p)).and_then(|p| t.parent(p))?;
            Some((t, sp))
        }).collect()
    }

    /// The slide's empty title box, and whether words in it would be over something else.
    fn empty_title(&self, page: &Page, look: &Look) -> Option<(usize, bool)> {
        let d = &page.d;
        let sp = title_boxes(d).into_iter().find(|&s| !d.has_ancestor(s, "mc:fallback") && child(d, s, "txbody").is_some())?;
        let place = |s: usize| placed(d, s).or_else(|| look.placeholders(d, s).into_iter().find_map(|(p, q)| placed(p, q)));
        let Some(mine) = place(sp) else { return Some((sp, true)) };
        let empty = |s: usize| d.is(s, "p:sp") && d.find_in(s, "p:ph").is_some() && words(d, s).is_empty();
        let taken = d.elements().into_iter().any(|s| s != sp && matches!(d.name(s), Some("p:sp" | "p:pic" | "p:graphicframe" | "p:cxnsp")) && !empty(s) && place(s).map_or(true, |r| meets(r, mine)));
        Some((sp, taken))
    }

    /// The line that looks like a title, for each slide that has none.
    fn suggested_titles(&self) -> BTreeMap<u32, String> {
        let bare = self.report.findings.iter().filter(|f| f.rule == "slide-title").filter_map(|f| self.page(f));
        bare.filter_map(|p| Some((p.number, words(&p.d, self.title_line(p, &self.look(p))?)))).collect()
    }

    /// Whether another slide has these words as its title, or is offered them.
    fn elsewhere(&self, wanted: &str, slide: u32) -> bool {
        let wanted = wanted.to_lowercase();
        self.pages.iter().filter(|p| p.number != slide).any(|p| title(&p.d).as_ref().or(self.titles.get(&p.number)).map_or(false, |t| t.to_lowercase() == wanted))
    }

    /// The slides with this title, in words: "3, 5 and 9".
    fn same_title(&self, wanted: &str) -> String {
        let wanted = wanted.to_lowercase();
        let all: Vec<String> = self.pages.iter().filter(|p| title(&p.d).map_or(false, |t| t.to_lowercase() == wanted)).map(|p| p.number.to_string()).collect();
        match all.split_last() {
            Some((last, rest)) if !rest.is_empty() => format!("{} and {last}", rest.join(", ")),
            _ => all.concat(),
        }
    }

    // ---- the offers ----

    fn fill(&self, i: usize, f: &Finding, o: &mut Offer) {
        let get = |k: &str| f.params.get(k).cloned().unwrap_or_default();
        let page = self.page(f);
        let nodes = self.marked(i);
        o.places = nodes.len().max(1);
        let line = || page.zip(nodes.first()).map(|(p, &n)| short(&words(&p.d, n), 120)).unwrap_or_default();
        match f.rule.as_str() {
            "page-title" => {
                o.ask = Ask::Text;
                o.before = get("title");
                let first = self.pages.first().filter(|p| p.number == 1).and_then(|p| title(&p.d).or_else(|| self.titles.get(&1).cloned())).filter(|t| !placeholder_title(t));
                if first.is_some() {
                    o.tier = Tier::Automatic;
                }
                o.suggestion = first.map(|t| short(&t, 200)).or_else(|| crate::repair::title_from_name(&self.name));
                o.action = "Write the title in the presentation's properties.".into();
                o.after = o.suggestion.clone();
            }
            "page-lang" | "lang-mismatch" => {
                o.ask = Ask::Language;
                o.before = get("lang");
                let guess = if f.rule == "page-lang" { other_language(&self.all_words(), "") } else { f.params.get("found").map(String::as_str).and_then(known_language) };
                // A tag that is only written wrongly, such as en_US, says which language is meant.
                let mended = o.before.replace('_', "-");
                let mended = (f.rule == "page-lang" && lang_tag_ok(&mended)).then_some(mended);
                o.suggestion = mended.or(guess.map(|g| tag_for(g).to_string()));
                if f.rule == "page-lang" && o.suggestion.is_some() {
                    o.tier = Tier::Automatic;
                }
                o.action = "Set the language of the presentation's text.".into();
                o.after = o.suggestion.clone();
            }
            "slide-title" => {
                o.ask = Ask::Text;
                o.suggestion = page.and_then(|p| self.titles.get(&p.number).cloned());
                o.after = o.suggestion.clone();
                o.action = if o.suggestion.is_some() {
                    let same = o.suggestion.as_ref().map_or(false, |t| self.elsewhere(t, page.map_or(0, |p| p.number)));
                    if same {
                        "Make the line at the top of the slide its title. It keeps its place and its look. Another slide has the same line, so you may want to add what is new on this one."
                    } else {
                        "Make the line at the top of the slide its title. It keeps its place and its look."
                    }
                } else {
                    o.tier = Tier::Manual;
                    match page.and_then(|p| self.empty_title(p, &self.look(p))) {
                        Some((_, false)) => "Write a title in the slide's empty title box. It is shown on the slide.",
                        _ => "Give the slide a title just above its top edge. Screen readers read it, and it is not seen when the slides are shown.",
                    }
                }
                .into();
            }
            "slide-title-same" => {
                o.ask = Ask::Text;
                o.before = get("title");
                // What is new on the slide is for the author to say. A number would be shown on it and say nothing.
                o.tier = Tier::Manual;
                o.action = format!("Slides {} have this title. Type one that says what is new on this slide, or leave it as it is.", self.same_title(&o.before));
            }
            "slide-order" => {
                let order = page.and_then(|p| self.order(p, f));
                let Some(order) = order.filter(|o| o.safe) else {
                    o.tier = Tier::ByHand;
                    o.action = "Things on this slide lie over each other, so a new order could hide one of them. Put them in order in PowerPoint's Selection Pane, which lists what is read first at the bottom.".into();
                    return;
                };
                if f.variant.is_none() {
                    // Nothing on the slide looks different, and a title comes first.
                    o.tier = Tier::Automatic;
                    o.before = format!("Read after: {}", get("after"));
                    o.after = Some(format!("Read first: {}", get("text")));
                    o.action = "Have the title read first. Nothing on the slide moves or looks different.".into();
                } else {
                    let said = |n: usize| page.map(|p| short(&words(&p.d, n), 60)).filter(|w| !w.is_empty()).unwrap_or_else(|| "a picture, a table or a drawing".into());
                    o.before = order.moves.iter().take(6).map(|m| format!("{}: read after {}", said(m.0), said(m.1))).collect::<Vec<_>>().join("\n");
                    o.after = Some("Each is read before what stands under it.".into());
                    o.action = "Have these read from the top down, as they stand on the slide. Nothing on it moves or looks different.".into();
                }
            }
            "slide-transition" => {
                o.action = if f.variant.as_deref() == Some("timed") { "Take off the slide's timing and its transition, so that it waits for the person showing it." } else { "Take off the slide's transition." }.into();
            }
            "alt-missing" | "alt-weak" => {
                o.tier = Tier::Manual;
                o.ask = Ask::Description;
                o.before = get("alt");
                o.action = "Write the picture's description.".into();
            }
            "contrast-text" => {
                o.ask = Ask::Color;
                o.before = format!("{} on {}", get("foreground"), get("background"));
                if let (Some(fg), Some(bg), Ok(min)) = (rgb(&get("foreground")), rgb(&get("background")), get("minimum").parse()) {
                    // Over a picture, the new colour is read on its darkest and on its lightest part.
                    let new = match rgb(&get("other")) {
                        Some(other) => match readable_on(fg, &[bg, other], min) {
                            Some(new) => new,
                            None => {
                                o.tier = Tier::ByHand;
                                o.action = "The picture behind this text is light in some places and dark in others, so no one colour can be read on all of it. Put a plain box behind the text, or move it off the picture.".into();
                                return;
                            }
                        },
                        None => readable(fg, bg, min),
                    };
                    let new = hex(new);
                    o.after = Some(format!("{new} on {}", get("background")));
                    o.suggestion = Some(new);
                }
                o.action = "Change the colour of this text.".into();
            }
            "table-headers" => {
                let cells = page.zip(nodes.first()).and_then(|(p, &t)| Some(self.first_row(&p.d, t)?.into_iter().map(|c| words(&p.d, c)).collect::<Vec<_>>())).unwrap_or_default();
                o.before = short(&cells.join(" | "), 160);
                let empty = cells.iter().filter(|w| w.is_empty()).count();
                if cells.len() > 1 && empty * 2 <= cells.len() && cells.iter().all(|w| w.chars().count() <= 80) {
                    o.after = Some(format!("Header row: {}", o.before));
                    o.action = "Mark the table's first row as its header row. It takes the look the table's style has for one.".into();
                } else {
                    o.tier = Tier::ByHand;
                    o.action = "The first row does not look like the names of the columns. If the names are in another row, move it to the top or split the table, and mark it as the header row in PowerPoint.".into();
                }
            }
            "list-unmarked" => {
                let Some(p) = page else { return };
                let most = if nodes.len() > 14 { 12 } else { 14 };
                let mut shown: Vec<String> = nodes.iter().take(most).map(|&n| short(&words(&p.d, n), 80)).collect();
                if nodes.len() > most {
                    shown.push(format!("... and {} more lines", nodes.len() - most));
                }
                o.before = shown.join("\n");
                let items = self.list(p, nodes);
                let counts = items.iter().any(|i| matches!(i.1.marker, Marker::Count { .. }));
                let mut after = if counts { "A numbered list with the same numbers, made by PowerPoint." } else { "A bulleted list made by PowerPoint." }.to_string();
                let odd: Vec<String> = items.iter().filter_map(|(_, i)| i.jump.as_ref().map(|j| format!("\"{}\" comes after \"{j}\"", i.mark))).collect();
                if !odd.is_empty() {
                    let more = if odd.len() > 5 { format!(", and {} more", odd.len() - 5) } else { String::new() };
                    after.push_str(&format!(" Look at the numbers: {}{more}. They stay as they are typed.", odd[..odd.len().min(5)].join(", ")));
                }
                for (_, i) in items.iter().filter(|i| i.1.mended) {
                    after.push_str(&format!(" \"{}\" becomes \"{}\".", i.mark, i.mark.replace(',', ".")));
                }
                o.after = Some(after);
                o.action = "Take off the typed marks and make these lines a real list.".into();
            }
            "link-vague" | "link-address" => {
                o.tier = Tier::Manual;
                o.ask = Ask::Text;
                o.before = line();
                o.action = "Change the link's words. It still goes to the same place.".into();
            }
            "text-small" => {
                o.ask = Ask::Points;
                o.before = format!("{} points", get("size"));
                o.suggestion = Some(format!("{SMALL_POINTS}"));
                o.after = Some(format!("{SMALL_POINTS} points"));
                o.action = "Make this text larger. It takes up more of the slide.".into();
            }
            _ => o.tier = Tier::ByHand,
        }
    }

    fn first_row(&self, d: &Dom, table: usize) -> Option<Vec<usize>> {
        let row = d.element_children(table).find(|&x| d.local(x) == Some("tr"))?;
        Some(d.element_children(row).filter(|&x| d.local(x) == Some("tc")).collect())
    }

    fn order(&self, page: &Page, f: &Finding) -> Option<Order> {
        let (title, other) = orders(&page.d, &self.look(page), None);
        if f.variant.is_none() { title } else { other }
    }

    /// The list a finding is about, by its lines.
    fn list(&self, page: &Page, lines: &[usize]) -> Vec<(usize, Item)> {
        let d = &page.d;
        let apart: Vec<_> = lines.iter().filter_map(|&p| self.boxes.get(&(page.number, p)).map(|i| (p, i.clone()))).collect();
        if !apart.is_empty() {
            return apart;
        }
        let Some(sp) = lines.first().and_then(|&p| d.ancestors(p).find(|&a| d.is(a, "p:sp"))) else { return Vec::new() };
        let look = self.look(page);
        let from = sources(d, &look, sp);
        typed_lists(d, &from, sp).into_iter().find(|l| l[0].0 == lines[0]).unwrap_or_default()
    }

    // ---- making them ----

    fn repair(&mut self, i: usize, answer: Option<String>, decorative: bool) -> Outcome<Option<String>> {
        let f = self.report.findings[i].clone();
        let gone = "What it is about is no longer there.";
        let answer = answer.filter(|a| !a.is_empty());
        let text = || answer.clone().ok_or("It needs an answer, and none was given.");
        let at = self.pages.iter().position(|p| Some(p.number) == f.at.slide);
        let path = at.map(|k| self.pages[k].path.clone()).unwrap_or_default();
        // What the finding is about, in the part to be written.
        let nodes: Vec<usize> = at.map_or_else(Vec::new, |k| self.marked(i).iter().filter_map(|n| self.pages[k].same.get(n).copied()).collect());
        if decorative && !matches!(f.rule.as_str(), "alt-missing" | "alt-weak") {
            return Err("Only a picture or an object can be decorative.".into());
        }
        match f.rule.as_str() {
            "page-title" => {
                let t = text()?;
                if placeholder_title(&t) {
                    return Err(format!("\"{t}\" does not say what the presentation is about."));
                }
                self.pack.set_title(&t, "PowerPoint")?;
            }
            "page-lang" => self.set_language(&language(&text()?)?, f.params.get("lang").map(String::as_str), false)?,
            "lang-mismatch" => self.set_language(&language(&text()?)?, f.params.get("lang").map(String::as_str), true)?,
            "slide-title" | "slide-title-same" => {
                let t = squash(&text()?);
                if placeholder_title(&t) {
                    return Err(format!("\"{t}\" does not say what the slide is about."));
                }
                let k = at.ok_or(gone)?;
                if f.rule == "slide-title" {
                    self.give_title(k, &t)?;
                } else {
                    let page = &self.pages[k];
                    let sp = title_boxes(&page.d).into_iter().find(|&s| !words(&page.d, s).is_empty()).ok_or(gone)?;
                    let (sp, old) = (page.same[&sp], words(&page.d, sp));
                    self.retitle(&path, sp, &old, &t)?;
                }
            }
            "slide-order" => {
                let page = &self.pages[at.ok_or(gone)?];
                let order = self.order(page, &f).ok_or(gone)?;
                if !order.safe {
                    return Err("Something on the slide would be hidden; put it in order in PowerPoint.".into());
                }
                let moves: Vec<(usize, usize)> = order.moves.iter().map(|m| (page.same[&m.0], page.same[&m.1])).collect();
                let t = self.tree(&path)?;
                for (n, next) in moves {
                    if t.here(n) && t.here(next) {
                        t.move_before(n, next);
                    }
                }
            }
            "slide-transition" => {
                let t = self.tree(&path)?;
                for x in t.all("p:transition") {
                    // Newer transitions are kept beside an older one, and both go.
                    let mut out = x;
                    while let Some(p) = t.parent(out).filter(|&p| matches!(t.name(p), "mc:Choice" | "mc:Fallback" | "mc:AlternateContent")) {
                        out = p;
                    }
                    t.remove(out);
                }
            }
            "alt-missing" | "alt-weak" => {
                let pr = *nodes.first().ok_or(gone)?;
                if decorative {
                    decorate(self.tree(&path)?, pr);
                    return Ok(Some("Mark the picture as decorative.".into()));
                }
                let words = squash(&text()?);
                if placeholder_alt(&words, None) {
                    return Err(format!("\"{words}\" does not say what the picture shows."));
                }
                self.tree(&path)?.set_attr(pr, "descr", &words);
            }
            "contrast-text" => {
                let get = |k: &str| f.params.get(k).cloned().unwrap_or_default();
                let new = rgb(&text()?).ok_or("A colour is written as #RRGGBB.")?;
                let bg = rgb(&get("background")).ok_or(gone)?;
                if [Some(bg), rgb(&get("other"))].into_iter().flatten().any(|b| ratio(new, b) < get("minimum").parse().unwrap_or(4.5)) {
                    return Err(format!("{} on {} is still too close to read easily.", hex(new), hex(bg)));
                }
                let page = &self.pages[at.ok_or(gone)?];
                let links: BTreeSet<usize> = page.d.find_all("a:hlinkclick").into_iter().filter(|&l| !link_keeps_colour(&page.d, l)).map(|l| page.same[&l]).collect();
                let t = self.tree(&path)?;
                for r in nodes {
                    paint(t, r, new);
                    // A link is shown in the theme's colour for links until it says that it keeps its own.
                    let Some(link) = t.child(r, "a:rPr").and_then(|p| t.child(p, "a:hlinkClick")).filter(|l| links.contains(l)) else { continue };
                    let ext = "<a:ext uri=\"{A12FA001-AC4F-418D-AE19-62706E023703}\"><ahyp:hlinkClr xmlns:ahyp=\"http://schemas.microsoft.com/office/drawing/2018/hyperlinkcolor\" val=\"tx\"/></a:ext>";
                    let list = t.ensure(link, "a:extLst", &["a:snd", "a:extLst"]);
                    for x in t.within(list).into_iter().filter(|&x| t.name(x).ends_with(":hlinkClr")).filter_map(|x| t.parent(x)).collect::<Vec<_>>() {
                        t.remove(x);
                    }
                    t.insert(list, None, ext);
                }
            }
            "table-headers" => self.mark_header(at.ok_or(gone)?, *self.marked(i).first().ok_or(gone)?)?,
            "list-unmarked" => self.make_list(at.ok_or(gone)?, i)?,
            "link-vague" | "link-address" => {
                let words = squash(&text()?);
                let t = self.tree(&path)?;
                let w = nodes.first().and_then(|&r| t.child(r, "a:t")).ok_or(gone)?;
                // The spaces around the link's words are the sentence's.
                let old = t.text(w);
                let (before, after) = (old.len() - old.trim_start().len(), old.trim_end().len());
                t.set_text(w, &format!("{}{words}{}", &old[..before], &old[after.max(before)..]));
            }
            "text-small" => {
                let points: f64 = text()?.parse().map_err(|_| "A size is a number of points.")?;
                if !(SMALL_POINTS..=72.0).contains(&points) {
                    return Err(format!("The size must be from {SMALL_POINTS} to 72 points."));
                }
                let page = &self.pages[at.ok_or(gone)?];
                // PowerPoint may show the words of a box smaller than their size says, to make them fit.
                let scale = |r: usize| page.d.ancestors(r).find(|&a| page.d.is(a, "p:sp")).map_or(1.0, |sp| shrunk(&page.d, sp));
                let sizes: Vec<(usize, u32)> = self.marked(i).iter().map(|r| (page.same[r], (points * 2.0 / scale(*r)).ceil() as u32 * 50)).collect();
                let t = self.tree(&path)?;
                for (r, size) in sizes {
                    let pr = properties(t, r, "a:rPr");
                    t.set_attr(pr, "sz", &size.to_string());
                }
            }
            _ => return Err("This one is done by hand in PowerPoint.".into()),
        }
        Ok(None)
    }

    /// Sets the language of text that has none, and of text that says `old`: with `kind`, any kind of that language.
    fn set_language(&mut self, lang: &str, old: Option<&str>, kind: bool) -> Outcome<()> {
        let first = |l: &str| l.split('-').next().unwrap_or("").to_ascii_lowercase();
        let wrong = |l: &str| old.map_or(false, |o| if kind { first(o) == first(l) } else { o == l });
        for path in self.pages.iter().map(|p| p.path.clone()).chain([self.main.clone()]).collect::<Vec<_>>() {
            let t = self.tree(&path)?;
            for r in t.within(0) {
                match t.name(r) {
                    "a:r" | "a:fld" => {
                        let pr = properties(t, r, "a:rPr");
                        if t.attr(pr, "lang").map_or(true, |l| wrong(&l)) {
                            t.set_attr(pr, "lang", lang);
                        }
                    }
                    "a:endParaRPr" | "a:defRPr" if t.attr(r, "lang").map_or(false, |l| wrong(&l)) => t.set_attr(r, "lang", lang),
                    _ => {}
                }
            }
        }
        let main = self.main.clone();
        let t = self.tree(&main)?;
        let style = t.ensure(t.root(), "p:defaultTextStyle", PRESENTATION);
        let all = t.ensure(style, "a:defPPr", LEVELS);
        let run = t.ensure(all, "a:defRPr", PPR);
        t.set_attr(run, "lang", lang);
        self.lang = Some(lang.into());
        Ok(())
    }

    // ---- titles ----

    /// Other words for a box with one title in it.
    fn retitle(&mut self, path: &str, sp: usize, old: &str, new: &str) -> Outcome<()> {
        if old == new {
            return Ok(());
        }
        let t = self.tree(path)?;
        let body = t.child(sp, "p:txBody").ok_or("The title is no longer there.")?;
        let lines: Vec<usize> = t.kids(body).filter(|&p| t.name(p) == "a:p").collect();
        let used: Vec<usize> = lines.iter().copied().filter(|&p| atoms(t, p).iter().any(|a| !a.1.trim().is_empty())).collect();
        if let (Some(more), Some(&last)) = (new.strip_prefix(old).filter(|_| !old.is_empty()), used.last()) {
            let its = squash(&atoms(t, last).into_iter().map(|a| a.1).collect::<String>());
            set_words(t, last, &its, &format!("{its}{more}"));
            return Ok(());
        }
        let p = match used.first().or(lines.first()) {
            Some(&p) => p,
            None => t.insert(body, None, "<a:p/>"),
        };
        set_words(t, p, "", new);
        for x in used.into_iter().filter(|&x| x != p) {
            t.remove(x);
        }
        Ok(())
    }

    fn give_title(&mut self, k: usize, words_for_it: &str) -> Outcome<()> {
        let page = &self.pages[k];
        let look = self.look(page);
        let path = page.path.clone();
        let empty = self.empty_title(page, &look).map(|(sp, taken)| (page.same[&sp], taken, self.read_first(page, sp)));
        if let Some(sp) = self.title_line(page, &look) {
            let old = words(&page.d, sp);
            self.make_title(k, sp)?;
            let sp = self.pages[k].same[&sp];
            return self.retitle(&path, sp, &old, words_for_it);
        }
        if let Some((sp, false, before)) = empty {
            self.retitle(&path, sp, "", words_for_it)?;
            if let Some(x) = before {
                self.tree(&path)?.move_before(sp, x);
            }
            return Ok(());
        }
        // Above the slide, where PowerPoint puts a title that is not shown. It is read first.
        let colour = hex(look.plain_text(&page.d));
        let (wide, high) = (self.size.0 * 0.8, INCH * 0.5);
        let place = format!("<a:xfrm><a:off x=\"{:.0}\" y=\"-{:.0}\"/><a:ext cx=\"{wide:.0}\" cy=\"{high:.0}\"/></a:xfrm>", self.size.0 * 0.1, high * 1.2);
        let lang = self.lang.as_ref().map_or(String::new(), |l| format!(" lang=\"{}\"", escape(l, true)));
        let kind = self.title_places(&self.pages[k]).first().and_then(|(t, sp)| t.within(*sp).into_iter().find(|&x| t.name(x) == "p:ph").and_then(|p| t.attr(p, "type"))).unwrap_or_else(|| "title".into());
        let t = self.tree(&path)?;
        let body = format!(
            "<a:bodyPr rot=\"0\" vert=\"horz\" anchor=\"b\"><a:normAutofit/></a:bodyPr><a:lstStyle/><a:p><a:r><a:rPr{lang} sz=\"1800\"><a:solidFill><a:srgbClr val=\"{}\"/></a:solidFill></a:rPr><a:t>{}</a:t></a:r></a:p>",
            colour.trim_start_matches('#'),
            escape(words_for_it, false)
        );
        let tree = t.all("p:spTree").first().copied().ok_or("The slide is written in an unusual way.")?;
        let first = t.kids(tree).find(|&x| !matches!(t.name(x), "p:nvGrpSpPr" | "p:grpSpPr"));
        if let Some((sp, ..)) = empty {
            // The empty title box is over something else on the slide, so it is moved out of sight.
            let pr = t.child(sp, "p:spPr").ok_or("The title box is written in an unusual way.")?;
            put(t, pr, "a:xfrm", &place, &["a:xfrm"]);
            let old = t.child(sp, "p:txBody").ok_or("The title box is written in an unusual way.")?;
            t.insert(sp, Some(old), &format!("<p:txBody>{body}</p:txBody>"));
            t.remove(old);
            // Out there it is over nothing.
            if let Some(x) = first.filter(|&x| x != sp) {
                t.move_before(sp, x);
            }
            return Ok(());
        }
        let id = t.within(0).into_iter().filter(|&x| t.name(x) == "p:cNvPr").filter_map(|x| t.attr(x, "id")?.parse::<u32>().ok()).max().map_or(2, |m| m + 1);
        let ns = if t.attr(t.root(), "xmlns:a").is_some() { "" } else { " xmlns:a=\"http://schemas.openxmlformats.org/drawingml/2006/main\"" };
        t.insert(
            tree,
            first,
            &format!("<p:sp{ns}><p:nvSpPr><p:cNvPr id=\"{id}\" name=\"Title {id}\"/><p:cNvSpPr><a:spLocks noGrp=\"1\"/></p:cNvSpPr><p:nvPr><p:ph type=\"{kind}\"/></p:nvPr></p:nvSpPr><p:spPr>{place}</p:spPr><p:txBody>{body}</p:txBody></p:sp>"),
        );
        Ok(())
    }

    /// What a new title is to be put before so that it is read first, when that hides nothing.
    fn read_first(&self, page: &Page, sp: usize) -> Option<usize> {
        let order = orders(&page.d, &self.look(page), Some(sp)).0.filter(|o| o.safe)?;
        Some(page.same[&order.moves[0].1])
    }

    /// Makes a text box the slide's title. What it does not say about its look, and the title box of the layout would, is
    /// written on it as it is now.
    fn make_title(&mut self, k: usize, sp: usize) -> Outcome<()> {
        let page = &self.pages[k];
        let (d, path) = (&page.d, page.path.clone());
        let places = self.title_places(page);
        let front = self.read_first(page, sp);
        let levels: BTreeSet<u32> = paragraphs(d, sp).into_iter().map(|p| level(d, p)).collect();
        let empty: Vec<usize> = title_boxes(d).into_iter().map(|s| page.same[&s]).collect();
        let sp = page.same[&sp];

        let next = |path: &str, kind: &str| rel_target(&self.pack.zip, &rels_of(path), &dir(path), kind);
        let master = next(&path, "/slideLayout").and_then(|l| next(&l, "/slideMaster")).and_then(|m| part(&self.pack.zip, &m).ok());
        let mut t = self.pack.parts[&path].clone();
        let pres = &self.pack.parts[&self.main];
        fn style<'t>(t: &'t Tree, name: &str) -> Chain<'t> {
            t.all(name).first().map(|&x| (t, x)).into_iter().collect()
        }
        let bodies: Chain = places.iter().filter_map(|(q, s)| q.child(*s, "p:txBody").map(|b| (q, b))).collect();
        // Where the look comes from now, and where a title's comes from, beside the box itself.
        let mut was: Chain = Vec::new();
        let mut will = under(&bodies, "a:lstStyle");
        if let Some(m) = &master {
            was.extend(style(m, "p:otherStyle"));
            will.extend(style(m, "p:titleStyle"));
        }
        was.extend(style(pres, "p:defaultTextStyle"));
        will.extend(style(pres, "p:defaultTextStyle"));

        let text = t.child(sp, "p:txBody").ok_or("The line is no longer there.")?;
        let list = t.ensure(text, "a:lstStyle", &["a:bodyPr", "a:lstStyle", "a:p"]);
        let font = t.child(sp, "p:style").and_then(|s| t.child(s, "a:fontRef"));
        let font_colour = font.and_then(|f| t.kids(f).next()).map(|c| format!("<a:solidFill>{}</a:solidFill>", t.written(c)));
        let family = if font.and_then(|f| t.attr(f, "idx")).as_deref() == Some("major") { "mj" } else { "mn" };
        for l in levels {
            let name = format!("a:lvl{l}pPr");
            let (was, will) = (under(&was, &name), under(&will, &name));
            let own = t.ensure(list, &name, LEVELS);
            for (a, none) in [("marL", "0"), ("marR", "0"), ("indent", "0"), ("algn", "l"), ("rtl", "0")] {
                let now = said(&was, a).unwrap_or_else(|| none.into());
                if t.attr(own, a).is_none() && now != said(&will, a).unwrap_or_else(|| none.into()) {
                    t.set_attr(own, a, &now);
                }
            }
            let bullets: &[&str] = &["a:buNone", "a:buAutoNum", "a:buChar", "a:buBlip"];
            let whole = "<a:spcPct val=\"100000\"/>";
            let none = "<a:spcPts val=\"0\"/>";
            for (names, default) in [(&["a:lnSpc"][..], format!("<a:lnSpc>{whole}</a:lnSpc>")), (&["a:spcBef"], format!("<a:spcBef>{none}</a:spcBef>")), (&["a:spcAft"], format!("<a:spcAft>{none}</a:spcAft>")), (bullets, "<a:buNone/>".into())] {
                keep(&mut t, own, names, &was, &will, &default, PPR, false);
            }
            let run = t.ensure(own, "a:defRPr", PPR);
            let (was, will) = (under(&was, "a:defRPr"), under(&will, "a:defRPr"));
            for (a, none) in [("sz", "1800"), ("b", "0"), ("i", "0"), ("u", "none"), ("strike", "noStrike"), ("cap", "none"), ("spc", "0"), ("baseline", "0")] {
                let now = said(&was, a).unwrap_or_else(|| none.into());
                if t.attr(run, a).is_none() && now != said(&will, a).unwrap_or_else(|| none.into()) {
                    t.set_attr(run, a, &now);
                }
            }
            keep(&mut t, run, &["a:ln"], &was, &will, "<a:ln><a:noFill/></a:ln>", RPR, false);
            match &font_colour {
                // The box's own style says the colour, which a title's would not always keep.
                Some(c) => keep(&mut t, run, FILLS, &Vec::new(), &Vec::new(), c, RPR, true),
                None => keep(&mut t, run, FILLS, &was, &will, "<a:solidFill><a:schemeClr val=\"tx1\"/></a:solidFill>", RPR, false),
            }
            keep(&mut t, run, &["a:effectLst", "a:effectDag"], &was, &will, "<a:effectLst/>", RPR, false);
            for (n, script) in [("a:latin", "lt"), ("a:ea", "ea"), ("a:cs", "cs")] {
                let theme = format!("<{n} typeface=\"+{family}-{script}\"/>");
                if font.is_some() {
                    keep(&mut t, run, &[n], &Vec::new(), &Vec::new(), &theme, RPR, true);
                } else {
                    keep(&mut t, run, &[n], &was, &will, &theme, RPR, false);
                }
            }
        }

        let frame = under(&bodies, "a:bodyPr");
        let own = t.ensure(text, "a:bodyPr", &["a:bodyPr", "a:lstStyle", "a:p"]);
        for (a, none) in [("rot", "0"), ("vert", "horz"), ("wrap", "square"), ("lIns", "91440"), ("tIns", "45720"), ("rIns", "91440"), ("bIns", "45720"), ("numCol", "1"), ("anchor", "t"), ("anchorCtr", "0")] {
            if t.attr(own, a).is_none() && said(&frame, a).map_or(false, |v| v != none) {
                t.set_attr(own, a, none);
            }
        }
        keep(&mut t, own, FITS, &Vec::new(), &frame, "<a:noAutofit/>", &["a:prstTxWarp", "a:noAutofit", "a:normAutofit", "a:spAutoFit", "a:scene3d", "a:sp3d", "a:flatTx", "a:extLst"], false);
        let shape = t.child(sp, "p:spPr").ok_or("The line is written in an unusual way.")?;
        let theirs: Chain = places.iter().filter_map(|(q, s)| q.child(*s, "p:spPr").map(|b| (q, b))).collect();
        let order = &["a:xfrm", "a:custGeom", "a:prstGeom", "a:noFill", "a:solidFill", "a:gradFill", "a:blipFill", "a:pattFill", "a:grpFill", "a:ln", "a:effectLst", "a:effectDag", "a:scene3d", "a:sp3d", "a:extLst"];
        keep(&mut t, shape, FILLS, &Vec::new(), &theirs, "<a:noFill/>", order, false);
        keep(&mut t, shape, &["a:ln"], &Vec::new(), &theirs, "<a:ln><a:noFill/></a:ln>", order, false);
        keep(&mut t, shape, &["a:effectLst", "a:effectDag"], &Vec::new(), &theirs, "<a:effectLst/>", order, false);

        // An empty title box would be a second title. It can be named by an animation, which would then name nothing.
        for e in empty {
            let id = t.within(e).into_iter().find(|&x| t.name(x) == "p:cNvPr").and_then(|x| t.attr(x, "id"));
            if t.all("p:spTgt").into_iter().any(|x| t.attr(x, "spid") == id) {
                return Err("The slide has an empty title box that an animation uses; type the title in it in PowerPoint.".into());
            }
            t.remove(e);
        }
        let about = t.child(sp, "p:nvSpPr").ok_or("The line is written in an unusual way.")?;
        if let Some(c) = t.child(about, "p:cNvSpPr") {
            t.drop_attr(c, "txBox");
        }
        let nv = t.ensure(about, "p:nvPr", &["p:cNvPr", "p:cNvSpPr", "p:nvPr"]);
        let first = t.kids(nv).next();
        t.insert(nv, first, "<p:ph type=\"title\"/>");
        if let Some(x) = front.filter(|&x| t.here(x)) {
            t.move_before(sp, x);
        }
        *self.tree(&path)? = t;
        Ok(())
    }

    // ---- tables ----

    fn mark_header(&mut self, k: usize, table: usize) -> Outcome<()> {
        let page = &self.pages[k];
        let path = page.path.clone();
        let table = page.same[&table];
        let styles = rel_target(&self.pack.zip, &rels_of(&self.main), &dir(&self.main), "/tableStyles").and_then(|p| part(&self.pack.zip, &p).ok());
        let t = self.tree(&path)?;
        let pr = properties(t, table, "a:tblPr");
        let id = t.child(pr, "a:tableStyleId").map(|x| t.text(x));
        // A header row's words take the style's colour for one. On a cell with a colour of its own they keep the one they have.
        let style = styles.as_ref().and_then(|s| s.all("a:tblStyle").into_iter().find(|&x| s.attr(x, "styleId") == id).map(|x| (s, x)));
        let colour = |part: &str| style.and_then(|(s, x)| s.child(x, part).and_then(|p| s.child(p, "a:tcTxStyle")).and_then(|p| s.kids(p).find(|&c| s.name(c).ends_with("Clr"))).map(|c| s.written(c)));
        // PowerPoint's own styles need not be in the file, and most of them have such a colour.
        if colour("a:firstRow").is_some() || (id.is_some() && style.is_none()) {
            let now = format!("<a:solidFill>{}</a:solidFill>", colour("a:wholeTbl").unwrap_or_else(|| "<a:schemeClr val=\"tx1\"/>".into()));
            let row = t.child(table, "a:tr").ok_or("The table is no longer there.")?;
            for cell in t.kids(row).filter(|&c| t.name(c) == "a:tc").collect::<Vec<_>>() {
                if !t.child(cell, "a:tcPr").map_or(false, |p| t.kids(p).any(|x| FILLS.contains(&t.name(x)))) {
                    continue;
                }
                for r in t.within(cell).into_iter().filter(|&r| t.name(r) == "a:r").collect::<Vec<_>>() {
                    let pr = properties(t, r, "a:rPr");
                    if !t.kids(pr).any(|x| FILLS.contains(&t.name(x)) || t.name(x) == "a:hlinkClick") {
                        put(t, pr, "a:solidFill", &now, RPR);
                    }
                }
            }
        }
        t.set_attr(pr, "firstRow", "1");
        Ok(())
    }

    // ---- lists ----

    fn make_list(&mut self, k: usize, finding: usize) -> Outcome<()> {
        struct Plan {
            p: usize,
            /// How many of its first characters are the mark and the spaces around it.
            take: usize,
            /// Where its words start and its mark from there, when it does not stand so already.
            stands: Option<(i64, i64)>,
            /// From 0, when it changes.
            level: Option<usize>,
            bullet: String,
        }
        let page = &self.pages[k];
        let (d, path) = (&page.d, page.path.clone());
        let items = self.list(page, self.marked(finding));
        let changed = "The lines no longer start with typed marks.";
        if items.is_empty() {
            return Err(changed.into());
        }
        let holder = |p: usize| d.ancestors(p).find(|&a| d.is(a, "p:sp"));
        let look = self.look(page);
        let t = &self.pack.parts[&path];
        let mut plans: Vec<Plan> = Vec::new();
        // The lines of one box, or a box for each line.
        for items in items.chunk_by(|a, b| holder(a.0) == holder(b.0)) {
            let sp = holder(items[0].0).ok_or(changed)?;
            let from = sources(d, &look, sp);
            let order = paragraphs(d, sp);
            let spot = |p: usize| order.iter().position(|&x| x == p).unwrap_or(0);
            // The level of an outline is the paragraph's own, when the box looks the same at all of them.
            let base = level(d, items[0].0);
            let deepest = items.iter().map(|i| i.1.level as u32).max().unwrap_or(0) + base;
            let flat = items.len() > 1 && items.iter().all(|i| level(d, i.0) == base) && deepest <= 9 && (base + 1..=deepest).all(|l| from.alike(base, l));

            let (mut wide, mut needs): (BTreeMap<usize, i64>, BTreeMap<usize, i64>) = Default::default();
            for (p, i) in items {
                let points = d.element_children(*p).find(|&r| d.is(r, "a:r")).map_or(18.0, |r| run_points(d, &from, *p, r));
                let w = wide.entry(i.run).or_insert(if matches!(i.marker, Marker::Bullet { .. }) { 285_750 } else { 342_900 });
                let own = width(&i.mark, (points * 2.0) as u32) as i64 * 635;
                *w = (*w).max(own);
                let need = needs.entry(i.run).or_insert(0);
                *need = (*need).max(own);
            }
            // The line before: its place, its kind and level, its number, and where its count starts.
            let mut last: Option<(usize, String, usize, u32, u32)> = None;
            for (p, i) in items {
                let node = page.same[p];
                let text: String = atoms(t, node).into_iter().map(|a| a.1).collect();
                let rest = text.trim_start();
                let before = text.chars().count() - rest.chars().count();
                if !matches!(i.marker, Marker::Bullet { .. }) && !rest.starts_with(&i.mark) {
                    return Err(changed.into());
                }
                let after: String = rest.chars().skip(i.mark.chars().count()).collect();
                let take = text.chars().count() - after.trim_start().chars().count();
                let (left, first) = stand(d, &from, *p);
                let set_in: i64 = text.chars().take(before).map(|c| if c == '\t' { 914_400 } else { 50_800 }).sum();
                let deeper = (flat && i.level > 0).then_some(base as usize - 1 + i.level);
                // A number wider than the room before its words would touch them.
                let tight = !matches!(i.marker, Marker::Bullet { .. }) && first < 0 && -first < needs[&i.run];
                let stands = if first < 0 && set_in == 0 && !tight {
                    // A level's own places are another's.
                    deeper.map(|_| (left, first))
                } else {
                    let w = wide[&i.run];
                    Some(((left + first + set_in).max(0) + w, -w))
                };
                let bullet = match &i.marker {
                    Marker::Bullet { sure } => {
                        last = None;
                        format!("<a:buFont typeface=\"Arial\"/><a:buChar char=\"{}\"/>", if *sure { escape(&i.mark, true) } else { "•".into() })
                    }
                    Marker::Count { value, shape } => {
                        if *value == 0 {
                            return Err("PowerPoint's own numbers start at 1, and this list has a 0; make it a list in PowerPoint.".into());
                        }
                        let kind = counted(shape).ok_or(changed)?;
                        // PowerPoint counts on from the paragraph right before. After anything else, it is told where to start.
                        let start = match &last {
                            Some((at, k, l, v, s)) if at + 1 == spot(*p) && *k == kind && *l == i.level && v + 1 == *value => *s,
                            _ => *value,
                        };
                        last = Some((spot(*p), kind.clone(), i.level, *value, start));
                        let start = if start == 1 { String::new() } else { format!(" startAt=\"{start}\"") };
                        format!("<a:buFont typeface=\"+mj-lt\"/><a:buAutoNum type=\"{kind}\"{start}/>")
                    }
                };
                plans.push(Plan { p: node, take, stands, level: deeper, bullet });
            }
        }

        let t = self.tree(&path)?;
        for plan in plans {
            let mut take = plan.take;
            for (n, text) in atoms(t, plan.p) {
                let len = text.chars().count();
                if take == 0 {
                    break;
                }
                if len <= take {
                    // A run with nothing left in it goes too, and so does a line end typed before the words.
                    let whole = if t.name(n) == "a:t" { t.parent(n).unwrap_or(n) } else { n };
                    t.remove(whole);
                } else {
                    t.set_text(n, &text.chars().skip(take).collect::<String>());
                }
                take = take.saturating_sub(len);
            }
            let pr = properties(t, plan.p, "a:pPr");
            for x in t.kids(pr).filter(|&x| matches!(t.name(x), "a:buFontTx" | "a:buFont" | "a:buNone" | "a:buAutoNum" | "a:buChar" | "a:buBlip")).collect::<Vec<_>>() {
                t.remove(x);
            }
            let after = t.kids(pr).find(|&x| matches!(t.name(x), "a:tabLst" | "a:defRPr" | "a:extLst"));
            t.insert(pr, after, &plan.bullet);
            if let Some((left, first)) = plan.stands {
                t.set_attr(pr, "marL", &left.to_string());
                t.set_attr(pr, "indent", &first.to_string());
            }
            if let Some(l) = plan.level {
                t.set_attr(pr, "lvl", &l.to_string());
            }
        }
        Ok(())
    }
}

/// The nearest darker or lighter shade of a colour that is read on all of these.
fn readable_on(fg: Rgb, on: &[Rgb], min: f64) -> Option<Rgb> {
    let mix = |k: u32, end: u32| -> Rgb { std::array::from_fn(|i| ((fg[i] as u32 * (100 - k) + end * k + 50) / 100) as u8) };
    (0..=100).flat_map(|k| [mix(k, 0), mix(k, 255)]).find(|&c| on.iter().all(|&b| ratio(c, b) >= min))
}

/// Writes on `own` the first of some elements as it is now, unless `own` has one, or what it will be built on says the same.
#[allow(clippy::too_many_arguments)]
fn keep(t: &mut Tree, own: usize, names: &[&str], was: &Chain, will: &Chain, none: &str, order: &[&str], always: bool) {
    if t.kids(own).any(|x| names.contains(&t.name(x))) {
        return;
    }
    let now = written(was, names).unwrap_or_else(|| none.to_string());
    if always || written(will, names).unwrap_or_else(|| none.to_string()) != now {
        let name: String = now[1..].chars().take_while(|c| !c.is_whitespace() && !matches!(c, '/' | '>')).collect();
        put(t, own, &name, &now, order);
    }
}

impl Repairs for Deck<'_> {
    fn report(&self) -> &Report {
        &self.report
    }

    fn offers(&self) -> Vec<Offer> {
        offer_each(&self.report, |i, f, o| self.fill(i, f, o))
    }

    /// The language first, so that new words are given it. Titles last: a line that becomes one is copied with its look,
    /// which a repair before may have changed.
    fn turn(&self, rule: &str) -> u8 {
        match rule {
            "page-lang" | "lang-mismatch" => 0,
            "slide-title" | "slide-title-same" => 2,
            _ => 1,
        }
    }

    fn make(&mut self, i: usize, answer: Option<String>, decorative: bool) -> Outcome<Option<String>> {
        self.repair(i, answer, decorative)
    }

    fn finish(&mut self) -> Outcome<Vec<u8>> {
        self.pack.write(None)
    }
}
