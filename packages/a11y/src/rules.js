// Made by tools/sync_a11y_rules.mjs from specs/a11y/rules.json; change that file, not this one.
export default {
  "catalogue": "A11Y-1",
  "revision": "1.3",
  "wcag": "2.1",
  "statuses": [
    { "id": "pass", "word": "Pass", "symbol": "✓" },
    { "id": "fail", "word": "Fail", "symbol": "✗" },
    { "id": "needs-review", "word": "Needs review", "symbol": "?" },
    { "id": "not-tested", "word": "Not tested", "symbol": "○" },
    { "id": "not-applicable", "word": "Not applicable", "symbol": "–" }
  ],
  "criteria": {
    "1.1.1": { "name": "Non-text Content", "level": "A" },
    "1.2.1": { "name": "Audio-only and Video-only (Prerecorded)", "level": "A" },
    "1.2.2": { "name": "Captions (Prerecorded)", "level": "A" },
    "1.2.5": { "name": "Audio Description (Prerecorded)", "level": "AA" },
    "1.3.1": { "name": "Info and Relationships", "level": "A" },
    "1.3.2": { "name": "Meaningful Sequence", "level": "A" },
    "1.4.1": { "name": "Use of Color", "level": "A" },
    "1.4.2": { "name": "Audio Control", "level": "A" },
    "1.4.3": { "name": "Contrast (Minimum)", "level": "AA" },
    "1.4.4": { "name": "Resize Text", "level": "AA" },
    "1.4.11": { "name": "Non-text Contrast", "level": "AA" },
    "2.1.1": { "name": "Keyboard", "level": "A" },
    "2.2.1": { "name": "Timing Adjustable", "level": "A" },
    "2.2.2": { "name": "Pause, Stop, Hide", "level": "A" },
    "2.3.1": { "name": "Three Flashes or Below Threshold", "level": "A" },
    "2.4.1": { "name": "Bypass Blocks", "level": "A" },
    "2.4.2": { "name": "Page Titled", "level": "A" },
    "2.4.3": { "name": "Focus Order", "level": "A" },
    "2.4.4": { "name": "Link Purpose (In Context)", "level": "A" },
    "2.4.5": { "name": "Multiple Ways", "level": "AA" },
    "2.4.6": { "name": "Headings and Labels", "level": "AA" },
    "2.4.7": { "name": "Focus Visible", "level": "AA" },
    "3.1.1": { "name": "Language of Page", "level": "A" },
    "3.1.2": { "name": "Language of Parts", "level": "AA" },
    "3.3.2": { "name": "Labels or Instructions", "level": "A" },
    "4.1.1": { "name": "Parsing", "level": "A" },
    "4.1.2": { "name": "Name, Role, Value", "level": "A" }
  },
  "rules": [
    {
      "id": "alt-missing",
      "kind": "machine",
      "title": "Pictures with no description",
      "wcag": ["1.1.1"],
      "basis": "requirement",
      "checks": ["source", "html", "epub", "docx", "pptx", "pdf"],
      "message": "This picture has no description and is not marked as decorative.",
      "fix": "Write a short description of what the picture shows or does, or mark it as decorative if it adds nothing."
    },
    {
      "id": "alt-weak",
      "kind": "machine",
      "title": "Descriptions that say nothing about the picture",
      "wcag": ["1.1.1"],
      "basis": "requirement",
      "checks": ["source", "html", "epub", "docx", "pptx", "pdf"],
      "message": "This picture's description says nothing about it: \"{alt}\".",
      "fix": "Replace the description with words that say what the picture shows or does."
    },
    {
      "id": "alt-decorative-text",
      "kind": "machine",
      "title": "Decorative pictures that also have a description",
      "wcag": ["1.1.1"],
      "basis": "requirement",
      "checks": ["source", "html", "epub"],
      "message": "This picture is marked as decorative but also has a description.",
      "fix": "Remove the description, or stop marking the picture as decorative."
    },
    {
      "id": "heading-empty",
      "kind": "machine",
      "title": "Headings with no words",
      "wcag": ["1.3.1", "2.4.6"],
      "basis": "requirement",
      "checks": ["source", "html", "epub", "docx", "pdf"],
      "message": "This heading has no words.",
      "fix": "Write the heading's words, or make it ordinary text."
    },
    {
      "id": "heading-order",
      "kind": "machine",
      "title": "Headings that skip a level",
      "wcag": ["1.3.1", "2.4.6"],
      "basis": "practice",
      "checks": ["source", "html", "epub", "docx", "pdf"],
      "message": "A level {level} heading follows a level {previous} heading, so a level is skipped.",
      "fix": "Use level {expected} here, or change the headings so that none is skipped."
    },
    {
      "id": "heading-start",
      "kind": "machine",
      "title": "Headings that do not start at level 1",
      "wcag": ["1.3.1", "2.4.6"],
      "basis": "practice",
      "checks": ["source", "html", "epub", "docx", "pdf"],
      "message": "The first heading is level {level}, not level 1.",
      "fix": "Make the main heading level 1."
    },
    {
      "id": "page-lang",
      "kind": "machine",
      "title": "Documents that do not say their language",
      "wcag": ["3.1.1"],
      "basis": "requirement",
      "checks": ["source", "html", "epub", "docx", "pptx", "pdf"],
      "message": "The {what} does not say what language it is in.",
      "variants": {
        "invalid": "The {what} says its language is \"{lang}\", which is not a language tag."
      },
      "fix": "Set the language (such as en or en-US)."
    },
    {
      "id": "page-title",
      "kind": "machine",
      "title": "Documents with no title",
      "wcag": ["2.4.2"],
      "basis": "requirement",
      "checks": ["source", "html", "epub", "docx", "pptx", "pdf"],
      "message": "The {what} has no title.",
      "variants": {
        "placeholder": "The {what}'s title is a placeholder: \"{title}\"."
      },
      "fix": "Give it a title that says what it is about."
    },
    {
      "id": "pdf-title-shown",
      "kind": "machine",
      "title": "PDFs that show their file name instead of their title",
      "wcag": ["2.4.2"],
      "basis": "requirement",
      "checks": ["pdf"],
      "message": "The PDF shows its file name in the title bar instead of its title.",
      "fix": "Make the PDF with \"Display document title\" (DisplayDocTitle) turned on."
    },
    {
      "id": "pdf-tagged",
      "kind": "machine",
      "title": "PDFs with no tags",
      "wcag": ["1.3.1"],
      "basis": "requirement",
      "checks": ["pdf"],
      "message": "The PDF has no tags, so a screen reader cannot tell headings, lists or pictures from other text.",
      "fix": "Make the PDF again with tags turned on (a tagged PDF)."
    },
    {
      "id": "control-name",
      "kind": "machine",
      "title": "Buttons and fields with no name",
      "wcag": ["4.1.2"],
      "basis": "requirement",
      "checks": ["source", "html", "epub", "docx"],
      "message": "This {role} has no name, so a screen reader cannot say what it is.",
      "fix": "Give it a visible label, or a name for screen readers (aria-label; in Word, the title in the control's properties)."
    },
    {
      "id": "link-name",
      "kind": "machine",
      "title": "Links with no words",
      "wcag": ["2.4.4", "4.1.2"],
      "basis": "requirement",
      "checks": ["source", "html", "epub", "docx", "pptx", "pdf"],
      "message": "This link has no words, so a screen reader cannot say where it goes.",
      "fix": "Put words in the link that say where it goes."
    },
    {
      "id": "link-vague",
      "kind": "machine",
      "title": "Links whose words say nothing about where they go",
      "wcag": ["2.4.4"],
      "basis": "requirement",
      "checks": ["source", "html", "epub", "docx", "pptx"],
      "message": "This link says only \"{text}\", which says nothing about where it goes.",
      "fix": "Use words that say where the link goes, such as the title of the page it opens."
    },
    {
      "id": "id-duplicate",
      "kind": "machine",
      "title": "Ids used more than once",
      "wcag": ["4.1.1"],
      "basis": "requirement",
      "checks": ["html", "epub"],
      "message": "The id \"{id}\" is used {count} times; each id may be used only once.",
      "fix": "Give each element its own id, and update anything that refers to it."
    },
    {
      "id": "id-reference",
      "kind": "machine",
      "title": "References to ids that are not there",
      "wcag": ["1.3.1", "4.1.2"],
      "basis": "requirement",
      "checks": ["html", "epub"],
      "message": "{attribute} refers to \"{id}\", which is not on the page.",
      "fix": "Point it at an element that is there, or remove the reference."
    },
    {
      "id": "role-unknown",
      "kind": "machine",
      "title": "Roles that do not exist",
      "wcag": ["4.1.2"],
      "basis": "requirement",
      "checks": ["html", "epub"],
      "message": "The role \"{role}\" does not exist, so screen readers ignore it.",
      "fix": "Use one of the ARIA roles, or remove the role."
    },
    {
      "id": "landmark-main",
      "kind": "machine",
      "title": "Pages with no main part",
      "wcag": ["1.3.1", "2.4.1"],
      "basis": "practice",
      "checks": ["html"],
      "message": "The page has no main part (a main element).",
      "fix": "Put the page's own content in a main element."
    },
    {
      "id": "bypass-blocks",
      "kind": "machine",
      "title": "Pages with no way to skip past repeated parts",
      "wcag": ["2.4.1"],
      "basis": "requirement",
      "checks": ["html"],
      "message": "The page repeats a navigation block and has no way to skip past it: no main part, no headings and no skip link.",
      "variants": {
        "skip-target": "The link that skips to the content goes to \"#{id}\", which is not on the page."
      },
      "fix": "Add a link at the top that skips to the content, or a main element and headings."
    },
    {
      "id": "contrast-text",
      "kind": "machine",
      "title": "Text whose colours are too close",
      "wcag": ["1.4.3"],
      "basis": "requirement",
      "checks": ["source", "html", "epub", "docx", "pptx", "pdf"],
      "message": "{foreground} on {background} is {ratio} to 1; {size} text needs at least {minimum} to 1.",
      "variants": {
        "uncertain-bold": "{foreground} on {background} is {ratio} to 1, which is enough only if the text is bold, and it could not be told whether it is.",
        "picture": "{foreground} is about {ratio} to 1 on the picture behind it, which is near {background} there; {size} text needs at least {minimum} to 1.",
        "unknown-background": "The text's colour is {foreground}, but what is behind it (a picture or a gradient) could not be measured."
      },
      "fix": "Make the text darker or its background lighter (or the other way round) until they reach {minimum} to 1."
    },
    {
      "id": "contrast-graphic",
      "kind": "machine",
      "title": "Marks and controls whose colours are too close",
      "wcag": ["1.4.11"],
      "basis": "requirement",
      "checks": ["source"],
      "message": "{foreground} against {background} is {ratio} to 1; a mark or a control needs at least 3 to 1.",
      "fix": "Choose colours further apart until they reach 3 to 1."
    },
    {
      "id": "keyboard-reach",
      "kind": "machine",
      "title": "Things that can be clicked but not reached with the keyboard",
      "wcag": ["2.1.1"],
      "basis": "requirement",
      "checks": ["source", "html", "epub"],
      "message": "This {what} reacts to a click but cannot be reached with the Tab key.",
      "variants": {
        "removed": "This {what} has been taken out of the Tab order (tabindex -1)."
      },
      "fix": "Use a button or a link, or make it reachable with tabindex=\"0\"."
    },
    {
      "id": "keyboard-operate",
      "kind": "machine",
      "title": "Things that react to a click but not to a key",
      "wcag": ["2.1.1"],
      "basis": "requirement",
      "checks": ["source", "html", "epub"],
      "message": "This {what} reacts to a click but not to Enter or Space.",
      "fix": "Make Enter and Space do what a click does, or use a real button."
    },
    {
      "id": "focus-order",
      "kind": "machine",
      "title": "A Tab order that may be out of order",
      "wcag": ["2.4.3"],
      "basis": "requirement",
      "checks": ["source", "html", "epub"],
      "message": "This sets its own place in the Tab order (tabindex {tabindex}), which usually puts it out of order.",
      "variants": {
        "duplicate": "{count} things share place {order} in the Tab order, so the order between them is not fixed."
      },
      "fix": "Let the Tab order follow the reading order: remove the positive tabindex, or give each thing its own place."
    },
    {
      "id": "focus-order-gaps",
      "kind": "machine",
      "title": "A Tab order with gaps",
      "wcag": ["2.4.3"],
      "basis": "practice",
      "checks": ["source"],
      "message": "The Tab order has gaps: {gaps}.",
      "fix": "Number the Tab order 1, 2, 3 and so on with no gaps."
    },
    {
      "id": "focus-visible",
      "kind": "machine",
      "title": "Styles that hide where the keyboard is",
      "wcag": ["2.4.7"],
      "basis": "requirement",
      "checks": ["html", "epub"],
      "message": "A style rule ({selector}) takes away the focus outline without showing focus another way.",
      "fix": "Keep the outline, or show focus another way: a border, a shadow or a background."
    },
    {
      "id": "captions-missing",
      "kind": "machine",
      "title": "Videos with no captions",
      "wcag": ["1.2.2"],
      "basis": "requirement",
      "checks": ["source", "html", "epub", "docx", "pptx"],
      "message": "This video has no captions.",
      "variants": {
        "embedded": "This embedded video keeps its captions where it is hosted, so they cannot be checked here.",
        "unknown": "This video's captions could not be checked."
      },
      "fix": "Add a captions track (a WebVTT file), or turn captions on where the video is hosted."
    },
    {
      "id": "transcript-missing",
      "kind": "machine",
      "title": "Sound with no transcript",
      "wcag": ["1.2.1"],
      "basis": "requirement",
      "checks": ["source", "html", "epub"],
      "message": "This sound has no transcript that could be found.",
      "fix": "Put a transcript next to it, or a link to one."
    },
    {
      "id": "audio-description",
      "kind": "machine",
      "title": "Videos with no audio description",
      "wcag": ["1.2.5"],
      "basis": "requirement",
      "checks": ["source", "html", "epub"],
      "message": "This video has no audio description track. If it shows things that the sound does not say, it needs one.",
      "fix": "Add a description track, or a version of the video whose narration says what is shown."
    },
    {
      "id": "media-autoplay",
      "kind": "machine",
      "title": "Sound that plays by itself",
      "wcag": ["1.4.2"],
      "basis": "requirement",
      "checks": ["source", "html", "epub"],
      "message": "This {what} plays sound by itself when the page opens.",
      "fix": "Do not start it by itself, or start it muted."
    },
    {
      "id": "timed-content",
      "kind": "machine",
      "title": "Content that moves on or ends on a timer",
      "wcag": ["2.2.1", "2.2.2"],
      "basis": "requirement",
      "checks": ["source", "html", "epub"],
      "message": "This content moves on or ends on a timer.",
      "variants": {
        "refresh": "The page reloads or moves on by itself after {seconds} seconds.",
        "moving": "A {element} element moves or blinks its text with no way to stop it."
      },
      "fix": "Let people turn off, extend or pause the time limit or the movement."
    },
    {
      "id": "table-headers",
      "kind": "machine",
      "title": "Tables with no header cells",
      "wcag": ["1.3.1"],
      "basis": "requirement",
      "checks": ["source", "html", "epub", "docx", "pptx", "pdf"],
      "message": "This table has no header cells, so a screen reader cannot say which row or column a cell is in.",
      "fix": "Mark the first row (or the first column) as header cells."
    },
    {
      "id": "headings-none",
      "kind": "machine",
      "title": "Documents with no headings",
      "wcag": ["1.3.1", "2.4.6"],
      "basis": "practice",
      "checks": ["html", "docx"],
      "message": "This document has {paragraphs} paragraphs and no headings, so a screen reader user cannot move through it by section.",
      "variants": {
        "page": "This page has no headings, so a screen reader user cannot move through it by section.",
        "short": "This short document has no headings. Some checkers ask for at least one."
      },
      "fix": "Turn the lines that name each part into headings, with Word's heading styles, or h1 to h6 on a web page."
    },
    {
      "id": "heading-unmarked",
      "kind": "machine",
      "title": "Text made to look like a heading",
      "wcag": ["1.3.1", "2.4.6"],
      "basis": "requirement",
      "checks": ["docx"],
      "message": "\"{text}\" looks like a heading but is ordinary text, so a screen reader does not say it is one.",
      "fix": "If it names the part that follows, give it a heading style. If it is only emphasis, leave it."
    },
    {
      "id": "heading-deep",
      "kind": "machine",
      "title": "Headings deeper than level 6",
      "wcag": ["1.3.1"],
      "basis": "practice",
      "checks": ["html", "docx"],
      "message": "This heading is level {level}. Web pages, PDFs and many screen readers know only levels 1 to 6.",
      "fix": "Use level 6 or higher up, or make it ordinary text."
    },
    {
      "id": "list-unmarked",
      "kind": "machine",
      "title": "Lists typed by hand",
      "wcag": ["1.3.1"],
      "basis": "requirement",
      "checks": ["html", "docx", "pptx"],
      "message": "These {items} lines are a list typed with \"{marker}\", so a screen reader does not say that it is a list or how long it is.",
      "variants": {
        "boxes": "Typed numbers such as \"{marker}\" make one list of separate text boxes, so a screen reader reads each number as plain words."
      },
      "fix": "Take out the typed marks and use the program's own bullets or numbering (a ul or ol on a web page)."
    },
    {
      "id": "link-address",
      "kind": "machine",
      "title": "Links that show a web address",
      "wcag": ["2.4.4"],
      "basis": "practice",
      "checks": ["html", "docx", "pptx"],
      "message": "This link shows its web address, which a screen reader reads out letter by letter: {text}",
      "fix": "Use words that say where the link goes, and keep the address in the link. In a list of references an address may be right."
    },
    {
      "id": "link-same-words",
      "kind": "machine",
      "title": "Links with the same words that go to different places",
      "wcag": ["2.4.4"],
      "basis": "practice",
      "checks": ["docx"],
      "message": "Links that say \"{text}\" go to {places} different places.",
      "fix": "Give each link words of its own that say where it goes."
    },
    {
      "id": "table-merged",
      "kind": "machine",
      "title": "Tables with merged or split cells",
      "wcag": ["1.3.1"],
      "basis": "practice",
      "checks": ["docx", "pptx"],
      "message": "This table has merged or split cells, so a screen reader may lose track of the row and column.",
      "fix": "Split the merged cells so that every row has the same columns, or make two simpler tables."
    },
    {
      "id": "table-nested",
      "kind": "machine",
      "title": "Tables inside a table",
      "wcag": ["1.3.1", "1.3.2"],
      "basis": "practice",
      "checks": ["docx"],
      "message": "This table is inside a cell of another table, which is hard to follow with a screen reader.",
      "fix": "Move the inner table out, below the outer one."
    },
    {
      "id": "table-blank",
      "kind": "machine",
      "title": "Tables with an empty row or column",
      "wcag": ["1.3.1"],
      "basis": "practice",
      "checks": ["docx"],
      "message": "This table has {blank}, which may make a screen reader user think that the table has ended.",
      "fix": "Take out the empty row or column, and set the spacing in the table's own settings. A form's empty boxes may be right."
    },
    {
      "id": "table-caption",
      "kind": "machine",
      "title": "Tables with no caption",
      "wcag": ["1.3.1"],
      "basis": "practice",
      "checks": ["html", "docx"],
      "message": "This table has no caption or title.",
      "variants": {
        "cell": "This table's first row is one wide cell, which looks like a caption but is read as a header or data."
      },
      "fix": "Add a caption: in Word, References, Insert Caption, or a title in the table's properties (Alt Text); on a web page, a caption element."
    },
    {
      "id": "object-floating",
      "kind": "machine",
      "title": "Pictures and objects that float over the text",
      "wcag": ["1.3.2"],
      "basis": "practice",
      "checks": ["docx"],
      "message": "This object floats, so a screen reader may reach it out of order or not at all.",
      "fix": "Set its text wrapping to In Line with Text."
    },
    {
      "id": "text-box",
      "kind": "machine",
      "title": "Words in text boxes",
      "wcag": ["1.3.2"],
      "basis": "practice",
      "checks": ["docx"],
      "message": "These words are in a text box, which a screen reader may read out of order or miss: \"{text}\".",
      "fix": "Move the words into the page, and use a border or shading if they need to stand out."
    },
    {
      "id": "spacing-empty",
      "kind": "machine",
      "title": "Empty paragraphs used for spacing",
      "wcag": [],
      "basis": "practice",
      "checks": ["docx"],
      "message": "This empty paragraph makes space on the page; a screen reader may say \"blank\" for each one.",
      "fix": "Take it out, and set the space before or after the paragraph, or use a page break."
    },
    {
      "id": "text-small",
      "kind": "machine",
      "title": "Very small text",
      "wcag": [],
      "basis": "practice",
      "checks": ["html", "docx", "pptx"],
      "message": "This text is {size} points; text under 9 points is hard to read.",
      "fix": "Make it at least 9 points; 11 or 12 is better for reading."
    },
    {
      "id": "text-justified",
      "kind": "machine",
      "title": "Justified text",
      "wcag": [],
      "basis": "practice",
      "checks": ["docx"],
      "message": "This text is justified (straight on both sides), which leaves uneven gaps that make it harder to read.",
      "fix": "Align it to the left."
    },
    {
      "id": "lang-mismatch",
      "kind": "machine",
      "title": "Documents that may be set to the wrong language",
      "wcag": ["3.1.1"],
      "basis": "requirement",
      "checks": ["docx", "pptx"],
      "message": "The document says its language is {lang}, but most of it reads as {found}, so a screen reader may say it with the wrong sounds.",
      "fix": "Set the proofing language to the language the text is in."
    },
    {
      "id": "access-restricted",
      "kind": "machine",
      "title": "Documents with editing restricted",
      "wcag": [],
      "basis": "practice",
      "checks": ["docx"],
      "message": "Editing is restricted in this document, which can stop assistive technology from working with it.",
      "fix": "Take the restriction off (Review, Restrict Editing) unless it is needed."
    },
    {
      "id": "heading-long",
      "kind": "machine",
      "title": "Very long headings",
      "wcag": ["2.4.6"],
      "basis": "practice",
      "checks": ["html"],
      "message": "This heading is {length} characters long, which is slow to move past with a screen reader.",
      "fix": "Shorten it to under 120 characters."
    },
    {
      "id": "alt-long",
      "kind": "machine",
      "title": "Very long descriptions",
      "wcag": ["1.1.1"],
      "basis": "practice",
      "checks": ["html"],
      "message": "This picture's description is {length} characters long; a screen reader reads it in one go, with no way to pause and move about in it.",
      "fix": "Shorten it to under 120 characters, and put the detail in the text near the picture."
    },
    {
      "id": "alt-repeats",
      "kind": "machine",
      "title": "Descriptions that repeat the words beside them",
      "wcag": ["1.1.1"],
      "basis": "practice",
      "checks": ["html"],
      "message": "This picture's description repeats the words of the link or button it is in, so a screen reader says \"{alt}\" twice.",
      "fix": "Mark the picture as decorative (alt=\"\"), since the words are already there."
    },
    {
      "id": "table-scope",
      "kind": "machine",
      "title": "Header cells that do not say what they head",
      "wcag": ["1.3.1"],
      "basis": "practice",
      "checks": ["html"],
      "message": "{cells} header cells in this table do not say whether they head a row or a column.",
      "fix": "Add scope=\"col\" or scope=\"row\" to each header cell."
    },
    {
      "id": "table-empty",
      "kind": "machine",
      "title": "Tables with nothing in them",
      "wcag": ["1.3.1"],
      "basis": "practice",
      "checks": ["html"],
      "message": "This table has nothing in it.",
      "fix": "Take the table out, or fill it in."
    },
    {
      "id": "link-adjacent",
      "kind": "machine",
      "title": "Links side by side that go to the same place",
      "wcag": ["2.4.4"],
      "basis": "practice",
      "checks": ["html"],
      "message": "This link goes to the same place as the one just before it, so a screen reader user meets it twice.",
      "fix": "Make the two into one link."
    },
    {
      "id": "list-structure",
      "kind": "machine",
      "title": "Lists put together wrongly",
      "wcag": ["1.3.1"],
      "basis": "requirement",
      "checks": ["html"],
      "message": "This list item is not in a list, so a screen reader cannot say that it is one of several.",
      "variants": {
        "child": "This list has something other than list items directly in it ({element}).",
        "term": "This term or description ({element}) is not in a description list."
      },
      "fix": "Put every item (li) directly in a list (ul or ol), and nothing else directly in the list; keep terms (dt, dd) in a dl."
    },
    {
      "id": "zoom-blocked",
      "kind": "machine",
      "title": "Pages that stop people zooming in",
      "wcag": ["1.4.4"],
      "basis": "requirement",
      "checks": ["html"],
      "message": "This page stops people zooming in on a phone or tablet.",
      "variants": {
        "limited": "This page lets people zoom to {scale} times only; some need up to 5 times."
      },
      "fix": "Take user-scalable=no and maximum-scale out of the viewport setting."
    },
    {
      "id": "frame-title",
      "kind": "machine",
      "title": "Frames with no title",
      "wcag": ["4.1.2"],
      "basis": "requirement",
      "checks": ["html"],
      "message": "This frame has no title, so a screen reader cannot say what is in it.",
      "variants": {
        "same": "{count} frames have the same title, \"{title}\"."
      },
      "fix": "Give the frame a title of its own that says what is in it."
    },
    {
      "id": "accesskey-duplicate",
      "kind": "machine",
      "title": "Shortcut keys used more than once",
      "wcag": ["2.1.1"],
      "basis": "practice",
      "checks": ["html"],
      "message": "The shortcut key (accesskey) \"{key}\" is used {count} times.",
      "fix": "Give each one a key of its own, or take them out."
    },
    {
      "id": "tag-outdated",
      "kind": "machine",
      "title": "Outdated HTML tags",
      "wcag": [],
      "basis": "practice",
      "checks": ["html"],
      "message": "The {element} tag is no longer part of HTML.",
      "fix": "Use a current tag, and style sheets for looks."
    },
    {
      "id": "page-long",
      "kind": "machine",
      "title": "Very long pages",
      "wcag": [],
      "basis": "practice",
      "checks": ["html"],
      "message": "This page has {words} words. Some checkers suggest splitting pages of more than 3,000.",
      "fix": "Split it into shorter pages, or make sure that its headings and contents list make it easy to move about in."
    },
    {
      "id": "lang-part",
      "kind": "machine",
      "title": "Passages whose language is not written as a language tag",
      "wcag": ["3.1.2"],
      "basis": "requirement",
      "checks": ["html"],
      "message": "This passage says its language is \"{lang}\", which is not a language tag.",
      "fix": "Set the language (such as es or fr-CA)."
    },
    {
      "id": "aria-unknown",
      "kind": "machine",
      "title": "ARIA attributes that do not exist",
      "wcag": ["4.1.2"],
      "basis": "requirement",
      "checks": ["html"],
      "message": "\"{attribute}\" is not an ARIA attribute, so it does nothing.",
      "fix": "Correct the attribute's spelling, or take it out."
    },
    {
      "id": "aria-required",
      "kind": "machine",
      "title": "Roles with a required attribute missing",
      "wcag": ["4.1.2"],
      "basis": "requirement",
      "checks": ["html"],
      "message": "The role \"{role}\" needs {attribute}, which is not there.",
      "fix": "Add the attribute and keep it up to date, or use the HTML element that does the same."
    },
    {
      "id": "control-label",
      "kind": "machine",
      "title": "Fields with no visible label",
      "wcag": ["3.3.2"],
      "basis": "requirement",
      "checks": ["html"],
      "message": "This {role} is named only by a hint or placeholder, which is not always shown or read.",
      "fix": "Give it a label that stays on the page."
    },
    {
      "id": "group-unnamed",
      "kind": "machine",
      "title": "Sets of choices that are not grouped",
      "wcag": ["1.3.1"],
      "basis": "practice",
      "checks": ["html"],
      "message": "The {count} choices named \"{name}\" are not in a group, so a screen reader does not say which question they answer.",
      "fix": "Put them in a fieldset whose legend asks the question."
    },
    {
      "id": "slide-title-same",
      "kind": "machine",
      "title": "Slides with the same title",
      "wcag": ["2.4.2", "2.4.6"],
      "basis": "practice",
      "checks": ["pptx"],
      "message": "Slide {slide} has the same title as slide {first}: \"{title}\".",
      "fix": "Give each slide a title of its own, such as by adding what is new on it."
    },
    {
      "id": "slide-order",
      "kind": "machine",
      "title": "Things on a slide read out of order",
      "wcag": ["1.3.2"],
      "basis": "requirement",
      "checks": ["pptx"],
      "message": "On slide {slide}, the title \"{text}\" is read after \"{after}\".",
      "variants": {
        "above": "On slide {slide}, \"{text}\" stands above \"{after}\" and is read after it."
      },
      "fix": "Put the things on the slide in the order they should be read. PowerPoint's Selection Pane lists what is read first at the bottom."
    },
    {
      "id": "slide-transition",
      "kind": "machine",
      "title": "Slides with transitions or timings",
      "wcag": ["2.2.1"],
      "basis": "practice",
      "checks": ["pptx"],
      "message": "Slide {slide} has a transition effect, which can distract some people or make them unwell.",
      "variants": {
        "timed": "Slide {slide} moves on by itself after {seconds} seconds, which may be too fast to read."
      },
      "fix": "Take the transition off (Transitions, None), and let the person showing the slides move on."
    },
    {
      "id": "bookmarks",
      "kind": "machine",
      "title": "Long documents with no contents list or bookmarks",
      "wcag": ["2.4.5"],
      "basis": "practice",
      "checks": ["epub", "pdf"],
      "message": "The {what} has no contents list or bookmarks.",
      "fix": "Make the document with bookmarks, or a contents list, made from its headings."
    },
    {
      "id": "slide-title",
      "kind": "machine",
      "title": "Slides with no title",
      "wcag": ["2.4.2", "2.4.6"],
      "basis": "practice",
      "checks": ["source", "pptx"],
      "message": "Slide {slide} has no title.",
      "fix": "Give the slide a title. It can be placed off the slide if it should not be seen."
    },
    {
      "id": "ebook-metadata",
      "kind": "machine",
      "title": "E-books that do not describe their accessibility",
      "wcag": [],
      "basis": "practice",
      "checks": ["epub"],
      "message": "The e-book does not describe its own accessibility (it has no {missing}).",
      "fix": "Add the accessibility details to the package file: access mode, features, hazards and a summary."
    },
    {
      "id": "captions-format",
      "kind": "machine",
      "title": "Captions files that cannot be read",
      "wcag": ["1.2.2"],
      "basis": "requirement",
      "checks": ["vtt"],
      "message": "The captions file cannot be read: {detail}.",
      "fix": "Save the captions again as WebVTT."
    },
    {
      "id": "captions-reading",
      "kind": "machine",
      "title": "Captions that are hard to read in time",
      "wcag": ["1.2.2"],
      "basis": "practice",
      "checks": ["source", "vtt"],
      "message": "This caption shows {rate} characters a second; more than {limit} is hard to read in time.",
      "variants": {
        "line": "A line of this caption is {length} characters long; more than {limit} is hard to read in time.",
        "lines": "This caption has {lines} lines; more than {limit} covers too much of the picture.",
        "overlap": "This caption starts before the one before it ends."
      },
      "fix": "Split long captions, or show each one for longer."
    },
    {
      "id": "reading-order",
      "kind": "person",
      "title": "Check the reading order",
      "wcag": ["1.3.2"],
      "basis": "requirement",
      "checks": ["source", "html", "epub", "docx", "pptx", "pdf"],
      "message": "Listen to it with a screen reader, or read it with the styles turned off, and check that everything comes in the order it is meant to be read."
    },
    {
      "id": "alt-meaning",
      "kind": "person",
      "title": "Check what each description says",
      "wcag": ["1.1.1"],
      "basis": "requirement",
      "checks": ["source", "html", "epub", "docx", "pptx", "pdf"],
      "message": "Read each picture's description with the picture in mind: does it say what the picture shows or does, in this place?"
    },
    {
      "id": "color-only",
      "kind": "person",
      "title": "Check that colour is not the only signal",
      "wcag": ["1.4.1"],
      "basis": "requirement",
      "checks": ["source", "html", "epub", "docx", "pptx", "pdf"],
      "message": "Look for anything said only by colour, such as a red word for wrong or a green line for done, and add words, a symbol or a pattern."
    },
    {
      "id": "keyboard-trial",
      "kind": "person",
      "title": "Try it with the keyboard alone",
      "wcag": ["2.1.1", "2.4.3", "2.4.7"],
      "basis": "requirement",
      "checks": ["source", "html", "epub"],
      "message": "Move through it with Tab, Shift+Tab, Enter, Space and the arrow keys: can everything be reached and used, in a sensible order, and can you always see where you are?"
    },
    {
      "id": "captions-accuracy",
      "kind": "person",
      "title": "Check the captions against the sound",
      "wcag": ["1.2.2"],
      "basis": "requirement",
      "checks": ["source", "html", "epub", "docx", "pptx", "vtt"],
      "message": "Watch with the captions on: do they say what is said, who is speaking and the sounds that matter, in time?"
    },
    {
      "id": "flashing",
      "kind": "person",
      "title": "Check for flashing",
      "wcag": ["2.3.1"],
      "basis": "requirement",
      "checks": ["source", "html", "epub", "docx", "pptx", "vtt"],
      "message": "Make sure that nothing flashes more than three times in a second."
    }
  ]
};
