# PDF-DOC-1: a document for the suite's PDF writer

Revision 1.1, 2026-12-06. The writer is the crate `openstage-pdf` (`crates/openstage-pdf`), tag `pdf-v0.2.0`. Revision 1.1 adds
`footer`; a document of revision 1.0 is a document of 1.1. (Revision 1.0 was tag `pdf-v0.1.0`, which refuses `footer`.)

A tool that wants a PDF does not lay out pages. It writes what its document is made of, in reading order, as one JSON
object, and the writer lays out the pages and writes a tagged PDF meant to meet PDF/UA-1. So every tool gets the same
tags, bookmarks, links and contents page numbers, on Windows, a Mac and Linux, with no browser engine.

## 1. The document

UTF-8 JSON, one object. A field the format does not name is refused (so a misspelt field is found, not ignored).

| Field | Type | Required | Meaning |
|---|---|---|---|
| `format` | string | yes | Always `"PDF-DOC-1"`. |
| `title` | string | yes, not blank | The title. A PDF reader shows it in its title bar (PDF/UA asks for it). |
| `lang` | string | yes, not blank | The language of the text, a BCP 47 tag: `"en"`, `"fr-CA"`. |
| `author` | string | no | For the file's properties. |
| `creator` | string | no | The program that made the document, for the file's properties. |
| `page` | object | no | `width`, `height` and `margin`, in points (72 to the inch). Default A4 with 2 cm margins: 595.28, 841.89, 56.69. US Letter is 612, 792. The margin is at least 18. |
| `header` | string | no | The words at the top of every page (a running header). Left out: none. |
| `footer` | string | no | Words at the bottom left of every page, beside the page number (revision 1.1). Left out: none. |
| `page_numbers` | boolean | no, default true | A page number at the foot of every page. |
| `bare_first_page` | boolean | no, default false | No header, footer or page number on the first page (a title page). |
| `accent` | string | no | The colour of headings, callout labels and bars, `"#RRGGBB"`. The caller makes sure it is dark enough on white (4.5 to 1). Default near-black. |
| `blocks` | array | yes | The blocks, in reading order (section 2). |

The header, the footer and the page numbers are marked as artifacts, so a screen reader does not read them on every page.

## 2. Blocks

Each block is an object with `kind` and the fields of that kind.

| `kind` | Fields | Becomes |
|---|---|---|
| `title` | `runs` | The document's title in large type, tagged `P` (PDF 1.7 has no title tag). |
| `heading` | `level` (1 to 6), `runs`, `id`, `new_page` | `H1` to `H6`, and a bookmark. `id` lets links and contents go to it. `new_page`: start a new page first. A heading is never left alone at the foot of a page. |
| `paragraph` | `runs`, `id` | `P`. |
| `list` | `ordered`, `start` (default 1), `items` | `L` with `LI`, `Lbl` (the number or bullet) and `LBody`. Each item is an array of blocks. |
| `figure` | `src`, `alt`, `decorative`, `width`, `caption` | `Figure` with `alt` as its description, and `Caption`. `src` names a PNG or JPEG the caller supplies. A picture with no `alt` (or `decorative: true`) is an artifact, and the writer says so in its notes. It is shown at `width` points, never wider than the text or than its own size at 96 pixels to the inch. |
| `table` | `header_rows` (default 1), `rows`, `caption` | `Table`, `TR`, `TH` (scope Column) for the header rows and `TD` for the rest, with `Caption`. Each row is an array of cells; each cell is an array of runs. |
| `callout` | `label`, `blocks` | `Div`: the label in bold first (so its kind is said in words, never by colour alone), then its blocks, on a shaded box with a bar. |
| `code` | `text` | `P` holding `Code`. New lines in `text` are kept. |
| `contents` | `title`, `entries` | The title as `H1` (and a bookmark), then `TOC` with a `TOCI` and a `Link` for each entry. Each entry is `{ "target": id, "words": "...", "level": 1 }`; the writer puts in the page the target is on, and the link's description says it ("Saving your work, page 4"). |
| `page-break` | none | A new page. |

## 3. Runs

A run is `{ "text": "...", "bold": false, "italic": false, "code": false, "link": null }`.

- `code` marks a name on the screen, a key or code: it is tagged `Code`.
- `link` is a web address (`https://`, `mailto:`) or `#id` for a heading or paragraph with that `id`. A link is tagged `Link`
  with a link annotation whose description is its words. A link to an `id` that is not in the document is drawn but not linked.
- New lines (`\n`) in a run start a new line.

## 4. What the writer gives back

The PDF, the number of pages, and notes for the author in plain words: a picture that was not found or could not be read,
a picture with no description, characters the built-in font cannot show, a contents entry whose target is missing.

It refuses, with a reason, a document of another format, with no title, with no language, or with a page too small for its
margins.

## 5. Conformance

The writer asks krilla to check PDF/UA-1 as it writes, so a file that breaks a rule krilla can check is not written. The
crate's tests write a file with every kind of block (`target/pdf-samples/`), and veraPDF's PDF/UA-1 check passes on them
(veraPDF 1.30.3, 2026-12-06). What no checker can judge (good descriptions, a sensible heading order) stays the tool's and
the author's.

## 6. Limits of revision 1.1

- One font family, Source Sans 3 (Latin, Greek and Cyrillic). Text in other scripts is kept and read but drawn as empty boxes;
  the writer says so.
- Left-to-right text only.
- No monospaced font: code is in Source Sans 3 on a shaded band.
- A table row is never split across pages, and the header row is not repeated on the next page.
