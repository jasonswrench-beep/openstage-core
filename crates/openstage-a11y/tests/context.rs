//! What a tool is given to show beside each finding (`specs/a11y/REPAIRS.md`, "Showing a finding").

use openstage_a11y::check_bytes;
use openstage_a11y::context::{context, Context};
use openstage_a11y::zip::Zip;
use std::collections::BTreeMap;

fn read(case: &str, file: &str) -> Vec<u8> {
    std::fs::read(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testsets/a11y/cases").join(case).join(file)).unwrap()
}

/// Every finding of a case, with what is shown for it.
fn all(case: &str, file: &str) -> Vec<(openstage_a11y::Finding, Context)> {
    let bytes = read(case, file);
    let report = check_bytes(file, &bytes, &Default::default()).unwrap();
    assert!(!report.findings.is_empty());
    report.findings.iter().enumerate().map(|(i, f)| (f.clone(), context(file, &bytes, i, &Default::default(), &|_| None).unwrap())).collect()
}

fn of<'a>(list: &'a [(openstage_a11y::Finding, Context)], rule: &str) -> &'a Context {
    &list.iter().find(|(f, _)| f.rule == rule).unwrap_or_else(|| panic!("no {rule}")).1
}

#[test]
fn a_word_file() {
    for case in ["docx-problems", "docx-layout-problems", "docx-links-problems", "docx-structure-problems", "docx-tables-problems"] {
        for (f, c) in all(case, "problems.docx") {
            let object = f.at.object.as_deref().unwrap_or("");
            if object.starts_with("paragraph ") || object.starts_with("link ") {
                assert_eq!(c.lines.iter().filter(|l| l.here).count(), 1, "{}", f.key);
                assert!(c.lines.len() <= 7);
            } else if object.starts_with("table ") {
                assert!(!c.table.is_empty() && c.size.unwrap().0 >= c.table.len(), "{}", f.key);
            }
            if f.rule == "text-box" {
                assert_eq!(c.lines.iter().find(|l| l.here).unwrap().text, "Office hours are on Monday");
            }
            if f.rule.starts_with("alt-") {
                assert!(c.picture.is_some(), "{}", f.key);
            }
        }
    }
}

#[test]
fn a_presentation() {
    for case in ["pptx-problems", "pptx-look-problems"] {
        for (f, c) in all(case, "problems.pptx") {
            if f.rule == "alt-missing" {
                assert!(c.picture.is_some(), "{}", f.key);
            }
            if f.rule == "contrast-text" {
                assert!(c.lines.iter().any(|l| l.here), "{}", f.key);
            }
        }
    }
}

#[test]
fn a_web_page_shows_the_tag_and_a_picture_from_its_own_folder() {
    let page = br#"<html lang="en"><title>Tides</title><body><h1>Tides</h1><p>See <a href="x.html">click here</a> for more.</p><img src="img/moon.png"><img src="https://example.org/a.png"></body></html>"#;
    let report = check_bytes("page.html", page, &Default::default()).unwrap();
    let asked = std::cell::RefCell::new(Vec::new());
    let load = |p: &str| {
        asked.borrow_mut().push(p.to_string());
        Some(b"PNG".to_vec())
    };
    let got: Vec<_> = report.findings.iter().enumerate().map(|(i, f)| (f.clone(), context("page.html", page, i, &Default::default(), &load).unwrap())).collect();
    let link = of(&got, "link-vague");
    assert_eq!(link.lines[0].text, "click here");
    assert!(link.lines[0].here && link.lines[1].text == "See click here for more.");
    let pictures: Vec<_> = got.iter().filter(|(f, _)| f.rule == "alt-missing").map(|(_, c)| c.picture.clone().unwrap()).collect();
    assert_eq!((pictures[0].media.as_str(), pictures[0].bytes.as_slice()), ("image/png", &b"PNG"[..]));
    assert!(pictures[1].bytes.is_empty(), "a picture on another site is not fetched");
    assert_eq!(asked.into_inner(), ["img/moon.png"]);
}

#[test]
fn a_finding_that_is_not_there() {
    assert!(context("problems.docx", &read("docx-problems", "problems.docx"), 999, &Default::default(), &|_| None).is_err());
}

#[test]
fn the_picture_itself_from_a_word_file() {
    // Two pictures that Word gave the same number: each finding shows its own.
    let picture = |rel: &str| {
        format!("<w:p><w:r><w:drawing><wp:inline><wp:docPr id=\"1\" name=\"Picture 1\"/><a:graphic><a:graphicData uri=\"http://schemas.openxmlformats.org/drawingml/2006/picture\"><pic:pic><pic:blipFill><a:blip r:embed=\"{rel}\"/></pic:blipFill></pic:pic></a:graphicData></a:graphic></wp:inline></w:drawing></w:r></w:p>")
    };
    let doc = format!(
        "<w:document xmlns:w=\"w\" xmlns:r=\"r\" xmlns:wp=\"wp\" xmlns:a=\"a\" xmlns:pic=\"pic\"><w:body><w:p><w:r><w:t>The moon</w:t></w:r></w:p>{}{}{}</w:body></w:document>",
        picture("rId91"),
        picture("rId92"),
        picture("rId93")
    );
    let rels = "<Relationships><Relationship Id=\"rId91\" Type=\"image\" Target=\"media/a.png\"/><Relationship Id=\"rId92\" Type=\"image\" Target=\"media/b.jpg\"/><Relationship Id=\"rId93\" Type=\"image\" Target=\"media/c.emf\"/></Relationships>";
    let base = std::fs::read(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testsets/a11y/cases/docx-clean/clean.docx")).unwrap();
    let parts = [("word/document.xml", doc.as_str()), ("word/_rels/document.xml.rels", rels), ("word/media/a.png", "first"), ("word/media/b.jpg", "second"), ("word/media/c.emf", "third")];
    let parts: BTreeMap<String, Vec<u8>> = parts.iter().map(|(n, t)| (n.to_string(), t.as_bytes().to_vec())).collect();
    let bytes = Zip::open(&base).unwrap().with_changed(&parts).unwrap();
    let report = check_bytes("moon.docx", &bytes, &Default::default()).unwrap();
    let shown: Vec<_> = (0..report.findings.len())
        .filter(|&i| report.findings[i].rule == "alt-missing")
        .map(|i| context("moon.docx", &bytes, i, &Default::default(), &|_| None).unwrap().picture.unwrap())
        .map(|p| (p.media, String::from_utf8(p.bytes).unwrap()))
        .collect();
    let want = [("image/png", "first"), ("image/jpeg", "second"), ("", "")];
    assert_eq!(shown, want.map(|(a, b)| (a.to_string(), b.to_string())));
}

#[test]
fn a_drawing_made_of_many_shapes_is_one_picture() {
    let base = read("pptx-problems", "problems.pptx");
    let path = "ppt/slides/slide1.xml";
    let xml = String::from_utf8(Zip::open(&base).unwrap().read(path).unwrap()).unwrap();
    let shape = |id: u32, more: &str| format!("<p:sp><p:nvSpPr><p:cNvPr id=\"{id}\" name=\"Oval {id}\"{more}/><p:cNvSpPr/><p:nvPr/></p:nvSpPr><p:spPr/></p:sp>");
    let group = |id: u32, inside: &str| format!("<p:grpSp><p:nvGrpSpPr><p:cNvPr id=\"{id}\" name=\"Group {id}\"/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr/>{inside}</p:grpSp>");
    let drawing = group(900, &[shape(901, ""), group(902, &(shape(903, "") + &shape(904, ""))), shape(905, " descr=\"The sun\"")].concat());
    let changed = xml.replace("</p:spTree>", &[drawing, group(910, &shape(911, "")), shape(920, ""), "</p:spTree>".into()].concat());
    let bytes = Zip::open(&base).unwrap().with_changed(&BTreeMap::from([(path.to_string(), changed.into_bytes())])).unwrap();
    let report = check_bytes("a.pptx", &bytes, &Default::default()).unwrap();
    let ids: Vec<&str> = report.findings.iter().filter(|f| f.rule == "alt-missing").filter_map(|f| f.at.id.as_deref()).filter(|i| i.starts_with('9')).collect();
    assert_eq!(ids, ["920", "900", "911"]);
}
