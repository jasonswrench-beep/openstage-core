# openstage-pdf

The suite's PDF writer. A tool gives it a document as a plain list of blocks (format PDF-DOC-1,
[`specs/pdf/PDF-DOC-1.md`](../../specs/pdf/PDF-DOC-1.md)) and gets back a tagged PDF meant to meet PDF/UA-1: headings,
paragraphs, lists, pictures with their descriptions, tables with header cells, callouts, code, links, bookmarks and a list of
contents with page numbers. It needs no browser engine, so it works the same on Windows, a Mac and Linux.

```rust
let written = openstage_pdf::write_json(&json, &|src| std::fs::read(folder.join(src)).ok())?;
std::fs::write(path, &written.pdf)?;
for note in written.notes { /* tell the author */ }
```

## Checks

- `cargo test`: line breaking, every kind of block, the contents page numbers, the refusals, and that the same document makes
  the same file twice. krilla checks the PDF/UA-1 rules it can while writing; the samples go to `target/pdf-samples/`.
- `CHECK PDF-UA.bat` (double-click on Windows): the tests, then veraPDF's PDF/UA-1 check on the samples. It needs veraPDF
  installed in `%USERPROFILE%\verapdf` and Java.

## What is inside, and their licences

- [krilla](https://github.com/LaurenzV/krilla) 0.8 (MIT or Apache-2.0) writes the PDF; rustybuzz (MIT) measures text the way
  krilla draws it; unicode-linebreak (Apache-2.0) finds where a line may break. Every dependency is MIT, Apache-2.0, BSD, Zlib
  or Unicode-3.0 (checked 2026-12-06 with `cargo metadata`).
- The fonts in `fonts/`: Source Sans 3 Regular, Italic, Bold and Bold Italic, by Adobe, under the SIL Open Font License 1.1
  (`fonts/LICENSE-SourceSans3.md`). They are built into the program. **A tool that ships this crate must ship that licence
  file too** (in its NOTICE or third-party list), as the licence asks.
