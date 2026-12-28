//! Repairs of a Word file (`specs/a11y/REPAIRS.md`): what can be done about each finding, and a new copy of the file
//! with the chosen repairs made. The file given is never changed, and everything a repair is not about is written back
//! as it was.
//!
//! ```no_run
//! use openstage_a11y::repair::{offers, repair, Choice};
//! let bytes = std::fs::read("syllabus.docx").unwrap();
//! let offers = offers("syllabus.docx", &bytes, &Default::default()).unwrap();
//! let choices: Vec<Choice> = offers.offers.iter().filter(|o| o.suggestion.is_some()).map(|o| Choice::accept(&o.id)).collect();
//! let done = repair("syllabus.docx", &bytes, &choices, true, &Default::default()).unwrap();
//! std::fs::write("syllabus - accessible.docx", done.bytes).unwrap();
//! ```

use crate::contrast::{hex, parse_css_color, ratio, Rgb};
use crate::dom::{squash, Dom};
use crate::html::{lang_tag_ok, placeholder_alt, placeholder_title};
use crate::ooxml::{para_props, heading_of, read_docx, rel_target, style_id, WStyle, WordFile};
use crate::outline::{outlines, Item};
use crate::paths::dir;
use crate::report::{Collector, Finding, Input, Report};
use crate::text::{other_language, short, tag_for, Marker, SMALL_POINTS};
use crate::tree::{escape, Tree};
use crate::word::{look, run_text, runs, stand, typed_line, Look};
use crate::zip::Zip;
use crate::{check_bytes, kind_of, Error, Options};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// How much of a person a repair needs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Tier {
    /// Safe to make without asking.
    Automatic,
    /// Shown first, and made when a person agrees.
    Guided,
    /// Needs words only a person can give.
    Manual,
    /// Not made here: a person does it in Word.
    ByHand,
}

/// What a repair asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Ask {
    /// Only whether to do it.
    Nothing,
    Text,
    /// A picture's description, or that it is decorative.
    Description,
    /// A heading level, 1 to 6.
    Level,
    /// A language tag, such as `en-US`.
    Language,
    /// A colour, `#RRGGBB`.
    Color,
    /// A size in points.
    Points,
}

/// What can be done about one finding.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Offer {
    /// The finding's key; when two findings have the same key, the later ones end in `~2`, `~3`.
    pub id: String,
    pub rule: String,
    pub tier: Tier,
    /// What the repair does, in words. Empty for `by-hand`; the finding's own fix says what to do.
    pub action: String,
    pub ask: Ask,
    /// The answer used when none is given.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub suggestion: Option<String>,
    /// What is there now, in words.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub before: String,
    /// What the suggestion makes of it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub after: Option<String>,
    /// How many places it changes.
    pub places: usize,
}

/// A person's answer to an offer.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Choice {
    pub id: String,
    /// The answer; without one the offer's suggestion is used.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub answer: Option<String>,
    /// Mark the picture as decorative (for `alt-missing`, `alt-weak` and `object-floating`).
    #[serde(default)]
    pub decorative: bool,
}

impl Choice {
    pub fn accept(id: &str) -> Choice {
        Choice { id: id.into(), ..Choice::default() }
    }
    pub fn answer(id: &str, answer: &str) -> Choice {
        Choice { id: id.into(), answer: Some(answer.into()), ..Choice::default() }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Offers {
    pub report: Report,
    pub offers: Vec<Offer>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Done {
    pub id: String,
    pub rule: String,
    pub action: String,
}

/// A choice that was not carried out, and why.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Skipped {
    pub id: String,
    pub reason: String,
}

#[derive(Debug, Clone)]
pub struct Repaired {
    /// The new file.
    pub bytes: Vec<u8>,
    pub done: Vec<Done>,
    pub skipped: Vec<Skipped>,
    /// The report on the file as it was, and on the new one.
    pub before: Report,
    pub after: Report,
}

/// What can be repaired in a Word file, one offer for each finding of its report, in the same order.
pub fn offers(name: &str, bytes: &[u8], options: &Options) -> Result<Offers, Error> {
    let job = Job::open(name, bytes, options)?;
    Ok(Offers { report: job.report.clone(), offers: job.offers() })
}

/// Makes a new copy with the chosen repairs, and, when `automatic` is set, those that need no asking. A choice may also
/// name a line that has no finding, to make it a heading: `heading-unmarked word/document.xml#object=paragraph 5` with
/// a level as its answer.
pub fn repair(name: &str, bytes: &[u8], choices: &[Choice], automatic: bool, options: &Options) -> Result<Repaired, Error> {
    let mut job = Job::open(name, bytes, options)?;
    let offers = job.offers();
    let mut todo: Vec<(Option<usize>, Choice)> = Vec::new();
    let (mut done, mut skipped) = (Vec::new(), Vec::new());
    let skip = |id: &str, reason: &str| Skipped { id: id.into(), reason: reason.into() };
    let mut seen = BTreeSet::new();
    for c in choices {
        if !seen.insert(c.id.clone()) {
            skipped.push(skip(&c.id, "It was chosen twice; the first answer was used."));
            continue;
        }
        let i = offers.iter().position(|o| o.id == c.id);
        if i.is_none() && !c.id.starts_with("heading-unmarked ") {
            skipped.push(skip(&c.id, "This file has no such finding."));
            continue;
        }
        todo.push((i, c.clone()));
    }
    if automatic {
        todo.extend(offers.iter().enumerate().filter(|(_, o)| o.tier == Tier::Automatic && !seen.contains(&o.id)).map(|(i, o)| (Some(i), Choice::accept(&o.id))));
    }
    // Changes of level first: they move the headings the file had, and a new heading has the level it was given. What takes
    // paragraphs out comes last.
    todo.sort_by_key(|(i, _)| {
        let turn = match i.map_or("heading-unmarked", |i| offers[i].rule.as_str()) {
            "heading-start" | "heading-order" | "heading-deep" => 0,
            "heading-empty" => 2,
            "spacing-empty" => 3,
            _ => 1,
        };
        (turn, *i)
    });
    for (i, c) in todo {
        let result = match i {
            Some(i) if offers[i].tier == Tier::ByHand => Err("This has to be put right by hand.".to_string()),
            Some(i) => {
                let answer = c.answer.clone().or_else(|| offers[i].suggestion.clone()).map(|a| a.trim().to_string());
                job.make(i, answer, c.decorative).map(|action| (offers[i].rule.clone(), action.unwrap_or_else(|| offers[i].action.clone())))
            }
            None => job.heading_anywhere(&c).map(|a| ("heading-unmarked".to_string(), a)),
        };
        match result {
            Ok((rule, action)) => done.push(Done { id: c.id, rule, action }),
            Err(reason) => skipped.push(Skipped { id: c.id, reason }),
        }
    }
    job.count_captions();
    let new = job.write().map_err(Error::Damaged)?;
    let after = check_bytes(name, &new, options)?;
    Ok(Repaired { bytes: new, done, skipped, before: job.report, after })
}

const PPR: &[&str] = &[
    "w:pStyle", "w:keepNext", "w:keepLines", "w:pageBreakBefore", "w:framePr", "w:widowControl", "w:numPr", "w:suppressLineNumbers", "w:pBdr", "w:shd", "w:tabs", "w:suppressAutoHyphens", "w:kinsoku", "w:wordWrap",
    "w:overflowPunct", "w:topLinePunct", "w:autoSpaceDE", "w:autoSpaceDN", "w:bidi", "w:adjustRightInd", "w:snapToGrid", "w:spacing", "w:ind", "w:contextualSpacing", "w:mirrorIndents", "w:suppressOverlap", "w:jc",
    "w:textDirection", "w:textAlignment", "w:textboxTightWrap", "w:outlineLvl", "w:divId", "w:cnfStyle", "w:rPr", "w:sectPr", "w:pPrChange",
];
const RPR: &[&str] = &[
    "w:rStyle", "w:rFonts", "w:b", "w:bCs", "w:i", "w:iCs", "w:caps", "w:smallCaps", "w:strike", "w:dstrike", "w:outline", "w:shadow", "w:emboss", "w:imprint", "w:noProof", "w:snapToGrid", "w:vanish", "w:webHidden",
    "w:color", "w:spacing", "w:w", "w:kern", "w:position", "w:sz", "w:szCs", "w:highlight", "w:u", "w:effect", "w:bdr", "w:shd", "w:fitText", "w:vertAlign", "w:rtl", "w:cs", "w:em", "w:lang", "w:eastAsianLayout",
    "w:specVanish", "w:oMath",
];
/// In a cell's properties.
const TCPR: &[&str] = &["w:tcBorders", "w:shd", "w:noWrap", "w:tcMar", "w:textDirection", "w:tcFitText", "w:vAlign", "w:hideMark", "w:headers", "w:cellIns", "w:cellDel", "w:cellMerge", "w:tcPrChange"];
/// In a row's properties only the marks of tracked changes have a place: the end.
const TRPR: &[&str] = &["w:tblHeader", "w:ins", "w:del", "w:trPrChange"];
/// The ends of bookmarks, comments and permissions, which can stand between paragraphs too.
const MARKS: &[&str] = &["w:bookmarkStart", "w:bookmarkEnd", "w:commentRangeStart", "w:commentRangeEnd", "w:permStart", "w:permEnd"];

const OFFICE: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
const W: &str = "http://schemas.openxmlformats.org/wordprocessingml/2006/main";
const DECORATIVE: &str = "http://schemas.microsoft.com/office/drawing/2017/decorative";

type Outcome<T> = Result<T, String>;

/// One file being repaired.
struct Job<'a> {
    bytes: &'a [u8],
    zip: Zip<'a>,
    file: WordFile,
    folder: String,
    report: Report,
    /// The nodes each finding is about, in `doc`.
    nodes: BTreeMap<usize, Vec<usize>>,
    /// The main part, and the others that have been opened to be changed.
    doc: Tree,
    parts: BTreeMap<String, Tree>,
    changed: BTreeSet<String>,
    name: String,
    /// What each element the checks read is in `doc`.
    same: BTreeMap<usize, usize>,
    /// Every paragraph, table, link and control of `doc`, in the order they are counted in.
    paragraphs: Vec<usize>,
    tables: Vec<usize>,
    links: Vec<usize>,
    controls: Vec<usize>,
    /// The headings as they stand, by paragraph.
    levels: BTreeMap<usize, u8>,
    /// The numbers of the captions written, as they are shown until Word counts them itself.
    numbers: Vec<usize>,
}

/// Where a table's title is now.
enum Title {
    /// The line (or the number and the line) above it, which is only its title.
    Lines(Vec<usize>),
    /// Its first row, one cell across the table.
    Row(usize),
    /// A heading above it, which stays.
    Near,
}

/// One level of a list as Word counts it.
#[derive(Clone)]
struct Level {
    /// `(1)`, `a.`, `I.`; for a bullet, the bullet.
    shape: String,
    bullet: bool,
    start: u32,
    left: i32,
    hanging: i32,
}

/// How wide a typed mark is, in twentieths of a point, in letters of a size in half-points.
fn width(mark: &str, size: u32) -> i32 {
    let em = |c: char| match c {
        'i' | 'l' | 'j' | '.' | ',' | ')' | '(' | '-' => 333,
        'I' => 333,
        c if c.is_uppercase() => 722,
        _ => 556,
    };
    (mark.chars().map(em).sum::<i32>() + 250) * size as i32 / 100
}

impl<'a> Job<'a> {
    fn open(name: &str, bytes: &'a [u8], options: &Options) -> Result<Job<'a>, Error> {
        if kind_of(name, bytes) != Some("docx") {
            return Err(Error::Unsupported("only Word files (.docx) can be repaired so far".into()));
        }
        // The plain check says why, when the file cannot be read.
        check_bytes(name, bytes, options)?;
        let zip = Zip::open(bytes).map_err(Error::Damaged)?;
        if zip.names().iter().any(|n| n.starts_with("_xmlsignatures/")) {
            return Err(Error::Unsupported("it has a digital signature, which a repair would break; ask its signer for a copy without one".into()));
        }
        let mut c = Collector::new("docx");
        let file = read_docx(bytes, &mut c).map_err(Error::Damaged)?;
        let marked = c.marked();
        let short_name = name.rsplit(['/', '\\']).next().unwrap_or(name).to_string();
        let report = c.finish(Input { name: short_name.clone(), kind: "docx".into(), files: 1 });
        let doc = part(&zip, &file.main).map_err(Error::Damaged)?;
        // The two readers must agree on every element, or a repair could land in the wrong place.
        let (theirs, ours) = (file.d.elements(), doc.within(0));
        let agree = theirs.len() == ours.len() && theirs.iter().zip(&ours).all(|(&a, &b)| file.d.name(a).map_or(false, |n| n.eq_ignore_ascii_case(doc.name(b))));
        if file.d.truncated || !agree {
            return Err(Error::Damaged("it is too large, or its main part is written in a way the repairs do not follow".into()));
        }
        let same: BTreeMap<usize, usize> = theirs.iter().copied().zip(ours.iter().copied()).collect();
        let nodes = marked.into_iter().map(|(i, v)| (i, v.iter().filter_map(|n| same.get(n).copied()).collect())).collect();
        let levels = file.d.find_all("w:p").into_iter().filter_map(|p| Some((same[&p], heading_of(&file.d, &file.styles, p)?))).collect();
        Ok(Job {
            bytes,
            folder: dir(&file.main),
            paragraphs: doc.all("w:p"),
            tables: doc.all("w:tbl"),
            links: doc.all("w:hyperlink"),
            controls: doc.all("w:sdt"),
            zip, file, report, nodes, doc, same, levels,
            parts: BTreeMap::new(),
            changed: BTreeSet::new(),
            numbers: Vec::new(),
            name: short_name,
        })
    }

    // ---- what is there ----

    fn marked(&self, i: usize) -> &[usize] {
        self.nodes.get(&i).map_or(&[], Vec::as_slice)
    }

    /// The paragraph, table, link or control a finding names, such as "table 2".
    fn numbered(&self, f: &Finding) -> Option<usize> {
        let (what, n) = f.at.object.as_deref()?.rsplit_once(' ')?;
        let list = match what {
            "paragraph" => &self.paragraphs,
            "table" => &self.tables,
            "link" => &self.links,
            "control" => &self.controls,
            _ => return None,
        };
        n.parse::<usize>().ok()?.checked_sub(1).and_then(|n| list.get(n).copied())
    }

    /// What each element of `doc` is for the checks.
    fn back(&self) -> BTreeMap<usize, usize> {
        self.same.iter().map(|(&t, &o)| (o, t)).collect()
    }

    /// What is typed as a list in these lines.
    fn typed(&self, lines: &[usize]) -> Vec<Vec<Item>> {
        let back = self.back();
        let lines: Vec<_> = lines.iter().map(|p| typed_line(&self.file.d, &self.file.styles, back[p])).collect();
        outlines(&lines)
    }

    fn words(&self, n: usize) -> String {
        squash(&self.doc.within(n).into_iter().filter(|&x| self.doc.name(x) == "w:t").map(|x| self.doc.text(x)).collect::<String>())
    }

    fn all_words(&self) -> String {
        self.paragraphs.iter().map(|&p| self.words(p)).collect::<Vec<_>>().join("\n")
    }

    fn title_suggestion(&self) -> Option<String> {
        let mut heads: Vec<(u8, String)> = self.levels.iter().map(|(&p, &l)| (l, self.words(p))).filter(|(_, t)| !t.is_empty() && !placeholder_title(t)).collect();
        // The first heading of the highest level.
        heads.sort_by_key(|h| h.0);
        heads.into_iter().next().map(|h| short(&h.1, 200))
    }

    fn title_from_name(&self) -> Option<String> {
        let stem = self.name.rsplit_once('.').map_or(self.name.as_str(), |x| x.0);
        let t = squash(&stem.replace(['_', '-', '.'], " "));
        (!t.is_empty() && !placeholder_title(&t)).then_some(t)
    }

    /// The level suggested for each line made to look like a heading, by paragraph. The headings the file has count as they
    /// are once their own levels are put right, so that one stray "Heading 7" does not send every line after it to level 6.
    /// Lines set the same way get the same level, and one at the left gets the level below a centred one.
    fn suggested_levels(&self) -> BTreeMap<usize, u8> {
        let lines: BTreeSet<usize> = self.report.findings.iter().filter(|f| f.rule == "heading-unmarked").filter_map(|f| self.numbered(f)).collect();
        let theirs = self.back();
        let mut out = BTreeMap::new();
        // The levels of the headings a place is under, as the file has them: how many there are is the level it should have.
        let mut above: Vec<u8> = Vec::new();
        let mut known: Vec<(Look, u8)> = Vec::new();
        // The level of the heading or line before.
        let mut last = 0;
        for p in &self.paragraphs {
            if let Some(&l) = self.levels.get(p).filter(|_| !self.words(*p).is_empty()) {
                above.retain(|&a| a < l);
                above.push(l);
                last = above.len() as u8;
                known.retain(|k| k.1 <= last + 1);
            } else if lines.contains(p) {
                let its = look(&self.file.d, &self.file.styles, theirs[p]);
                // Only the first line before any heading can be the document's own.
                if above.is_empty() && out.is_empty() {
                    out.insert(*p, 1);
                    last = 1;
                    continue;
                }
                let level = known.iter().find(|k| k.0 == its).map(|k| k.1).unwrap_or_else(|| {
                    let centred = known.iter().filter(|k| k.0.centred && !its.centred && k.0.size >= its.size).map(|k| k.1 + 1).max();
                    centred.unwrap_or(above.len().max(1) as u8 + 1)
                });
                // No level is skipped.
                let level = level.min(last + 1).min(6);
                last = level;
                if !known.iter().any(|k| k.0 == its) {
                    known.push((its, level));
                }
                out.insert(*p, level);
            }
        }
        out
    }

    // ---- the offers ----

    fn offers(&self) -> Vec<Offer> {
        let mut ids: BTreeMap<String, usize> = BTreeMap::new();
        let levels = self.suggested_levels();
        let list = self.report.findings.iter().enumerate();
        list.map(|(i, f)| {
            let n = ids.entry(f.key.clone()).or_insert(0);
            *n += 1;
            let id = if *n == 1 { f.key.clone() } else { format!("{}~{n}", f.key) };
            let mut o = Offer { id, rule: f.rule.clone(), tier: Tier::Guided, action: String::new(), ask: Ask::Nothing, suggestion: None, before: String::new(), after: None, places: self.marked(i).len().max(1) };
            self.fill(i, f, &mut o, &levels);
            o
        })
        .collect()
    }

    fn fill(&self, i: usize, f: &Finding, o: &mut Offer, levels: &BTreeMap<usize, u8>) {
        let node = self.numbered(f);
        let get = |k: &str| f.params.get(k).cloned().unwrap_or_default();
        let line = |n: Option<usize>| n.map(|n| short(&self.words(n), 120)).unwrap_or_default();
        match f.rule.as_str() {
            "page-title" => {
                o.ask = Ask::Text;
                o.before = get("title");
                o.suggestion = self.title_suggestion();
                if o.suggestion.is_some() {
                    o.tier = Tier::Automatic;
                } else {
                    o.suggestion = self.title_from_name();
                }
                o.action = "Write the title in the document's properties.".into();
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
                o.action = "Set the document's language.".into();
                o.after = o.suggestion.clone();
            }
            "heading-unmarked" => {
                o.ask = Ask::Level;
                let level = node.and_then(|n| levels.get(&n)).copied().unwrap_or(2);
                o.suggestion = Some(level.to_string());
                o.action = "Make this line a real heading.".into();
                o.before = line(node);
                o.after = Some(format!("Heading {level}: {}", o.before));
            }
            "heading-start" | "heading-order" | "heading-deep" => {
                o.ask = Ask::Level;
                let level = match f.rule.as_str() {
                    "heading-start" => "1".to_string(),
                    "heading-order" => get("expected"),
                    _ => "6".to_string(),
                };
                o.action = if f.rule == "heading-deep" { "Change the heading's level.".into() } else { "Change the heading's level, and move the headings under it up with it.".into() };
                o.before = format!("Heading {}: {}", get("level"), line(node));
                o.after = Some(format!("Heading {level}: {}", line(node)));
                o.suggestion = Some(level);
            }
            "heading-empty" => {
                o.action = "Take out the empty heading.".into();
                o.after = Some(String::new());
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
                    let new = hex(readable(fg, bg, min));
                    o.after = Some(format!("{new} on {}", get("background")));
                    o.suggestion = Some(new);
                }
                o.action = "Change the colour of this text.".into();
            }
            "table-headers" => {
                let first = node.and_then(|t| self.doc.child(t, "w:tr"));
                o.before = first.map(|r| self.cells(r)).unwrap_or_default();
                o.after = Some(format!("Header row: {}", o.before));
                o.action = "Mark the table's first row as its header row.".into();
                if !first.map_or(false, |r| self.names_columns(r)) {
                    o.tier = Tier::ByHand;
                    o.after = None;
                    o.action = "The first row does not look like the names of the columns. If the names are in another row, move it to the top or split the table, and mark it as the header row in Word.".into();
                }
            }
            "table-caption" => {
                o.tier = Tier::Manual;
                o.ask = Ask::Text;
                o.before = node.and_then(|t| self.doc.child(t, "w:tr")).map(|r| self.cells(r)).unwrap_or_default();
                let found = node.and_then(|t| self.table_title(t));
                o.action = match found.as_ref().map(|f| &f.1) {
                    Some(Title::Lines(_)) => "Make the title above the table its caption, in Word's Caption style.",
                    Some(Title::Row(row)) if self.under_title(*row).is_some() => "Move the title from the table's first row to a caption above the table, and mark the next row as its header row.",
                    Some(Title::Row(_)) => "Move the title from the table's first row to a caption above the table.",
                    _ => "Write a caption above the table. It is shown on the page.",
                }
                .into();
                if !self.typed_numbers() {
                    o.action.push_str(" Word numbers it (Table 1, Table 2).");
                }
                o.suggestion = found.map(|f| f.0);
                if o.suggestion.is_some() {
                    o.tier = Tier::Guided;
                    o.after = o.suggestion.clone();
                }
            }
            "table-blank" => {
                o.before = get("blank");
                o.action = "Take out the table's empty rows and columns.".into();
                if let Some(Err(why)) = node.map(|t| self.empty_parts(t)) {
                    o.tier = Tier::ByHand;
                    o.action = why;
                }
                let filled = node.map_or(0, |t| self.doc.kids(t).filter(|&r| self.doc.name(r) == "w:tr" && !self.blank(r)).count());
                if filled < 2 {
                    o.tier = Tier::ByHand;
                    o.action = "The empty rows look like a form's, for people to write in. If they are not, take them out in Word.".into();
                }
            }
            "list-unmarked" => {
                let lines = self.marked(i);
                let most = if lines.len() > 14 { 12 } else { 14 };
                let mut shown: Vec<String> = lines.iter().take(most).map(|&p| short(&self.words(p), 80)).collect();
                if lines.len() > most {
                    shown.push(format!("... and {} more lines", lines.len() - most));
                }
                o.before = shown.join("\n");
                let items: Vec<Item> = self.typed(lines).into_iter().flatten().collect();
                let deep = items.iter().map(|i| i.level + 1).max().unwrap_or(1);
                let counted = items.iter().any(|i| matches!(i.marker, Marker::Count { .. }));
                let mut after = match (deep, counted) {
                    (1, true) => "A numbered list with the same numbers, made by Word.".to_string(),
                    (1, false) => "A bulleted list made by Word.".into(),
                    (n, true) => format!("One list of {n} levels with the same numbers and letters, made by Word."),
                    (n, false) => format!("One bulleted list of {n} levels, made by Word."),
                };
                // Nothing is renumbered, and a number that may be a mistake is told.
                let odd: Vec<String> = items.iter().filter_map(|i| i.jump.as_ref().map(|j| format!("\"{}\" comes after \"{j}\"", i.mark))).collect();
                if !odd.is_empty() {
                    let more = if odd.len() > 5 { format!(", and {} more", odd.len() - 5) } else { String::new() };
                    after.push_str(&format!(" Look at the numbers: {}{more}. They stay as they are typed.", odd[..odd.len().min(5)].join(", ")));
                }
                for i in items.iter().filter(|i| i.mended) {
                    after.push_str(&format!(" \"{}\" becomes \"{}\".", i.mark, i.mark.replace(',', ".")));
                }
                o.after = Some(after);
                o.action = "Take off the typed marks and make these lines a real list.".into();
            }
            "link-name" | "link-vague" | "link-address" | "link-same-words" => {
                o.tier = Tier::Manual;
                o.ask = Ask::Text;
                o.before = line(node);
                o.action = "Change the link's words. It still goes to the same place.".into();
            }
            "object-floating" => {
                o.action = "Put the object in line with the text. The page may look different.".into();
                o.before = f.at.object.clone().unwrap_or_default();
            }
            "spacing-empty" => {
                o.action = "Take out the empty paragraphs, and put the same space on the paragraph before them.".into();
            }
            "text-small" => {
                o.ask = Ask::Points;
                o.before = format!("{} points", get("size"));
                o.suggestion = Some(format!("{SMALL_POINTS}"));
                o.after = Some(format!("{SMALL_POINTS} points"));
                o.action = "Make this text larger.".into();
            }
            "text-justified" => o.action = "Align these paragraphs to the left.".into(),
            "control-name" => {
                o.tier = Tier::Manual;
                o.ask = Ask::Text;
                o.before = line(node);
                o.action = "Give the control a title.".into();
            }
            _ => o.tier = Tier::ByHand,
        }
    }

    /// Whether a line starts with a typed table number, and whether the number is all there is.
    fn numbered_table(s: &str) -> Option<bool> {
        let rest = s.strip_prefix("Table").or_else(|| s.strip_prefix("TABLE"))?.strip_prefix(' ')?.trim_start();
        let digits = rest.chars().take_while(|c| c.is_ascii_digit() || *c == '.' || *c == '-').count();
        rest.starts_with(|c: char| c.is_ascii_digit()).then(|| rest[digits..].trim_start_matches([':', '.']).trim().is_empty())
    }

    /// Whether the file numbers its tables by hand. Numbers Word makes would not go with them.
    fn typed_numbers(&self) -> bool {
        let t = &self.doc;
        let counted = |p: usize| t.within(p).into_iter().any(|x| t.name(x) == "w:instrText" && t.text(x).contains("SEQ ") || t.attr(x, "w:instr").map_or(false, |i| i.contains("SEQ ")));
        self.paragraphs.iter().any(|&p| t.here(p) && Self::numbered_table(&self.words(p)).is_some() && !counted(p))
    }

    /// The title the file already gives a table, and where: the numbered line above it ("Table 2. Costs", or "Table 2" with
    /// the title on the next line), a centred line right above it, a first row that is one cell across the table, or a
    /// heading right above it.
    fn table_title(&self, table: usize) -> Option<(String, Title)> {
        let t = &self.doc;
        let fits = |s: &str| !s.is_empty() && s.chars().count() <= 200;
        let around: Vec<usize> = t.kids(t.parent(table)?).collect();
        let at = around.iter().position(|&x| x == table)?;
        let mut above = around[..at].iter().rev().copied().filter(|&x| !MARKS.contains(&t.name(x)) && !(t.name(x) == "w:p" && self.words(x).is_empty() && self.blank(x)));
        let mut line = || above.next().filter(|&x| t.name(x) == "w:p").map(|x| (x, squash(&self.words(x)))).filter(|s| fits(&s.1));
        let first = line();
        if let Some((p, near)) = &first {
            match Self::numbered_table(near) {
                Some(false) => return Some((near.clone(), Title::Lines(vec![*p]))),
                Some(true) => {}
                None => {
                    if let Some((q, number)) = line().filter(|n| Self::numbered_table(&n.1) == Some(true)) {
                        return Some((format!("{}. {near}", number.trim_end_matches(['.', ':'])), Title::Lines(vec![q, *p])));
                    }
                }
            }
        }
        let title = |s: &str| fits(s) && s.chars().count() <= 160 && s.split(' ').count() <= 25 && !s.ends_with(['.', ',', ';', ':']);
        let rows: Vec<Vec<usize>> = t.kids(table).filter(|&r| t.name(r) == "w:tr").map(|r| t.kids(r).filter(|&c| t.name(c) == "w:tc").collect()).collect();
        if rows.len() > 1 && rows[0].len() == 1 && rows.iter().any(|o| o.len() > 1) {
            let row = t.parent(rows[0][0])?;
            let only_words = t.within(row).into_iter().all(|x| !matches!(t.name(x), "w:drawing" | "w:pict" | "w:object" | "w:tbl" | "w:ins" | "w:del" | "w:sdt" | "w:hyperlink" | "w:footnoteReference" | "w:endnoteReference" | "w:fldChar" | "w:vMerge" | "w:commentReference"));
            let words = squash(&t.within(row).into_iter().filter(|&x| t.name(x) == "w:p").map(|p| self.words(p)).collect::<Vec<_>>().join(" "));
            if only_words && title(&words) {
                return Some((words, Title::Row(row)));
            }
        }
        let (p, near) = first.filter(|f| title(&f.1) && f.1.split(' ').count() <= 15 && Self::numbered_table(&f.1).is_none())?;
        if self.levels.contains_key(&p) {
            return Some((near, Title::Near));
        }
        let its = self.back().get(&p).map(|&x| look(&self.file.d, &self.file.styles, x))?;
        let earlier = self.paragraphs.iter().take_while(|&&x| x != p).any(|&x| !self.words(x).is_empty());
        match (its.centred && earlier, its.bold) {
            (true, _) => Some((near, Title::Lines(vec![p]))),
            (false, true) => Some((near, Title::Near)),
            _ => None,
        }
    }

    /// Whether a row of a table can be the names of its columns: not a title across the table, not instructions or
    /// other long text, and not mostly empty.
    fn names_columns(&self, row: usize) -> bool {
        let t = &self.doc;
        let cells: Vec<usize> = t.kids(row).filter(|&c| t.name(c) == "w:tc").collect();
        let words: Vec<String> = cells.iter().map(|&c| self.words(c)).collect();
        let empty = words.iter().filter(|w| w.trim().is_empty()).count();
        cells.len() > 1 && empty * 2 <= cells.len() && words.iter().all(|w| w.chars().count() <= 80)
    }

    /// Marks a row as one of the table's header rows.
    fn mark_header(&mut self, row: usize) {
        let pr = self.doc.child(row, "w:trPr").unwrap_or_else(|| {
            let before = self.doc.kids(row).find(|&x| self.doc.name(x) != "w:tblPrEx");
            self.doc.insert(row, before, "<w:trPr/>")
        });
        let h = self.doc.ensure(pr, "w:tblHeader", TRPR);
        self.doc.drop_attr(h, "w:val");
    }

    /// The row under a table's title row, when it names the columns. It is the header row once the title is out of the table.
    fn under_title(&self, title: usize) -> Option<usize> {
        let t = &self.doc;
        let next = t.kids(t.parent(title)?).skip_while(|&r| r != title).skip(1).find(|&r| t.name(r) == "w:tr")?;
        self.names_columns(next).then_some(next)
    }

    fn cells(&self, row: usize) -> String {
        short(&self.doc.kids(row).filter(|&c| self.doc.name(c) == "w:tc").map(|c| self.words(c)).collect::<Vec<_>>().join(" | "), 160)
    }

    // ---- making them ----

    /// Makes the repair for finding `i`. An answer is there unless the repair asks for nothing or none was given.
    fn make(&mut self, i: usize, answer: Option<String>, decorative: bool) -> Outcome<Option<String>> {
        let f = self.report.findings[i].clone();
        let node = self.numbered(&f).filter(|&n| self.doc.here(n));
        let nodes: Vec<usize> = self.marked(i).iter().copied().filter(|&n| self.doc.here(n)).collect();
        let answer = answer.filter(|a| !a.is_empty());
        let text = || answer.clone().ok_or("It needs an answer, and none was given.");
        let gone = "What it is about is no longer there.";
        if decorative {
            if !matches!(f.rule.as_str(), "alt-missing" | "alt-weak" | "object-floating") {
                return Err("Only a picture or an object can be decorative.".into());
            }
            let n = *nodes.first().ok_or(gone)?;
            let pr = if self.doc.name(n) == "wp:docPr" { n } else { self.doc.child(n, "wp:docPr").ok_or("This older kind of picture cannot be marked as decorative; describe it instead.")? };
            self.decorate(pr);
            return Ok(Some("Mark the picture as decorative.".into()));
        }
        match f.rule.as_str() {
            "page-title" => {
                let t = text()?;
                if placeholder_title(&t) {
                    return Err(format!("\"{t}\" does not say what the document is about."));
                }
                self.set_title(&t)?;
            }
            "page-lang" => self.set_language(&language(&text()?)?, None)?,
            "lang-mismatch" => {
                let old = f.params.get("lang").cloned().unwrap_or_default();
                self.set_language(&language(&text()?)?, Some(&old))?;
            }
            "heading-unmarked" => {
                let level = level(&text()?)?;
                self.make_heading(node.ok_or(gone)?, level)?;
            }
            "heading-start" | "heading-order" | "heading-deep" => {
                let (p, mut to) = (node.ok_or(gone)?, level(&text()?)?);
                if f.rule == "heading-order" {
                    // A repair before this one may have moved the heading above it.
                    let at = self.paragraphs.iter().position(|&x| x == p).unwrap_or(0);
                    to = to.min(self.paragraphs[..at].iter().rev().find_map(|x| self.levels.get(x)).map_or(1, |l| l + 1));
                }
                // A heading too deep may have been moved up already, with the one above it.
                if f.rule != "heading-deep" || self.levels.get(&p).map_or(false, |&l| l > 6) {
                    self.move_level(p, to, f.rule != "heading-deep")?;
                }
            }
            "heading-empty" => {
                let p = node.ok_or(gone)?;
                if self.take_out(p).is_err() {
                    // Something else is in it: it stays, as ordinary text.
                    self.not_a_heading(p);
                    return Ok(Some("Make the empty heading ordinary text, since it holds something else.".into()));
                }
                self.levels.remove(&p);
            }
            "alt-missing" | "alt-weak" => {
                let t = squash(&text()?);
                if placeholder_alt(&t, None) {
                    return Err(format!("\"{t}\" does not say what the picture shows."));
                }
                let n = *nodes.first().ok_or(gone)?;
                if self.doc.name(n) == "wp:docPr" {
                    self.doc.set_attr(n, "descr", &t);
                } else {
                    self.doc.set_attr(n, "alt", &t);
                }
            }
            "contrast-text" => {
                let get = |k: &str| f.params.get(k).cloned().unwrap_or_default();
                let new = rgb(&text()?).ok_or("A colour is written as #RRGGBB.")?;
                let bg = rgb(&get("background")).ok_or(gone)?;
                let min: f64 = get("minimum").parse().unwrap_or(4.5);
                if ratio(new, bg) < min {
                    return Err(format!("{} on {} is still too close to read easily.", hex(new), hex(bg)));
                }
                for r in nodes {
                    let c = self.run_property(r, "w:color");
                    for a in ["w:themeColor", "w:themeTint", "w:themeShade"] {
                        self.doc.drop_attr(c, a);
                    }
                    self.doc.set_attr(c, "w:val", hex(new).trim_start_matches('#'));
                }
            }
            "table-headers" => {
                let row = self.doc.child(node.ok_or(gone)?, "w:tr").ok_or(gone)?;
                self.mark_header(row);
            }
            "table-caption" => {
                let t = squash(&text()?);
                self.caption(node.ok_or(gone)?, &t)?;
            }
            "table-blank" => self.shrink_table(node.ok_or(gone)?)?,
            "list-unmarked" => self.make_list(&nodes)?,
            "link-name" | "link-vague" | "link-address" | "link-same-words" => self.set_link_words(node.ok_or(gone)?, &squash(&text()?))?,
            "object-floating" => self.put_in_line(*nodes.first().ok_or(gone)?)?,
            "spacing-empty" => return self.spacing(&nodes).map(Some),
            "text-small" => {
                let points: f64 = text()?.parse().map_err(|_| "A size is a number of points.")?;
                if !(SMALL_POINTS..=72.0).contains(&points) {
                    return Err(format!("The size must be from {SMALL_POINTS} to 72 points."));
                }
                self.enlarge(&nodes, points);
            }
            "text-justified" => {
                let start = if self.strict() { "start" } else { "left" };
                for p in nodes {
                    let jc = self.paragraph_property(p, "w:jc");
                    self.doc.set_attr(jc, "w:val", start);
                }
            }
            "control-name" => {
                let pr = self.doc.child(node.ok_or(gone)?, "w:sdtPr").ok_or(gone)?;
                let a = self.doc.child(pr, "w:alias").unwrap_or_else(|| {
                    let before = self.doc.kids(pr).find(|&x| self.doc.name(x) != "w:rPr");
                    self.doc.insert(pr, before, "<w:alias/>")
                });
                self.doc.set_attr(a, "w:val", &squash(&text()?));
            }
            _ => return Err("This one is done by hand in Word.".into()),
        }
        Ok(None)
    }

    fn heading_anywhere(&mut self, c: &Choice) -> Outcome<String> {
        let place = format!("heading-unmarked {}#object=paragraph ", self.file.main);
        let n = c.id.strip_prefix(&place).and_then(|n| n.parse::<usize>().ok()).and_then(|n| n.checked_sub(1)).and_then(|n| self.paragraphs.get(n).copied()).ok_or("This file has no such paragraph.")?;
        let level = level(c.answer.as_deref().ok_or("It needs a level, 1 to 6.")?)?;
        if !self.doc.here(n) || self.words(n).is_empty() {
            return Err("The paragraph has no words.".into());
        }
        self.make_heading(n, level)?;
        Ok("Make this line a real heading.".into())
    }

    /// The transitional form of the format, or the strict one, which says `start` for `left`.
    fn strict(&self) -> bool {
        self.doc.attr(self.doc.root(), "xmlns:w").map_or(false, |v| v.contains("purl.oclc.org"))
    }

    fn paragraph_property(&mut self, p: usize, name: &str) -> usize {
        let ppr = self.doc.child(p, "w:pPr").unwrap_or_else(|| {
            let first = self.doc.kids(p).next();
            self.doc.insert(p, first, "<w:pPr/>")
        });
        self.doc.ensure(ppr, name, PPR)
    }

    fn run_property(&mut self, r: usize, name: &str) -> usize {
        let rpr = self.doc.child(r, "w:rPr").unwrap_or_else(|| {
            let first = self.doc.kids(r).next();
            self.doc.insert(r, first, "<w:rPr/>")
        });
        self.doc.ensure(rpr, name, RPR)
    }

    fn drop_paragraph_property(&mut self, p: usize, name: &str) {
        if let Some(x) = self.doc.child(p, "w:pPr").and_then(|pp| self.doc.child(pp, name)) {
            self.doc.remove(x);
        }
    }

    // ---- headings ----

    fn make_heading(&mut self, p: usize, level: u8) -> Outcome<()> {
        let id = self.heading_style(level)?;
        let s = self.paragraph_property(p, "w:pStyle");
        let old = self.doc.attr(s, "w:val");
        self.doc.set_attr(s, "w:val", &id);
        self.keep_look(p, old.as_deref(), &id);
        self.drop_paragraph_property(p, "w:outlineLvl");
        self.levels.insert(p, level);
        Ok(())
    }

    /// A line that is given another style keeps the look it had: its font, size, place and space, so that the pages stay as
    /// they were. It takes the new style's colour, unless that is too light to read easily.
    fn keep_look(&mut self, p: usize, old: Option<&str>, new: &str) {
        let styles = &self.file.styles;
        // Normal, for a line that names no style.
        let old = styles.paragraph(old);
        // A style added just now is not among those read. It says only what is written in `add_style`.
        let added = styles.chain(Some(new)).is_empty();
        let none = WStyle::default();
        fn of<T>(styles: &crate::ooxml::Styles, none: &WStyle, style: Option<&str>, f: impl Fn(&WStyle) -> Option<T>) -> Option<T> {
            styles.said(none, style, f)
        }
        let new = if added { old } else { Some(new) };
        let had = styles.run_look(&self.file.d, old, None);
        let has = styles.run_look(&self.file.d, new, None);
        // Word's own size is 10 points when the file says none.
        let size = had.size.unwrap_or(20);
        let resize = added || has.size.unwrap_or(20) != size;
        let colour = had.color.clone().unwrap_or_else(|| "auto".into());
        let light = has.color.as_ref().and_then(|c| rgb(c)).map_or(false, |c| ratio(c, [255, 255, 255]) < 4.5);
        let recolour = light && !added && has.color.as_ref() != Some(&colour);
        let bold = had.bold.unwrap_or(false);
        let rebold = bold != (added || has.bold.unwrap_or(false));
        let italic = had.italic.unwrap_or(false);
        let reitalic = italic != has.italic.unwrap_or(false);
        let word = || ("ascii", "Times New Roman".to_string());
        let font = had.font.clone().unwrap_or_else(word);
        let refont = font != has.font.clone().unwrap_or_else(word);
        type Side = (u32, bool);
        let sides = |style| -> (Side, Side) {
            let n = |f: fn(&WStyle) -> Option<u32>| of(styles, &none, style, f).unwrap_or(0);
            let auto = |f: fn(&WStyle) -> Option<bool>| of(styles, &none, style, f).unwrap_or(false);
            ((n(|s| s.before), auto(|s| s.before_auto)), (n(|s| s.after), auto(|s| s.after_auto)))
        };
        let (was, is) = (sides(old), sides(new));
        let line = |style| of(styles, &none, style, |s| s.line.clone()).unwrap_or((240, "auto".into()));
        let lines = (line(old), line(new));
        let align = |style| of(styles, &none, style, |s| s.align.clone());
        let aligns = (align(old), align(new));
        let place = |style| (of(styles, &none, style, |s| s.left).unwrap_or(0), of(styles, &none, style, |s| s.first).unwrap_or(0));
        let places = (place(old), place(new));

        let direct = |job: &Self, name: &str| job.doc.child(p, "w:pPr").and_then(|pp| job.doc.child(pp, name));
        for (side, was, is) in [("w:before", was.0, is.0), ("w:after", was.1, is.1)] {
            let own = direct(self, "w:spacing");
            let says = |k: &str| own.map_or(false, |s| self.doc.attr(s, &format!("{side}{k}")).is_some());
            let (said, auto) = (["", "Lines"].iter().any(|k| says(k)), says("Autospacing"));
            if auto || (!added && was == is) {
                continue;
            }
            let s = if !said || is.1 { self.paragraph_property(p, "w:spacing") } else { continue };
            if !said {
                self.doc.set_attr(s, side, &was.0.to_string());
            }
            if is.1 != was.1 {
                self.doc.set_attr(s, &format!("{side}Autospacing"), if was.1 && !said { "1" } else { "0" });
            }
        }
        if lines.0 != lines.1 && !direct(self, "w:spacing").map_or(false, |s| self.doc.attr(s, "w:line").is_some()) {
            let s = self.paragraph_property(p, "w:spacing");
            self.doc.set_attr(s, "w:line", &lines.0 .0.to_string());
            self.doc.set_attr(s, "w:lineRule", &lines.0 .1);
        }
        let start = if self.strict() { "start" } else { "left" };
        if places.0 != places.1 {
            let own = direct(self, "w:ind");
            let says = |names: &[&str]| own.map_or(false, |i| names.iter().any(|n| self.doc.attr(i, n).is_some()));
            let (left, first) = (says(&["w:left", "w:start"]), says(&["w:hanging", "w:firstLine"]));
            if !(left && first) {
                let i = self.paragraph_property(p, "w:ind");
                if !left {
                    self.doc.set_attr(i, &format!("w:{start}"), &places.0 .0.to_string());
                }
                if !first {
                    self.doc.set_attr(i, if places.0 .1 < 0 { "w:hanging" } else { "w:firstLine" }, &places.0 .1.abs().to_string());
                }
            }
        }
        if aligns.0 != aligns.1 && direct(self, "w:jc").is_none() {
            let j = self.paragraph_property(p, "w:jc");
            self.doc.set_attr(j, "w:val", aligns.0.as_deref().unwrap_or(start));
        }
        let runs: Vec<usize> = self.doc.within(p).into_iter().filter(|&r| self.doc.name(r) == "w:r").collect();
        for r in runs {
            let own = self.doc.child(r, "w:rPr");
            let says = |n: &str| own.map_or(false, |pr| self.doc.child(pr, n).is_some());
            // A style of the words' own can set any of it.
            if says("w:rStyle") {
                continue;
            }
            let fonts = own.and_then(|pr| self.doc.child(pr, "w:rFonts"));
            let refont = refont && !fonts.map_or(false, |f| ["w:ascii", "w:asciiTheme"].iter().any(|a| self.doc.attr(f, a).is_some()));
            let (resize, recolour, rebold, reitalic) = (resize && !says("w:sz"), recolour && !says("w:color"), rebold && !says("w:b"), reitalic && !says("w:i"));
            if refont {
                let f = self.run_property(r, "w:rFonts");
                let theme = if font.0 == "asciiTheme" { "Theme" } else { "" };
                for a in ["ascii", "hAnsi"] {
                    self.doc.set_attr(f, &format!("w:{a}{theme}"), &font.1);
                }
            }
            for (change, on, names) in [(rebold, bold, ["w:b", "w:bCs"]), (reitalic, italic, ["w:i", "w:iCs"])] {
                for name in names.iter().filter(|_| change) {
                    let b = self.run_property(r, name);
                    if on {
                        self.doc.drop_attr(b, "w:val");
                    } else {
                        self.doc.set_attr(b, "w:val", "0");
                    }
                }
            }
            if resize {
                for name in ["w:sz", "w:szCs"] {
                    let s = self.run_property(r, name);
                    self.doc.set_attr(s, "w:val", &size.to_string());
                }
            }
            if recolour {
                let c = self.run_property(r, "w:color");
                self.doc.set_attr(c, "w:val", &colour);
            }
        }
    }

    fn not_a_heading(&mut self, p: usize) {
        self.drop_paragraph_property(p, "w:pStyle");
        self.drop_paragraph_property(p, "w:outlineLvl");
        self.levels.remove(&p);
    }

    /// Moves a heading to a level, and with it the headings that follow until one above it.
    fn move_level(&mut self, p: usize, to: u8, with_those_under: bool) -> Outcome<()> {
        let from = *self.levels.get(&p).ok_or("It is no longer a heading.")?;
        let at = self.paragraphs.iter().position(|&x| x == p).unwrap_or(0);
        let mut moving = vec![(p, to)];
        if with_those_under && to < from {
            for &q in &self.paragraphs[at + 1..] {
                match self.levels.get(&q) {
                    Some(&l) if l < from => break,
                    Some(&l) => moving.push((q, l - (from - to))),
                    None => {}
                }
            }
        }
        for (q, l) in moving {
            if self.doc.here(q) {
                self.make_heading(q, l.min(6))?;
            }
        }
        Ok(())
    }

    /// The file's styles, added when it has none, as some programs that write Word files leave them out.
    fn styles(&mut self) -> Outcome<&mut Tree> {
        let path = format!("{}/styles.xml", self.folder);
        if !self.zip.has(&path) && !self.parts.contains_key(&path) {
            let rels = format!("{}/_rels/{}.rels", self.folder, self.file.main.rsplit('/').next().unwrap_or("document.xml"));
            if rel_target(&self.zip, &rels, &self.folder, "/styles").is_some() {
                return Err("Its styles are kept in an unusual place; make this change in Word.".into());
            }
            self.add_part(&path, &format!("<w:styles xmlns:w=\"{W}\"></w:styles>"), "application/vnd.openxmlformats-officedocument.wordprocessingml.styles+xml", &rels, "styles.xml", &format!("{OFFICE}/styles"))?;
        }
        self.part_to_change(&path)
    }

    /// The id of Word's own style for a heading level, added when the file does not have it.
    fn heading_style(&mut self, level: u8) -> Outcome<String> {
        let t = self.styles()?;
        let wanted = format!("heading {level}");
        let styles: Vec<usize> = t.all("w:style");
        let named = |t: &Tree, s: usize| t.child(s, "w:name").and_then(|n| t.attr(n, "w:val")).unwrap_or_default();
        if let Some(&s) = styles.iter().find(|&&s| t.attr(s, "w:type").as_deref() == Some("paragraph") && named(t, s).eq_ignore_ascii_case(&wanted)) {
            // Its own outline level, or its name, must make it this level.
            let own = t.child(s, "w:pPr").and_then(|p| t.child(p, "w:outlineLvl")).and_then(|o| t.attr(o, "w:val"));
            if own.map_or(true, |o| o == (level - 1).to_string()) {
                return t.attr(s, "w:styleId").ok_or_else(|| "The heading style has no id.".into());
            }
            return Err(format!("This file's \"Heading {level}\" style is set to another level; change the style in Word first."));
        }
        // Little space of its own, so that a file whose lines become headings keeps its pages.
        let size = [32, 28, 26, 24, 22, 22][level as usize - 1];
        let look = format!("<w:pPr><w:keepNext/><w:keepLines/><w:spacing w:before=\"120\" w:after=\"0\"/><w:outlineLvl w:val=\"{}\"/></w:pPr><w:rPr><w:b/><w:bCs/><w:sz w:val=\"{size}\"/><w:szCs w:val=\"{size}\"/></w:rPr>", level - 1);
        Ok(add_style(t, &format!("Heading{level}"), &wanted, 9, &look))
    }

    // ---- captions ----

    fn caption_style(&mut self) -> Outcome<String> {
        let t = self.styles()?;
        let found = t.all("w:style").into_iter().find(|&s| t.attr(s, "w:type").as_deref() == Some("paragraph") && t.child(s, "w:name").and_then(|n| t.attr(n, "w:val")).map_or(false, |n| n.eq_ignore_ascii_case("caption")));
        match found {
            Some(s) => t.attr(s, "w:styleId").ok_or_else(|| "The caption style has no id.".into()),
            None => Ok(add_style(t, "Caption", "caption", 35, "<w:pPr><w:keepNext/><w:spacing w:before=\"120\" w:after=\"60\"/></w:pPr><w:rPr><w:b/><w:bCs/></w:rPr>")),
        }
    }

    /// Gives a table a caption above it: the title the file gives it, where it stands now, or a new line.
    fn caption(&mut self, table: usize, words: &str) -> Outcome<()> {
        let parent = self.doc.parent(table).ok_or("The table is no longer there.")?;
        let found = self.table_title(table);
        let number = !self.typed_numbers();
        let style = self.caption_style()?;
        let (said, mut place) = found.map_or((String::new(), None), |f| (f.0, Some(f.1)));
        if let Some(Title::Row(row)) = place {
            if let Some(next) = self.under_title(row) {
                self.mark_header(next);
            }
            self.move_top_border(row);
            // The title's own line is moved out, so that it looks as it did in the table. Light words on a dark cell would not
            // be seen on the page.
            let lines: Vec<usize> = self.doc.within(row).into_iter().filter(|&x| self.doc.name(x) == "w:p" && !self.words(x).trim().is_empty()).collect();
            if let [p] = lines[..] {
                self.doc.move_before(p, table);
                self.doc.remove(row);
                for x in self.doc.within(p) {
                    let light = || self.doc.attr(x, "w:val").and_then(|c| rgb(&c)).map_or(false, |c| ratio(c, [255, 255, 255]) < 4.5);
                    if self.doc.name(x) == "w:color" && (self.doc.attr(x, "w:themeColor").is_some() || light()) {
                        self.doc.remove(x);
                    }
                }
                place = Some(Title::Lines(vec![p]));
            }
        }
        if let Some(Title::Lines(mut lines)) = place {
            if said != words {
                // Other words were given: they go in the last line, and the number in the one before is in them.
                let last = lines.pop().ok_or("The title is no longer there.")?;
                for p in lines.drain(..) {
                    self.doc.remove(p);
                }
                let mut atoms = Vec::new();
                self.atoms(last, &mut atoms);
                let mut words = Some(words);
                for (a, _) in atoms {
                    match words.filter(|_| self.doc.name(a) == "w:t") {
                        Some(w) => {
                            self.write_text(a, w);
                            words = None;
                        }
                        None => self.doc.remove(a),
                    }
                }
                lines.push(last);
            }
            for &p in &lines {
                self.start_on_new_page(p);
                let s = self.paragraph_property(p, "w:pStyle");
                let old = self.doc.attr(s, "w:val");
                self.doc.set_attr(s, "w:val", &style);
                self.keep_look(p, old.as_deref(), &style);
                self.drop_paragraph_property(p, "w:outlineLvl");
                self.paragraph_property(p, "w:keepNext");
                self.levels.remove(&p);
                // Right above the table, with the empty lines that were between them before it.
                self.doc.move_before(p, table);
            }
            if number {
                let p = lines[0];
                let first = self.doc.kids(p).find(|&x| self.doc.name(x) == "w:r");
                let look = first.and_then(|r| self.doc.child(r, "w:rPr")).map(|pr| self.doc.written(pr)).unwrap_or_default();
                let before = self.doc.kids(p).find(|&x| self.doc.name(x) != "w:pPr" && !MARKS.contains(&self.doc.name(x)));
                self.number(p, before, &look, ". ");
            }
            return Ok(());
        }
        let middle = |job: &Self, n: usize, pr: &str| job.doc.within(n).into_iter().filter(|&x| job.doc.name(x) == pr).filter_map(|x| job.doc.child(x, "w:jc")).any(|j| job.doc.attr(j, "w:val").as_deref() == Some("center"));
        let centred = match place {
            Some(Title::Row(row)) => {
                let yes = middle(self, row, "w:pPr");
                self.doc.remove(row);
                yes
            }
            _ => self.doc.child(table, "w:tblPr").and_then(|pr| self.doc.child(pr, "w:jc")).map_or(false, |j| self.doc.attr(j, "w:val").as_deref() == Some("center")),
        };
        let jc = if centred { "<w:jc w:val=\"center\"/>" } else { "" };
        let look = self.file.styles.run_look(&self.file.d, Some(&style), None);
        let light = look.color.as_ref().and_then(|c| rgb(c)).map_or(false, |c| ratio(c, [255, 255, 255]) < 4.5);
        let small = look.size.map_or(false, |z| (z as f64) < SMALL_POINTS * 2.0);
        let mut own = String::new();
        if light {
            own.push_str("<w:color w:val=\"auto\"/>");
        }
        if small {
            own.push_str(&format!("<w:sz w:val=\"{0}\"/><w:szCs w:val=\"{0}\"/>", SMALL_POINTS * 2.0));
        }
        let own = if own.is_empty() { own } else { format!("<w:rPr>{own}</w:rPr>") };
        let p = self.doc.insert(parent, Some(table), &format!("<w:p><w:pPr><w:pStyle w:val=\"{}\"/><w:keepNext/>{jc}</w:pPr></w:p>", escape(&style, true)));
        if number {
            self.number(p, None, &own, ". ");
        }
        self.doc.insert(p, None, &format!("<w:r>{own}<w:t xml:space=\"preserve\">{}</w:t></w:r>", escape(words, false)));
        Ok(())
    }

    /// Gives the row under a title row the line above it that the title row had, before the title row goes. The two often have
    /// none between them, and the table would be left open at the top.
    fn move_top_border(&mut self, title: usize) {
        let Some(next) = self.doc.parent(title).and_then(|t| self.doc.kids(t).skip_while(|&r| r != title).skip(1).find(|&r| self.doc.name(r) == "w:tr")) else { return };
        let top = |job: &Self, cell: usize| job.doc.child(cell, "w:tcPr").and_then(|pr| job.doc.child(pr, "w:tcBorders")).and_then(|b| job.doc.child(b, "w:top"));
        let cells = |job: &Self, row: usize| job.doc.kids(row).filter(|&c| job.doc.name(c) == "w:tc").collect::<Vec<_>>();
        let drawn = |job: &Self, b: &usize| !matches!(job.doc.attr(*b, "w:val").as_deref(), None | Some("nil" | "none"));
        let line = cells(self, title).first().and_then(|&c| top(self, c)).filter(|b| drawn(self, b)).map(|b| self.doc.written(b));
        for cell in cells(self, next) {
            let old = top(self, cell);
            if let Some(old) = old.filter(|b| line.is_some() || !drawn(self, b)) {
                self.doc.remove(old);
            }
            if let Some(line) = &line {
                let pr = self.doc.child(cell, "w:tcPr").unwrap_or_else(|| {
                    let first = self.doc.kids(cell).next();
                    self.doc.insert(cell, first, "<w:tcPr/>")
                });
                let borders = self.doc.ensure(pr, "w:tcBorders", TCPR);
                let first = self.doc.kids(borders).next();
                self.doc.insert(borders, first, line);
            }
        }
    }

    /// Writes "Table 1", with a number that Word counts.
    fn number(&mut self, p: usize, before: Option<usize>, look: &str, then: &str) {
        self.doc.insert(p, before, &format!("<w:r>{look}<w:t xml:space=\"preserve\">Table </w:t></w:r>"));
        let f = self.doc.insert(p, before, &format!("<w:fldSimple w:instr=\" SEQ Table \\* ARABIC \"><w:r>{look}<w:t>1</w:t></w:r></w:fldSimple>"));
        self.doc.insert(p, before, &format!("<w:r>{look}<w:t xml:space=\"preserve\">{then}</w:t></w:r>"));
        self.numbers.push(f);
    }

    /// Shows each new caption's number as Word will count it, and has Word count the ones after it again.
    fn count_captions(&mut self) {
        if self.numbers.is_empty() {
            return;
        }
        let counts = |s: &str| s.split_whitespace().take(2).eq(["SEQ", "Table"]);
        let (mut n, mut begin, mut moved) = (0, None, false);
        for x in self.doc.within(0) {
            match self.doc.name(x) {
                "w:fldChar" if self.doc.attr(x, "w:fldCharType").as_deref() == Some("begin") => begin = Some(x),
                "w:instrText" if counts(&self.doc.text(x)) => {
                    n += 1;
                    if let Some(b) = begin.filter(|_| moved) {
                        self.doc.set_attr(b, "w:dirty", "true");
                    }
                }
                "w:fldSimple" if self.doc.attr(x, "w:instr").map_or(false, |i| counts(&i)) => {
                    n += 1;
                    if self.numbers.contains(&x) {
                        moved = true;
                        if let Some(t) = self.doc.within(x).into_iter().find(|&t| self.doc.name(t) == "w:t") {
                            self.doc.set_text(t, &n.to_string());
                        }
                    } else if moved {
                        self.doc.set_attr(x, "w:dirty", "true");
                    }
                }
                _ => {}
            }
        }
    }

    // ---- lists ----

    fn make_list(&mut self, lines: &[usize]) -> Outcome<()> {
        // Everything is worked out before anything is changed.
        struct Plan {
            p: usize,
            atoms: Vec<(usize, String)>,
            /// How many characters come off, with the space around them.
            take: usize,
            /// Where the line's words start, and how far the mark stands before them.
            left: i32,
            hanging: i32,
            /// It says so already.
            keeps: bool,
            item: Item,
        }
        let back = self.back();
        let outlines = self.typed(lines);
        if outlines.is_empty() {
            return Err("The lines no longer start with typed marks.".into());
        }
        for outline in outlines {
            let mut plan: Vec<Plan> = Vec::new();
            let mut room: BTreeMap<usize, i32> = BTreeMap::new();
            for item in outline {
                let p = lines[item.line];
                let mut atoms = Vec::new();
                self.atoms(p, &mut atoms);
                let text: String = atoms.iter().map(|a| a.1.as_str()).collect();
                let rest = text.trim_start();
                if !matches!(item.marker, Marker::Bullet { .. }) && !rest.starts_with(&item.mark) {
                    return Err("The lines no longer start with typed marks.".into());
                }
                let after: String = rest.chars().skip(item.mark.chars().count()).collect();
                let take = text.chars().count() - after.trim_start().chars().count();
                let s = stand(&self.file.d, &self.file.styles, back[&p]);
                let size = look(&self.file.d, &self.file.styles, back[&p]).size.unwrap_or(24);
                let wide = width(&item.mark, size);
                let keeps = s.hangs && !s.pushed;
                // A line keeps the place of its mark, and of its words when a tab was typed before them.
                let (left, hanging) = if keeps {
                    (s.left, s.left - s.at)
                } else if after.starts_with('\t') {
                    let left = s.stop(s.at + wide - 250 * size as i32 / 100);
                    (left, left - s.at)
                } else {
                    let r = room.entry(item.run).or_insert(360);
                    *r = (*r).max((wide + 89) / 90 * 90);
                    (s.at, 0)
                };
                plan.push(Plan { p, atoms, take, left, hanging, keeps, item });
            }
            for l in plan.iter_mut().filter(|l| l.hanging == 0) {
                l.hanging = room.get(&l.item.run).copied().unwrap_or(360);
                l.left += l.hanging;
            }

            // Which of Word's lists each line is in. One list does for all while it counts as the typed numbers do; a number
            // that does not follow, or another kind of number at a level, starts one more.
            let mut lists: Vec<Vec<Option<Level>>> = Vec::new();
            let mut open: Vec<(usize, usize)> = Vec::new();
            let mut uses = Vec::new();
            for l in &plan {
                let k = l.item.level.min(open.len());
                let level = match &l.item.marker {
                    Marker::Bullet { sure } => Level { shape: if *sure { l.item.mark.clone() } else { "•".into() }, bullet: true, start: 1, left: l.left, hanging: l.hanging },
                    Marker::Count { value, shape } => Level { shape: shape.clone(), bullet: false, start: *value, left: l.left, hanging: l.hanging },
                };
                let list = match open.get(k) {
                    Some(o) if o.0 == l.item.run => o.1,
                    before => {
                        let over = k.checked_sub(1).map(|j| open[j].1);
                        // Word has not started this level over since it was last used here.
                        let used = before.map(|o| o.1);
                        let fits = over.filter(|&n| used != Some(n)).filter(|&n| lists[n].get(k).map_or(true, |have| have.as_ref().map_or(true, |h| h.shape == level.shape && h.start == level.start)));
                        fits.unwrap_or_else(|| {
                            lists.push(over.map_or(Vec::new(), |n| lists[n][..k].to_vec()));
                            lists.len() - 1
                        })
                    }
                };
                let levels = &mut lists[list];
                if levels.len() <= k {
                    levels.resize(k + 1, None);
                }
                levels[k].get_or_insert(level);
                open.truncate(k);
                open.push((l.item.run, list));
                uses.push((list, k));
            }
            let ids = lists.iter().map(|l| self.new_list(l)).collect::<Outcome<Vec<String>>>()?;

            for (l, (list, k)) in plan.into_iter().zip(uses) {
                self.start_on_new_page(l.p);
                // Lines left empty before the mark keep their space.
                let empty = l.atoms.iter().scan(0, |at, a| (*at < l.take).then(|| (*at += a.1.chars().count(), a.1.as_str()).1)).take_while(|t| t.trim().is_empty()).filter(|t| *t == "\n").count();
                if empty > 0 {
                    let size = look(&self.file.d, &self.file.styles, back[&l.p]).size.unwrap_or(24);
                    self.add_space(l.p, "w:before", empty as u32 * size as u32 * 23 / 2);
                }
                let mut take = l.take;
                for (n, text) in l.atoms {
                    let len = text.chars().count();
                    if take == 0 {
                        break;
                    }
                    if len <= take && self.doc.name(n) != "w:t" {
                        self.doc.remove(n);
                    } else {
                        let left: String = text.chars().skip(take).collect();
                        self.write_text(n, &left);
                    }
                    take = take.saturating_sub(len);
                }
                let own = self.doc.child(l.p, "w:pPr").and_then(|pp| self.doc.child(pp, "w:ind"));
                let level = lists[list][k].as_ref();
                let same = level.map_or(false, |v| (v.left, v.hanging) == (l.left, l.hanging));
                if (own.is_some() && !l.keeps) || !same {
                    let ind = self.paragraph_property(l.p, "w:ind");
                    let side = if self.strict() || self.doc.attr(ind, "w:start").is_some() { "w:start" } else { "w:left" };
                    for a in ["w:firstLine", "w:firstLineChars", "w:hangingChars", "w:leftChars", "w:startChars"] {
                        self.doc.drop_attr(ind, a);
                    }
                    self.doc.set_attr(ind, side, &l.left.to_string());
                    self.doc.set_attr(ind, "w:hanging", &l.hanging.to_string());
                }
                let pr = self.paragraph_property(l.p, "w:numPr");
                let order = ["w:ilvl", "w:numId"];
                let i = self.doc.ensure(pr, "w:ilvl", &order);
                self.doc.set_attr(i, "w:val", &k.to_string());
                let id = self.doc.ensure(pr, "w:numId", &order);
                self.doc.set_attr(id, "w:val", &ids[list]);
            }
        }
        Ok(())
    }

    /// Whether this ends a page or a column. No repair of the words takes one out.
    fn breaks_page(&self, n: usize) -> bool {
        self.doc.name(n) == "w:br" && matches!(self.doc.attr(n, "w:type").as_deref(), Some("page" | "column"))
    }

    /// Has a paragraph that starts with a page break start a new page by itself instead. Whatever Word puts before its words,
    /// such as a number, would stay behind on the page before.
    fn start_on_new_page(&mut self, p: usize) {
        for x in self.doc.within(p) {
            match self.doc.name(x) {
                "w:t" if !self.doc.text(x).trim().is_empty() => return,
                "w:drawing" | "w:pict" | "w:object" => return,
                "w:br" if self.doc.attr(x, "w:type").as_deref() == Some("page") => {
                    self.doc.remove(x);
                    self.paragraph_property(p, "w:pageBreakBefore");
                    return;
                }
                _ => {}
            }
        }
    }

    /// The pieces of text of a paragraph's own runs, with what each reads as.
    fn atoms(&self, n: usize, out: &mut Vec<(usize, String)>) {
        for x in self.doc.kids(n) {
            match self.doc.name(x) {
                "w:r" => {
                    for a in self.doc.kids(x).filter(|&a| !self.breaks_page(a)) {
                        let text = match self.doc.name(a) {
                            "w:t" => self.doc.text(a),
                            "w:tab" => "\t".into(),
                            "w:br" | "w:cr" => "\n".into(),
                            "w:noBreakHyphen" => "-".into(),
                            "w:sym" => "•".into(),
                            _ => continue,
                        };
                        out.push((a, text));
                    }
                }
                "w:hyperlink" | "w:ins" | "w:moveTo" | "w:sdt" | "w:sdtContent" | "w:smartTag" | "w:customXml" | "w:fldSimple" => self.atoms(x, out),
                _ => {}
            }
        }
    }

    fn write_text(&mut self, t: usize, text: &str) {
        self.doc.set_text(t, text);
        if text.trim() != text {
            self.doc.set_attr(t, "xml:space", "preserve");
        }
    }

    /// Adds a list to the numbering part, and gives its number.
    fn new_list(&mut self, levels: &[Option<Level>]) -> Outcome<String> {
        let rels = format!("{}/_rels/{}.rels", self.folder, self.file.main.rsplit('/').next().unwrap_or("document.xml"));
        let path = match rel_target(&self.zip, &rels, &self.folder, "/numbering") {
            Some(p) => p,
            None => {
                let p = format!("{}/numbering.xml", self.folder);
                if !self.parts.contains_key(&p) {
                    self.add_part(&p, &format!("<w:numbering xmlns:w=\"{W}\"></w:numbering>"), "application/vnd.openxmlformats-officedocument.wordprocessingml.numbering+xml", &rels, "numbering.xml", &format!("{OFFICE}/numbering"))?;
                }
                p
            }
        };
        let t = self.part_to_change(&path)?;
        let root = t.root();
        let next = |t: &Tree, name: &str, attr: &str| t.all(name).into_iter().filter_map(|n| t.attr(n, attr)?.parse::<u32>().ok()).max().map_or(1, |m| m + 1);
        let (kind, num) = (next(t, "w:abstractNum", "w:abstractNumId"), next(t, "w:num", "w:numId"));
        let mut xml = String::new();
        for (i, l) in levels.iter().enumerate() {
            let Some(l) = l else { continue };
            let kinds = [('1', "decimal"), ('a', "lowerLetter"), ('A', "upperLetter"), ('i', "lowerRoman"), ('I', "upperRoman")];
            let (format, shown) = match kinds.iter().find(|k| !l.bullet && l.shape.contains(k.0)) {
                Some((c, format)) => (*format, l.shape.replace(*c, &format!("%{}", i + 1))),
                None => ("bullet", l.shape.clone()),
            };
            xml.push_str(&format!("<w:lvl w:ilvl=\"{i}\"><w:start w:val=\"{}\"/><w:numFmt w:val=\"{format}\"/><w:lvlText w:val=\"{}\"/><w:lvlJc w:val=\"left\"/><w:pPr><w:ind w:left=\"{}\" w:hanging=\"{}\"/></w:pPr></w:lvl>", l.start, escape(&shown, true), l.left, l.hanging));
        }
        let kind_of = if levels.len() > 1 { "multilevel" } else { "singleLevel" };
        let before = t.kids(root).find(|&x| matches!(t.name(x), "w:num" | "w:numIdMacAtCleanup"));
        t.insert(root, before, &format!("<w:abstractNum w:abstractNumId=\"{kind}\"><w:multiLevelType w:val=\"{kind_of}\"/>{xml}</w:abstractNum>"));
        let before = t.child(root, "w:numIdMacAtCleanup");
        t.insert(root, before, &format!("<w:num w:numId=\"{num}\"><w:abstractNumId w:val=\"{kind}\"/></w:num>"));
        Ok(num.to_string())
    }

    // ---- links, pictures, text ----

    fn set_link_words(&mut self, link: usize, words: &str) -> Outcome<()> {
        let mut atoms = Vec::new();
        self.atoms(link, &mut atoms);
        let Some(&(first, _)) = atoms.iter().find(|a| self.doc.name(a.0) == "w:t") else {
            self.doc.insert(link, None, &format!("<w:r><w:t>{}</w:t></w:r>", escape(words, false)));
            return Ok(());
        };
        self.write_text(first, words);
        for (a, _) in atoms.into_iter().filter(|a| a.0 != first) {
            let run = self.doc.parent(a);
            self.doc.remove(a);
            // A run with nothing left but its look goes too.
            if let Some(r) = run.filter(|&r| self.doc.kids(r).all(|x| self.doc.name(x) == "w:rPr")) {
                self.doc.remove(r);
            }
        }
        Ok(())
    }

    fn decorate(&mut self, pr: usize) {
        self.doc.set_attr(pr, "descr", "");
        self.doc.drop_attr(pr, "title");
        let old: Vec<usize> = self.doc.within(pr).into_iter().filter(|&x| self.doc.name(x).ends_with(":decorative")).collect();
        if let Some(&d) = old.first() {
            self.doc.set_attr(d, "val", "1");
            return;
        }
        let main = "http://schemas.openxmlformats.org/drawingml/2006/main";
        let ext = format!("<a:ext uri=\"{{C183D7F6-B498-43B3-948B-1728B52AA6E4}}\"><adec:decorative xmlns:adec=\"{DECORATIVE}\" val=\"1\"/></a:ext>");
        match self.doc.child(pr, "a:extLst") {
            Some(l) => self.doc.insert(l, None, &ext),
            None => self.doc.insert(pr, None, &format!("<a:extLst xmlns:a=\"{main}\">{ext}</a:extLst>")),
        };
    }

    /// Turns a floating object (`wp:anchor`) into one in line with the text (`wp:inline`).
    fn put_in_line(&mut self, anchor: usize) -> Outcome<()> {
        if self.doc.name(anchor) != "wp:anchor" || self.doc.child(anchor, "wp:extent").is_none() {
            return Err("The object does not say how large it is, so it cannot be moved into the text.".into());
        }
        for a in self.doc.attr_names(anchor) {
            if !matches!(a.as_str(), "distT" | "distB" | "distL" | "distR") && !a.starts_with("xmlns") && !a.ends_with(":anchorId") && !a.ends_with(":editId") {
                self.doc.drop_attr(anchor, &a);
            }
        }
        // What an object in line can hold; the rest says where it floated.
        let keep = ["wp:extent", "wp:effectExtent", "wp:docPr", "wp:cNvGraphicFramePr", "a:graphic"];
        for x in self.doc.kids(anchor).collect::<Vec<_>>() {
            if !keep.contains(&self.doc.name(x)) {
                self.doc.remove(x);
            }
        }
        self.doc.rename(anchor, "wp:inline");
        Ok(())
    }

    fn enlarge(&mut self, paragraphs: &[usize], points: f64) {
        let size = (points * 2.0).round() as u32;
        let back = self.back();
        let mut small = Vec::new();
        let d: &Dom = &self.file.d;
        for p in paragraphs.iter().filter_map(|p| back.get(p)) {
            let ppr = d.element_children(*p).find(|&x| d.local(x) == Some("ppr"));
            let style = self.file.styles.paragraph(style_id(d, ppr, "pstyle"));
            let mut rs = Vec::new();
            runs(d, *p, &mut rs);
            for r in rs.into_iter().filter(|&r| !run_text(d, r).trim().is_empty()) {
                let look = self.file.styles.run_look(d, style, d.element_children(r).find(|&x| d.local(x) == Some("rpr")));
                if look.size.map_or(false, |z| (z as f64) < SMALL_POINTS * 2.0) {
                    small.push(self.same[&r]);
                }
            }
        }
        for r in small {
            for name in ["w:sz", "w:szCs"] {
                let s = self.run_property(r, name);
                self.doc.set_attr(s, "w:val", &size.to_string());
            }
        }
    }

    // ---- tables ----

    /// The empty rows, and the empty columns' cells, that can be taken out of a table.
    fn empty_parts(&self, table: usize) -> Outcome<Vec<usize>> {
        let t = &self.doc;
        let rows: Vec<usize> = t.kids(table).filter(|&r| t.name(r) == "w:tr").collect();
        let cells = |r: usize| t.kids(r).filter(|&c| t.name(c) == "w:tc").collect::<Vec<_>>();
        // Nothing between the table and its cells but rows, and nothing merged: then a cell's place is its column.
        let plain = |r: usize| !t.within(r).into_iter().any(|x| matches!(t.name(x), "w:gridSpan" | "w:vMerge" | "w:hMerge" | "w:gridBefore" | "w:gridAfter"));
        let tracked = |r: usize| t.child(r, "w:trPr").map_or(false, |p| t.kids(p).any(|x| matches!(t.name(x), "w:ins" | "w:del" | "w:trPrChange")));
        let empty = |c: usize| self.blank(c) && !self.loose(c);
        let empty_row = |r: usize| cells(r).into_iter().all(empty) && plain(r) && !tracked(r);
        let mut out: Vec<usize> = rows.iter().copied().filter(|&r| empty_row(r)).collect();
        let left: Vec<usize> = rows.iter().copied().filter(|r| !out.contains(r)).collect();
        if left.is_empty() {
            return Err("The whole table is empty; take it out in Word.".into());
        }
        let width = cells(rows[0]).len();
        if rows.iter().all(|&r| plain(r) && !tracked(r) && cells(r).len() == width) {
            let grid: Vec<usize> = t.child(table, "w:tblGrid").map(|g| t.kids(g).filter(|&x| t.name(x) == "w:gridCol").collect()).unwrap_or_default();
            for k in 0..width {
                if left.iter().all(|&r| empty(cells(r)[k])) {
                    out.extend(left.iter().map(|&r| cells(r)[k]));
                    if grid.len() == width {
                        out.push(grid[k]);
                    }
                }
            }
        }
        if out.is_empty() {
            return Err("Some of its cells are merged or hold a bookmark; take the empty ones out in Word.".into());
        }
        Ok(out)
    }

    fn shrink_table(&mut self, table: usize) -> Outcome<()> {
        self.empty_parts(table)?.into_iter().for_each(|n| self.doc.remove(n));
        Ok(())
    }

    /// Nothing in it that is seen: no words, picture, field, break or tracked deletion.
    fn blank(&self, n: usize) -> bool {
        let t = &self.doc;
        t.within(n).into_iter().all(|x| match t.name(x) {
            "w:t" => t.text(x).trim().is_empty(),
            "w:br" => !matches!(t.attr(x, "w:type").as_deref(), Some("page" | "column")),
            "w:p" | "w:r" | "w:tab" | "w:cr" | "w:proofErr" | "w:tc" | "w:tr" => true,
            name if MARKS.contains(&name) => true,
            _ => t.within_properties(x, n),
        })
    }

    /// Whether it holds one end of a bookmark or a comment whose other end is outside.
    fn loose(&self, n: usize) -> bool {
        let mut open: BTreeSet<(String, String)> = BTreeSet::new();
        for x in self.doc.within(n) {
            let name = self.doc.name(x);
            if MARKS.contains(&name) {
                let key = (name.trim_end_matches("Start").trim_end_matches("End").to_string(), self.doc.attr(x, "w:id").unwrap_or_default());
                if !open.remove(&key) {
                    open.insert(key);
                }
            }
        }
        !open.is_empty()
    }

    // ---- empty paragraphs ----

    /// Takes a paragraph with nothing in it out, leaving the ends of bookmarks and comments where it was.
    fn take_out(&mut self, p: usize) -> Outcome<()> {
        let t = &self.doc;
        let no = || Err("It holds something else.".to_string());
        if !self.blank(p) {
            return no();
        }
        let ppr = t.child(p, "w:pPr");
        let held = ppr.map_or(false, |x| t.within(x).into_iter().any(|y| matches!(t.name(y), "w:sectPr" | "w:pageBreakBefore" | "w:ins" | "w:del" | "w:moveFrom" | "w:moveTo" | "w:pPrChange" | "w:framePr")));
        if held || !t.kids(p).all(|x| matches!(t.name(x), "w:pPr" | "w:r" | "w:proofErr") || MARKS.contains(&t.name(x))) {
            return no();
        }
        let Some(parent) = t.parent(p) else { return no() };
        let around: Vec<usize> = t.kids(parent).filter(|&x| !MARKS.contains(&t.name(x)) && t.name(x) != "w:proofErr").collect();
        let at = around.iter().position(|&x| x == p).unwrap_or(0);
        let name = |i: Option<usize>| i.and_then(|i| around.get(i)).map_or("", |&x| t.name(x));
        let (before, after) = (name(at.checked_sub(1)), name(Some(at + 1)));
        // A cell or a text box ends with a paragraph, two tables stay two, and nothing is left with nothing in it.
        let last = matches!(after, "" | "w:sectPr");
        if (last && before != "w:p") || (before == "w:tbl" && after == "w:tbl") {
            return no();
        }
        let marks: Vec<usize> = t.kids(p).filter(|&x| MARKS.contains(&t.name(x))).collect();
        marks.into_iter().for_each(|m| self.doc.move_before(m, p));
        self.doc.remove(p);
        Ok(())
    }

    /// How much of the page an empty paragraph takes up, in twentieths of a point.
    fn height(&self, node: usize) -> u32 {
        let (d, styles) = (&self.file.d, &self.file.styles);
        let ppr = d.element_children(node).find(|&x| d.local(x) == Some("ppr"));
        let style = styles.paragraph(style_id(d, ppr, "pstyle"));
        let mut own = WStyle::default();
        if let Some(pp) = ppr {
            para_props(d, pp, &mut own);
        }
        let size = styles.run_look(d, style, ppr.and_then(|pp| d.element_children(pp).find(|&x| d.local(x) == Some("rpr")))).size.unwrap_or(20);
        // Most fonts' lines are a little higher than their letters' size.
        let one = size * 23 / 2;
        let line = match styles.said(&own, style, |s| s.line.clone()) {
            Some((n, rule)) if rule == "exact" => n,
            Some((n, rule)) if rule == "atLeast" => n.max(one),
            Some((n, _)) => one * n / 240,
            None => one,
        };
        let space = |k: fn(&WStyle) -> Option<u32>, auto: fn(&WStyle) -> Option<bool>| if styles.said(&own, style, auto).unwrap_or(false) { 0 } else { styles.said(&own, style, k).unwrap_or(0) };
        line + space(|s| s.before, |s| s.before_auto) + space(|s| s.after, |s| s.after_auto)
    }

    /// Gives a paragraph more space above (`w:before`) or below (`w:after`) than it has.
    fn add_space(&mut self, q: usize, side: &str, space: u32) {
        let s = self.paragraph_property(q, "w:spacing");
        let style = self.doc.child(q, "w:pPr").and_then(|pp| self.doc.child(pp, "w:pStyle")).and_then(|x| self.doc.attr(x, "w:val"));
        let styles = &self.file.styles;
        let (style, none) = (styles.paragraph(style.as_deref()), WStyle::default());
        let auto = styles.said(&none, style, |x| if side == "w:after" { x.after_auto } else { x.before_auto }).unwrap_or(false);
        let close = styles.said(&none, style, |x| x.close).unwrap_or(false) || self.doc.child(q, "w:pPr").and_then(|pp| self.doc.child(pp, "w:contextualSpacing")).is_some();
        let own = self.doc.attr(s, side).and_then(|v| v.parse::<u32>().ok());
        // The space the paragraph had, and that of the empty ones. Word allows 1,584 points at most.
        let old = own.or_else(|| styles.said(&none, style, |x| if side == "w:after" { x.after } else { x.before }).filter(|_| !auto)).unwrap_or(0);
        self.doc.set_attr(s, side, &(old + space).min(31_680).to_string());
        self.doc.drop_attr(s, &format!("{side}Lines"));
        self.doc.drop_attr(s, &format!("{side}Autospacing"));
        if auto {
            self.doc.set_attr(s, &format!("{side}Autospacing"), "0");
        }
        if close {
            let c = self.paragraph_property(q, "w:contextualSpacing");
            self.doc.set_attr(c, "w:val", "0");
        }
    }

    fn spacing(&mut self, empty: &[usize]) -> Outcome<String> {
        let set: BTreeSet<usize> = empty.iter().copied().collect();
        let back = self.back();
        let mut taken = 0;
        let mut i = 0;
        // Runs of empty paragraphs, one at a time.
        while i < empty.len() {
            let p = empty[i];
            i += 1;
            if !self.doc.here(p) {
                continue;
            }
            let Some(parent) = self.doc.parent(p) else { continue };
            let around: Vec<usize> = self.doc.kids(parent).filter(|&x| matches!(self.doc.name(x), "w:p" | "w:tbl" | "w:sdt" | "w:sectPr")).collect();
            let from = around.iter().position(|&x| x == p).unwrap_or(0);
            let run: Vec<usize> = around[from..].iter().copied().take_while(|x| set.contains(x)).collect();
            let before = from.checked_sub(1).map(|k| around[k]).filter(|&x| self.doc.name(x) == "w:p");
            let after = around.get(from + run.len()).copied().filter(|&x| self.doc.name(x) == "w:p");
            let mut space = 0;
            for &q in &run {
                if self.take_out(q).is_ok() {
                    taken += 1;
                    space += back.get(&q).map_or(276, |&x| self.height(x));
                }
            }
            if space == 0 {
                continue;
            }
            let place = before.map(|q| (q, "w:after")).or(after.map(|q| (q, "w:before")));
            if let Some((q, side)) = place {
                self.add_space(q, side, space);
            }
        }
        if taken == 0 {
            return Err("The empty paragraphs hold something else, such as a tracked change; take them out in Word.".into());
        }
        Ok(format!("Take out {taken} empty paragraph{}, and put the same space on the paragraph before.", if taken == 1 { "" } else { "s" }))
    }

    // ---- the other parts ----

    fn set_title(&mut self, title: &str) -> Outcome<()> {
        let path = "docProps/core.xml";
        if !self.zip.has(path) && !self.parts.contains_key(path) {
            if rel_target(&self.zip, "_rels/.rels", "", "/core-properties").is_some() {
                return Err("Its properties are kept in an unusual place; write the title in Word.".into());
            }
            let xml = "<cp:coreProperties xmlns:cp=\"http://schemas.openxmlformats.org/package/2006/metadata/core-properties\" xmlns:dc=\"http://purl.org/dc/elements/1.1/\"></cp:coreProperties>";
            self.add_part(path, xml, "application/vnd.openxmlformats-package.core-properties+xml", "_rels/.rels", path, "http://schemas.openxmlformats.org/package/2006/relationships/metadata/core-properties")?;
        }
        let t = self.part_to_change(path)?;
        let root = t.root();
        let n = match t.child(root, "dc:title") {
            Some(n) => n,
            None if t.attr(root, "xmlns:dc").is_some() => t.insert(root, None, "<dc:title/>"),
            None => t.insert(root, None, "<dc:title xmlns:dc=\"http://purl.org/dc/elements/1.1/\"/>"),
        };
        t.set_text(n, title);
        Ok(())
    }

    /// Sets the language new text and unmarked text has. With `old`, text marked as being in that language changes too.
    fn set_language(&mut self, lang: &str, old: Option<&str>) -> Outcome<()> {
        let t = self.styles()?;
        let root = t.root();
        let defaults = t.child(root, "w:docDefaults").unwrap_or_else(|| {
            let first = t.kids(root).next();
            t.insert(root, first, "<w:docDefaults/>")
        });
        let r = t.ensure(defaults, "w:rPrDefault", &["w:rPrDefault", "w:pPrDefault"]);
        let rpr = t.ensure(r, "w:rPr", &[]);
        let l = t.ensure(rpr, "w:lang", RPR);
        t.set_attr(l, "w:val", lang);
        let Some(old) = old else { return Ok(()) };
        let first = |l: &str| l.split('-').next().unwrap_or("").to_ascii_lowercase();
        let change = |t: &mut Tree| {
            for l in t.all("w:lang") {
                if t.attr(l, "w:val").map_or(false, |v| first(&v) == first(old)) {
                    t.set_attr(l, "w:val", lang);
                }
            }
        };
        change(t);
        change(&mut self.doc);
        Ok(())
    }

    /// Another part, read so that it can be changed.
    fn part_to_change(&mut self, path: &str) -> Outcome<&mut Tree> {
        if !self.parts.contains_key(path) {
            let t = part(&self.zip, path)?;
            self.parts.insert(path.to_string(), t);
        }
        self.changed.insert(path.to_string());
        Ok(self.parts.get_mut(path).expect("it was just put there"))
    }

    /// Adds a part, with its kind and a relationship to it.
    fn add_part(&mut self, path: &str, xml: &str, kind: &str, rels: &str, target: &str, relation: &str) -> Outcome<()> {
        let head = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n";
        if !self.zip.has(rels) && !self.parts.contains_key(rels) {
            self.parts.insert(rels.to_string(), Tree::parse(&format!("{head}<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\"></Relationships>"))?);
        }
        let t = self.part_to_change("[Content_Types].xml")?;
        // A prefix on the list's own name would be needed on what is put in it.
        if t.name(t.root()) != "Types" {
            return Err("Its list of parts is written in an unusual way.".into());
        }
        let name = format!("/{path}");
        if !t.all("Override").into_iter().any(|o| t.attr(o, "PartName").map_or(false, |p| p.eq_ignore_ascii_case(&name))) {
            t.insert(t.root(), None, &format!("<Override PartName=\"{}\" ContentType=\"{kind}\"/>", escape(&name, true)));
        }
        let t = self.part_to_change(rels)?;
        if t.name(t.root()) != "Relationships" {
            return Err("Its list of relationships is written in an unusual way.".into());
        }
        let ids: BTreeSet<String> = t.all("Relationship").into_iter().filter_map(|r| t.attr(r, "Id")).collect();
        let id = (1..).map(|i| format!("rIdA11y{i}")).find(|i| !ids.contains(i)).expect("there is always another number");
        t.insert(t.root(), None, &format!("<Relationship Id=\"{id}\" Type=\"{relation}\" Target=\"{target}\"/>"));
        self.parts.insert(path.to_string(), Tree::parse(&format!("{head}{xml}"))?);
        self.changed.insert(path.to_string());
        Ok(())
    }

    /// The new file. A part whose text did not change keeps its packed bytes.
    fn write(&self) -> Outcome<Vec<u8>> {
        let mut out = BTreeMap::new();
        let parts = self.changed.iter().filter_map(|p| Some((p.as_str(), self.parts.get(p)?))).chain([(self.file.main.as_str(), &self.doc)]);
        for (path, tree) in parts {
            let new = tree.write();
            let old = self.zip.read(path).unwrap_or_default();
            // The mark some programs put at the start of a file, left as it was.
            let mark: &[u8] = if old.starts_with(b"\xEF\xBB\xBF") { b"\xEF\xBB\xBF" } else { b"" };
            let new = [mark, new.as_bytes()].concat();
            if new != old {
                out.insert(path.to_string(), new);
            }
        }
        if out.is_empty() { Ok(self.bytes.to_vec()) } else { self.zip.with_changed(&out) }
    }
}

impl Tree {
    /// Whether `x` is a property, or in one, of something in `top`.
    fn within_properties(&self, x: usize, top: usize) -> bool {
        let mut n = x;
        loop {
            if matches!(self.name(n), "w:pPr" | "w:rPr" | "w:tcPr" | "w:trPr" | "w:tblPrEx") {
                return true;
            }
            match self.parent(n) {
                Some(p) if n != top => n = p,
                _ => return false,
            }
        }
    }
}

/// A part as a tree. Only UTF-8 is changed, which is what Word writes.
fn part(zip: &Zip, path: &str) -> Outcome<Tree> {
    let bytes = zip.read(path)?;
    let text = std::str::from_utf8(bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(&bytes)).map_err(|_| format!("{path} is not written in UTF-8"))?;
    Tree::parse(text).map_err(|e| format!("{path} is not well formed: {e}"))
}

fn known_language(name: &str) -> Option<&'static str> {
    ["English", "Spanish", "French", "German", "Italian", "Portuguese"].into_iter().find(|n| *n == name)
}

fn language(tag: &str) -> Outcome<String> {
    if lang_tag_ok(tag) { Ok(tag.to_string()) } else { Err(format!("\"{tag}\" is not a language tag; write one such as en-US.")) }
}

fn level(answer: &str) -> Outcome<u8> {
    answer.parse().ok().filter(|l| (1..=6).contains(l)).ok_or_else(|| "A heading's level is a number from 1 to 6.".into())
}

fn rgb(v: &str) -> Option<Rgb> {
    let v = v.trim();
    let digits = v.strip_prefix('#').unwrap_or(v);
    (digits.len() == 6 && digits.chars().all(|c| c.is_ascii_hexdigit())).then(|| parse_css_color(&format!("#{digits}")))?.map(|c| c.rgb)
}

/// The nearest darker (or, on a dark background, lighter) shade of a colour that reaches the ratio.
fn readable(fg: Rgb, bg: Rgb, min: f64) -> Rgb {
    let end: Rgb = if ratio([0, 0, 0], bg) >= ratio([255, 255, 255], bg) { [0, 0, 0] } else { [255, 255, 255] };
    let mix = |k: u32| -> Rgb { std::array::from_fn(|i| ((fg[i] as u32 * (100 - k) + end[i] as u32 * k + 50) / 100) as u8) };
    (0..=100).map(mix).find(|&c| ratio(c, bg) >= min).unwrap_or(end)
}

/// Adds a paragraph style on top of the file's Normal, and gives its id.
fn add_style(t: &mut Tree, id: &str, name: &str, priority: u32, look: &str) -> String {
    let styles = t.all("w:style");
    let normal = styles.iter().find(|&&s| t.attr(s, "w:type").as_deref() == Some("paragraph") && matches!(t.attr(s, "w:default").as_deref(), Some("1" | "true"))).and_then(|&s| t.attr(s, "w:styleId"));
    let ids: BTreeSet<String> = styles.iter().filter_map(|&s| t.attr(s, "w:styleId")).collect();
    let mut id = id.to_string();
    while ids.contains(&id) {
        id.push('0');
    }
    let based = normal.map_or(String::new(), |n| format!("<w:basedOn w:val=\"{0}\"/><w:next w:val=\"{0}\"/>", escape(&n, true)));
    t.insert(t.root(), None, &format!("<w:style w:type=\"paragraph\" w:styleId=\"{id}\"><w:name w:val=\"{name}\"/>{based}<w:uiPriority w:val=\"{priority}\"/><w:qFormat/>{look}</w:style>"));
    id
}
