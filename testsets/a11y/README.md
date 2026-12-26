# The A11Y-1 conformance set

Small inputs, each with the report a checker of the OpenStage accessibility rules
([A11Y-1](../../specs/a11y/A11Y-1.md)) must give for it. The expected findings were worked out by hand from the rules,
not copied from any checker's output.

| Case | Input | What it is about |
|---|---|---|
| `html-clean` | a page | Nothing to find, in the light and the dark scheme. |
| `html-pictures` | a page | Missing, placeholder and file-name descriptions; a decorative picture with a description; an image button and an SVG with no name. |
| `html-headings` | a page | A first heading of level 2, a skipped level, an empty heading. |
| `html-names` | a page | Buttons, fields and links with no name; vague links; the keyboard; a positive tabindex; a misspelt role. |
| `html-ids` | a page | An id used twice; references to ids that are not there. |
| `html-contrast` | a page | Colours in both schemes, large and bold text, text on a picture, a see-through tint. |
| `html-media` | a page | Captions, descriptions, transcripts, sound that starts by itself, an embedded video, a refresh and a marquee. |
| `html-tables` | a page | Header cells. |
| `html-lang-title`, `html-no-lang` | a page | A language tag with an underscore, a placeholder title, no language. |
| `site` | a folder | Pages in a folder and a sub-folder sharing a style sheet; a focus rule reported once; focus shown on a surrounding box (not reported); navigation with no way past; a broken skip link; a page with no title. |
| `epub-clean`, `epub-problems` | EPUB 3 | The package's details and contents list; chapters as pages; one outline for the whole book. |
| `docx-clean`, `docx-problems` | Word | Title, language, headings from styles, pictures, a header row, links, colours from styles. |
| `docx-structure-clean`, `docx-structure-problems` | Word | Lines that stand in for headings, a level 7 heading, typed lists, empty paragraphs; and near misses. |
| `docx-no-headings`, `docx-short` | Word | 12 paragraphs with no heading, in the wrong language, with editing restricted; 11 paragraphs. |
| `docx-links-clean`, `docx-links-problems` | Word | Links that show an address; the same words for different places. |
| `docx-tables-clean`, `docx-tables-problems` | Word | Merged cells, empty rows and columns, a table in a table, captions. |
| `docx-layout-clean`, `docx-layout-problems` | Word | Floating objects, text boxes, shapes, small and justified text, a video, a control, a page header. |
| `pptx-problems` | PowerPoint | Slide titles, pictures, a table, a link, large text on a dark shape. |
| `vtt-clean`, `vtt-reading`, `vtt-broken` | WebVTT | Reading in time; a file that does not start with WEBVTT. |
| `pdf-not-yet` | PDF | Engine 0.1 reads no PDFs, so every PDF rule is not tested. |

Each case is a folder in `cases/` with its input and `expected.json`:

| Member | |
|---|---|
| `input` | The file (or folder) to check, inside the case's folder. |
| `findings` | Every finding the report must have, by `key`, with its `rule` and `status`, and its `variant`, `count` and `params` where given. A report with one more or one fewer fails. |
| `rules` | Rule statuses the report must have. |
| `summary`, `checklist`, `limits`, `kind`, `files` | Where given: summary numbers, the person rules on the checklist (exactly), limits that must be listed, the input's kind and how many files were read. |

## Checking a checker

```bash
node testsets/a11y/check/check_engine.mjs --engine crates/openstage-a11y/target/debug/openstage-a11y
```

Any program that takes `check <input> --json` and prints an A11Y-1 report can be checked this way. The engine's own
tests (`cargo test` in `crates/openstage-a11y`) make the same comparison.

The Word, PowerPoint and EPUB files are made from their parts by `make_cases.mjs`, so nothing here is a binary file that
cannot be read; `node testsets/a11y/make_cases.mjs` writes every case again and `SHA256SUMS.txt`.

## The ratios, worked out

Luminance by A11Y-1 section 3.1, to five places (`L(v)` is one channel's linear value; a grey's luminance is that
value):

| Colour | L |
|---|---|
| `#FFFFFF` | 1 |
| `#949494` (148) | 0.29614 |
| `#999999` (153) | 0.31855 |
| `#AAAAAA` (170) | 0.40198 |
| `#777777` (119) | 0.18447 |
| `#767676` (118) | 0.18116 |
| `#595959` (89) | 0.09990 |
| `#808080` (128) | 0.21586 |
| `#555555` (85) | 0.09084 |
| `#5A5A5A` (90) | 0.10224 |
| `#222222` (34) | 0.01600 |
| `#1F1F1F` (31) | 0.01370 |
| `#111111` (17) | 0.00561 |
| `#000000` | 0 |

| Case | Pair | Ratio | In words | Minimum | Result |
|---|---|---|---|---|---|
| `html-contrast` `#grey` | #777777 on #FFFFFF | 1.05 / 0.23447 = 4.478 | 4.4 | 4.5 | fail (twice) |
| `html-contrast` `#large` | #949494 on #FFFFFF, 24px (18pt) | 1.05 / 0.34614 = 3.033 | 3.0 | 3 | pass |
| `html-contrast` `#boldish` | #949494, 19px bold (14.25pt) | 3.033 | 3.0 | 3 | pass |
| `html-contrast` `#smallbold` | #949494, 18px bold (13.5pt, not large) | 3.033 | 3.0 | 4.5 | fail |
| `html-contrast` `#tint` | #000000 on rgba(0,0,0,.5) over #FFFFFF = #808080 (127.5 rounds to 128) | 0.26586 / 0.05 = 5.317 | 5.3 | 4.5 | pass |
| `html-contrast` `#ok` | #595959 on #FFFFFF | 1.05 / 0.14990 = 7.005 | 7.0 | 4.5 | pass |
| `html-contrast` `#grey`, dark | #555555 on #222222 | 0.14084 / 0.06600 = 2.134 | 2.1 | 4.5 | fail (twice) |
| `html-contrast` `#tint`, dark | #000000 on rgba(0,0,0,.5) over #222222 = #111111 | 0.05561 / 0.05 = 1.112 | 1.1 | 4.5 | fail |
| `html-contrast` `#large`, dark | #949494 on #222222 | 0.34614 / 0.06600 = 5.245 | 5.2 | 3 | pass |
| `site` `#muted`, `#p2` | #999999 on #FFFFFF | 1.05 / 0.36855 = 2.849 | 2.8 | 4.5 | fail |
| `epub-problems` `#faint` | #AAAAAA on #FFFFFF | 1.05 / 0.45198 = 2.323 | 2.3 | 4.5 | fail |
| `docx-clean` (Subtle style) | #767676 on #FFFFFF, 11pt | 1.05 / 0.23116 = 4.542 | 4.5 | 4.5 | pass |
| `docx-problems` paragraph 3 | #999999 on #FFFFFF, 11pt | 2.849 | 2.8 | 4.5 | fail |
| `pptx-look-problems` shape 3 | #B4C6E7 (accent 1, #4472C4, with 40% of its lightness and 60% more) on #FFFFFF, 20pt | 1.05 / 0.60861 = 1.725 | 1.7 | 3 | fail |
| `pptx-look-problems` shape 4 | #FFFFFF on #FFFFFF, 18pt | 1.000 | 1.0 | 3 | fail |
| `pptx-look-clean` shape 5 | #FFFFFF on #203864 (accent 1, 50% darker), 18pt | 1.05 / 0.09056 = 11.595 | 11.5 | 3 | pass |
| `pptx-look-clean` link | #0563C1 on #FFFFFF, 20pt | 1.05 / 0.17806 = 5.897 | 5.8 | 3 | pass |
| `pptx-problems` shape 5 | #5A5A5A on #1F1F1F, 24pt | 0.15224 / 0.06370 = 2.390 | 2.3 | 3 | fail |

## Changes

- **1.2** (2026-12-26): five web page cases and two PowerPoint cases for the new rules. The tables in `html-clean` and
  `html-tables` have captions, `html-contrast` has a heading, and `html-tables` and `site` have one more finding each. The Word file in
  `docx-structure-clean` has a table of contents, and the objects in the layout cases say their size.
- **1.1** (2026-12-26): ten Word cases for the new rules; the table in `docx-clean` has a title, and the one in
  `docx-problems` is reported as having no caption.
- **1.0** (2026-11-16): the first 20 cases.
