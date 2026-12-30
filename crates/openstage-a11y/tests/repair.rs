//! Each repair takes its finding away and changes nothing else (`specs/a11y/REPAIRS.md`).

use openstage_a11y::repair::{offers, repair, Ask, Choice, Offer, Repaired, Tier};
use openstage_a11y::zip::Zip;
use openstage_a11y::{check_bytes, Report};
use std::collections::BTreeMap;

const DOC: &str = "word/document.xml";

fn case(id: &str) -> Vec<u8> {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testsets/a11y/cases").join(id);
    let file = if id.contains("problems") { "problems.docx" } else { "clean.docx" };
    std::fs::read(dir.join(file)).unwrap()
}

/// The clean case with another body, other styles added, or more parts.
fn made(body: &str, more: &[(&str, &str)]) -> Vec<u8> {
    let base = case("docx-clean");
    let ns = "xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\" xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\"";
    let mut parts = BTreeMap::from([(DOC.to_string(), format!("\u{FEFF}<?xml version=\"1.0\"?>\r\n<w:document {ns}><w:body>{body}<w:sectPr/></w:body></w:document>").into_bytes())]);
    parts.extend(more.iter().map(|(n, t)| (n.to_string(), t.as_bytes().to_vec())));
    Zip::open(&base).unwrap().with_changed(&parts).unwrap()
}

fn p(ppr: &str, text: &str) -> String {
    format!("<w:p>{}<w:r><w:t>{text}</w:t></w:r></w:p>", if ppr.is_empty() { String::new() } else { format!("<w:pPr>{ppr}</w:pPr>") })
}

fn text(bytes: &[u8], part: &str) -> String {
    String::from_utf8(Zip::open(bytes).unwrap().read(part).unwrap()).unwrap()
}

/// What a person might answer.
fn answer(o: &Offer) -> Choice {
    match (&o.suggestion, o.ask) {
        (Some(_), _) | (None, Ask::Nothing) => Choice::accept(&o.id),
        (None, Ask::Language) => Choice::answer(&o.id, "en-US"),
        _ => Choice::answer(&o.id, &format!("Words for {} & \"more\"", o.rule)),
    }
}

fn fix(bytes: &[u8], choices: &[Choice], automatic: bool) -> Repaired {
    let r = repair("test file.docx", bytes, choices, automatic, &Default::default()).unwrap();
    assert_eq!(check_bytes("test file.docx", &r.bytes, &Default::default()).unwrap(), r.after);
    r
}

fn rules(r: &Report) -> Vec<&str> {
    r.findings.iter().map(|f| f.rule.as_str()).collect()
}

/// The tags and texts of some XML that are in one and not in the other.
fn difference(old: &str, new: &str) -> (Vec<String>, Vec<String>) {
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
    let more = |a: &BTreeMap<String, i32>, b: &BTreeMap<String, i32>| a.iter().filter(|(k, n)| **n > *b.get(*k).unwrap_or(&0)).map(|(k, _)| k.clone()).collect();
    (more(&a, &b), more(&b, &a))
}

/// What a repair may touch in the main part: the start of each tag it takes out or puts in, and `#` for words.
fn may_touch(rule: &str) -> &'static [&'static str] {
    match rule {
        "page-title" | "page-lang" => &[],
        "heading-unmarked" | "heading-start" | "heading-order" | "heading-deep" => &["w:pPr", "w:pStyle", "w:outlineLvl", "w:spacing", "w:ind", "w:jc", "w:rPr", "w:rFonts", "w:b", "w:bCs", "w:i", "w:iCs", "w:sz", "w:szCs", "w:color"],
        "heading-empty" => &["w:p", "w:pPr", "w:pStyle", "w:r"],
        "alt-missing" | "alt-weak" => &["wp:docPr", "v:shape"],
        "contrast-text" => &["w:rPr", "w:color"],
        "table-headers" => &["w:trPr", "w:tblHeader"],
        "table-caption" => &["#", "w:p", "w:pPr", "w:pStyle", "w:keepNext", "w:r", "w:t", "w:fldSimple"],
        "table-blank" => &["w:tr", "w:trPr", "w:tc", "w:tcPr", "w:p", "w:gridCol", "w:cantSplit"],
        "list-unmarked" => &["#", "w:t", "w:tab", "w:sym", "w:pPr", "w:numPr", "w:ilvl", "w:numId", "w:ind"],
        "link-name" | "link-vague" | "link-address" | "link-same-words" => &["#", "w:t", "w:r"],
        "object-floating" => &["wp:"],
        "spacing-empty" => &["w:p", "w:pPr", "w:spacing", "w:r", "w:t"],
        "text-small" => &["w:rPr", "w:sz", "w:szCs"],
        "text-justified" => &["w:pPr", "w:jc"],
        "control-name" => &["w:alias"],
        "lang-mismatch" => &["w:lang"],
        r => panic!("no list for {r}"),
    }
}

const PROBLEMS: &[&str] = &["docx-problems", "docx-structure-problems", "docx-links-problems", "docx-tables-problems", "docx-layout-problems"];

#[test]
fn each_repair_takes_its_finding_away_and_touches_nothing_else() {
    let mut made = BTreeMap::new();
    let extra = rich();
    let files: Vec<(&str, Vec<u8>)> = PROBLEMS.iter().map(|id| (*id, case(id))).chain([("rich", extra)]).collect();
    for (id, bytes) in &files {
        let all = offers("test file.docx", bytes, &Default::default()).unwrap();
        assert_eq!(all.offers.len(), all.report.findings.len());
        for o in all.offers.iter().filter(|o| o.tier != Tier::ByHand) {
            let r = fix(bytes, &[answer(o)], false);
            assert_eq!((r.done.len(), &r.skipped[..]), (1, &[][..]), "{id} {}", o.id);
            let count = |r: &Report| r.findings.iter().filter(|f| f.rule == o.rule).count();
            assert_eq!(count(&r.after), count(&all.report) - 1, "{id} {}", o.id);
            let (out, put) = difference(&text(bytes, DOC), &text(&r.bytes, DOC));
            for x in out.iter().chain(&put) {
                let name = x.trim_start_matches(['<', '/']).split([' ', '/', '>']).next().unwrap();
                let fine = may_touch(&o.rule).iter().any(|m| if x.starts_with('<') { *m == name || (m.ends_with(':') && name.starts_with(m)) } else { *m == "#" });
                assert!(fine, "{id} {}: touched {x}", o.id);
            }
            // Every other part is byte for byte what it was.
            let (a, b) = (Zip::open(bytes).unwrap(), Zip::open(&r.bytes).unwrap());
            let may = ["docProps/core.xml", "word/styles.xml", "word/numbering.xml", "[Content_Types].xml", "word/_rels/document.xml.rels", DOC];
            for n in a.names().iter().filter(|n| !may.contains(&n.as_str())) {
                assert_eq!(a.read(n).unwrap(), b.read(n).unwrap(), "{id} {n}");
            }
            *made.entry(o.rule.clone()).or_insert(0) += 1;
        }
    }
    // Every repair there is has been tried; `page-lang` has a test of its own.
    let tried: Vec<&str> = made.keys().map(String::as_str).collect();
    let every = ["alt-missing", "alt-weak", "contrast-text", "control-name", "heading-deep", "heading-empty", "heading-order", "heading-start", "heading-unmarked", "lang-mismatch", "link-address", "link-name", "link-same-words", "link-vague", "list-unmarked", "object-floating", "page-title", "spacing-empty", "table-blank", "table-caption", "table-headers", "text-justified", "text-small"];
    assert_eq!(tried, every);
}

/// A document with much that no repair may touch, and the problems the set's cases do not have.
fn rich() -> Vec<u8> {
    let es = "La biblioteca de la universidad es un lugar para los estudiantes que buscan libros y artículos en la ciudad. ".repeat(4);
    let body = [
        p("<w:pStyle w:val=\"Heading2\"/>", "Inicio"),
        p("<w:outlineLvl w:val=\"6\"/>", "Hondo"),
        "<w:p><w:pPr><w:pStyle w:val=\"Heading3\"/></w:pPr><w:bookmarkStart w:id=\"7\" w:name=\"x\"/></w:p>".into(),
        format!("<w:p w:rsidR=\"00AB\"><w:commentRangeStart w:id=\"3\"/><w:ins w:id=\"9\" w:author=\"Ana\"><w:r><w:rPr><w:lang w:val=\"en-GB\"/></w:rPr><w:t>{es}</w:t></w:r></w:ins><w:del w:id=\"10\" w:author=\"Ana\"><w:r><w:delText>viejo</w:delText></w:r></w:del><w:commentRangeEnd w:id=\"3\"/><w:r><w:commentReference w:id=\"3\"/></w:r><w:bookmarkEnd w:id=\"7\"/></w:p>"),
        "<w:p><w:r><w:fldChar w:fldCharType=\"begin\"/></w:r><w:r><w:instrText xml:space=\"preserve\"> PAGE </w:instrText></w:r><w:r><w:fldChar w:fldCharType=\"end\"/></w:r></w:p>".into(),
        "<w:p><w:r><w:t>Ver </w:t></w:r><w:hyperlink w:anchor=\"x\"><w:r><w:t></w:t></w:r></w:hyperlink></w:p>".into(),
        "<w:p><w:hyperlink w:anchor=\"x\"><w:r><w:rPr><w:b/></w:rPr><w:t xml:space=\"preserve\">click </w:t></w:r><w:r><w:t>here</w:t></w:r></w:hyperlink></w:p>".into(),
        "<w:p><w:r><w:t>(b)</w:t></w:r><w:r><w:tab/><w:t>Uno</w:t></w:r></w:p>".into(),
        p("<w:ind w:left=\"720\" w:firstLine=\"100\"/>", "(c) Dos"),
    ];
    made(&body.concat(), &[("word/comments.xml", "<c>A comment</c>"), ("word/media/x.bin", "\u{1}\u{2}")])
}

#[test]
fn all_repairs_together() {
    for id in PROBLEMS {
        let bytes = case(id);
        let all = offers("test file.docx", &bytes, &Default::default()).unwrap();
        let hands: Vec<&str> = all.offers.iter().filter(|o| o.tier == Tier::ByHand).map(|o| o.rule.as_str()).collect();
        let choices: Vec<Choice> = all.offers.iter().filter(|o| o.tier != Tier::ByHand).map(answer).collect();
        let r = fix(&bytes, &choices, true);
        assert!(r.skipped.is_empty(), "{id}: {:?}", r.skipped);
        assert_eq!(rules(&r.after), hands, "{id}");
        // The same input and answers give the same file.
        assert_eq!(fix(&bytes, &choices, true).bytes, r.bytes);
    }
}

#[test]
fn a_file_with_nothing_chosen_is_given_back_as_it_was() {
    for id in PROBLEMS.iter().chain(&["docx-clean"]) {
        let bytes = case(id);
        assert_eq!(fix(&bytes, &[], false).bytes, bytes);
    }
}

#[test]
fn title_and_language_need_no_asking_when_the_words_say_them() {
    let en = "The library of the university is a place for the students that look for books and articles in the city. ".repeat(4);
    let bytes = made(&[p("<w:pStyle w:val=\"Heading1\"/>", "Using the library &amp; its rooms"), p("", &en)].concat(), &[("word/styles.xml", &text(&case("docx-clean"), "word/styles.xml").replace("<w:lang w:val=\"en-US\"/>", "")), ("docProps/core.xml", "<cp:coreProperties xmlns:cp=\"http://schemas.openxmlformats.org/package/2006/metadata/core-properties\"/>")]);
    let r = fix(&bytes, &[], true);
    assert_eq!(rules(&r.before), ["page-title", "page-lang"]);
    assert_eq!(rules(&r.after), [""; 0]);
    assert!(text(&r.bytes, "docProps/core.xml").contains(">Using the library &amp; its rooms</dc:title>"));
    assert!(text(&r.bytes, "word/styles.xml").contains("<w:lang w:val=\"en-US\"/>"));
    assert_eq!(text(&r.bytes, DOC), text(&bytes, DOC));
    // With only the file's name to go by, a person is asked.
    let bytes = made(&p("", "Hello"), &[("docProps/core.xml", "<cp:coreProperties xmlns:cp=\"x\"/>")]);
    let o = offers("week_2-notes.docx", &bytes, &Default::default()).unwrap().offers.remove(0);
    assert_eq!((o.tier, o.suggestion.as_deref()), (Tier::Guided, Some("week 2 notes")));
}

#[test]
fn a_typed_list_keeps_its_numbers_and_gets_the_parts_it_needs() {
    let r = fix(&rich(), &offers("a.docx", &rich(), &Default::default()).unwrap().offers.iter().filter(|o| o.rule == "list-unmarked").map(answer).collect::<Vec<_>>(), false);
    let list = text(&r.bytes, "word/numbering.xml");
    assert!(list.contains("<w:start w:val=\"2\"/><w:numFmt w:val=\"lowerLetter\"/><w:lvlText w:val=\"(%1)\"/>"), "{list}");
    let doc = text(&r.bytes, DOC);
    assert!(doc.contains("<w:t></w:t></w:r><w:r><w:t>Uno</w:t>"), "{doc}");
    assert!(doc.contains("<w:numPr><w:ilvl w:val=\"0\"/><w:numId w:val=\"1\"/></w:numPr><w:ind w:left=\"1180\" w:hanging=\"360\"/></w:pPr><w:r><w:t>Dos</w:t>"), "{doc}");
    assert!(text(&r.bytes, "[Content_Types].xml").contains("PartName=\"/word/numbering.xml\""));
    assert!(text(&r.bytes, "word/_rels/document.xml.rels").contains("Target=\"numbering.xml\""));
}

#[test]
fn a_file_with_no_styles_is_given_them() {
    let mut z = BTreeMap::new();
    let ns = "xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\"";
    let office = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
    z.insert("[Content_Types].xml".to_string(), format!("<Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\"><Default Extension=\"rels\" ContentType=\"application/vnd.openxmlformats-package.relationships+xml\"/><Override PartName=\"/{DOC}\" ContentType=\"application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml\"/></Types>"));
    z.insert("_rels/.rels".to_string(), format!("<Relationships {ns}><Relationship Id=\"rId1\" Type=\"{office}/officeDocument\" Target=\"{DOC}\"/></Relationships>"));
    z.insert(DOC.to_string(), format!("<w:document xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\"><w:body>{}{}</w:body></w:document>", p("", "Grading"), p("", "Every week has one reading.")));
    let empty = [&b"PK\x05\x06"[..], &[0; 18][..]].concat();
    let bytes = Zip::open(&empty).unwrap().with_changed(&z.into_iter().map(|(n, t)| (n, t.into_bytes())).collect()).unwrap();
    let found = offers("a.docx", &bytes, &Default::default()).unwrap().offers;
    let lang = found.iter().find(|o| o.rule == "page-lang").unwrap();
    let r = fix(&bytes, &[Choice::answer(&lang.id, "en-US")], false);
    assert!(r.skipped.is_empty(), "{:?}", r.skipped);
    assert!(!rules(&r.after).contains(&"page-lang"));
    assert!(text(&r.bytes, "word/styles.xml").contains("<w:lang w:val=\"en-US\"/>"));
    assert!(text(&r.bytes, "[Content_Types].xml").contains("PartName=\"/word/styles.xml\""));
    assert!(text(&r.bytes, "word/_rels/document.xml.rels").contains("Target=\"styles.xml\""));
}

#[test]
fn a_heading_takes_those_under_it_along() {
    let h = |l: u8, t: &str| p(&format!("<w:outlineLvl w:val=\"{}\"/>", l - 1), t);
    let bytes = made(&[h(1, "A"), h(3, "B"), h(5, "C"), h(4, "D"), h(2, "E"), h(3, "F")].concat(), &[]);
    let all = offers("a.docx", &bytes, &Default::default()).unwrap().offers;
    let r = fix(&bytes, &all.iter().filter(|o| o.rule == "heading-order").map(answer).collect::<Vec<_>>(), false);
    let doc = text(&r.bytes, DOC);
    let styles: Vec<&str> = doc.split("<w:pStyle w:val=\"").skip(1).map(|s| &s[..8]).collect();
    // B, C and D moved; A, E and F kept their own levels.
    assert_eq!(styles, ["Heading2", "Heading3", "Heading3"]);
    assert!(!rules(&r.after).contains(&"heading-order"));
}

#[test]
fn empty_paragraphs_leave_their_space_and_their_bookmarks() {
    let blank = "<w:p/>";
    let body = [
        p("", "One"), blank.into(), "<w:p><w:bookmarkStart w:id=\"1\" w:name=\"b\"/><w:bookmarkEnd w:id=\"1\"/></w:p>".into(), p("", "Two"),
        "<w:p><w:pPr><w:rPr><w:del w:id=\"2\" w:author=\"Ana\"/></w:rPr></w:pPr></w:p>".into(), p("", "Three"), "<w:p><w:r><w:br w:type=\"page\"/></w:r></w:p>".into(), p("", "Four"),
    ]
    .concat();
    let bytes = made(&body, &[]);
    let r = fix(&bytes, &[Choice::accept("spacing-empty word/document.xml#object=paragraph 2")], false);
    let doc = text(&r.bytes, DOC);
    assert!(doc.contains("<w:pPr><w:spacing w:after=\"506\"/></w:pPr><w:r><w:t>One</w:t></w:r></w:p><w:bookmarkStart w:id=\"1\" w:name=\"b\"/><w:bookmarkEnd w:id=\"1\"/><w:p><w:r><w:t>Two"), "{doc}");
    assert!(doc.contains("<w:del w:id=\"2\"") && doc.contains("w:type=\"page\""));
    assert!(doc.starts_with("\u{FEFF}<?xml version=\"1.0\"?>\r\n"));
}

#[test]
fn pictures_can_be_described_or_marked_as_decorative() {
    let bytes = case("docx-problems");
    let o = offers("a.docx", &bytes, &Default::default()).unwrap().offers.into_iter().find(|o| o.rule == "alt-missing").unwrap();
    let r = fix(&bytes, &[Choice { decorative: true, ..Choice::accept(&o.id) }], false);
    assert!(!rules(&r.after).contains(&"alt-missing"));
    assert!(text(&r.bytes, DOC).contains("adec:decorative"));
    // The other way round: a description takes the place of an older one.
    let r = fix(&bytes, &[Choice::answer(&o.id, "image")], false);
    assert_eq!((r.bytes == bytes, r.skipped[0].reason.as_str()), (true, "\"image\" does not say what the picture shows."));
}

#[test]
fn answers_that_would_not_help_are_refused_with_a_reason() {
    let bytes = case("docx-problems");
    let all = offers("a.docx", &bytes, &Default::default()).unwrap().offers;
    let id = |rule: &str| all.iter().find(|o| o.rule == rule).unwrap().id.clone();
    let choices = [
        Choice::answer(&id("contrast-text"), "#999998"),
        Choice::accept(&id("alt-missing")),
        Choice::answer("alt-missing word/document.xml#id=999", "A door"),
        Choice::answer("heading-unmarked word/document.xml#object=paragraph 999", "2"),
    ];
    let r = fix(&bytes, &choices, false);
    assert_eq!((r.done.len(), r.skipped.len()), (0, 4), "{:?}", r.skipped);
    assert!(r.bytes == bytes);
}

#[test]
fn any_line_can_be_made_a_heading() {
    let bytes = made(&[p("", "Not bold, but a heading"), p("", "Text.")].concat(), &[]);
    let r = fix(&bytes, &[Choice::answer("heading-unmarked word/document.xml#object=paragraph 1", "4")], false);
    let doc = text(&r.bytes, DOC);
    let line = &doc[..doc.find("Not bold").unwrap()];
    assert!(line.contains("<w:pStyle w:val=\"Heading4\"/>"));
    // It keeps the size and the space it had.
    assert!(line.contains("<w:spacing w:before=\"0\" w:after=\"") && line.contains("<w:sz w:val=\""), "{line}");
    // The file had no style for level 4.
    assert!(text(&r.bytes, "word/styles.xml").contains("<w:name w:val=\"heading 4\"/>"));
}

/// A bold line, in the middle or at the left.
fn bold(centred: bool, words: &str) -> String {
    let jc = if centred { "<w:pPr><w:jc w:val=\"center\"/></w:pPr>" } else { "" };
    format!("<w:p>{jc}<w:r><w:rPr><w:b/></w:rPr><w:t>{words}</w:t></w:r></w:p>")
}

fn levels(bytes: &[u8]) -> Vec<(String, String)> {
    let all = offers("a.docx", bytes, &Default::default()).unwrap().offers;
    all.into_iter().filter(|o| o.rule == "heading-unmarked").map(|o| (o.before, o.suggestion.unwrap())).collect()
}

fn pairs<'a>(list: &'a [(String, String)]) -> Vec<(&'a str, &'a str)> {
    list.iter().map(|(a, b)| (a.as_str(), b.as_str())).collect()
}

#[test]
fn one_heading_that_is_too_deep_does_not_take_the_new_ones_with_it() {
    let h = |l: u8, t: &str| p(&format!("<w:outlineLvl w:val=\"{}\"/>", l - 1), t);
    let words = p("", "Some words under it.");
    let body = [h(2, "Syllabus"), words.clone(), bold(false, "GRADING"), words.clone(), h(7, "GRADE"), words.clone(), bold(false, "Attendance"), words.clone(), bold(false, "Late work"), words];
    let bytes = made(&body.concat(), &[]);
    assert_eq!(pairs(&levels(&bytes)), [("GRADING", "2"), ("Attendance", "2"), ("Late work", "2")]);
    // Every suggestion taken: the levels are the ones shown, and none is skipped.
    let all = offers("a.docx", &bytes, &Default::default()).unwrap().offers;
    let r = fix(&bytes, &all.iter().filter(|o| o.rule.starts_with("heading-")).map(answer).collect::<Vec<_>>(), false);
    let doc = text(&r.bytes, DOC);
    let styles: Vec<&str> = doc.split("<w:pStyle w:val=\"").skip(1).map(|s| &s[..8]).collect();
    assert_eq!(styles, ["Heading1", "Heading2", "Heading2", "Heading2", "Heading2"]);
    assert!(!rules(&r.after).iter().any(|r| r.starts_with("heading-")));
}

#[test]
fn a_heading_at_the_left_goes_under_a_centred_one() {
    let words = p("", "Some words under it.");
    let lines = [(true, "Author Note"), (true, "Method"), (false, "Participants"), (false, "Procedure"), (true, "Results")];
    let bytes = made(&lines.iter().map(|(c, t)| bold(*c, t) + &words).collect::<String>(), &[]);
    assert_eq!(pairs(&levels(&bytes)), [("Author Note", "1"), ("Method", "2"), ("Participants", "3"), ("Procedure", "3"), ("Results", "2")]);
    // Not under one that ended with the heading before it.
    let h = p("<w:outlineLvl w:val=\"0\"/>", "Part Two");
    let bytes = made(&[bold(true, "Part One"), words.clone(), bold(true, "Method"), words.clone(), h, words.clone(), bold(false, "Reading"), words].concat(), &[]);
    assert_eq!(pairs(&levels(&bytes)), [("Part One", "1"), ("Method", "2"), ("Reading", "2")]);
}

#[test]
fn the_caption_of_a_table_or_figure_is_not_a_heading() {
    let words = p("", "Some words under it.");
    let body = [bold(false, "Results"), words.clone(), bold(false, "Table 1"), bold(false, "Means and Deviations"), words.clone(), bold(false, "Figure 4.2. Three Models"), words.clone(), bold(false, "Table manners"), words];
    let bytes = made(&body.concat(), &[]);
    assert_eq!(pairs(&levels(&bytes)), [("Results", "1"), ("Table manners", "2")]);
}

#[test]
fn an_empty_heading_is_only_reported_as_empty() {
    let h = |l: u8, t: &str| p(&format!("<w:outlineLvl w:val=\"{}\"/>", l - 1), t);
    let found = check_bytes("a.docx", &made(&[h(3, ""), h(1, "Title"), p("", "Words.")].concat(), &[]), &Default::default()).unwrap();
    let headings: Vec<&str> = rules(&found).into_iter().filter(|r| r.starts_with("heading")).collect();
    assert_eq!(headings, ["heading-empty"]);
}

#[test]
fn files_a_repair_would_break_are_refused() {
    let signed = made(&p("", "Hello"), &[("_xmlsignatures/sig1.xml", "<s/>")]);
    assert!(offers("a.docx", &signed, &Default::default()).unwrap_err().to_string().contains("digital signature"));
    assert!(offers("a.html", b"PK", &Default::default()).is_err());
}

#[test]
fn a_long_numbered_line_goes_with_the_others_of_its_kind() {
    let words = p("", "Some words under it.");
    let long = "Which two of the readings from the first month would you give to a friend who missed them, and why?";
    let body: String = [
        "1. What is a tide?".to_string(), format!("2. {long}"), format!("3. {long}"), "4. What is a moon?".into(), format!("9. {long}"), long.into(),
    ].iter().map(|t| bold(false, t) + &words).collect();
    let found = levels(&made(&body, &[]));
    let begin: Vec<&str> = found.iter().map(|(t, _)| t.split(' ').next().unwrap()).collect();
    assert_eq!(begin, ["1.", "2.", "3.", "4."], "not a long line by itself, numbered or not");
    // The same number set another way does not make one.
    let body = [bold(true, "1. What is a tide?"), words.clone(), bold(false, &format!("2. {long}")), words].concat();
    assert_eq!(levels(&made(&body, &[])).len(), 1);
}

#[test]
fn a_first_row_that_does_not_name_the_columns_is_left_to_a_person() {
    let row = |cells: &[&str]| format!("<w:tr>{}</w:tr>", cells.iter().map(|c| format!("<w:tc>{}</w:tc>", p("", c))).collect::<String>());
    let table = |rows: &[String]| format!("<w:tbl><w:tblPr/><w:tblGrid/>{}</w:tbl>{}", rows.concat(), p("", "Text."));
    let tier = |rule: &str, rows: &[String]| offers("a.docx", &made(&table(rows), &[]), &Default::default()).unwrap().offers.into_iter().find(|o| o.rule == rule).unwrap().tier;
    let data = row(&["Quiz", "10", "May 1"]);
    let long = "Read each of the statements below and mark how far you agree with it, from one to five, in the space beside it.";
    assert_eq!(tier("table-headers", &[row(&["Work", "Points", "Due"]), data.clone()]), Tier::Guided);
    assert_eq!(tier("table-headers", &[row(&["", "Points", "Due"]), data.clone()]), Tier::Guided, "the corner may be empty");
    for first in [&["Grades"][..], &[long, "1", "2"], &["", "", "Due"]] {
        assert_eq!(tier("table-headers", &[row(first), data.clone()]), Tier::ByHand, "{first:?}");
    }
    let blank = row(&["", "", ""]);
    assert_eq!(tier("table-blank", &[row(&["Work", "Points", "Due"]), blank.clone()]), Tier::ByHand, "a form to write in");
    assert_eq!(tier("table-blank", &[row(&["Work", "Points", "Due"]), blank, data]), Tier::Guided);

    // Accepting one all the same changes nothing.
    let bytes = made(&table(&[row(&["Grades"]), row(&["Quiz", "10"])]), &[]);
    let id = offers("a.docx", &bytes, &Default::default()).unwrap().offers.into_iter().find(|o| o.rule == "table-headers").unwrap().id;
    let r = fix(&bytes, &[Choice::accept(&id)], false);
    assert!(r.done.is_empty() && r.skipped.len() == 1);
}

#[test]
fn a_light_heading_style_does_not_make_a_new_contrast_issue() {
    let styles = |colour: &str| format!("<w:styles xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\"><w:style w:type=\"paragraph\" w:default=\"1\" w:styleId=\"Normal\"><w:name w:val=\"Normal\"/></w:style><w:style w:type=\"paragraph\" w:styleId=\"Heading1\"><w:name w:val=\"heading 1\"/><w:basedOn w:val=\"Normal\"/><w:pPr><w:outlineLvl w:val=\"0\"/></w:pPr><w:rPr><w:color w:val=\"{colour}\"/></w:rPr></w:style></w:styles>");
    let give = |colour: &str| {
        let bytes = made(&p("", "Office hours"), &[("word/styles.xml", &styles(colour))]);
        fix(&bytes, &[Choice::answer("heading-unmarked word/document.xml#object=paragraph 1", "1")], false)
    };
    let r = give("4F81BD");
    assert!(text(&r.bytes, DOC).contains("<w:r><w:rPr><w:color w:val=\"auto\"/></w:rPr><w:t>Office hours"), "{}", text(&r.bytes, DOC));
    assert!(!rules(&r.after).contains(&"contrast-text"));
    assert!(!text(&give("1F3864").bytes, DOC).contains("w:color"), "a dark style keeps its colour");
}

#[test]
fn a_new_heading_keeps_the_size_and_space_its_line_had() {
    let styles = |more: &str| format!("<w:styles xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\"><w:docDefaults><w:rPrDefault><w:rPr><w:sz w:val=\"24\"/></w:rPr></w:rPrDefault></w:docDefaults><w:style w:type=\"paragraph\" w:default=\"1\" w:styleId=\"Normal\"><w:name w:val=\"Normal\"/><w:pPr><w:spacing w:after=\"160\"/></w:pPr></w:style><w:style w:type=\"paragraph\" w:styleId=\"Heading1\"><w:name w:val=\"heading 1\"/><w:basedOn w:val=\"Normal\"/><w:pPr>{more}<w:outlineLvl w:val=\"0\"/></w:pPr><w:rPr><w:sz w:val=\"32\"/></w:rPr></w:style></w:styles>");
    let give = |more: &str, ppr: &str| {
        let bytes = made(&p(ppr, "Office hours"), &[("word/styles.xml", &styles(more))]);
        text(&fix(&bytes, &[Choice::answer("heading-unmarked word/document.xml#object=paragraph 1", "1")], false).bytes, DOC)
    };
    let doc = give("<w:spacing w:before=\"240\" w:after=\"60\"/>", "");
    assert!(doc.contains("<w:pStyle w:val=\"Heading1\"/><w:spacing w:before=\"0\" w:after=\"160\"/></w:pPr><w:r><w:rPr><w:sz w:val=\"24\"/><w:szCs w:val=\"24\"/></w:rPr><w:t>Office hours"), "{doc}");
    // What the line says itself stands, and nothing is written that the style says too.
    let doc = give("<w:spacing w:before=\"240\"/>", "<w:spacing w:before=\"80\"/>");
    assert!(doc.contains("<w:spacing w:before=\"80\"/></w:pPr>"), "{doc}");
}

#[test]
fn a_table_gets_the_title_the_file_gives_it() {
    let row = |cells: &[&str]| format!("<w:tr>{}</w:tr>", cells.iter().map(|c| format!("<w:tc>{}</w:tc>", p("", c))).collect::<String>());
    let title = |above: &[&str], first: &[&str]| {
        let body = above.iter().map(|t| p("", t)).chain(["<w:tbl><w:tblPr/><w:tblGrid/>".into(), row(first), row(&["Quiz", "10"]), "</w:tbl>".into(), p("", "Text.")]).collect::<String>();
        let o = offers("a.docx", &made(&body, &[]), &Default::default()).unwrap().offers.into_iter().find(|o| o.rule == "table-caption").unwrap();
        assert_eq!(o.tier == Tier::Guided, o.suggestion.is_some());
        o.suggestion
    };
    let names = ["Work", "Points"];
    assert_eq!(title(&["Table 2. What counts"], &names).as_deref(), Some("Table 2. What counts"));
    assert_eq!(title(&["Table 2", "What counts", ""], &names).as_deref(), Some("Table 2. What counts"));
    assert_eq!(title(&["Text."], &["What counts"]).as_deref(), Some("What counts"));
    for above in [&["The work is below."][..], &["Table 2"], &["Table manners"], &[]] {
        assert_eq!(title(above, &names), None, "{above:?}");
    }
}

/// The answers to every offer of one rule.
fn accept(bytes: &[u8], rule: &str) -> (Vec<Offer>, Repaired) {
    let mine: Vec<Offer> = offers("a.docx", bytes, &Default::default()).unwrap().offers.into_iter().filter(|o| o.rule == rule).collect();
    let r = fix(bytes, &mine.iter().map(answer).collect::<Vec<_>>(), false);
    assert!(r.skipped.is_empty(), "{:?}", r.skipped);
    (mine, r)
}

/// The lists of a repaired file, counted as Word counts them: each line's level, number and place.
fn counted(bytes: &[u8]) -> Vec<String> {
    let (doc, list) = (text(bytes, DOC), text(bytes, "word/numbering.xml"));
    let get = |s: &str, tag: &str, a: &str| -> Option<String> { Some(s.split_once(&format!("<{tag} "))?.1.split_once('>')?.0.split_once(&format!("{a}=\""))?.1.split_once('"')?.0.to_string()) };
    let mut state: BTreeMap<(String, usize), u32> = BTreeMap::new();
    let mut out = Vec::new();
    for p in doc.split("<w:p>").filter(|p| p.contains("<w:numId ")) {
        let (num, level) = (get(p, "w:numId", "w:val").unwrap(), get(p, "w:ilvl", "w:val").unwrap().parse::<usize>().unwrap());
        let kind = get(list.split(&format!("<w:num w:numId=\"{num}\">")).nth(1).unwrap(), "w:abstractNumId", "w:val").unwrap();
        let lvl = list.split(&format!("w:abstractNumId=\"{kind}\"><w:multi")).nth(1).unwrap().split("</w:abstractNum>").next().unwrap().split(&format!("<w:lvl w:ilvl=\"{level}\">")).nth(1).unwrap().split("</w:lvl>").next().unwrap();
        let start: u32 = get(lvl, "w:start", "w:val").unwrap().parse().unwrap();
        let n = *state.entry((num.clone(), level)).and_modify(|n| *n += 1).or_insert(start);
        state.retain(|k, _| k.0 != num || k.1 <= level);
        let letter = |a: u8| ((a + (n - 1) as u8) as char).to_string();
        let roman = ["", "i", "ii", "iii", "iv", "v", "vi"];
        let shown = match get(lvl, "w:numFmt", "w:val").unwrap().as_str() {
            "decimal" => n.to_string(),
            "lowerLetter" => letter(b'a'),
            "upperLetter" => letter(b'A'),
            "lowerRoman" => roman[n as usize].to_string(),
            "upperRoman" => roman[n as usize].to_uppercase(),
            _ => String::new(),
        };
        let ind = if p.contains("<w:ind ") { p } else { lvl };
        let at = get(ind, "w:ind", "w:left").unwrap().parse::<i32>().unwrap() - get(ind, "w:ind", "w:hanging").unwrap().parse::<i32>().unwrap();
        out.push(format!("{level} {} {at}", get(lvl, "w:lvlText", "w:val").unwrap().replace(&format!("%{}", level + 1), &shown)));
    }
    out
}

#[test]
fn an_outline_becomes_one_list_with_every_number_and_place_as_typed() {
    let line = |at: u32, words: &str| if at == 0 { p("", words) } else { p(&format!("<w:ind w:left=\"{at}\"/>"), words) };
    let body = [
        line(0, "I. Culture"), line(720, "A. Symbols"), line(1440, "1. Words"), line(1440, "2. Things"), line(720, "B. Rites"),
        line(0, "II. Climate"), line(720, "A. Warm"), line(1440, "1. Open"), line(2160, "i. One"), line(2160, "ii. Two"), line(2160, "iv. Four"), line(1440, "2, Closed"),
        line(0, "IV. Change"), line(720, "A. Slow"), line(0, "IV. Again"), line(720, "A. Fast"), line(720, "B. Faster"), line(0, "V. End"),
        p("", "Read this part before the class."),
    ].concat();
    let (o, r) = accept(&made(&body, &[]), "list-unmarked");
    assert_eq!(o.len(), 1);
    let after = o[0].after.as_deref().unwrap();
    assert!(after.starts_with("One list of 4 levels") && after.contains("\"iv.\" comes after \"ii.\", \"IV.\" comes after \"II.\", \"IV.\" comes after \"IV.\". They stay") && after.ends_with("\"2,\" becomes \"2.\"."), "{after}");
    assert!(o[0].before.ends_with("... and 6 more lines"));
    let want = ["0 I. 0", "1 A. 720", "2 1. 1440", "2 2. 1440", "1 B. 720", "0 II. 0", "1 A. 720", "2 1. 1440", "3 i. 2160", "3 ii. 2160", "3 iv. 2160", "2 2. 1440", "0 IV. 0", "1 A. 720", "0 IV. 0", "1 A. 720", "1 B. 720", "0 V. 0"];
    assert_eq!(counted(&r.bytes), want);
    assert!(!rules(&r.after).contains(&"list-unmarked"));
}

#[test]
fn items_line_up_however_they_were_set_in() {
    let tab = |ppr: &str, words: &str| p(ppr, "").replace("<w:t></w:t>", &format!("<w:tab/><w:t>{words}</w:t>"));
    let body = [tab("", "1. One"), tab("", "2. Two"), p("<w:ind w:left=\"720\"/>", "3. Three"), p("<w:ind w:firstLine=\"720\"/>", "4. Four"), p("<w:ind w:left=\"1440\" w:hanging=\"720\"/>", "5. Five")].concat();
    let (_, r) = accept(&made(&body, &[]), "list-unmarked");
    assert_eq!(counted(&r.bytes), ["0 1. 720", "0 2. 720", "0 3. 720", "0 4. 720", "0 5. 720"]);
    assert!(!text(&r.bytes, DOC).contains("<w:tab/>"));
}

#[test]
fn a_new_heading_looks_as_its_line_did() {
    let styles = "<w:styles xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\"><w:docDefaults><w:rPrDefault><w:rPr><w:rFonts w:ascii=\"Georgia\" w:hAnsi=\"Georgia\"/></w:rPr></w:rPrDefault></w:docDefaults><w:style w:type=\"paragraph\" w:default=\"1\" w:styleId=\"Normal\"><w:name w:val=\"Normal\"/></w:style><w:style w:type=\"paragraph\" w:styleId=\"Heading1\"><w:name w:val=\"heading 1\"/><w:basedOn w:val=\"Normal\"/><w:pPr><w:spacing w:before=\"100\" w:beforeAutospacing=\"1\"/><w:ind w:left=\"300\"/><w:jc w:val=\"center\"/><w:outlineLvl w:val=\"0\"/></w:pPr><w:rPr><w:rFonts w:ascii=\"Arial\" w:hAnsi=\"Arial\"/><w:i/></w:rPr></w:style></w:styles>";
    let r = fix(&made(&p("<w:ind w:hanging=\"360\"/>", "Office hours"), &[("word/styles.xml", styles)]), &[Choice::answer("heading-unmarked word/document.xml#object=paragraph 1", "1")], false);
    let doc = text(&r.bytes, DOC);
    assert!(doc.contains("<w:pStyle w:val=\"Heading1\"/><w:spacing w:before=\"0\" w:beforeAutospacing=\"0\"/><w:ind w:hanging=\"360\" w:left=\"0\"/><w:jc w:val=\"left\"/></w:pPr><w:r><w:rPr><w:rFonts w:ascii=\"Georgia\" w:hAnsi=\"Georgia\"/><w:i w:val=\"0\"/><w:iCs w:val=\"0\"/></w:rPr>"), "{doc}");
}

#[test]
fn a_table_gets_a_caption_people_can_see() {
    let row = |cells: &[&str]| format!("<w:tr>{}</w:tr>", cells.iter().map(|c| format!("<w:tc>{}</w:tc>", p("", c))).collect::<String>());
    let table = |first: &[&str]| format!("<w:tbl><w:tblPr/><w:tblGrid/>{}{}{}</w:tbl>", row(first), row(&["Work", "Points"]), row(&["Quiz", "10"]));
    let plain = |doc: &str| doc.replace("</w:p>", "\n").split('<').filter_map(|x| x.split_once('>')).map(|x| x.1).collect::<String>();
    let centred = "<w:jc w:val=\"center\"/>";
    let body = [p("", "The course"), p(centred, "How the work is graded"), p("", ""), table(&["Kind", "Weight"]), p("", "More."), table(&["What counts this year"]), p("", "Last."), table(&["Day", "Room"]), p("", "End.")].concat();
    let (o, r) = accept(&made(&body, &[]), "table-caption");
    let suggested: Vec<Option<&str>> = o.iter().map(|o| o.suggestion.as_deref()).collect();
    assert_eq!(suggested, [Some("How the work is graded"), Some("What counts this year"), None]);
    let words = plain(&text(&r.bytes, DOC));
    assert!(words.contains("The course\n\nTable 1. How the work is graded\nKind\n"), "{words}");
    assert!(words.contains("More.\nTable 2. What counts this year\nWork\n"), "{words}");
    assert!(words.contains("Last.\nTable 3. Words for table-caption &amp; \"more\"\nDay\n"), "{words}");
    assert!(!rules(&r.after).contains(&"table-caption"));
    // The row under a title that was moved out names the columns.
    assert!(o[1].action.contains("and mark the next row as its header row.") && text(&r.bytes, DOC).contains("<w:trPr><w:tblHeader/></w:trPr><w:tc><w:p><w:r><w:t>Work"), "{}", text(&r.bytes, DOC));

    // Tables numbered by hand keep those numbers, and get no others.
    let body = [p("", "The course"), p("", "Table 4. Weights"), table(&["Kind", "Weight"]), p("", "More."), table(&["What counts this year"]), p("", "End.")].concat();
    let r = accept(&made(&body, &[]), "table-caption").1;
    let doc = text(&r.bytes, DOC);
    assert!(!doc.contains("SEQ") && plain(&doc).contains("Table 4. Weights\nKind") && plain(&doc).contains("More.\nWhat counts this year\nWork"), "{doc}");

    // A heading above a table stays one, and its words are suggested.
    let body = [p("", "The course"), p("<w:pStyle w:val=\"Heading2\"/>", "Grading"), table(&["Kind", "Weight"]), p("", "End.")].concat();
    let r = accept(&made(&body, &[]), "table-caption").1;
    assert!(plain(&text(&r.bytes, DOC)).contains("Grading\nTable 1. Grading\nKind"));
}

#[test]
fn a_page_break_before_a_typed_number_or_a_title_stays() {
    let brk = |words: &str| p("", words).replace("<w:t>", "<w:br w:type=\"page\"/><w:t>");
    let table = "<w:tbl><w:tblPr/><w:tblGrid/><w:tr><w:tc><w:p><w:r><w:t>Day</w:t></w:r></w:p></w:tc><w:tc><w:p><w:r><w:t>Room</w:t></w:r></w:p></w:tc></w:tr><w:tr><w:tc><w:p><w:r><w:t>Monday</w:t></w:r></w:p></w:tc><w:tc><w:p><w:r><w:t>12</w:t></w:r></w:p></w:tc></w:tr></w:tbl>";
    let body = [p("", "I. One"), brk("II. Two"), p("", "III. Three").replace("<w:t>", "<w:br/><w:t>"), p("", "Some words."), brk("Table 1. Rooms"), table.into(), p("", "End.")].concat();
    let doc = text(&accept(&made(&body, &[]), "list-unmarked").1.bytes, DOC);
    assert!(doc.contains("<w:pageBreakBefore/><w:numPr>") && doc.contains("<w:t>Two</w:t>") && doc.matches("w:type=\"page\"").count() == 1, "{doc}");
    // An empty line before a mark leaves its space.
    assert!(doc.contains("w:before=\""), "{doc}");
    let doc = text(&accept(&made(&body, &[]), "table-caption").1.bytes, DOC);
    assert!(doc.contains("<w:pStyle w:val=\"Caption\"/><w:keepNext/><w:pageBreakBefore/>") && doc.matches("w:type=\"page\"").count() == 1, "{doc}");
}

#[test]
fn a_table_keeps_its_top_line_when_its_title_row_goes() {
    let cell = |line: &str, words: &str| format!("<w:tc><w:tcPr><w:tcW w:w=\"10\" w:type=\"dxa\"/><w:tcBorders>{line}</w:tcBorders></w:tcPr>{}</w:tc>", p("", words));
    let table = |line: &str| {
        let none = "<w:top w:val=\"nil\"/><w:bottom w:val=\"single\"/>";
        format!("<w:tbl><w:tblPr/><w:tblGrid/><w:tr>{}</w:tr><w:tr>{}{}</w:tr><w:tr>{}{}</w:tr></w:tbl>", cell(line, "Rooms this term"), cell(none, "Day"), cell(none, "Room"), cell("", "Monday"), cell("", "12"))
    };
    let after = |line: &str| text(&accept(&made(&[p("", "First."), table(line), p("", "End.")].concat(), &[]), "table-caption").1.bytes, DOC);
    // The table's own line shows again.
    let doc = after("<w:bottom w:val=\"nil\"/>");
    assert_eq!((doc.matches("w:val=\"nil\"").count(), doc.matches("<w:tcBorders><w:bottom w:val=\"single\"/></w:tcBorders>").count()), (0, 2), "{doc}");
    // A line of the title row's own moves down.
    let doc = after("<w:top w:val=\"double\"/><w:bottom w:val=\"nil\"/>");
    assert_eq!(doc.matches("<w:tcBorders><w:top w:val=\"double\"/><w:bottom w:val=\"single\"/></w:tcBorders>").count(), 2, "{doc}");
}
