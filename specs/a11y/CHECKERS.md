# What campus accessibility checkers look for

Checked 2026-12-26 against what each maker or campus publishes. OpenStage Access is meant to leave a Word file that these
checkers accept, and to report on slides and web pages, so each of their published checks has an A11Y-1 rule here, or a reason
why not. **This is a map of
published checks, not a promise of the same score**: nobody outside can see how a checker decides, and only uploading a
file shows what it says.

## A Word file

| What is checked | Ally | YuJa Panorama | Accessibility+ (D2L) | Microsoft Word | A11Y-1 rule |
|---|---|---|---|---|---|
| Description on pictures | Major | Major | Yes | Error | `alt-missing`, `alt-weak` |
| Contrast | Major | Major | Yes | Warning | `contrast-text` |
| No headings | Major, from 12 paragraphs | Major | Yes | Tip | `headings-none` (fails from 12 paragraphs, needs review under) |
| First heading not level 1 | Major | Major | | | `heading-start` |
| Heading levels skipped | Minor | Minor | | | `heading-order` |
| Headings deeper than 6 | Minor | Minor | | | `heading-deep` |
| Table with no header row | Major | Major | Yes | Error | `table-headers` |
| Table with no caption | | Major | | | `table-caption` |
| Merged, split or nested cells | | | | Warning | `table-merged`, `table-nested` |
| Document title | | Major | Yes | | `page-title` |
| Language not set | Minor | Minor | Yes | | `page-lang` |
| Wrong language set | Minor | Minor | Yes | | `lang-mismatch` |
| Link words | | Minor | Yes | | `link-vague`, `link-name`, `link-address`, `link-same-words` |
| Typed lists | | Minor | Yes | | `list-unmarked` |
| Picture not in line with the text | | Minor | | | `object-floating` |
| Text under 9 points | | Minor | Yes | | `text-small` |
| Justified text | | Minor | | | `text-justified` |
| Names on form controls | | | | Error | `control-name` |
| Editing restricted | | | | Error | `access-restricted` |
| Damaged or protected with a password | Severe | Severe | | | The engine says that it cannot check the file, and why |
| Old file format | | Off by default | | | Not checked: only .docx is read |

Accessibility+ publishes groups of checks, not single ones, so "Yes" there means that the group names it.

## A PowerPoint file

| What is checked | Ally | YuJa Panorama | A11Y-1 rule |
|---|---|---|---|
| Description on pictures | Major | Major | `alt-missing`, `alt-weak` |
| Contrast | Major | Major | `contrast-text`, also over most pictures (not in tables, charts and diagrams) |
| Slide titles | Major, as headings: one title for each 7 slides | Major | `slide-title` (every slide), `slide-title-same` |
| Document title | | Major | `page-title` |
| Table with no header row | Major | Major | `table-headers`; also `table-merged` |
| Transitions | | Major | `slide-transition` (any effect or timing needs review; YuJa does not say which it counts) |
| Link words | | Minor | `link-vague`, `link-address` |
| Language not set, or the wrong one | Minor | Minor | `page-lang`, `lang-mismatch` |
| Text under 9 points | | Minor | `text-small` |
| Reading order | | Minor | `slide-order` (a title read late, a thing read after what stands under it); a person checks the rest (`reading-order`) |
| Damaged or protected with a password | Severe | Severe | The engine says that it cannot check the file, and why |
| Old file format | | Off by default | Not checked: only .pptx is read |

## A web page

Ally publishes no weight for some of its checks; those say "Yes".

| What is checked | Ally | YuJa Panorama | A11Y-1 rule |
|---|---|---|---|
| Description on pictures; not a placeholder or a file name | Major | Major | `alt-missing`, `alt-weak` |
| Description over 120 characters | | Major | `alt-long` |
| Description repeats the link's or button's words | Major | | `alt-repeats` |
| Decorative picture in a link or button with no words | | Minor | `link-name`, `control-name` |
| Contrast | Major | Major | `contrast-text` |
| No headings; first heading not level 1; empty heading | Major | Major (no headings) | `headings-none`, `heading-start`, `heading-empty` |
| Heading levels skipped; deeper than 6 | Minor | Minor | `heading-order`, `heading-deep` |
| Heading over 120 characters | | Minor | `heading-long` |
| More than 3,000 words | | Minor | `page-long` |
| Table with no header cells; with no content; with no caption | Major | Major | `table-headers`, `table-empty`, `table-caption` |
| Caption typed as a cell | Major | | `table-caption` (variant `cell`) |
| Header cells with no scope | Major, in large tables | Major | `table-scope` |
| Link words | Minor | Minor | `link-name`, `link-vague`, `link-address` |
| Two links side by side to one place | | Minor | `link-adjacent` |
| Text under 9 points | | Minor | `text-small` |
| Typed lists | | Minor | `list-unmarked` |
| List items outside lists, and other things in them | Yes; Minor for description lists | Severe | `list-structure` |
| Zoom turned off | Yes, up to 5 times | Severe | `zoom-blocked` |
| Video captions; audio description | Major | Major (captions) | `captions-missing`, `audio-description` (a person looks at embedded players) |
| Labels on fields; names on buttons | Major | Major (buttons) | `control-name`, `control-label`, `group-unnamed` |
| Title on frames | Yes | Major | `frame-title` |
| Page title; language, on the page and its parts | Minor for language | Off by default | `page-title`, `page-lang`, `lang-part` |
| An id or an access key used twice | Yes | Major | `id-duplicate`, `accesskey-duplicate` |
| Outdated elements | | Major | `tag-outdated` |
| ARIA roles and attributes | Yes | | `role-unknown`, `aria-unknown`, `aria-required`, `id-reference` |
| Order of the Tab key; main part; a way past navigation | Yes | | `focus-order`, `landmark-main`, `bypass-blocks` |

**Not covered for web pages**: the size of things to press (YuJa, Major), since the engine does not lay a page out; links that
no longer work (YuJa, off by default), since it never goes online; picture maps made by a server; which ARIA attributes and
values each role allows; a table header over 120 characters (YuJa, Minor); and whether captions were made by a person.

## Other checkers

- **UDOIT** (Canvas) reads uploaded Word, PowerPoint, Excel and PDF files. Its pages name missing descriptions in Word and
  PowerPoint files and do not list the rest by file type.
- **They do not read uploaded Word files**, by the guides read: Canvas's editor checker, Brightspace's basic checker, the
  Moodle toolkit's heatmap, and Pope Tech's Canvas guide.

**Not known**: how YuJa Panorama recognises a table's caption. `table-caption` accepts a title or description in the table's
properties, or a paragraph in the Caption style directly above or below. The repair writes the caption, which people can see. Test both in Panorama before relying on either.

Sources: [Ally](https://help.anthology.com/ally-lms/en/administrators/ally-accessibility-checklist.html),
[YuJa Panorama](https://support.yuja.com/hc/en-us/articles/360053990193),
[Accessibility+](https://community.d2l.com/brightspace/kb/articles/33653-what-accessibility-checks-for-in-content),
[Microsoft](https://support.microsoft.com/en-gb/accessibility/office-accessibility/rules-for-the-accessibility-checker),
[UDOIT and Canvas](https://kb.wisc.edu/158672), [UDOIT on files](https://it.umn.edu/node/157701),
[Brightspace](https://www.uvm.edu/it/kb/article/brightspace-accessibility-checker-and-ally/),
[Moodle](https://teachinghub.bath.ac.uk/guide/moodle-accessibility-plus-toolkit/),
[Pope Tech](https://teaching.uoregon.edu/resources/popetech-accessibility-guide).
