# What campus accessibility checkers look for in a Word file

Checked 2026-12-26 against what each maker or campus publishes. OpenStage Access is meant to leave a Word file that these
checkers accept, so each of their published checks has an A11Y-1 rule here, or a reason why not. **This is a map of
published checks, not a promise of the same score**: nobody outside can see how a checker decides, and only uploading a
file shows what it says.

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

- **UDOIT** (Canvas) reads uploaded Word, PowerPoint, Excel and PDF files. Its pages name missing descriptions in Word and
  PowerPoint files and do not list the rest by file type.
- **They do not read uploaded Word files**, by the guides read: Canvas's editor checker, Brightspace's basic checker, the
  Moodle toolkit's heatmap, and Pope Tech's Canvas guide.

**Not known**: how YuJa Panorama recognises a table's caption. `table-caption` accepts a title or description in the table's
properties, or a paragraph in the Caption style directly above or below. Test both in Panorama before relying on either.

Sources: [Ally](https://help.anthology.com/ally-lms/en/administrators/ally-accessibility-checklist.html),
[YuJa Panorama](https://support.yuja.com/hc/en-us/articles/360053990193),
[Accessibility+](https://community.d2l.com/brightspace/kb/articles/33653-what-accessibility-checks-for-in-content),
[Microsoft](https://support.microsoft.com/en-gb/accessibility/office-accessibility/rules-for-the-accessibility-checker),
[UDOIT and Canvas](https://kb.wisc.edu/158672), [UDOIT on files](https://it.umn.edu/node/157701),
[Brightspace](https://www.uvm.edu/it/kb/article/brightspace-accessibility-checker-and-ally/),
[Moodle](https://teachinghub.bath.ac.uk/guide/moodle-accessibility-plus-toolkit/),
[Pope Tech](https://teaching.uoregon.edu/resources/popetech-accessibility-guide).
