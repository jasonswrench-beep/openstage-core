// SPDX-License-Identifier: Apache-2.0
//! A document with every kind of block is written, and the file is looked at: krilla's PDF/UA-1 checks passed (or `write` would have
//! failed), and the parts a screen reader and a PDF reader need are there. The PDFs are also saved under target/pdf-samples so an
//! outside checker (veraPDF) can be run on them; the Mac and Windows builds do that.

use std::collections::HashMap;

use openstage_pdf::{write, write_json, Block, ContentsEntry, Document, PageSetup, Run, FORMAT};

/// A small PNG made here, so the test needs no file: 40 by 20 pixels of one colour.
fn png() -> Vec<u8> {
    fn crc(data: &[u8]) -> u32 {
        let mut c = 0xFFFF_FFFFu32;
        for b in data {
            c ^= *b as u32;
            for _ in 0..8 {
                c = if c & 1 != 0 { 0xEDB8_8320 ^ (c >> 1) } else { c >> 1 };
            }
        }
        !c
    }
    fn adler(data: &[u8]) -> u32 {
        let (mut a, mut b) = (1u32, 0u32);
        for x in data {
            a = (a + *x as u32) % 65521;
            b = (b + a) % 65521;
        }
        (b << 16) | a
    }
    fn chunk(out: &mut Vec<u8>, kind: &[u8], data: &[u8]) {
        out.extend((data.len() as u32).to_be_bytes());
        let mut body = kind.to_vec();
        body.extend(data);
        out.extend(&body);
        out.extend(crc(&body).to_be_bytes());
    }
    let (w, h) = (40u32, 20u32);
    let mut raw = Vec::new();
    for _ in 0..h {
        raw.push(0);
        for _ in 0..w {
            raw.extend([0x2A, 0x6F, 0xB5]);
        }
    }
    // Stored (uncompressed) deflate blocks.
    let mut z = vec![0x78, 0x01];
    for (i, part) in raw.chunks(65535).enumerate() {
        let last = (i + 1) * 65535 >= raw.len();
        z.push(last as u8);
        z.extend((part.len() as u16).to_le_bytes());
        z.extend((!(part.len() as u16)).to_le_bytes());
        z.extend(part);
    }
    z.extend(adler(&raw).to_be_bytes());
    let mut out = vec![0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
    let mut ihdr = Vec::new();
    ihdr.extend(w.to_be_bytes());
    ihdr.extend(h.to_be_bytes());
    ihdr.extend([8, 2, 0, 0, 0]);
    chunk(&mut out, b"IHDR", &ihdr);
    chunk(&mut out, b"IDAT", &z);
    chunk(&mut out, b"IEND", &[]);
    out
}

fn runs(t: &str) -> Vec<Run> {
    vec![Run::plain(t)]
}

fn every_kind() -> Document {
    let long = "This paragraph is long enough to wrap onto several lines, so the writer has to break it at the spaces and keep every word. ".repeat(6);
    let mut blocks = vec![
        Block::Title { runs: runs("A guide to the sample program") },
        Block::Contents {
            title: "Contents".into(),
            entries: vec![
                ContentsEntry { target: "start".into(), words: "Getting started".into(), level: 1 },
                ContentsEntry { target: "save".into(), words: "Saving your work".into(), level: 2 },
                ContentsEntry { target: "later".into(), words: "A topic further on".into(), level: 1 },
            ],
        },
        Block::Heading { level: 1, runs: runs("Getting started"), id: Some("start".into()), new_page: true },
        Block::Paragraph {
            runs: vec![
                Run::plain("Press "),
                Run { text: "Save".into(), bold: true, code: true, ..Run::default() },
                Run::plain(" to keep your work, or read "),
                Run { text: "the help pages".into(), link: Some("https://example.org/help".into()), ..Run::default() },
                Run::plain(" and "),
                Run { text: "the later topic".into(), link: Some("#later".into()), ..Run::default() },
                Run::plain(". "),
                Run { text: "In italics.".into(), italic: true, ..Run::default() },
            ],
            id: None,
        },
        Block::Paragraph { runs: runs(&long), id: None },
        Block::Heading { level: 2, runs: runs("Saving your work"), id: Some("save".into()), new_page: false },
        Block::List { ordered: true, start: 1, items: vec![vec![Block::Paragraph { runs: runs("Open the File menu."), id: None }], vec![Block::Paragraph { runs: runs("Choose Save."), id: None }]] },
        Block::List { ordered: false, start: 1, items: vec![vec![Block::Paragraph { runs: runs("A point."), id: None }], vec![Block::Paragraph { runs: runs("Another point."), id: None }]] },
        Block::Figure { src: "shot.png".into(), alt: Some("The Save button, at the top left of the window.".into()), decorative: false, width: None, caption: Some(runs("Figure 1. The Save button.")) },
        Block::Figure { src: "shot.png".into(), alt: None, decorative: true, width: Some(20.0), caption: None },
        Block::Table {
            header_rows: 1,
            rows: vec![
                vec![runs("Key"), runs("What it does")],
                vec![runs("Ctrl+S"), runs("Saves the file.")],
                vec![runs("Ctrl+Z"), runs("Undoes the last change, and pressed again, the one before it.")],
            ],
            caption: Some(runs("Table 1. Keys")),
        },
        Block::Callout { label: "Note".into(), blocks: vec![Block::Paragraph { runs: runs("A saved file can be opened on any computer."), id: None }] },
        Block::Code { text: "openstage --save \"My guide\"\nsecond line".into() },
    ];
    for i in 0..40 {
        blocks.push(Block::Paragraph { runs: runs(&format!("Filler paragraph {i}, so the later topic is a few pages on. {long}")), id: None });
    }
    blocks.push(Block::Heading { level: 1, runs: runs("A topic further on"), id: Some("later".into()), new_page: false });
    blocks.push(Block::Paragraph { runs: runs("The end."), id: None });
    Document {
        format: FORMAT.into(),
        title: "A guide to the sample program".into(),
        lang: "en".into(),
        author: Some("OpenStage".into()),
        creator: Some("openstage-pdf tests".into()),
        page: PageSetup::default(),
        header: Some("A guide to the sample program".into()),
        footer: Some("Sample Company, 2026".into()),
        page_numbers: true,
        bare_first_page: true,
        accent: Some("#1F3A5F".into()),
        blocks,
    }
}

fn pictures() -> HashMap<String, Vec<u8>> {
    HashMap::from([("shot.png".to_string(), png())])
}

fn save(name: &str, pdf: &[u8]) {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("target").join("pdf-samples");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join(name), pdf).unwrap();
}

/// The file with every compressed stream (the pages' drawing, where the artifact marks are) unpacked after it, so a test can look for
/// a mark wherever it is written.
fn unpacked(pdf: &[u8]) -> Vec<u8> {
    use std::io::Read;
    let mut out = pdf.to_vec();
    let mut at = 0;
    while let Some(i) = pdf[at..].windows(7).position(|w| w == b"stream
").map(|i| i + at) {
        let start = i + 7;
        // "endstream" ends with "stream" too; only a stream's start counts.
        if i > 0 && pdf[i - 1] == b'd' {
            at = start;
            continue;
        }
        let Some(len) = pdf[start..].windows(9).position(|w| w == b"endstream") else { break };
        let mut text = Vec::new();
        if flate2::read::ZlibDecoder::new(&pdf[start..start + len]).read_to_end(&mut text).is_ok() {
            out.extend(text);
        }
        at = start + len;
    }
    out
}

fn has(pdf: &[u8], what: &str) -> bool {
    let all = unpacked(pdf);
    all.windows(what.len()).any(|w| w == what.as_bytes())
}

#[test]
fn every_kind_of_block_makes_a_tagged_pdf_that_passes_the_pdf_ua_checks() {
    let pics = pictures();
    let written = write(&every_kind(), &|s| pics.get(s).cloned()).expect("written");
    save("every-kind.pdf", &written.pdf);
    let pdf = &written.pdf;
    assert!(pdf.starts_with(b"%PDF-1.7"), "PDF/UA-1 is PDF 1.7");
    assert!(written.pages >= 4, "{} pages", written.pages);
    for part in ["/StructTreeRoot", "/MarkInfo", "/Lang", "/Outlines", "/DisplayDocTitle", "pdfuaid", "/Figure", "/Table", "/TH", "/TOC", "/TOCI", "/Link", "/LBody", "/Artifact", "/Alt", "/Caption", "/Code", "/H1", "/H2"] {
        assert!(has(pdf, part), "the PDF has no {part}");
    }
    assert!(written.notes.is_empty(), "{:?}", written.notes);
}

#[test]
fn the_contents_says_the_page_each_topic_is_on() {
    let pics = pictures();
    let doc = every_kind();
    let written = write(&doc, &|s| pics.get(s).cloned()).expect("written");
    // The link annotations say the entry's words and its page; "Getting started" starts a new page after the contents, page 2.
    assert!(has(&written.pdf, "Getting started, page 2"), "no page for the first entry");
    assert!(written.pdf.windows(b"A topic further on, page ".len()).any(|w| w == b"A topic further on, page "));
}

#[test]
fn a_missing_picture_or_a_picture_with_no_description_is_said() {
    let mut doc = every_kind();
    doc.blocks.push(Block::Figure { src: "gone.png".into(), alt: Some("x".into()), decorative: false, width: None, caption: None });
    doc.blocks.push(Block::Figure { src: "shot.png".into(), alt: Some("  ".into()), decorative: false, width: None, caption: None });
    let pics = pictures();
    let written = write(&doc, &|s| pics.get(s).cloned()).expect("written");
    assert!(written.notes.iter().any(|n| n.contains("gone.png") && n.contains("not found")), "{:?}", written.notes);
    assert!(written.notes.iter().any(|n| n.contains("no description")), "{:?}", written.notes);
}

#[test]
fn a_document_without_a_title_or_a_language_or_with_another_format_is_refused() {
    let none = |_: &str| None;
    let mut d = every_kind();
    d.title = " ".into();
    assert!(write(&d, &none).unwrap_err().contains("title"));
    let mut d = every_kind();
    d.lang = String::new();
    assert!(write(&d, &none).unwrap_err().contains("language"));
    let mut d = every_kind();
    d.format = "PDF-DOC-9".into();
    assert!(write(&d, &none).unwrap_err().contains("PDF-DOC-1"));
}

#[test]
fn the_json_form_reads_and_an_unknown_field_is_refused() {
    let json = r##"{"format":"PDF-DOC-1","title":"Short","lang":"fr","page":{"width":612,"height":792,"margin":54},
      "blocks":[{"kind":"heading","level":1,"runs":[{"text":"Bonjour"}],"id":"b"},
                {"kind":"paragraph","runs":[{"text":"Un paragraphe, avec "},{"text":"un lien","link":"#b"},{"text":"."}]},
                {"kind":"page-break"},
                {"kind":"callout","label":"Attention","blocks":[{"kind":"paragraph","runs":[{"text":"Texte."}]}]}]}"##;
    let written = write_json(json, &|_| None).expect("written");
    save("json-letter-fr.pdf", &written.pdf);
    assert_eq!(written.pages, 2);
    assert!(has(&written.pdf, "/Lang(fr)"));
    let bad = json.replace("\"title\":\"Short\"", "\"title\":\"Short\",\"colour\":1");
    assert!(write_json(&bad, &|_| None).unwrap_err().contains("could not be read"));
}

#[test]
fn the_same_document_makes_the_same_file_twice() {
    let pics = pictures();
    let a = write(&every_kind(), &|s| pics.get(s).cloned()).unwrap().pdf;
    let b = write(&every_kind(), &|s| pics.get(s).cloned()).unwrap().pdf;
    assert_eq!(a, b);
}
