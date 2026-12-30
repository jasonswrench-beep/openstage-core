# Repairs of Word and PowerPoint files

What the engine can do about each finding in a Word file (`docx`) or a PowerPoint file (`pptx`), and how a tool asks for it.
The checks are in [A11Y-1](A11Y-1.md) sections 6.3 and 6.4. Web pages are checked, not repaired.

## What a repair promises

1. **The file given is never changed.** A repair makes a new file. The command-line program does not write over one.
2. **What a repair is not about stays as it was.** Only the tags it must change are written anew: every other byte of the part
   is kept, and every other part keeps its packed bytes. Comments, tracked changes, fields and formatting are not touched.
3. **A repair that cannot be made is not made in part**, and it says why.
4. **The new file is checked again**, and the result carries both reports.
5. The same file with the same answers gives the same new file, byte for byte.

It refuses a file with a digital signature, which any change would break, and a file the checks cannot read.

## How much of a person it needs

| Tier | |
|---|---|
| `automatic` | Safe to make without asking. |
| `guided` | Shown first, with a suggestion, and made when a person agrees. |
| `manual` | Needs words only a person can give. |
| `by-hand` | Not made here; the finding's `fix` says what to do in Word or PowerPoint. |

## A Word file

| Rule | Tier | What it does |
|---|---|---|
| `page-title` | automatic when a heading gives the title, else guided (the file's name) | Writes the title in the document's properties. |
| `page-lang` | automatic when the words say the language (50 or more) or the tag is only written wrongly (`en_US`), else guided | Sets the default language. A file that has no styles is given them. |
| `lang-mismatch` | guided | Sets the default language, and the language of text marked as being in the wrong one. |
| `heading-unmarked` | guided | Gives the line Word's own heading style. The line keeps the font, size, bold, italics, place and space it had, so that pages stay as they were. It takes the style's colour, unless that is under 4.5 to 1 on white. A style the file does not have is added. Any other line can be made a heading the same way, by its number. The suggested level is one below the headings the line is under, counted as they are once their own levels are put right. Lines set the same way (centred or not, size, bold) get the same level, and one at the left gets the level below a centred one. |
| `heading-start`, `heading-order` | guided | Moves the heading to the level that follows, and the headings the file had under it by as many levels. A new heading keeps the level it was given. |
| `heading-deep` | guided | Moves the heading to level 6. |
| `heading-empty` | guided | Takes the empty heading out; when it holds something else, makes it ordinary text. |
| `alt-missing`, `alt-weak` | manual | Writes the description, or marks the picture as decorative. A placeholder such as "image" is refused. |
| `contrast-text` | guided | Changes the colour everywhere this pair is used, to the nearest darker or lighter shade that passes. An answer that does not pass is refused. |
| `table-headers` | guided, or by-hand when the first row is one cell across the table, has a cell of more than 80 characters, or is more than half empty | Marks the first row as a header row. |
| `table-caption` | guided when the file gives the title (a numbered line above, such as "Table 2. Costs"; a centred line right above; a first row that is one cell across the table; or a heading right above), else manual | Puts a caption people can see above the table, in Word's Caption style, with a number that Word counts ("Table 1"). A title line becomes the caption where it is and keeps its look. A title row is moved out of the table with the look it had, its top line goes to the row under it, and the row under it is marked as the header row when it names the columns. A heading stays, and its words are only suggested. A file whose tables are numbered by hand keeps those numbers and gets no others. |
| `table-blank` | guided, or by-hand when only one row has anything in it, as in a form to be filled in, or the empty cells are merged or hold a bookmark | Takes out empty rows, and empty columns when nothing in the table is merged. |
| `list-unmarked` | guided | Takes the typed marks off and makes a real list, of as many levels as the outline has. Every number and letter stays as it was typed: one that does not follow the one before it starts another list there, and the offer names it. Only a slip such as `2,` between `1.` and `3.` becomes `2.`, which the offer also says. The marks stay where they were on the page, and a line that began with a page break still starts a new page. Hyphens and asterisks become bullets. |
| `link-name`, `link-vague`, `link-address`, `link-same-words` | manual | Changes the link's words, not where it goes. |
| `object-floating` | guided | Puts the object in line with the text, or marks it as decorative. |
| `spacing-empty` | guided | Takes the empty paragraphs out and puts the height each had on the paragraph before. One that holds a tracked change stays. |
| `text-small` | guided | Makes the text 9 points, or the size given. |
| `text-justified` | guided | Aligns the paragraphs to the left. |
| `control-name` | manual | Gives the control a title. |
| `headings-none`, `table-merged`, `table-nested`, `text-box`, `captions-missing`, `access-restricted` | by-hand | |

Taking an empty heading out can show a skipped level that it hid. A tool shows the new report, and offers what is in it.

## A PowerPoint file

| Rule | Tier | What it does |
|---|---|---|
| `page-title` | automatic when the first slide has a title, else guided (the file's name) | Writes the title in the presentation's properties. |
| `page-lang` | automatic when the words say the language (50 or more) or the tag is only written wrongly, else guided | Sets the language of the text that names none. |
| `lang-mismatch` | guided | Sets the language of text marked as being in the wrong one. |
| `slide-title` | guided when a line at the top of the slide looks like its title, else manual | The line at the top becomes the title and keeps its place and its look; an empty title box goes. With no such line, the words given go in the slide's empty title box when nothing is in its way, where they can be seen, or else in a title just above the slide's top edge, which screen readers read and nobody sees when the slides are shown. The offer says which. The new title is read first when that hides nothing. |
| `slide-title-same` | manual | Gives the slide the title the author types. The offer names every slide with the title and suggests nothing: a number added to it would say nothing about the slide. With no answer the title stays as it is. |
| `slide-order` | automatic for the title; guided for the rest (`above`); by-hand when it would hide something | Moves the title to the start of the reading order, or a thing to just before what stands under it. Nothing changes place on the slide. Things later in the order are drawn over earlier ones, so where a move could change what is seen, it is left to a person. |
| `slide-transition` | guided | Takes the effect or the timing off. Slides then move on with a click. |
| `alt-missing`, `alt-weak` | manual | Writes the description, or marks the object as decorative. |
| `contrast-text` | guided | Changes the colour of that pair on the slide to the nearest shade that passes. Over a picture, it is one that passes on both the darkest and the lightest part under the words. A link keeps the new colour in place of the theme's link colour. |
| `table-headers` | guided, or by-hand as for a Word file | Turns on the table's header row. Cells with a fill of their own keep the text colour they had. |
| `list-unmarked` | guided | Takes the typed marks off and makes real bullets or numbers, with the same numbers. In a list of separate text boxes, each box keeps its place and its number. The words move a little to the right when the number would touch them. |
| `link-vague`, `link-address` | manual | Changes the link's words, not where it goes. |
| `text-small` | guided | Makes the text 9 points as shown, or the size given, allowing for PowerPoint's own shrinking to fit. |
| `table-merged`, `captions-missing` | by-hand | |

Notes, animations, layouts, masters and themes are not changed.

## Asking for repairs

`openstage_a11y::repair::offers(name, bytes, options)` gives the report and one offer for each finding:

```json
{
  "id": "heading-unmarked word/document.xml#object=paragraph 2",
  "rule": "heading-unmarked",
  "tier": "guided",
  "action": "Make this line a real heading.",
  "ask": "level",
  "suggestion": "2",
  "before": "What to bring",
  "after": "Heading 2: What to bring",
  "places": 1
}
```

`id` is the finding's key; when two findings have the same key (Word can give two pictures one number), the later ones end in
`~2`, `~3`. `ask` is `nothing`, `text`, `description`, `level`, `language`, `color` or `points`. With no `suggestion` it needs an
answer.

`repair(name, bytes, choices, automatic, options)` makes the new file. A choice is
`{ "id": "...", "answer": "...", "decorative": false }`; with no `answer`, the suggestion is used. **Every id is a place in the
file that was given**, so all the choices for one file are sent together, not one after another on the file each time made.

```bash
openstage-a11y repairs syllabus.docx --json
openstage-a11y repair syllabus.docx --to "syllabus - accessible.docx" --choices choices.json
```

## Showing a finding

`openstage_a11y::context::context(name, bytes, index, options, load)` gives a tool what to show beside the finding at `index`
of the report, for a Word file, a presentation or a web page: `lines` (the words at the place, marked `here`, and those around
it), `table` (its first rows) and `size`, `picture` (its name, what it is, and the image when it is a kind a web page can show),
and `code` (the tag, in a web page). A finding about the whole file has none of them. A picture on another website is named and
not fetched: `load` is asked only for files in the page's own folder, and never for another computer, a drive or a device; a
program that reads them from a disk uses `paths::on_disk`, which holds to the same.

## How it is tested

`crates/openstage-a11y/tests/repair.rs` makes each repair by itself on the test set's Word files, and looks that its finding is
gone, that only the tags it may touch differ, and that every other part is the same; then all of them together. `tests/repair_slides.rs` does the same for
presentations it makes itself. **Repaired presentations have not been opened in PowerPoint yet** (TESTING-TODO.md).
