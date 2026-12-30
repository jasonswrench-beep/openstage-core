//! Each repair of a presentation takes its finding away and changes nothing else (`specs/a11y/REPAIRS.md`).

use openstage_a11y::repair::{offers, repair, Ask, Choice, Offer, Repaired, Tier};
use openstage_a11y::zip::Zip;
use openstage_a11y::{check_bytes, Report};
use std::collections::{BTreeMap, BTreeSet};

const PROBLEMS: &[&str] = &["pptx-problems", "pptx-look-problems"];
const ONE: &str = "ppt/slides/slide1.xml";

fn case(id: &str) -> Vec<u8> {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testsets/a11y/cases").join(id);
    std::fs::read(dir.join(if id.contains("problems") { "problems.pptx" } else { "clean.pptx" })).unwrap()
}

/// The clean case with other shapes on its first slide, and more parts.
fn made(shapes: &str, more: &[(&str, String)]) -> Vec<u8> {
    let base = case("pptx-look-clean");
    let old = text(&base, ONE);
    let (start, end) = (old.find("<p:sp>").unwrap(), old.find("</p:spTree>").unwrap());
    let mut parts = BTreeMap::from([(ONE.to_string(), format!("{}{shapes}{}", &old[..start], &old[end..]).into_bytes())]);
    parts.extend(more.iter().map(|(n, t)| (n.to_string(), t.clone().into_bytes())));
    Zip::open(&base).unwrap().with_changed(&parts).unwrap()
}

/// A text box. Its place is left, top, width and height in tenths of an inch.
fn text_box(id: u32, at: [i64; 4], paragraphs: &str) -> String {
    let [x, y, w, h] = at.map(|v| v * 91_440);
    format!("<p:sp><p:nvSpPr><p:cNvPr id=\"{id}\" name=\"Box {id}\"/><p:cNvSpPr txBox=\"1\"/><p:nvPr/></p:nvSpPr><p:spPr><a:xfrm><a:off x=\"{x}\" y=\"{y}\"/><a:ext cx=\"{w}\" cy=\"{h}\"/></a:xfrm><a:prstGeom prst=\"rect\"/></p:spPr><p:txBody><a:bodyPr/><a:lstStyle/>{paragraphs}</p:txBody></p:sp>")
}

fn title_box(id: u32, words: &str) -> String {
    format!("<p:sp><p:nvSpPr><p:cNvPr id=\"{id}\" name=\"Title {id}\"/><p:cNvSpPr/><p:nvPr><p:ph type=\"title\"/></p:nvPr></p:nvSpPr><p:spPr/><p:txBody><a:bodyPr/><a:lstStyle/>{words}</p:txBody></p:sp>")
}

fn p(text: &str, size: u32) -> String {
    format!("<a:p><a:r><a:rPr lang=\"en-US\" sz=\"{size}\"/><a:t>{text}</a:t></a:r></a:p>")
}

fn text(bytes: &[u8], part: &str) -> String {
    String::from_utf8(Zip::open(bytes).unwrap().read(part).unwrap()).unwrap()
}

fn all(bytes: &[u8]) -> Vec<Offer> {
    offers("test file.pptx", bytes, &Default::default()).unwrap().offers
}

fn the<'o>(offers: &'o [Offer], rule: &str) -> &'o Offer {
    offers.iter().find(|o| o.rule == rule).unwrap_or_else(|| panic!("no {rule}: {offers:?}"))
}

fn answer(o: &Offer) -> Choice {
    match (&o.suggestion, o.ask) {
        (Some(_), _) | (None, Ask::Nothing) => Choice::accept(&o.id),
        (None, Ask::Language) => Choice::answer(&o.id, "en-US"),
        _ => Choice::answer(&o.id, &format!("Words for {} & \"more\"", o.rule)),
    }
}

fn fix(bytes: &[u8], choices: &[Choice], automatic: bool) -> Repaired {
    let r = repair("test file.pptx", bytes, choices, automatic, &Default::default()).unwrap();
    assert_eq!(check_bytes("test file.pptx", &r.bytes, &Default::default()).unwrap(), r.after);
    r
}

fn rules(r: &Report) -> Vec<&str> {
    r.findings.iter().map(|f| f.rule.as_str()).collect()
}

/// The names of the tags, and `#` for words, that are in one text and not in the other.
fn touched(old: &str, new: &str) -> BTreeSet<String> {
    let pieces = |s: &str| {
        let mut m: BTreeMap<String, i32> = BTreeMap::new();
        for part in s.split_inclusive('>') {
            let (words, tag) = part.split_at(part.find('<').unwrap_or(part.len()));
            for x in [words, tag].into_iter().filter(|x| !x.is_empty()) {
                *m.entry(x.to_string()).or_insert(0) += 1;
            }
        }
        m
    };
    let (a, b) = (pieces(old), pieces(new));
    let names = a.keys().chain(b.keys()).filter(|k| a.get(*k) != b.get(*k));
    names.map(|x| if x.starts_with('<') { x.trim_start_matches(['<', '/']).split([' ', '/', '>']).next().unwrap().to_string() } else { "#".into() }).collect()
}

/// What a repair may touch on a slide.
fn may_touch(rule: &str) -> &'static [&'static str] {
    match rule {
        "page-title" => &[],
        "lang-mismatch" => &["a:rPr", "a:endParaRPr", "a:defRPr"],
        "slide-title" => &["#", "p:sp", "p:nvSpPr", "p:cNvPr", "p:cNvSpPr", "a:spLocks", "p:nvPr", "p:ph", "p:spPr", "a:xfrm", "a:off", "a:ext", "p:txBody", "a:bodyPr", "a:normAutofit", "a:lstStyle", "a:p", "a:r", "a:rPr", "a:solidFill", "a:srgbClr", "a:t"],
        "slide-title-same" => &["#"],
        "slide-transition" => &["p:transition", "p:fade"],
        "alt-missing" | "alt-weak" => &["p:cNvPr"],
        "contrast-text" => &["a:rPr", "a:solidFill", "a:srgbClr", "a:schemeClr", "a:lumMod", "a:lumOff"],
        "table-headers" => &["a:tblPr"],
        "list-unmarked" => &["#", "a:pPr", "a:buFont", "a:buAutoNum", "a:buChar"],
        "link-vague" | "link-address" => &["#"],
        "text-small" => &["a:rPr"],
        r => panic!("no list for {r}"),
    }
}

#[test]
fn each_repair_takes_its_finding_away_and_touches_nothing_else() {
    let mut tried = BTreeSet::new();
    for id in PROBLEMS {
        let bytes = case(id);
        let found = offers("test file.pptx", &bytes, &Default::default()).unwrap();
        assert_eq!(found.offers.len(), found.report.findings.len());
        for o in found.offers.iter().filter(|o| o.tier != Tier::ByHand) {
            let r = fix(&bytes, &[answer(o)], false);
            assert_eq!((r.done.len(), &r.skipped[..]), (1, &[][..]), "{id} {}", o.id);
            let count = |r: &Report| r.findings.iter().filter(|f| f.rule == o.rule).count();
            assert_eq!(count(&r.after), count(&found.report) - 1, "{id} {}", o.id);
            let (a, b) = (Zip::open(&bytes).unwrap(), Zip::open(&r.bytes).unwrap());
            let may = ["docProps/core.xml", "[Content_Types].xml", "_rels/.rels", "ppt/presentation.xml"];
            for n in a.names().iter().filter(|n| !may.contains(&n.as_str())) {
                if n.starts_with("ppt/slides/slide") {
                    let names = touched(&text(&bytes, n), &text(&r.bytes, n));
                    assert!(names.iter().all(|x| may_touch(&o.rule).contains(&x.as_str())), "{id} {}: {names:?}", o.id);
                } else {
                    assert_eq!(a.read(n).unwrap(), b.read(n).unwrap(), "{id} {n}");
                }
            }
            tried.insert(o.rule.clone());
        }
    }
    let every = ["alt-missing", "contrast-text", "lang-mismatch", "link-address", "link-vague", "list-unmarked", "slide-title", "slide-title-same", "slide-transition", "table-headers", "text-small"];
    assert_eq!(tried.iter().map(String::as_str).filter(|r| *r != "page-title").collect::<Vec<_>>(), every);
}

#[test]
fn all_repairs_together() {
    for id in PROBLEMS {
        let bytes = case(id);
        let found = all(&bytes);
        let hands: Vec<&str> = found.iter().filter(|o| o.tier == Tier::ByHand).map(|o| o.rule.as_str()).collect();
        let choices: Vec<Choice> = found.iter().filter(|o| o.tier != Tier::ByHand).map(answer).collect();
        let r = fix(&bytes, &choices, true);
        assert!(r.skipped.is_empty(), "{id}: {:?}", r.skipped);
        assert_eq!(rules(&r.after), hands, "{id}");
        assert_eq!(fix(&bytes, &choices, true).bytes, r.bytes);
        assert_eq!(fix(&bytes, &[], false).bytes, bytes);
    }
}

#[test]
fn the_line_at_the_top_becomes_the_title_and_keeps_its_look() {
    let body = text_box(8, [10, 30, 60, 20], &p("Some words about it", 2000));
    let bytes = made(&[body, title_box(4, "<a:p><a:endParaRPr lang=\"en-US\"/></a:p>"), text_box(9, [10, 4, 60, 8], &p("What is listening?", 3600))].concat(), &[]);
    let found = all(&bytes);
    let o = the(&found, "slide-title");
    assert_eq!((o.tier, o.suggestion.as_deref()), (Tier::Guided, Some("What is listening?")));
    let r = fix(&bytes, &[Choice::accept(&o.id)], false);
    let xml = text(&r.bytes, ONE);
    // The empty title box is gone, and the title is read first.
    assert!(!xml.contains("id=\"4\"") && xml.find("What is").unwrap() < xml.find("Some words").unwrap(), "{xml}");
    assert_eq!(xml.matches("<p:ph type=\"title\"/>").count(), 1);
    assert!(!rules(&r.after).contains(&"slide-title"));
    // Its size, and what the layout's title box would have changed, are its own.
    assert!(xml.contains("sz=\"3600\"") && xml.contains("<a:off x=\"914400\" y=\"365760\"/>"), "{xml}");
    // Other words take the place of the line's.
    let xml = text(&fix(&bytes, &[Choice::answer(&o.id, "Listening")], false).bytes, ONE);
    assert!(xml.contains("<a:t>Listening</a:t>") && !xml.contains("What is"));
}

#[test]
fn a_line_that_is_not_a_title_is_not_taken_for_one() {
    let small = [text_box(8, [10, 4, 60, 8], &p("Not larger than the rest", 2000)), text_box(9, [10, 30, 60, 20], &p("Some words about it", 2000))].concat();
    let low = [text_box(8, [10, 40, 60, 8], &p("Too far down", 3600))].concat();
    let sentence = text_box(8, [10, 4, 60, 8], &p("This is a sentence.", 3600));
    for shapes in [small, low, sentence] {
        let bytes = made(&shapes, &[]);
        let found = all(&bytes);
        let o = the(&found, "slide-title");
        assert_eq!((o.tier, &o.suggestion), (Tier::Manual, &None), "{shapes}");
        // The title goes above the slide, and nothing on it changes.
        let r = fix(&bytes, &[Choice::answer(&o.id, "Three models")], false);
        let xml = text(&r.bytes, ONE);
        assert!(xml.contains("y=\"-548640\"") && xml.contains(&shapes), "{xml}");
        assert!(rules(&r.after).iter().all(|x| *x != "slide-title" && *x != "contrast-text"));
    }
}

#[test]
fn a_shape_on_a_layout_with_a_filled_title_box_needs_a_fill_of_its_own() {
    let layout = "ppt/slideLayouts/slideLayout1.xml";
    let ns = "xmlns:a=\"http://schemas.openxmlformats.org/drawingml/2006/main\" xmlns:p=\"http://schemas.openxmlformats.org/presentationml/2006/main\"";
    let filled = format!("<p:sldLayout {ns}><p:cSld><p:spTree>{}</p:spTree></p:cSld></p:sldLayout>", title_box(2, "<a:p/>").replace("<p:spPr/>", "<p:spPr><a:noFill/></p:spPr>"));
    let style = "</p:spPr><p:style><a:lnRef idx=\"0\"/><a:fillRef idx=\"1\"/><a:effectRef idx=\"0\"/><a:fontRef idx=\"minor\"/></p:style>";
    let line = |own: &str| text_box(5, [5, 4, 60, 8], &p("Group roles", 3200)).replace("</p:spPr>", &format!("{own}{style}"));
    let suggests = |own: &str| the(&all(&made(&line(own), &[(layout, filled.clone())])), "slide-title").suggestion.clone();
    assert_eq!(suggests("<a:noFill/>").as_deref(), Some("Group roles"));
    assert_eq!(suggests(""), None, "it would lose the fill its style gives it");
}

#[test]
fn an_empty_title_box_is_used_where_it_stands_or_moved_out_of_sight() {
    let empty = title_box(4, "<a:p><a:endParaRPr lang=\"en-US\"/></a:p>");
    let below = text_box(8, [10, 60, 60, 8], &p("Words far below.", 2000));
    let place = "<p:spPr><a:xfrm><a:off x=\"0\" y=\"0\"/><a:ext cx=\"9000000\" cy=\"900000\"/></a:xfrm></p:spPr>";
    let free = made(&[empty.replace("<p:spPr/>", place), below.clone()].concat(), &[]);
    let id = the(&all(&free), "slide-title").id.clone();
    let xml = text(&fix(&free, &[Choice::answer(&id, "Results")], false).bytes, ONE);
    assert!(xml.contains("<a:r><a:rPr lang=\"en-US\"/><a:t>Results</a:t></a:r>") && xml.contains(place), "{xml}");
    let over = text_box(9, [5, 5, 60, 30], &p("Long words that lie over the title box, all of them.", 2000));
    let taken = made(&[empty.replace("<p:spPr/>", place), over].concat(), &[]);
    let xml = text(&fix(&taken, &[Choice::answer(&id, "Results")], false).bytes, ONE);
    assert!(xml.contains("y=\"-548640\"") && xml.matches("type=\"title\"").count() == 1, "{xml}");
}

#[test]
fn a_title_used_twice_waits_for_the_author() {
    let bytes = case("pptx-look-problems");
    let xml = text(&bytes, "ppt/slides/slide3.xml").replace(">Fin<", ">IMPRIMIR<");
    let bytes = Zip::open(&bytes).unwrap().with_changed(&BTreeMap::from([("ppt/slides/slide3.xml".to_string(), xml.into_bytes())])).unwrap();
    let found = all(&bytes);
    let same: Vec<&Offer> = found.iter().filter(|o| o.rule == "slide-title-same").collect();
    assert_eq!(same.len(), 2);
    for o in &same {
        assert!(o.suggestion.is_none() && o.tier == Tier::Manual && o.action.contains("Slides 1, 2 and 3 have this title."), "{o:?}");
    }
    // Accepting everything, or saying nothing, leaves the titles as they are.
    let r = fix(&bytes, &[Choice::accept(&same[0].id)], true);
    assert_eq!(rules(&r.after).iter().filter(|r| **r == "slide-title-same").count(), 2);
    assert!(!text(&r.bytes, "ppt/slides/slide3.xml").contains("(2)"));
    let r = fix(&bytes, &[Choice::answer(&same[0].id, "Printing at home"), Choice::answer(&same[1].id, "Printing in the library")], false);
    assert!(!rules(&r.after).contains(&"slide-title-same"));
}

fn ids(xml: &str) -> Vec<&str> {
    xml.split("<p:cNvPr id=\"").skip(2).map(|s| s.split('"').next().unwrap()).collect()
}

#[test]
fn the_title_is_read_first_when_that_hides_nothing() {
    let title = title_box(4, &p("Results", 4000)).replace("<p:spPr/>", "<p:spPr><a:xfrm><a:off x=\"914400\" y=\"300000\"/><a:ext cx=\"6000000\" cy=\"800000\"/></a:xfrm></p:spPr>");
    let below = text_box(8, [10, 30, 60, 20], &p("Words below the title.", 2000));
    let bytes = made(&[below.clone(), title.clone()].concat(), &[]);
    let found = all(&bytes);
    assert_eq!(the(&found, "slide-order").tier, Tier::Automatic);
    let r = fix(&bytes, &[], true);
    assert!(!rules(&r.after).contains(&"slide-order"));
    let new = text(&r.bytes, ONE);
    assert_eq!(ids(&new), ["4", "8"]);
    assert!(new.contains(&title) && new.contains(&below), "they only change places");

    // Moved to the front of the order, the title would be under this one.
    let over = text_box(8, [5, 2, 60, 20], &p("Words in a filled box.", 2000)).replace("<a:prstGeom prst=\"rect\"/>", "<a:prstGeom prst=\"rect\"/><a:solidFill><a:srgbClr val=\"FFFFFF\"/></a:solidFill>");
    let bytes = made(&[over, title].concat(), &[]);
    let o = the(&all(&bytes), "slide-order").clone();
    assert_eq!(o.tier, Tier::ByHand);
    let r = fix(&bytes, &[Choice::accept(&o.id)], true);
    assert_eq!(ids(&text(&r.bytes, ONE)), ["8", "4"]);
}

#[test]
fn a_line_made_a_title_is_read_first_too() {
    let line = text_box(9, [10, 3, 60, 7], &p("What we found", 3200));
    let words = text_box(8, [10, 30, 60, 20], &p("Words below the title.", 2000));
    let bytes = made(&[words, line].concat(), &[]);
    let o = the(&all(&bytes), "slide-title").clone();
    let r = fix(&bytes, &[Choice::accept(&o.id)], false);
    assert!(!rules(&r.after).iter().any(|r| matches!(*r, "slide-title" | "slide-order")), "{:?}", r.after.findings);
    assert_eq!(ids(&text(&r.bytes, ONE)), ["9", "8"]);
}

#[test]
fn what_stands_above_is_read_before() {
    let title = title_box(4, &p("Results", 4000));
    let (low, high) = (text_box(8, [10, 50, 60, 15], &p("The lower words.", 2000)), text_box(9, [10, 30, 60, 15], &p("The upper words.", 2000)));
    let bytes = made(&[title.clone(), low.clone(), high.clone()].concat(), &[]);
    let o = the(&all(&bytes), "slide-order").clone();
    assert_eq!(o.tier, Tier::Guided, "it is asked, not done");
    let r = fix(&bytes, &[Choice::accept(&o.id)], false);
    assert!(!rules(&r.after).contains(&"slide-order"));
    assert_eq!(ids(&text(&r.bytes, ONE)), ["4", "9", "8"]);
    // Side by side, either may come first.
    let beside = made(&[title, text_box(8, [50, 30, 40, 30], &p("On the right.", 2000)), text_box(9, [5, 30, 40, 30], &p("On the left.", 2000))].concat(), &[]);
    assert!(!all(&beside).iter().any(|o| o.rule == "slide-order"));
}

/// A picture of one colour on its left half and another on its right.
fn halves(left: [u8; 3], right: [u8; 3]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut e = png::Encoder::new(&mut out, 80, 60);
    e.set_color(png::ColorType::Rgb);
    let pixels: Vec<u8> = (0..80 * 60).flat_map(|i| if i % 80 < 40 { left } else { right }).collect();
    e.write_header().unwrap().write_image_data(&pixels).unwrap();
    out
}

/// One slide with words in this colour over a picture.
fn over_picture(colour: &str, picture: Vec<u8>, how: &str) -> Vec<u8> {
    let words = p("Large words over a picture", 3200).replace("sz=\"3200\"/>", &format!("sz=\"3200\"><a:solidFill><a:srgbClr val=\"{colour}\"/></a:solidFill></a:rPr>"));
    let bytes = made(&[title_box(4, &p("Pictures", 4000)), text_box(8, [5, 30, 85, 20], &words)].concat(), &[]);
    let rels = "ppt/slides/_rels/slide1.xml.rels";
    let back = format!("<p:bg><p:bgPr><a:blipFill><a:blip r:embed=\"rId77\"/>{how}</a:blipFill><a:effectLst/></p:bgPr></p:bg><p:spTree>");
    let xml = text(&bytes, ONE).replace("<p:spTree>", &back);
    let link = "<Relationship Id=\"rId77\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/image\" Target=\"../media/back.png\"/></Relationships>";
    let new = text(&bytes, rels).replace("</Relationships>", link);
    let main = "ppt/presentation.xml";
    let sized = text(&bytes, main).replace("</p:sldIdLst>", "</p:sldIdLst><p:sldSz cx=\"9144000\" cy=\"6858000\"/>");
    Zip::open(&bytes).unwrap().with_changed(&BTreeMap::from([(main.to_string(), sized.into_bytes()), (ONE.to_string(), xml.into_bytes()), (rels.to_string(), new.into_bytes()), ("ppt/media/back.png".to_string(), picture)])).unwrap()
}

#[test]
fn words_over_a_picture_get_a_colour_that_can_be_read_on_all_of_it() {
    for how in ["<a:stretch><a:fillRect/></a:stretch>", "<a:tile tx=\"0\" ty=\"0\" sx=\"100000\" sy=\"100000\" flip=\"none\" algn=\"tl\"/>"] {
        let bytes = over_picture("4F81BD", halves([0xA9, 0xDC, 0xE0], [0xC0, 0xE8, 0xEC]), how);
        let found = all(&bytes);
        let o = the(&found, "contrast-text");
        assert_eq!(o.tier, Tier::Guided);
        let r = fix(&bytes, &[Choice::accept(&o.id)], false);
        assert!(!rules(&r.after).contains(&"contrast-text"), "{how}");
        // Dark words on the same picture are left alone.
        assert!(!all(&over_picture("1F3864", halves([0xA9, 0xDC, 0xE0], [0xC0, 0xE8, 0xEC]), how)).iter().any(|o| o.rule == "contrast-text"));
    }
    // The blue words can be read on black and on white. The black title can be read on white only, and gets a grey.
    let bytes = over_picture("4F81BD", halves([0; 3], [255; 3]), "<a:stretch><a:fillRect/></a:stretch>");
    let found = all(&bytes);
    let o: Vec<&Offer> = found.iter().filter(|o| o.rule == "contrast-text").collect();
    assert!(o.len() == 1 && o[0].id.ends_with("#id=4"), "{o:?}");
    assert!(!rules(&fix(&bytes, &[Choice::accept(&o[0].id)], false).after).contains(&"contrast-text"));
    // A colour of the person's own is held to both ends too.
    let r = fix(&bytes, &[Choice::answer(&o[0].id, "#FFFFFF")], false);
    assert!(r.bytes == bytes && r.skipped.len() == 1);
}

#[test]
fn numbered_lines_in_boxes_of_their_own_are_one_list() {
    let title = title_box(4, &p("Steps", 4000));
    let line = |id: u32, y: i64, words: &str| text_box(id, [10, y, 70, 8], &p(words, 2000));
    let two = [title.replace("Steps", "More steps"), line(8, 20, "3) Send it"), line(9, 35, "4) Wait")].concat();
    let base = made(&[title, line(8, 20, "1) Fill in the form"), line(9, 35, "2) Sign it")].concat(), &[]);
    let part = "ppt/slides/slide2.xml";
    let old = text(&base, part);
    let xml = format!("{}{two}{}", &old[..old.find("<p:sp>").unwrap()], &old[old.find("</p:spTree>").unwrap()..]);
    let bytes = Zip::open(&base).unwrap().with_changed(&BTreeMap::from([(part.to_string(), xml.into_bytes())])).unwrap();
    let found = all(&bytes);
    let lists: Vec<Choice> = found.iter().filter(|o| o.rule == "list-unmarked").map(|o| Choice::accept(&o.id)).collect();
    assert_eq!(lists.len(), 2, "one for each slide");
    let r = fix(&bytes, &lists, false);
    assert!(!rules(&r.after).contains(&"list-unmarked"));
    let starts = |part: &str| text(&r.bytes, part).split("<a:buAutoNum ").skip(1).map(|s| s.split("/>").next().unwrap().to_string()).collect::<Vec<_>>();
    assert_eq!(starts(ONE), ["type=\"arabicParenR\"", "type=\"arabicParenR\" startAt=\"2\""]);
    assert_eq!(starts(part), ["type=\"arabicParenR\" startAt=\"3\"", "type=\"arabicParenR\" startAt=\"4\""]);
    assert!(text(&r.bytes, part).contains("<a:t>Send it</a:t>"));
}

#[test]
fn a_list_keeps_its_numbers() {
    // A text box looks the same at its first two levels, so the list can have both.
    let master = "ppt/slideMasters/slideMaster1.xml";
    let old = text(&case("pptx-look-clean"), master);
    let other = &old[old.find("<p:otherStyle>").unwrap() + 14..old.find("</p:otherStyle>").unwrap()];
    let levels = old.replace(&format!("{other}</p:otherStyle>"), &format!("{other}{}</p:otherStyle>", other.replace("a:lvl1pPr>", "a:lvl2pPr>")));
    let lines = ["I. One", "A. Under one", "B. Also under one", "II. Two", "", "III. Three"].map(|l| if l.is_empty() { "<a:p/>".to_string() } else { p(l, 2000) }).concat();
    let split = "<a:p><a:pPr algn=\"l\"><a:buNone/></a:pPr><a:r><a:rPr b=\"1\"/><a:t>•</a:t></a:r><a:r><a:t>\tBold mark</a:t></a:r></a:p><a:p><a:r><a:t>• Plain</a:t></a:r></a:p>";
    let bytes = made(&[title_box(4, &p("Lists", 4000)), text_box(8, [10, 20, 60, 20], &lines), text_box(9, [10, 50, 60, 20], split)].concat(), &[(master, levels)]);
    let found = all(&bytes);
    let lists: Vec<Choice> = found.iter().filter(|o| o.rule == "list-unmarked").map(answer).collect();
    assert_eq!(lists.len(), 2);
    let r = fix(&bytes, &lists, false);
    assert!(!rules(&r.after).contains(&"list-unmarked"));
    let xml = text(&r.bytes, ONE);
    let kinds: Vec<&str> = xml.split("<a:buAutoNum type=\"").skip(1).map(|s| s.split("/>").next().unwrap()).collect();
    assert_eq!(kinds, ["romanUcPeriod\"", "alphaUcPeriod\"", "alphaUcPeriod\"", "romanUcPeriod\" startAt=\"2\"", "romanUcPeriod\" startAt=\"3\""]);
    assert_eq!(xml.matches("lvl=\"1\"").count(), 2);
    assert!(xml.contains("<a:t>Under one</a:t>") && !xml.contains("I. "));
    // A run that held only the mark goes with it.
    assert!(xml.contains("<a:buFont typeface=\"Arial\"/><a:buChar char=\"•\"/></a:pPr><a:r><a:t>Bold mark</a:t></a:r>") && !xml.contains("buNone"), "{xml}");
}

#[test]
fn a_large_number_does_not_touch_its_words() {
    let hung = |size: u32| text_box(8, [10, 20, 70, 30], &["1) First", "2) Second"].map(|w| p(w, size).replace("<a:p>", "<a:p><a:pPr marL=\"342900\" indent=\"-342900\"/>")).concat());
    let indents = |size: u32| {
        let bytes = made(&[title_box(4, &p("Steps", 4000)), hung(size)].concat(), &[]);
        let id = the(&all(&bytes), "list-unmarked").id.clone();
        text(&fix(&bytes, &[Choice::accept(&id)], false).bytes, ONE).split(" indent=\"-").skip(1).map(|s| s.split('"').next().unwrap().parse::<i64>().unwrap()).collect::<Vec<_>>()
    };
    assert_eq!(indents(1800), [342_900; 2], "there is room, so nothing changes");
    let wide = indents(4000);
    assert!(wide[0] == wide[1] && wide[0] > 500_000, "{wide:?}");
}

#[test]
fn a_link_with_a_new_colour_says_that_it_keeps_it() {
    // The theme's colour for links, which a link has whatever its text says.
    let link = |own: &str| format!("<a:p><a:r><a:rPr lang=\"en-US\" sz=\"2000\">{own}<a:hlinkClick r:id=\"rId9\"/></a:rPr><a:t>The library's guide</a:t></a:r></a:p>");
    let own = "<a:solidFill><a:srgbClr val=\"000000\"/></a:solidFill>";
    let theme = text(&case("pptx-look-clean"), "ppt/theme/theme1.xml");
    let at = theme.find("<a:hlink>").unwrap() + 9;
    let end = theme.find("</a:hlink>").unwrap();
    let pale = format!("{}<a:srgbClr val=\"99CCFF\"/>{}", &theme[..at], &theme[end..]);
    let bytes = made(&[title_box(4, &p("Links", 4000)), text_box(8, [10, 30, 60, 20], &link(own))].concat(), &[("ppt/theme/theme1.xml", pale)]);
    let found = all(&bytes);
    let o = the(&found, "contrast-text");
    assert!(o.before.starts_with("#99CCFF"), "{}", o.before);
    let r = fix(&bytes, &[Choice::accept(&o.id)], false);
    assert!(!rules(&r.after).contains(&"contrast-text"));
    let xml = text(&r.bytes, ONE);
    assert!(xml.contains("val=\"tx\"/></a:ext></a:extLst></a:hlinkClick>") && xml.matches("<a:solidFill>").count() == 1, "{xml}");
}

#[test]
fn a_new_kind_of_transition_goes_with_the_one_kept_beside_it() {
    let bytes = case("pptx-look-problems");
    let part = "ppt/slides/slide2.xml";
    let xml = text(&bytes, part).replace("<p:transition><p:fade/></p:transition>", "<mc:AlternateContent xmlns:mc=\"http://schemas.openxmlformats.org/markup-compatibility/2006\"><mc:Choice xmlns:p14=\"x\" Requires=\"p14\"><p:transition spd=\"slow\" p14:dur=\"2000\"><p:fade/></p:transition></mc:Choice><mc:Fallback><p:transition spd=\"slow\"><p:fade/></p:transition></mc:Fallback></mc:AlternateContent>");
    let bytes = Zip::open(&bytes).unwrap().with_changed(&BTreeMap::from([(part.to_string(), xml.into_bytes())])).unwrap();
    let id = the(&all(&bytes), "slide-transition").id.clone();
    let new = text(&fix(&bytes, &[Choice::accept(&id)], false).bytes, part);
    assert!(!new.contains("transition") && !new.contains("mc:"), "{new}");
}

#[test]
fn the_language_is_written_on_the_text_and_for_new_text() {
    let en = "The library of the university is a place for the students that look for books and articles in the city. ".repeat(4);
    let bytes = made(&[title_box(4, &p("Library", 4000)), text_box(8, [10, 30, 60, 20], &p(&en, 2000))].concat(), &[]);
    let z = Zip::open(&bytes).unwrap();
    let parts = z.names().iter().filter(|n| n.starts_with("ppt/slides/slide") || *n == "ppt/presentation.xml").map(|n| (n.clone(), text(&bytes, n).replace(" lang=\"en-US\"", "").into_bytes())).collect();
    let bytes = z.with_changed(&parts).unwrap();
    let r = fix(&bytes, &[], true);
    assert!(rules(&r.before).contains(&"page-lang") && !rules(&r.after).contains(&"page-lang"));
    assert!(text(&r.bytes, "ppt/presentation.xml").contains("<a:defRPr lang=\"en-US\""));
    let xml = text(&r.bytes, ONE);
    assert_eq!(xml.matches("<a:r>").count(), xml.matches("lang=\"en-US\"").count());
}

#[test]
fn answers_that_would_not_help_are_refused_with_a_reason() {
    let bytes = case("pptx-problems");
    let found = all(&bytes);
    for (rule, words) in [("alt-missing", "image"), ("slide-title", "Untitled"), ("contrast-text", "#202020")] {
        let r = fix(&bytes, &[Choice::answer(&the(&found, rule).id, words)], false);
        assert!(r.bytes == bytes && r.skipped.len() == 1, "{rule}");
    }
    let r = fix(&bytes, &[Choice { decorative: true, ..Choice::accept(&the(&found, "alt-missing").id) }], false);
    assert!(!rules(&r.after).contains(&"alt-missing"));
}
