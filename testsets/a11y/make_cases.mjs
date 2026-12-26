// Writes the A11Y-1 conformance set: each case's input in cases/<id>/ and what a checker must report for it in
// cases/<id>/expected.json. The expected findings were worked out by hand from the rules (A11Y-1 sections 3 and 6),
// not taken from any checker's output; the ratios are worked out in README.md. Run from anywhere:
//   node testsets/a11y/make_cases.mjs
// The Word, PowerPoint and EPUB files are built here from their parts, so the set has no binary file that cannot be
// read. SHA256SUMS.txt is rewritten.

import { createHash } from "node:crypto";
import { mkdirSync, readdirSync, rmSync, statSync, readFileSync, writeFileSync } from "node:fs";
import { dirname, join, relative } from "node:path";
import { fileURLToPath } from "node:url";
import { writeArchive } from "../../packages/pstat/src/zip.js";

const HERE = dirname(fileURLToPath(import.meta.url));
const CASES = join(HERE, "cases");
const enc = (s) => new TextEncoder().encode(s);

// A finding the checker must report: rule, status, key (A11Y-1 section 4.2), and optionally variant, count and params.
const f = (rule, status, key, more = {}) => ({ rule, status, key, ...more });

const PAGE = (title, body, { lang = ' lang="en"', head = "" } = {}) =>
  `<!doctype html>\n<html${lang}>\n<head>\n<meta charset="utf-8">\n<title>${title}</title>${head}\n</head>\n<body>\n${body}\n</body>\n</html>\n`;

const cases = [];

cases.push({
  id: "html-clean",
  about: "A page with nothing to find: language, title, a main part, a skip link, headings in order, described and decorative pictures, a labelled field, a table with headers, a video with captions and descriptions, a sound with a transcript, and colours that pass in both schemes.",
  files: {
    "clean.html": `<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8">
<title>Changing the printer</title>
<style>
:root { color-scheme: light dark; --fg: #1a1a1a; --bg: #ffffff; --link: #0b57d0; }
@media (prefers-color-scheme: dark) { :root { --fg: #f0f0f0; --bg: #121212; --link: #a8c7fa; } }
body { color: var(--fg); background: var(--bg); font: 16px/1.5 sans-serif; }
a { color: var(--link); }
a:focus-visible { outline: 3px solid var(--link); }
</style>
</head>
<body>
<a href="#main" id="skip">Skip to the content</a>
<nav aria-label="Topics"><ul><li><a href="other.html">Printing a page</a></li></ul></nav>
<main id="main">
<h1>Changing the printer</h1>
<p>Choose the printer before you print.</p>
<img src="dialog.png" alt="The Print window, with the Printer list open">
<img src="divider.png" alt="">
<h2>Steps</h2>
<form><label for="copies">Copies</label> <input id="copies" type="number" value="1"> <button type="button">Print</button></form>
<table><caption>Keys</caption><tr><th scope="col">Key</th><th scope="col">Does</th></tr><tr><td>Ctrl+P</td><td>Opens Print</td></tr></table>
<video controls src="steps.mp4"><track kind="captions" src="steps.vtt" srclang="en" label="English"><track kind="descriptions" src="steps-ad.vtt" srclang="en"></video>
<p><audio controls src="intro.mp3"></audio> <a href="intro.html">Transcript of the introduction</a></p>
</main>
</body>
</html>
`,
  },
  input: "clean.html",
  expected: {
    findings: [],
    rules: { "page-lang": "pass", "page-title": "pass", "alt-missing": "pass", "heading-order": "pass", "heading-start": "pass", "contrast-text": "pass", "captions-missing": "pass", "audio-description": "pass", "table-headers": "pass", "bypass-blocks": "pass", "landmark-main": "pass", "control-name": "pass", "link-name": "pass", "timed-content": "not-applicable", "focus-visible": "not-applicable" },
    checklist: ["reading-order", "alt-meaning", "color-only", "keyboard-trial", "captions-accuracy", "flashing"],
  },
});

cases.push({
  id: "html-pictures",
  about: "Pictures: no description, placeholder descriptions (a word, a file name, the file's stem), a decorative picture that has a description, an image button and an SVG with no name. A picture hidden from screen readers and a decorative one with an empty description are fine.",
  files: {
    "pictures.html": PAGE("Pictures", `<main>
<h1>Pictures</h1>
<img id="none" src="a.png">
<img id="word" src="b.png" alt="image">
<img id="file" src="c.png" alt="photo-01.png">
<img id="stem" src="img/step_3.png" alt="step_3">
<img id="good" src="d.png" alt="The Save button, circled">
<img id="deco" src="e.png" alt="">
<img id="both" src="f.png" role="presentation" alt="A swirl">
<img id="hid" src="g.png" aria-hidden="true">
<input id="go" type="image" src="go.png">
<svg id="chart" role="img" viewBox="0 0 10 10"><rect width="10" height="10"/></svg>
<svg id="named" role="img" aria-label="A bar chart of sales"><rect width="10" height="10"/></svg>
</main>`),
  },
  input: "pictures.html",
  expected: {
    findings: [
      f("alt-missing", "fail", "alt-missing pictures.html#id=none"),
      f("alt-missing", "fail", "alt-missing pictures.html#id=go"),
      f("alt-missing", "fail", "alt-missing pictures.html#id=chart"),
      f("alt-weak", "fail", "alt-weak pictures.html#id=word", { params: { alt: "image" } }),
      f("alt-weak", "fail", "alt-weak pictures.html#id=file"),
      f("alt-weak", "fail", "alt-weak pictures.html#id=stem"),
      f("alt-decorative-text", "fail", "alt-decorative-text pictures.html#id=both"),
    ],
    rules: { "alt-missing": "fail", "alt-weak": "fail", "alt-decorative-text": "fail", "page-lang": "pass" },
  },
});

cases.push({
  id: "html-headings",
  about: "Headings: the first is level 2, a level is skipped, one is empty. A role=heading with aria-level and a heading whose only content is a described picture are fine.",
  files: {
    "headings.html": PAGE("Headings", `<main>
<h2 id="first">Getting started</h2>
<h4 id="skip">Before you begin</h4>
<h3 id="empty"></h3>
<div id="aria" role="heading" aria-level="3">Installing</div>
<h3 id="img"><img src="logo.png" alt="OpenStage"></h3>
</main>`),
  },
  input: "headings.html",
  expected: {
    findings: [
      f("heading-start", "fail", "heading-start headings.html#id=first", { params: { level: "2" } }),
      f("heading-order", "fail", "heading-order headings.html#id=skip", { params: { level: "4", previous: "2", expected: "3" } }),
      f("heading-empty", "fail", "heading-empty headings.html#id=empty"),
    ],
    rules: { "heading-start": "fail", "heading-order": "fail", "heading-empty": "fail", "role-unknown": "pass" },
  },
});

cases.push({
  id: "html-names",
  about: "Names, links and the keyboard: an empty button, a field with no label, an empty link, two vague links, a div button with no key handler, a span that only reacts to a click, a link taken out of the Tab order, a positive tabindex and a misspelt role.",
  files: {
    "names.html": PAGE("Names", `<main>
<h1>Names</h1>
<button id="b-empty"></button>
<button id="b-label" aria-label="Close"><svg aria-hidden="true" viewBox="0 0 10 10"><path d="M0 0L10 10"/></svg></button>
<input id="i-none" type="text">
<label for="i-for">Your name</label><input id="i-for" type="text">
<label>Colour <select id="s-wrap"><option>Red</option></select></label>
<a id="l-empty" href="/"><span></span></a>
<a id="l-here" href="/help">click here</a>
<a id="l-more" href="/more">Read more…</a>
<a id="l-good" href="/print">How to print</a>
<div id="d-btn" role="button" tabindex="0" onclick="go()">Save</div>
<span id="s-click" onclick="go()">Open</span>
<a id="l-out" href="/x" tabindex="-1">Hidden from Tab</a>
<a id="l-pos" href="/y" tabindex="3">Jumps ahead</a>
<div id="r-bad" role="buton">Send</div>
</main>`),
  },
  input: "names.html",
  expected: {
    findings: [
      f("control-name", "fail", "control-name names.html#id=b-empty", { params: { role: "button" } }),
      f("control-name", "fail", "control-name names.html#id=i-none", { params: { role: "text field" } }),
      f("link-name", "fail", "link-name names.html#id=l-empty"),
      f("link-vague", "needs-review", "link-vague names.html#id=l-here", { params: { text: "click here" } }),
      f("link-vague", "needs-review", "link-vague names.html#id=l-more", { params: { text: "Read more…" } }),
      f("keyboard-operate", "needs-review", "keyboard-operate names.html#id=d-btn"),
      f("keyboard-reach", "fail", "keyboard-reach names.html#id=s-click", { params: { what: "span element" } }),
      f("keyboard-reach", "needs-review", "keyboard-reach names.html#id=l-out", { variant: "removed", params: { what: "link" } }),
      f("focus-order", "needs-review", "focus-order names.html#id=l-pos", { params: { tabindex: "3" } }),
      f("role-unknown", "fail", "role-unknown names.html#id=r-bad", { params: { role: "buton" } }),
    ],
    rules: { "control-name": "fail", "link-name": "fail", "link-vague": "needs-review", "keyboard-reach": "fail", "keyboard-operate": "needs-review", "focus-order": "needs-review", "role-unknown": "fail", "id-reference": "pass" },
  },
});

cases.push({
  id: "html-ids",
  about: "Ids: one used twice, an aria-labelledby that names an id that is not there (so the field also has no name), and a label for nothing.",
  files: {
    "ids.html": PAGE("Ids", `<main>
<h1 id="top">Ids</h1>
<p id="dup">One</p>
<p id="dup">Two</p>
<input id="q" type="text" aria-labelledby="missing-label">
<label id="lab" for="nowhere">Search</label>
<p id="desc">Help text</p>
<input id="r" type="text" aria-label="Find" aria-describedby="desc">
</main>`),
  },
  input: "ids.html",
  expected: {
    findings: [
      f("id-duplicate", "fail", "id-duplicate ids.html#html/body/main[1]/p[1]", { params: { id: "dup", count: "2" } }),
      f("id-reference", "fail", "id-reference ids.html#id=q", { params: { attribute: "aria-labelledby", id: "missing-label" } }),
      f("id-reference", "fail", "id-reference ids.html#id=lab", { params: { attribute: "The label's for attribute", id: "nowhere" } }),
      f("control-name", "fail", "control-name ids.html#id=q"),
    ],
    rules: { "id-duplicate": "fail", "id-reference": "fail" },
  },
});

cases.push({
  id: "html-contrast",
  about: "Colours in the light and the dark scheme: grey text under 4.5 to 1 (twice, so counted twice), large and large bold text that pass at 3 to 1, bold text just under 14 points that fails, text on a picture (needs review), a half-black tint that passes on white and fails on the dark background, a print-only rule that is left out without a word, and a narrow-screen rule that is not followed and is listed in the limits.",
  files: {
    "colours.html": PAGE("Colours", `<main>
<h1 class="ok">Colours</h1>
<p id="grey">Grey text, 4.48 to 1.</p>
<p>More grey text.</p>
<p id="large" class="large">Large light text</p>
<p id="boldish" class="boldish">Bold text of 14.25 points</p>
<p id="smallbold" class="smallbold">Bold text of 13.5 points</p>
<p id="photo" class="photo">Text on a picture</p>
<p id="tint" class="tint">Black on a half-black tint</p>
<p id="ok" class="ok">Dark grey text, 7 to 1</p>
</main>`, {
      head: `
<style>
body { color: #777777; background: #ffffff; }
.large { font-size: 24px; color: #949494; }
.boldish { font-size: 19px; font-weight: bold; color: #949494; }
.smallbold { font-size: 18px; font-weight: 700; color: #949494; }
.photo { background: url(sky.jpg); color: #333333; }
.tint { background-color: rgba(0, 0, 0, 0.5); color: #000000; }
.ok { color: #595959; }
@media (prefers-color-scheme: dark) { body { color: #555555; background: #222222; } .ok { color: #cccccc; } }
@media print { body { color: #cccccc; } }
@media (max-width: 600px) { body { color: #000000; } }
</style>`,
    }),
  },
  input: "colours.html",
  expected: {
    findings: [
      f("contrast-text", "fail", "contrast-text colours.html#id=grey", { count: 2, params: { foreground: "#777777", background: "#FFFFFF", ratio: "4.4", minimum: "4.5", size: "normal" } }),
      f("contrast-text", "fail", "contrast-text colours.html#id=smallbold", { params: { foreground: "#949494", background: "#FFFFFF", ratio: "3.0", minimum: "4.5", size: "normal" } }),
      f("contrast-text", "needs-review", "contrast-text colours.html#id=photo", { variant: "unknown-background", params: { foreground: "#333333" } }),
      f("contrast-text", "fail", "contrast-text colours.html#id=grey@dark", { count: 2, params: { foreground: "#555555", background: "#222222", ratio: "2.1", minimum: "4.5" } }),
      f("contrast-text", "needs-review", "contrast-text colours.html#id=photo@dark", { variant: "unknown-background" }),
      f("contrast-text", "fail", "contrast-text colours.html#id=tint@dark", { params: { foreground: "#000000", background: "#111111", ratio: "1.1" } }),
    ],
    rules: { "contrast-text": "fail" },
    summary: { fail: 6, needsReview: 2 },
    limits: ["Rules inside @media (max-width: 600px) were not followed."],
  },
});

cases.push({
  id: "html-media",
  about: "Media and time: a video with no captions, videos with no description track (needs review), sound that plays by itself, sound with no transcript near it, an embedded video whose captions cannot be checked, a page that moves on after 30 seconds and a marquee.",
  files: {
    "media.html": PAGE("Media", `<main><h1>Media</h1>
<video id="v-bare" src="a.mp4" controls></video>
<video id="v-cap" src="b.mp4" controls><track kind="captions" src="b.vtt"></video>
<audio id="a-auto" src="c.mp3" autoplay></audio>
<p><audio id="a-plain" src="d.mp3" controls></audio></p>
<iframe id="yt" src="https://www.youtube-nocookie.com/embed/abc" title="A talk"></iframe>
<marquee id="mq">News</marquee>
</main>`, { head: `\n<meta http-equiv="refresh" content="30; url=next.html" id="refresh">` }),
  },
  input: "media.html",
  expected: {
    findings: [
      f("captions-missing", "fail", "captions-missing media.html#id=v-bare"),
      f("captions-missing", "needs-review", "captions-missing media.html#id=yt", { variant: "embedded" }),
      f("audio-description", "needs-review", "audio-description media.html#id=v-bare"),
      f("audio-description", "needs-review", "audio-description media.html#id=v-cap"),
      f("media-autoplay", "fail", "media-autoplay media.html#id=a-auto", { params: { what: "sound" } }),
      f("transcript-missing", "needs-review", "transcript-missing media.html#id=a-auto"),
      f("transcript-missing", "needs-review", "transcript-missing media.html#id=a-plain"),
      f("timed-content", "fail", "timed-content media.html#id=refresh", { variant: "refresh", params: { seconds: "30" } }),
      f("timed-content", "fail", "timed-content media.html#id=mq", { variant: "moving", params: { element: "marquee" } }),
    ],
    rules: { "captions-missing": "fail", "audio-description": "needs-review", "media-autoplay": "fail", "transcript-missing": "needs-review", "timed-content": "fail" },
    checklist: ["reading-order", "color-only", "captions-accuracy", "flashing"],
  },
});

cases.push({
  id: "html-tables",
  about: "Tables: one with no header cells fails; one with th but no scope needs review; one with scope, a layout table (role=presentation) and a table of one row are fine or not checked.",
  files: {
    "tables.html": PAGE("Tables", `<main><h1>Tables</h1>
<table id="bare"><caption>Keys</caption><tr><td>Key</td><td>Does</td></tr><tr><td>Ctrl+P</td><td>Print</td></tr></table>
<table id="good"><caption>More keys</caption><thead><tr><th>Key</th><th>Does</th></tr></thead><tbody><tr><td>Ctrl+S</td><td>Save</td></tr></tbody></table>
<table id="layout" role="presentation"><tr><td>a</td><td>b</td></tr><tr><td>c</td><td>d</td></tr></table>
<table id="one"><tr><td>Only</td><td>one row</td></tr></table>
<table id="scoped"><caption>Who does what</caption><tr><td scope="row">Name</td><td>Ana</td></tr><tr><td scope="row">Role</td><td>Editor</td></tr></table>
</main>`),
  },
  input: "tables.html",
  expected: {
    findings: [
      f("table-headers", "fail", "table-headers tables.html#id=bare"),
      f("table-scope", "needs-review", "table-scope tables.html#id=good", { params: { cells: "2" } }),
    ],
    rules: { "table-headers": "fail", "table-caption": "pass" },
  },
});

cases.push({
  id: "html-lang-title",
  about: "A language written with an underscore (en_US) and a placeholder title.",
  files: { "lang.html": PAGE("Untitled", `<main><h1>Hello</h1></main>`, { lang: ' lang="en_US"' }) },
  input: "lang.html",
  expected: {
    findings: [
      f("page-lang", "fail", "page-lang lang.html#html", { variant: "invalid", params: { lang: "en_US", what: "page" } }),
      f("page-title", "fail", "page-title lang.html#html", { variant: "placeholder", params: { title: "Untitled" } }),
    ],
    rules: { "page-lang": "fail", "page-title": "fail" },
  },
});

cases.push({
  id: "html-no-lang",
  about: "A page that does not say its language at all.",
  files: { "nolang.html": PAGE("Printing a page", `<main><h1>Printing a page</h1></main>`, { lang: "" }) },
  input: "nolang.html",
  expected: {
    findings: [f("page-lang", "fail", "page-lang nolang.html#html", { params: { what: "page" } })],
    rules: { "page-lang": "fail", "page-title": "pass" },
  },
});

cases.push({
  id: "site",
  about: "A help site (a folder): a shared style sheet in css/, read from the top page and from a page in a sub-folder (../css/site.css), with a colour that fails and a focus rule that takes the outline away (reported once, not once a page), and a search field whose own ring is taken away but whose box shows focus with :focus-within (not reported); a page with navigation, no headings and no way past it; a page whose skip link goes nowhere; a page with no title.",
  files: {
    "site/css/site.css": `.muted { color: #999999; }\na:focus { outline: none; }\nbutton:focus { outline: 0; box-shadow: 0 0 0 3px #000000; }\n.box input:focus-visible { outline: none; box-shadow: none; }\n.box:focus-within { outline: 3px solid #000000; }\n`,
    "site/index.html": PAGE("Help: contents", `<main><h1>Contents</h1><p id="muted" class="muted">Last changed in May.</p><p><a href="skip.html">The page with a broken skip link</a></p><button type="button">Print this page</button><div class="box"><input type="search" aria-label="Search the help"></div></main>`, { head: `\n<link rel="stylesheet" href="css/site.css">` }),
    "site/no-way.html": PAGE("No way past", `<nav><a href="a.html">One</a> <a href="b.html">Two</a> <a href="c.html">Three</a></nav>\n<div><p>The content.</p></div>`),
    "site/skip.html": PAGE("Broken skip link", `<a id="skip" href="#content">Skip to the content</a>\n<nav><a href="index.html">Contents</a></nav>\n<main id="main"><h1>Page</h1><p>Text.</p></main>`),
    "site/topics/printing.html": `<!doctype html>\n<html lang="en">\n<head>\n<link rel="stylesheet" href="../css/site.css">\n</head>\n<body>\n<main><h1>Printing</h1><p id="p2" class="muted">Choose Print from the File menu.</p><a href="../index.html">Back to the contents</a></main>\n</body>\n</html>\n`,
  },
  input: "site",
  expected: {
    kind: "site",
    files: 4,
    findings: [
      f("contrast-text", "fail", "contrast-text index.html#id=muted", { params: { foreground: "#999999", background: "#FFFFFF", ratio: "2.8" } }),
      f("focus-visible", "needs-review", "focus-visible css/site.css#line=2", { params: { selector: "a:focus" } }),
      f("landmark-main", "fail", "landmark-main no-way.html#html/body"),
      f("bypass-blocks", "fail", "bypass-blocks no-way.html#html/body"),
      f("headings-none", "fail", "headings-none no-way.html#html/body", { variant: "page" }),
      f("bypass-blocks", "fail", "bypass-blocks skip.html#id=skip", { variant: "skip-target", params: { id: "content" } }),
      f("page-title", "fail", "page-title topics/printing.html#html"),
      f("contrast-text", "fail", "contrast-text topics/printing.html#id=p2"),
    ],
    rules: { "contrast-text": "fail", "focus-visible": "needs-review", "landmark-main": "fail", "bypass-blocks": "fail", "page-title": "fail" },
  },
});

// Revision 1.2: what campus checkers look for in a web page.
const LONG_120 = "The library's front door on a rainy morning, with students waiting under umbrellas and a poster about the later opening."; // 120 characters
const LONG_121 = LONG_120.replace("rainy", "snowy").replace("later", "latest"); // 121

cases.push({
  id: "html-structure-clean",
  about: "Structure that looks like a problem and is not: a heading and a description of exactly 120 characters, well-formed lists (one with a script in it, a description list in div groups), two paragraphs that start with a number but do not follow each other, a table named by aria-label whose cells name their headers, a table that holds only a picture, French marked as fr, small raised text, and text of exactly 12 pixels (9 points).",
  files: {
    "clean.html": PAGE("Structure", `<main>
<h1>${LONG_120}</h1>
<img src="a.png" alt="${LONG_120}">
<ul><li>One</li><script>void 0;</script><li>Two</li></ul>
<ol><li>First<ul><li>Inside</li></ul></li></ol>
<dl><div><dt>Term</dt><dd>What it means</dd></div></dl>
<p>2024. That was the year.</p>
<p>7. Not the next number.</p>
<table aria-label="Marks"><tr><th id="w">Work</th><th id="p">Points</th></tr><tr><td headers="w">Essay</td><td headers="p">40</td></tr></table>
<table role="presentation"><tr><td><img src="b.png" alt="A map"></td></tr></table>
<p lang="fr">Bonjour</p>
<p>Note<sup style="font-size: 8px">1</sup></p>
<p style="font-size: 12px">Nine points.</p>
</main>`),
  },
  input: "clean.html",
  expected: {
    findings: [],
    rules: { "heading-long": "pass", "alt-long": "pass", "list-structure": "pass", "list-unmarked": "pass", "table-caption": "pass", "table-scope": "pass", "table-empty": "pass", "lang-part": "pass", "text-small": "pass", "tag-outdated": "pass", "headings-none": "pass", "heading-deep": "pass", "page-long": "pass", "zoom-blocked": "not-applicable" },
  },
});

cases.push({
  id: "html-structure-problems",
  about: "A heading and a description of 121 characters; a level 7 heading; an item outside a list, a list with a paragraph in it and a term outside a description list; a list typed in paragraphs, one typed with line breaks, and one typed with hyphens (needs review); a table with no caption, one whose first row is its title, and one with no content; a language written with an underscore on a paragraph; text of 11 pixels, twice (8.2 points); and a center element.",
  files: {
    "problems.html": PAGE("Structure", `<main>
<h1 id="long">${LONG_121}</h1>
<img id="longalt" src="a.png" alt="${LONG_121}">
<h2>Two</h2><h3>Three</h3><h4>Four</h4><h5>Five</h5><h6>Six</h6>
<div id="seven" role="heading" aria-level="7">Seven</div>
<div><li id="loose">Alone</li></div>
<ul id="wrong"><li>One</li><p>Two</p></ul>
<div><dt id="term">Term</dt></div>
<div><p id="typed">1. Open the file</p><p>2. Print it</p></div>
<p id="lines">a) Paper<br>b) Ink<br>c) Power</p>
<div><p id="hyphens">- Paper</p><p>- Ink</p></div>
<table id="plain"><tr><th scope="col">Work</th><th scope="col">Points</th></tr><tr><td>Essay</td><td>40</td></tr></table>
<table id="titled"><tr><th scope="col" colspan="2">Marks</th></tr><tr><td>Essay</td><td>40</td></tr></table>
<table id="empty"><tr><td></td><td> </td></tr><tr><td></td><td></td></tr></table>
<p id="lang" lang="fr_FR">Bonjour</p>
<p id="tiny" style="font-size: 11px">Small print.</p>
<p style="font-size: 11px">More small print.</p>
<center id="old">In the middle</center>
</main>`),
  },
  input: "problems.html",
  expected: {
    findings: [
      f("heading-long", "needs-review", "heading-long problems.html#id=long", { params: { length: "121" } }),
      f("alt-long", "needs-review", "alt-long problems.html#id=longalt", { params: { length: "121" } }),
      f("heading-deep", "fail", "heading-deep problems.html#id=seven", { params: { level: "7" } }),
      f("list-structure", "fail", "list-structure problems.html#id=loose"),
      f("list-structure", "fail", "list-structure problems.html#id=wrong", { variant: "child", params: { element: "p" } }),
      f("list-structure", "fail", "list-structure problems.html#id=term", { variant: "term", params: { element: "dt" } }),
      f("list-unmarked", "fail", "list-unmarked problems.html#id=typed", { params: { items: "2", marker: "1." } }),
      f("list-unmarked", "fail", "list-unmarked problems.html#id=lines", { params: { items: "3", marker: "a)" } }),
      f("list-unmarked", "needs-review", "list-unmarked problems.html#id=hyphens", { params: { items: "2", marker: "-" } }),
      f("table-caption", "needs-review", "table-caption problems.html#id=plain"),
      f("table-caption", "needs-review", "table-caption problems.html#id=titled", { variant: "cell" }),
      f("table-empty", "fail", "table-empty problems.html#id=empty"),
      f("table-headers", "fail", "table-headers problems.html#id=empty"),
      f("lang-part", "fail", "lang-part problems.html#id=lang", { params: { lang: "fr_FR" } }),
      f("text-small", "needs-review", "text-small problems.html#id=tiny", { count: 2, params: { size: "8.2" } }),
      f("tag-outdated", "needs-review", "tag-outdated problems.html#id=old", { params: { element: "center" } }),
    ],
    rules: {},
  },
});

cases.push({
  id: "html-controls-clean",
  about: "Links, frames and controls that look like problems and are not: two links to one page with words between them, a picture in a link described in other words than the link's, two frames with their own titles, different access keys, a named object, native check boxes and headings with no ARIA state, a custom slider with its value, two radio buttons in a fieldset, and a field named by aria-label.",
  files: {
    "clean.html": PAGE("Controls", `<main>
<h1>Controls</h1>
<p><a href="a.html">Printing</a> or <a href="a.html">the printing page</a></p>
<p><a href="b.html"><img src="b.png" alt="A printer"> Choose a printer</a></p>
<iframe src="one.html" title="Map of the library"></iframe><iframe src="two.html" title="Opening hours"></iframe>
<button accesskey="p">Print</button><button accesskey="s">Save</button>
<object data="chart.svg" aria-label="Loans by month"></object>
<p><label><input type="checkbox" role="switch"> Dark colours</label></p>
<div role="slider" tabindex="0" aria-label="Volume" aria-valuenow="5"></div>
<fieldset><legend>Size</legend><label><input type="radio" name="size"> A4</label> <label><input type="radio" name="size"> Letter</label></fieldset>
<input type="text" aria-label="Your name" placeholder="Ana Ruiz">
</main>`),
  },
  input: "clean.html",
  expected: {
    findings: [],
    rules: { "link-adjacent": "pass", "link-address": "pass", "alt-repeats": "pass", "frame-title": "pass", "accesskey-duplicate": "pass", "aria-unknown": "pass", "aria-required": "pass", "control-label": "pass", "group-unnamed": "pass", "alt-missing": "pass" },
  },
});

cases.push({
  id: "html-controls-problems",
  about: "Two links side by side to one page; a link that shows its address; a picture described in the words of its link; a frame with no title and two with the same one; an access key used twice; a misspelt ARIA attribute; a custom check box with no state; a field named only by its placeholder; two radio buttons with no group; an object with no name; and a Panopto video, whose captions cannot be seen.",
  files: {
    "problems.html": PAGE("Controls", `<main>
<h1>Controls</h1>
<p><a href="a.html">Printing</a> <a id="next" href="a.html">Read about printers</a></p>
<p><a id="address" href="https://example.org/guide">https://example.org/guide</a></p>
<p><a href="b.html"><img id="again" src="b.png" alt="Choose a printer"> Choose a printer</a></p>
<iframe id="bare" src="one.html"></iframe>
<iframe src="two.html" title="Hours"></iframe><iframe id="same" src="three.html" title="Hours"></iframe>
<button accesskey="p">Print</button><button id="key" accesskey="P">Preview</button>
<p id="typo" aria-labeledby="x">Words</p>
<div id="box" role="checkbox" tabindex="0" aria-label="Dark colours"></div>
<input id="hint" type="text" placeholder="Your name">
<label><input id="radio" type="radio" name="size"> A4</label> <label><input type="radio" name="size"> Letter</label>
<object id="thing" data="chart.svg"></object>
<iframe id="video" src="https://example.hosted.panopto.com/Panopto/Pages/Embed.aspx" title="A tour"></iframe>
</main>`),
  },
  input: "problems.html",
  expected: {
    findings: [
      f("link-adjacent", "needs-review", "link-adjacent problems.html#id=next"),
      f("link-address", "needs-review", "link-address problems.html#id=address", { params: { text: "https://example.org/guide" } }),
      f("alt-repeats", "needs-review", "alt-repeats problems.html#id=again", { params: { alt: "Choose a printer" } }),
      f("frame-title", "fail", "frame-title problems.html#id=bare"),
      f("frame-title", "needs-review", "frame-title problems.html#id=same", { variant: "same", params: { count: "2", title: "Hours" } }),
      f("accesskey-duplicate", "needs-review", "accesskey-duplicate problems.html#id=key", { params: { key: "p", count: "2" } }),
      f("aria-unknown", "fail", "aria-unknown problems.html#id=typo", { params: { attribute: "aria-labeledby" } }),
      f("aria-required", "fail", "aria-required problems.html#id=box", { params: { role: "checkbox", attribute: "aria-checked" } }),
      f("control-label", "needs-review", "control-label problems.html#id=hint"),
      f("group-unnamed", "needs-review", "group-unnamed problems.html#id=radio", { params: { count: "2", name: "size" } }),
      f("alt-missing", "fail", "alt-missing problems.html#id=thing"),
      f("captions-missing", "needs-review", "captions-missing problems.html#id=video", { variant: "embedded" }),
    ],
    rules: {},
  },
});

const VIEW = (content) => ({ head: `\n<meta id="view" name="viewport" content="${content}">` });
const WORDS = (n) => `<main><h1>Long</h1><p>${"word ".repeat(n - 1).trim()}</p></main>`;
cases.push({
  id: "html-page-settings",
  about: "A folder of pages: zoom turned off, zoom stopped at 1.5 times, zoom stopped at 4 times (needs review) and at 5 times (fine), and pages of 3,000 words (fine) and 3,001.",
  files: {
    "site/a-off.html": PAGE("Zoom off", `<main><h1>Zoom</h1></main>`, VIEW("width=device-width, user-scalable=no")),
    "site/b-low.html": PAGE("Zoom to 1.5", `<main><h1>Zoom</h1></main>`, VIEW("width=device-width, maximum-scale=1.5")),
    "site/c-four.html": PAGE("Zoom to 4", `<main><h1>Zoom</h1></main>`, VIEW("width=device-width, maximum-scale=4")),
    "site/d-five.html": PAGE("Zoom to 5", `<main><h1>Zoom</h1></main>`, VIEW("width=device-width, initial-scale=1, maximum-scale=5")),
    "site/e-3000.html": PAGE("3,000 words", WORDS(3000)),
    "site/f-3001.html": PAGE("3,001 words", WORDS(3001)),
  },
  input: "site",
  expected: {
    kind: "site",
    files: 6,
    findings: [
      f("zoom-blocked", "fail", "zoom-blocked a-off.html#id=view"),
      f("zoom-blocked", "fail", "zoom-blocked b-low.html#id=view"),
      f("zoom-blocked", "needs-review", "zoom-blocked c-four.html#id=view", { variant: "limited", params: { scale: "4" } }),
      f("page-long", "needs-review", "page-long f-3001.html#html/body", { params: { words: "3001" } }),
    ],
    rules: {},
  },
});

// EPUB 3.
const CONTAINER = `<?xml version="1.0" encoding="UTF-8"?>\n<container version="1.0" xmlns="urn:oasis:names:tc:opendocument:xmlns:container"><rootfiles><rootfile full-path="OEBPS/content.opf" media-type="application/oebps-package+xml"/></rootfiles></container>\n`;
const XHTML = (title, body, lang = ' xml:lang="en" lang="en"', head = "") =>
  `<?xml version="1.0" encoding="UTF-8"?>\n<!DOCTYPE html>\n<html xmlns="http://www.w3.org/1999/xhtml" xmlns:epub="http://www.idpf.org/2007/ops"${lang}>\n<head><title>${title}</title>${head}</head>\n<body>\n${body}\n</body>\n</html>\n`;
const epub = (parts) => writeArchive([{ name: "mimetype", data: enc("application/epub+zip"), method: 0 }, { name: "META-INF/container.xml", data: enc(CONTAINER) }, ...Object.entries(parts).map(([name, text]) => ({ name, data: enc(text) }))]);

cases.push({
  id: "epub-clean",
  about: "An EPUB with nothing to find: title, language, the four accessibility details, a contents list, and two chapters whose headings run 1, 2, 1.",
  build: {
    "clean.epub": () =>
      epub({
        "OEBPS/content.opf": `<?xml version="1.0" encoding="UTF-8"?>
<package xmlns="http://www.idpf.org/2007/opf" version="3.0" unique-identifier="id">
<metadata xmlns:dc="http://purl.org/dc/elements/1.1/">
<dc:identifier id="id">urn:uuid:7c1e2a3b-0000-4000-8000-000000000001</dc:identifier>
<dc:title>A Short Guide to Printing</dc:title>
<dc:language>en</dc:language>
<meta property="dcterms:modified">2026-11-16T00:00:00Z</meta>
<meta property="schema:accessMode">textual</meta>
<meta property="schema:accessMode">visual</meta>
<meta property="schema:accessibilityFeature">structuralNavigation</meta>
<meta property="schema:accessibilityFeature">alternativeText</meta>
<meta property="schema:accessibilityHazard">none</meta>
<meta property="schema:accessibilitySummary">Headings, a contents list and a description of every picture.</meta>
</metadata>
<manifest>
<item id="nav" href="nav.xhtml" media-type="application/xhtml+xml" properties="nav"/>
<item id="ch1" href="text/ch1.xhtml" media-type="application/xhtml+xml"/>
<item id="ch2" href="text/ch2.xhtml" media-type="application/xhtml+xml"/>
</manifest>
<spine><itemref idref="ch1"/><itemref idref="ch2"/></spine>
</package>
`,
        "OEBPS/nav.xhtml": XHTML("Contents", `<nav epub:type="toc" id="toc"><h1>Contents</h1><ol><li><a href="text/ch1.xhtml">Choosing a printer</a></li><li><a href="text/ch2.xhtml">Printing</a></li></ol></nav>`),
        "OEBPS/text/ch1.xhtml": XHTML("Choosing a printer", `<section epub:type="chapter" role="doc-chapter"><h1>Choosing a printer</h1><p>Open the list.</p><img src="../images/list.png" alt="The Printer list, open"/><h2>Network printers</h2><p>They show their room.</p></section>`),
        "OEBPS/text/ch2.xhtml": XHTML("Printing", `<section epub:type="chapter" role="doc-chapter"><h1>Printing</h1><p>Press Print.</p></section>`),
      }),
  },
  input: "clean.epub",
  expected: {
    kind: "epub",
    files: 3,
    findings: [],
    rules: { "page-title": "pass", "page-lang": "pass", "ebook-metadata": "pass", "bookmarks": "pass", "heading-order": "pass", "heading-start": "pass", "alt-missing": "pass", "role-unknown": "pass" },
  },
});

cases.push({
  id: "epub-problems",
  about: "An EPUB with no accessibility details and no contents list; chapter 1 has a picture with no description and faint text from the book's style sheet; chapter 2 does not say its language and its first heading is level 3, after chapter 1's level 1 (the book's headings are one outline).",
  build: {
    "problems.epub": () =>
      epub({
        "OEBPS/content.opf": `<?xml version="1.0" encoding="UTF-8"?>
<package xmlns="http://www.idpf.org/2007/opf" version="3.0" unique-identifier="id">
<metadata xmlns:dc="http://purl.org/dc/elements/1.1/">
<dc:identifier id="id">urn:uuid:7c1e2a3b-0000-4000-8000-000000000002</dc:identifier>
<dc:title>A Short Guide</dc:title>
<dc:language>en</dc:language>
<meta property="dcterms:modified">2026-11-16T00:00:00Z</meta>
</metadata>
<manifest>
<item id="ch1" href="text/ch1.xhtml" media-type="application/xhtml+xml"/>
<item id="ch2" href="text/ch2.xhtml" media-type="application/xhtml+xml"/>
<item id="css" href="css/book.css" media-type="text/css"/>
</manifest>
<spine><itemref idref="ch1"/><itemref idref="ch2"/></spine>
</package>
`,
        "OEBPS/css/book.css": `.faint { color: #aaaaaa; }\n`,
        "OEBPS/text/ch1.xhtml": XHTML("Chapter 1", `<section><h1>Chapter 1</h1><p class="faint" id="faint">Faint words.</p><img id="pic" src="../images/a.png"/></section>`, ' xml:lang="en" lang="en"', `<link rel="stylesheet" type="text/css" href="../css/book.css"/>`),
        "OEBPS/text/ch2.xhtml": XHTML("Chapter 2", `<section><h3 id="deep">Going deeper</h3><p>Text.</p></section>`, ""),
      }),
  },
  input: "problems.epub",
  expected: {
    kind: "epub",
    findings: [
      f("ebook-metadata", "fail", "ebook-metadata OEBPS/content.opf", { params: { missing: "access mode, features, hazards, summary" } }),
      f("bookmarks", "fail", "bookmarks OEBPS/content.opf"),
      f("alt-missing", "fail", "alt-missing OEBPS/text/ch1.xhtml#id=pic"),
      f("contrast-text", "fail", "contrast-text OEBPS/text/ch1.xhtml#id=faint", { params: { foreground: "#AAAAAA", background: "#FFFFFF", ratio: "2.3" } }),
      f("page-lang", "fail", "page-lang OEBPS/text/ch2.xhtml#html"),
      f("heading-order", "fail", "heading-order OEBPS/text/ch2.xhtml#id=deep", { params: { level: "3", previous: "1", expected: "2" } }),
    ],
    rules: { "ebook-metadata": "fail", "bookmarks": "fail", "page-title": "pass", "heading-start": "pass" },
  },
});

// Word.
const W = 'xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" xmlns:wp="http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:pic="http://schemas.openxmlformats.org/drawingml/2006/picture"';
const drawing = (id, name, descr, uri = "http://schemas.openxmlformats.org/drawingml/2006/picture") =>
  `<w:p><w:r><w:drawing><wp:inline><wp:extent cx="914400" cy="914400"/><wp:docPr id="${id}" name="${name}"${descr === null ? "" : ` descr="${descr}"`}/><a:graphic><a:graphicData uri="${uri}"><pic:pic/></a:graphicData></a:graphic></wp:inline></w:drawing></w:r></w:p>`;
const para = (text, style = null, rpr = "") => `<w:p>${style ? `<w:pPr><w:pStyle w:val="${style}"/></w:pPr>` : ""}${text === null ? "" : `<w:r>${rpr ? `<w:rPr>${rpr}</w:rPr>` : ""}<w:t xml:space="preserve">${text}</w:t></w:r>`}</w:p>`;
// More parts and styles for the cases that need them: `styles` (style elements), `links` (addresses, as rId1, rId2...),
// `settings` and `header` (the inside of those parts), `lang`.
const docx = (body, { title, styles = "", links = [], settings = null, header = null, lang = "en-US" }) =>
  writeArchive([
    { name: "[Content_Types].xml", data: enc(`<?xml version="1.0" encoding="UTF-8"?>\n<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/><Override PartName="/word/styles.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.styles+xml"/><Override PartName="/docProps/core.xml" ContentType="application/vnd.openxmlformats-package.core-properties+xml"/></Types>\n`) },
    { name: "_rels/.rels", data: enc(`<?xml version="1.0" encoding="UTF-8"?>\n<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="word/document.xml"/><Relationship Id="rId2" Type="http://schemas.openxmlformats.org/package/2006/relationships/metadata/core-properties" Target="docProps/core.xml"/></Relationships>\n`) },
    { name: "docProps/core.xml", data: enc(`<?xml version="1.0" encoding="UTF-8"?>\n<cp:coreProperties xmlns:cp="http://schemas.openxmlformats.org/package/2006/metadata/core-properties" xmlns:dc="http://purl.org/dc/elements/1.1/">${title ? `<dc:title>${title}</dc:title>` : ""}<dc:creator>OpenStage test set</dc:creator></cp:coreProperties>\n`) },
    { name: "word/styles.xml", data: enc(`<?xml version="1.0" encoding="UTF-8"?>\n<w:styles ${W}><w:docDefaults><w:rPrDefault><w:rPr><w:sz w:val="22"/><w:lang w:val="${lang}"/></w:rPr></w:rPrDefault></w:docDefaults><w:style w:type="paragraph" w:default="1" w:styleId="Normal"><w:name w:val="Normal"/></w:style><w:style w:type="paragraph" w:styleId="Heading1"><w:name w:val="heading 1"/><w:basedOn w:val="Normal"/><w:pPr><w:outlineLvl w:val="0"/></w:pPr><w:rPr><w:b/><w:sz w:val="32"/></w:rPr></w:style><w:style w:type="paragraph" w:styleId="Heading2"><w:name w:val="heading 2"/><w:basedOn w:val="Normal"/><w:pPr><w:outlineLvl w:val="1"/></w:pPr></w:style><w:style w:type="paragraph" w:styleId="Heading3"><w:name w:val="heading 3"/><w:basedOn w:val="Normal"/><w:pPr><w:outlineLvl w:val="2"/></w:pPr></w:style><w:style w:type="character" w:styleId="Subtle"><w:name w:val="Subtle"/><w:rPr><w:color w:val="767676"/></w:rPr></w:style>${styles}</w:styles>\n`) },
    { name: "word/document.xml", data: enc(`<?xml version="1.0" encoding="UTF-8"?>\n<w:document ${W}><w:body>${body}<w:sectPr/></w:body></w:document>\n`) },
    ...(links.length ? [{ name: "word/_rels/document.xml.rels", data: enc(`<?xml version="1.0" encoding="UTF-8"?>\n<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">${links.map((t, i) => `<Relationship Id="rId${i + 1}" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/hyperlink" Target="${t}" TargetMode="External"/>`).join("")}</Relationships>\n`) }] : []),
    ...(settings === null ? [] : [{ name: "word/settings.xml", data: enc(`<?xml version="1.0" encoding="UTF-8"?>\n<w:settings ${W}>${settings}</w:settings>\n`) }]),
    ...(header === null ? [] : [{ name: "word/header1.xml", data: enc(`<?xml version="1.0" encoding="UTF-8"?>\n<w:hdr ${W}>${header}</w:hdr>\n`) }]),
  ]);
const table = (header, caption = "") =>
  `<w:tbl>${caption ? `<w:tblPr><w:tblCaption w:val="${caption}"/></w:tblPr>` : ""}<w:tr>${header ? "<w:trPr><w:tblHeader/></w:trPr>" : ""}<w:tc><w:p><w:r><w:t>Key</w:t></w:r></w:p></w:tc><w:tc><w:p><w:r><w:t>Does</w:t></w:r></w:p></w:tc></w:tr><w:tr><w:tc><w:p><w:r><w:t>Ctrl+P</w:t></w:r></w:p></w:tc><w:tc><w:p><w:r><w:t>Print</w:t></w:r></w:p></w:tc></w:tr></w:tbl>`;

cases.push({
  id: "docx-clean",
  about: "A Word file with nothing to find: a title, a language, headings 1, 2, 1, a described picture, a table with a title whose first row repeats as a header, a link that says where it goes, and grey text (the Subtle style, #767676) that just passes at 4.54 to 1.",
  build: {
    "clean.docx": () =>
      docx(
        para("Printing", "Heading1") +
          para("Choose the printer first.") +
          drawing(1, "Picture 1", "The Print window, with the Printer list open") +
          para("Network printers", "Heading2") +
          `<w:p><w:r><w:rPr><w:rStyle w:val="Subtle"/></w:rPr><w:t>They show the room they are in.</w:t></w:r></w:p>` +
          table(true, "Keys for printing") +
          `<w:p><w:hyperlink r:id="rId9"><w:r><w:t>The printing help pages</w:t></w:r></w:hyperlink></w:p>` +
          para("Questions", "Heading1"),
        { title: "Printing a page" },
      ),
  },
  input: "clean.docx",
  expected: {
    kind: "docx",
    findings: [],
    rules: { "page-title": "pass", "page-lang": "pass", "heading-order": "pass", "heading-start": "pass", "alt-missing": "pass", "table-headers": "pass", "link-vague": "pass", "contrast-text": "pass" },
  },
});

cases.push({
  id: "docx-problems",
  about: "A Word file with no title; a level 3 heading after a level 1; light grey text; a picture with no description and one whose description is its name; a link that says click here; a table with no header row and no caption; an empty heading.",
  build: {
    "problems.docx": () =>
      docx(
        para("Setting up", "Heading1") +
          para("Choosing a printer", "Heading3") +
          para("Light grey words", null, `<w:color w:val="999999"/>`) +
          drawing(1, "Picture 1", null) +
          drawing(2, "Picture 2", "Picture 2") +
          drawing(3, "Chart 1", "A line chart of sign-ups by month", "http://schemas.openxmlformats.org/drawingml/2006/chart") +
          `<w:p><w:hyperlink r:id="rId9"><w:r><w:t>click here</w:t></w:r></w:hyperlink></w:p>` +
          table(false) +
          para(null, "Heading1"),
        { title: null },
      ),
  },
  input: "problems.docx",
  expected: {
    kind: "docx",
    findings: [
      f("page-title", "fail", "page-title docProps/core.xml", { params: { what: "Word file" } }),
      f("heading-order", "fail", "heading-order word/document.xml#object=paragraph 2", { params: { level: "3", previous: "1", expected: "2" } }),
      f("contrast-text", "fail", "contrast-text word/document.xml#object=paragraph 3", { params: { foreground: "#999999", background: "#FFFFFF", ratio: "2.8", size: "normal" } }),
      f("alt-missing", "fail", "alt-missing word/document.xml#id=1"),
      f("alt-weak", "fail", "alt-weak word/document.xml#id=2", { params: { alt: "Picture 2" } }),
      f("link-vague", "needs-review", "link-vague word/document.xml#object=link 1"),
      f("table-headers", "fail", "table-headers word/document.xml#object=table 1"),
      f("table-caption", "needs-review", "table-caption word/document.xml#object=table 1"),
      f("heading-empty", "fail", "heading-empty word/document.xml#object=paragraph 12"),
    ],
    rules: { "page-lang": "pass", "heading-start": "pass" },
  },
});

// How a Word file is built (section 6.3, revision 1.1): each rule has a file where it finds something and one where it
// looks and finds nothing, with near misses.
const DOC = "word/document.xml";
const inPara = (n) => `${DOC}#object=paragraph ${n}`;
const BOLD = "<w:b/>";
const EMPTY = "<w:p/>";
const styled = (text, ppr, rpr = "") => `<w:p><w:pPr>${ppr}</w:pPr><w:r>${rpr ? `<w:rPr>${rpr}</w:rPr>` : ""}<w:t xml:space="preserve">${text}</w:t></w:r></w:p>`;
const LISTED = '<w:numPr><w:ilvl w:val="0"/><w:numId w:val="1"/></w:numPr>';
const hyper = (id, text) => `<w:hyperlink r:id="rId${id}"><w:r><w:t>${text}</w:t></w:r></w:hyperlink>`;
const inText = (inner) => `<w:p><w:r><w:t xml:space="preserve">See </w:t></w:r>${inner}</w:p>`;
const cell = (text, pr = "", inner = "") => `<w:tc>${pr ? `<w:tcPr>${pr}</w:tcPr>` : ""}${inner}${text === null ? EMPTY : para(text)}</w:tc>`;
const row = (...cells) => `<w:tr>${cells.join("")}</w:tr>`;
const headRow = (...cells) => `<w:tr><w:trPr><w:tblHeader/></w:trPr>${cells.join("")}</w:tr>`;
const tableOf = (caption, ...rows) => `<w:tbl>${caption ? `<w:tblPr><w:tblCaption w:val="${caption}"/></w:tblPr>` : ""}${rows.join("")}</w:tbl>`;
const CAPTION = '<w:style w:type="paragraph" w:styleId="Caption"><w:name w:val="caption"/><w:basedOn w:val="Normal"/><w:rPr><w:b/></w:rPr></w:style>';
const PLAIN = "Read this part before the first class and bring your questions about it to the discussion.";

cases.push({
  id: "docx-structure-clean",
  about: "A Word file whose structure is right, with near misses: a table of contents with numbers in it, a real list, a bold sentence, a bold caption, a bold line in a list, one line that starts with a hyphen, numbers that do not follow each other, an empty paragraph between two tables and one at the end, editing restrictions that are not turned on, and Spanish words marked as Spanish.",
  build: {
    "clean.docx": () =>
      docx(
        para("Course outline", "Heading1") +
          para("1. Reading 2", "TOC1") +
          para("2. Writing 5", "TOC1") +
          para("The course runs for ten weeks and it meets on Mondays. You will read a part of the book for each class, and you will write a short answer to the question that is at the end of it.") +
          para("Bring the book to every class.", null, BOLD) +
          para(PLAIN) +
          styled("Paper", LISTED, BOLD) +
          styled("Pens", LISTED) +
          para("- 5 is the lowest mark you can get.") +
          para("1. This number stands alone.") +
          para("4. So does this one.") +
          para("Reading", "Heading2") +
          para("Figure 1. The reading plan", "Caption") +
          para("La biblioteca de la universidad es un lugar para los estudiantes que buscan los libros de la clase y para los que quieren leer en un lugar tranquilo. ".repeat(3).trim(), null, '<w:lang w:val="es-MX"/>') +
          table(true, "First keys") +
          EMPTY +
          table(true, "Second keys") +
          para(PLAIN) +
          EMPTY,
        { title: "Course outline", styles: `${CAPTION}<w:style w:type="paragraph" w:styleId="TOC1"><w:name w:val="toc 1"/></w:style>`, settings: '<w:documentProtection w:edit="readOnly" w:enforcement="0"/>' },
      ),
  },
  input: "clean.docx",
  expected: {
    kind: "docx",
    findings: [],
    rules: { "headings-none": "pass", "heading-unmarked": "pass", "heading-deep": "pass", "list-unmarked": "pass", "spacing-empty": "pass", "lang-mismatch": "pass", "access-restricted": "pass" },
  },
});

cases.push({
  id: "docx-structure-problems",
  about: "A Word file with a bold line and a large line that stand in for headings, a heading of level 7 (which also skips levels), three lists typed by hand (bullets with an empty line between two, numbers, hyphens), and two more empty paragraphs.",
  build: {
    "problems.docx": () =>
      docx(
        para("Course outline", "Heading1") + // 1
          para("What to bring", null, BOLD) + // 2
          para("• Paper") + // 3
          EMPTY + // 4
          para("• Pens") + // 5
          para("Grades", null, '<w:sz w:val="28"/>') + // 6
          para(PLAIN) + // 7
          para("1. Write the draft") + // 8
          para("2. Send the draft") + // 9
          para("3. Read the comments") + // 10
          EMPTY + // 11
          EMPTY + // 12
          para("- Mondays") + // 13
          para("- Fridays") + // 14
          styled("Late work", '<w:outlineLvl w:val="6"/>') + // 15
          para(PLAIN), // 16
        { title: "Course outline" },
      ),
  },
  input: "problems.docx",
  expected: {
    kind: "docx",
    findings: [
      f("heading-unmarked", "needs-review", `heading-unmarked ${inPara(2)}`, { params: { text: "What to bring" } }),
      f("list-unmarked", "fail", `list-unmarked ${inPara(3)}`, { params: { items: "2", marker: "•" } }),
      f("heading-unmarked", "needs-review", `heading-unmarked ${inPara(6)}`, { params: { text: "Grades" } }),
      f("list-unmarked", "fail", `list-unmarked ${inPara(8)}`, { params: { items: "3", marker: "1." } }),
      f("list-unmarked", "needs-review", `list-unmarked ${inPara(13)}`, { params: { items: "2", marker: "-" } }),
      f("spacing-empty", "needs-review", `spacing-empty ${inPara(4)}`, { count: 3 }),
      f("heading-deep", "fail", `heading-deep ${inPara(15)}`, { params: { level: "7" } }),
      f("heading-order", "fail", `heading-order ${inPara(15)}`, { params: { level: "7", previous: "1", expected: "2" } }),
    ],
    rules: { "headings-none": "pass" },
  },
});

cases.push({
  id: "docx-no-headings",
  about: "A Word file of 12 paragraphs with no heading, set to English although it is in Spanish, with editing restricted.",
  build: {
    "plain.docx": () =>
      docx(Array.from({ length: 12 }, () => para("La biblioteca de la universidad es un lugar para los estudiantes que buscan los libros de la clase.")).join(""), {
        title: "La biblioteca",
        settings: '<w:documentProtection w:edit="readOnly" w:enforcement="1"/>',
      }),
  },
  input: "plain.docx",
  expected: {
    kind: "docx",
    findings: [
      f("headings-none", "fail", `headings-none ${DOC}`, { params: { paragraphs: "12" } }),
      f("lang-mismatch", "needs-review", "lang-mismatch word/styles.xml", { params: { lang: "en-US", found: "Spanish" } }),
      f("access-restricted", "needs-review", "access-restricted word/settings.xml"),
    ],
    rules: { "heading-start": "not-applicable" },
  },
});

cases.push({
  id: "docx-short",
  about: "A Word file of 11 paragraphs with no heading: one under the number that fails, so it needs review.",
  build: { "short.docx": () => docx(para(PLAIN).repeat(11), { title: "A short note" }) },
  input: "short.docx",
  expected: { kind: "docx", findings: [f("headings-none", "needs-review", `headings-none ${DOC}`, { variant: "short", params: { paragraphs: "11" } })], rules: {} },
});

cases.push({
  id: "docx-links-clean",
  about: "Links that say where they go; two with the same words that go to the same page (one address ends with a slash); an e-mail address.",
  build: {
    "clean.docx": () =>
      docx(para("Links", "Heading1") + inText(hyper(1, "The style guide")) + inText(hyper(2, "the style guide")) + inText(hyper(3, "help@example.org")), {
        title: "Links",
        links: ["https://example.org/guide", "https://example.org/guide/", "mailto:help@example.org"],
      }),
  },
  input: "clean.docx",
  expected: { kind: "docx", findings: [], rules: { "link-address": "pass", "link-same-words": "pass", "link-vague": "pass", "link-name": "pass" } },
});

cases.push({
  id: "docx-links-problems",
  about: "A link that shows its address, and three links with the same words that go to two pages.",
  build: {
    "problems.docx": () =>
      docx(para("Links", "Heading1") + inText(hyper(1, "https://example.org/guide")) + inText(hyper(1, "Chapter notes")) + inText(hyper(1, "Chapter notes")) + inText(hyper(2, "Chapter notes")), {
        title: "Links",
        links: ["https://example.org/guide", "https://example.org/other"],
      }),
  },
  input: "problems.docx",
  expected: {
    kind: "docx",
    findings: [
      f("link-address", "needs-review", `link-address ${DOC}#object=link 1`, { params: { text: "https://example.org/guide" } }),
      f("link-same-words", "needs-review", `link-same-words ${DOC}#object=link 4`, { params: { text: "Chapter notes", places: "2" } }),
    ],
    rules: {},
  },
});

cases.push({
  id: "docx-tables-clean",
  about: "Simple tables with header rows: one with a title in its properties and one empty cell, one with a caption paragraph above it.",
  build: {
    "clean.docx": () =>
      docx(
        para("Tables", "Heading1") +
          tableOf("Grades", headRow(cell("Work"), cell("Points")), row(cell("Essay"), cell("40")), row(cell("Quiz"), cell(null))) +
          para("Table 2. Dates", "Caption") +
          tableOf("", headRow(cell("Work"), cell("Due")), row(cell("Essay"), cell("Monday"))) +
          para(PLAIN),
        { title: "Tables", styles: CAPTION },
      ),
  },
  input: "clean.docx",
  expected: { kind: "docx", findings: [], rules: { "table-headers": "pass", "table-merged": "pass", "table-nested": "pass", "table-blank": "pass", "table-caption": "pass" } },
});

cases.push({
  id: "docx-tables-problems",
  about: "Table 1 has a cell across two columns; table 2 has cells merged downwards, which are not empty cells; table 3 has an empty row and an empty column; table 4 holds table 5; table 6 has no caption.",
  build: {
    "problems.docx": () =>
      docx(
        para("Tables", "Heading1") +
          tableOf("One", headRow(cell("Work"), cell("Points")), row(cell("Essay and quiz", '<w:gridSpan w:val="2"/>'))) +
          para(PLAIN) +
          tableOf("Two", headRow(cell("Week"), cell("Work")), row(cell("First", '<w:vMerge w:val="restart"/>'), cell("Essay")), row(cell(null, "<w:vMerge/>"), cell("Quiz"))) +
          para(PLAIN) +
          tableOf("Three", headRow(cell("Work"), cell(null), cell("Points")), row(cell(null), cell(null), cell(null)), row(cell("Essay"), cell(null), cell("40"))) +
          para(PLAIN) +
          tableOf("Four", headRow(cell("Work"), cell("Parts")), row(cell("Essay"), cell("Two parts", "", tableOf("Five", headRow(cell("Part"), cell("Points")), row(cell("Draft"), cell("10")))))) +
          para(PLAIN) +
          tableOf("", headRow(cell("Work"), cell("Due")), row(cell("Essay"), cell("Monday"))) +
          para(PLAIN),
        { title: "Tables" },
      ),
  },
  input: "problems.docx",
  expected: {
    kind: "docx",
    findings: [
      f("table-merged", "needs-review", `table-merged ${DOC}#object=table 1`),
      f("table-merged", "needs-review", `table-merged ${DOC}#object=table 2`),
      f("table-blank", "needs-review", `table-blank ${DOC}#object=table 3`, { params: { blank: "an empty row and an empty column" } }),
      f("table-nested", "needs-review", `table-nested ${DOC}#object=table 5`),
      f("table-caption", "needs-review", `table-caption ${DOC}#object=table 6`),
    ],
    rules: { "table-headers": "pass" },
  },
});

const WPS = "http://schemas.microsoft.com/office/word/2010/wordprocessingShape";
const object = (id, name, { kind = "inline", descr = null, uri = "http://schemas.openxmlformats.org/drawingml/2006/picture", inside = "<pic:pic/>", ext = "" } = {}) =>
  `<w:drawing><wp:${kind}><wp:extent cx="914400" cy="914400"/><wp:docPr id="${id}" name="${name}"${descr === null ? "" : ` descr="${descr}"`}>${ext}</wp:docPr><a:graphic><a:graphicData uri="${uri}">${inside}</a:graphicData></a:graphic></wp:${kind}></w:drawing>`;
const DECORATIVE = '<a:extLst><a:ext uri="{C183D7F6-B498-43B3-948B-1728B52AA6E4}"><adec:decorative xmlns:adec="http://schemas.microsoft.com/office/drawing/2017/decorative" val="1"/></a:ext></a:extLst>';
const VIDEO = '<a:extLst><a:ext uri="{C809E66F-F1BF-436E-b5F7-EEA9579F0CBA}"><wp15:webVideoPr xmlns:wp15="http://schemas.microsoft.com/office/word/2012/wordprocessingDrawing" embeddedHtml="video" h="270" w="480"/></a:ext></a:extLst>';
const alone = (inner) => `<w:p><w:r>${inner}</w:r></w:p>`;
const both = (now, before) => `<mc:AlternateContent xmlns:mc="http://schemas.openxmlformats.org/markup-compatibility/2006"><mc:Choice Requires="wps">${now}</mc:Choice><mc:Fallback>${before}</mc:Fallback></mc:AlternateContent>`;
const control = (alias, kind) => `<w:sdt><w:sdtPr>${alias ? `<w:alias w:val="${alias}"/>` : ""}<w:${kind}/></w:sdtPr><w:sdtContent>${para("Choose one")}</w:sdtContent></w:sdt>`;

cases.push({
  id: "docx-layout-clean",
  about: "A picture in line with the text, a floating line marked as decorative, text of exactly 9 points, text aligned to the left in a style that is justified, and a named control.",
  build: {
    "clean.docx": () =>
      docx(
        para("Layout", "Heading1") +
          alone(object(1, "Picture 1", { descr: "The library's front door" })) +
          alone(object(2, "Line 2", { kind: "anchor", ext: DECORATIVE, uri: WPS, inside: "" })) +
          para(PLAIN, null, '<w:sz w:val="18"/>') +
          styled(PLAIN, '<w:pStyle w:val="Even"/><w:jc w:val="left"/>') +
          control("Term", "dropDownList"),
        { title: "Layout", styles: '<w:style w:type="paragraph" w:styleId="Even"><w:name w:val="Even"/><w:pPr><w:jc w:val="both"/></w:pPr></w:style>' },
      ),
  },
  input: "clean.docx",
  expected: {
    kind: "docx",
    findings: [],
    rules: { "object-floating": "pass", "text-box": "pass", "text-small": "pass", "text-justified": "pass", "alt-missing": "pass", "control-name": "pass" },
  },
});

cases.push({
  id: "docx-layout-problems",
  about: "A floating picture; a text box, with the copy Word keeps for older versions (which is not reported again); a shape and a group with no description; two paragraphs of 8.5 points; justified text from a style; an online video; a control with no name; and a page header, which is not checked.",
  build: {
    "problems.docx": () =>
      docx(
        para("Layout", "Heading1") + // 1
          alone(object(1, "Picture 1", { kind: "anchor", descr: "The library's front door" })) + // 2
          // 3, with the text box's own paragraph 4 and the older copy's 5
          alone(both(object(2, "Text Box 2", { kind: "anchor", uri: WPS, inside: `<wps:wsp xmlns:wps="${WPS}"><wps:txbx><w:txbxContent>${para("Office hours are on Monday")}</w:txbxContent></wps:txbx></wps:wsp>` }), `<w:pict><v:shape xmlns:v="urn:schemas-microsoft-com:vml" id="box"><v:textbox><w:txbxContent>${para("Office hours are on Monday")}</w:txbxContent></v:textbox></v:shape></w:pict>`)) +
          alone(object(3, "Arrow 3", { uri: WPS, inside: "" })) + // 6
          alone(object(4, "Group 4", { uri: "http://schemas.microsoft.com/office/word/2010/wordprocessingGroup", inside: "" })) + // 7
          para(PLAIN, null, '<w:sz w:val="17"/>') + // 8
          para(PLAIN, null, '<w:sz w:val="17"/>') + // 9
          styled(PLAIN, '<w:pStyle w:val="Even"/>') + // 10
          alone(object(5, "Video 5", { descr: "A tour of the library", ext: VIDEO })) + // 11
          control("", "dropDownList") +
          para(PLAIN),
        { title: "Layout", header: para("Course 101"), styles: '<w:style w:type="paragraph" w:styleId="Even"><w:name w:val="Even"/><w:pPr><w:jc w:val="both"/></w:pPr></w:style>' },
      ),
  },
  input: "problems.docx",
  expected: {
    kind: "docx",
    findings: [
      f("object-floating", "needs-review", `object-floating ${DOC}#id=1`),
      f("text-box", "needs-review", `text-box ${DOC}#id=2`, { params: { text: "Office hours are on Monday" } }),
      f("alt-missing", "fail", `alt-missing ${DOC}#id=3`),
      f("alt-missing", "fail", `alt-missing ${DOC}#id=4`),
      f("text-small", "needs-review", `text-small ${inPara(8)}`, { count: 2, params: { size: "8.5" } }),
      f("text-justified", "needs-review", `text-justified ${inPara(10)}`),
      f("captions-missing", "needs-review", `captions-missing ${DOC}#id=5`, { variant: "embedded" }),
      f("control-name", "fail", `control-name ${DOC}#object=control 1`, { params: { role: "drop-down list" } }),
    ],
    rules: {},
    checklist: ["reading-order", "color-only", "alt-meaning", "captions-accuracy", "flashing"],
    limits: ["Headers, footers, footnotes and endnotes were not checked."],
  },
});

// PowerPoint.
const P = 'xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main"';
const sp = (id, { title = false, text, fill = null, color = null, size = null, link = false }) =>
  `<p:sp><p:nvSpPr><p:cNvPr id="${id}" name="Shape ${id}"/><p:cNvSpPr/><p:nvPr>${title ? '<p:ph type="title"/>' : ""}</p:nvPr></p:nvSpPr><p:spPr>${fill ? `<a:solidFill><a:srgbClr val="${fill}"/></a:solidFill>` : ""}</p:spPr><p:txBody><a:bodyPr/><a:p><a:r><a:rPr lang="en-US"${size ? ` sz="${size}"` : ""}>${color ? `<a:solidFill><a:srgbClr val="${color}"/></a:solidFill>` : ""}${link ? '<a:hlinkClick r:id="rId9"/>' : ""}</a:rPr><a:t>${text}</a:t></a:r></a:p></p:txBody></p:sp>`;
const slide = (shapes) => `<?xml version="1.0" encoding="UTF-8"?>\n<p:sld ${P}><p:cSld><p:spTree><p:nvGrpSpPr><p:cNvPr id="1" name=""/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr/>${shapes}</p:spTree></p:cSld></p:sld>\n`;
const pptx = (slides, title, more = []) =>
  writeArchive([
    { name: "[Content_Types].xml", data: enc(`<?xml version="1.0" encoding="UTF-8"?>\n<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/ppt/presentation.xml" ContentType="application/vnd.openxmlformats-officedocument.presentationml.presentation.main+xml"/></Types>\n`) },
    { name: "_rels/.rels", data: enc(`<?xml version="1.0" encoding="UTF-8"?>\n<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="ppt/presentation.xml"/></Relationships>\n`) },
    { name: "docProps/core.xml", data: enc(`<?xml version="1.0" encoding="UTF-8"?>\n<cp:coreProperties xmlns:cp="http://schemas.openxmlformats.org/package/2006/metadata/core-properties" xmlns:dc="http://purl.org/dc/elements/1.1/"><dc:title>${title}</dc:title></cp:coreProperties>\n`) },
    { name: "ppt/presentation.xml", data: enc(`<?xml version="1.0" encoding="UTF-8"?>\n<p:presentation ${P}><p:sldIdLst>${slides.map((_, i) => `<p:sldId id="${256 + i}" r:id="rId${i + 2}"/>`).join("")}</p:sldIdLst></p:presentation>\n`) },
    { name: "ppt/_rels/presentation.xml.rels", data: enc(`<?xml version="1.0" encoding="UTF-8"?>\n<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">${slides.map((_, i) => `<Relationship Id="rId${i + 2}" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/slide" Target="slides/slide${i + 1}.xml"/>`).join("")}</Relationships>\n`) },
    ...slides.map((s, i) => ({ name: `ppt/slides/slide${i + 1}.xml`, data: enc(s) })),
    ...more.map(([name, text]) => ({ name, data: enc(text) })),
  ]);
const pic = (id, descr) => `<p:pic><p:nvPicPr><p:cNvPr id="${id}" name="Picture ${id}"${descr === null ? "" : ` descr="${descr}"`}/><p:cNvPicPr/><p:nvPr/></p:nvPicPr><p:blipFill/><p:spPr/></p:pic>`;
const tbl = (id, firstRow) =>
  `<p:graphicFrame><p:nvGraphicFramePr><p:cNvPr id="${id}" name="Table ${id}"/><p:cNvGraphicFramePr/><p:nvPr/></p:nvGraphicFramePr><a:graphic><a:graphicData uri="http://schemas.openxmlformats.org/drawingml/2006/table"><a:tbl><a:tblPr${firstRow ? ' firstRow="1"' : ""}/><a:tr><a:tc><a:txBody><a:p><a:r><a:t>Key</a:t></a:r></a:p></a:txBody></a:tc><a:tc><a:txBody><a:p><a:r><a:t>Does</a:t></a:r></a:p></a:txBody></a:tc></a:tr><a:tr><a:tc><a:txBody><a:p><a:r><a:t>Ctrl+P</a:t></a:r></a:p></a:txBody></a:tc><a:tc><a:txBody><a:p><a:r><a:t>Print</a:t></a:r></a:p></a:txBody></a:tc></a:tr></a:tbl></a:graphicData></a:graphic></p:graphicFrame>`;

cases.push({
  id: "pptx-problems",
  about: "A presentation: slide 1 has a title, a picture with no description and large grey text on a near-black shape (2.39 to 1, under 3 to 1); slide 2 has no title, a table with no header row and a link that says click here.",
  build: {
    "problems.pptx": () =>
      pptx(
        [
          slide(sp(2, { title: true, text: "Printing" }) + pic(4, "") + sp(5, { text: "Choose a printer", fill: "1F1F1F", color: "5A5A5A", size: 2400 })),
          slide(tbl(6, false) + sp(7, { text: "click here", link: true })),
        ],
        "Printing in three steps",
      ),
  },
  input: "problems.pptx",
  expected: {
    kind: "pptx",
    files: 2,
    findings: [
      f("alt-missing", "fail", "alt-missing ppt/slides/slide1.xml#id=4"),
      f("contrast-text", "fail", "contrast-text ppt/slides/slide1.xml#id=5", { params: { foreground: "#5A5A5A", background: "#1F1F1F", ratio: "2.3", minimum: "3", size: "large" } }),
      f("slide-title", "fail", "slide-title ppt/slides/slide2.xml#slide=2", { params: { slide: "2" } }),
      f("table-headers", "fail", "table-headers ppt/slides/slide2.xml#id=6"),
      f("link-vague", "needs-review", "link-vague ppt/slides/slide2.xml#id=7"),
    ],
    rules: { "page-title": "pass", "page-lang": "pass", "slide-title": "fail" },
  },
});

// Presentations with a layout, a master and the colours of the Office theme.
const REL = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
const rels = (...list) => `<?xml version="1.0" encoding="UTF-8"?>\n<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">${list.map(([id, type, target]) => `<Relationship Id="${id}" Type="${REL}/${type}" Target="${target}"/>`).join("")}</Relationships>\n`;
const box = ([x, y, w, h]) => `<a:off x="${x}" y="${y}"/><a:ext cx="${w}" cy="${h}"/>`;
const solid = (c) => (c ? `<a:solidFill>${c.startsWith("<") ? c : `<a:srgbClr val="${c}"/>`}</a:solidFill>` : "");
const scheme = (name, changes = "") => `<a:schemeClr val="${name}">${changes}</a:schemeClr>`;
const words = (text, { color = "", size = "", lang = "en-US", extra = "" } = {}) => `<a:p><a:r><a:rPr lang="${lang}"${size ? ` sz="${size}"` : ""}>${solid(color)}${extra}</a:rPr><a:t>${text}</a:t></a:r></a:p>`;
const shape = (id, { ph = "", at = null, geom = "", fill = "", body = "", fit = "", list = "", textBox = false, descr = "" } = {}) =>
  `<p:sp><p:nvSpPr><p:cNvPr id="${id}" name="Shape ${id}"${descr ? ` descr="${descr}"` : ""}/><p:cNvSpPr${textBox ? ' txBox="1"' : ""}/><p:nvPr>${ph}</p:nvPr></p:nvSpPr><p:spPr>${at ? `<a:xfrm>${box(at)}</a:xfrm>` : ""}${geom ? `<a:prstGeom prst="${geom}"><a:avLst/></a:prstGeom>` : ""}${solid(fill)}</p:spPr>${body ? `<p:txBody><a:bodyPr>${fit}</a:bodyPr><a:lstStyle>${list}</a:lstStyle>${body}</p:txBody>` : ""}</p:sp>`;
const tree = (shapes, bg = "") => `<p:cSld>${bg}<p:spTree><p:nvGrpSpPr><p:cNvPr id="1" name=""/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr/>${shapes}</p:spTree></p:cSld>`;
const deckSlide = (shapes, after = "") => `<?xml version="1.0" encoding="UTF-8"?>\n<p:sld ${P}>${tree(shapes)}${after}</p:sld>\n`;
const TITLE = '<p:ph type="title"/>';
const BODY = '<p:ph idx="1"/>';
const styleOf = (size, color) => `<a:lvl1pPr><a:defRPr sz="${size}">${solid(scheme(color))}</a:defRPr></a:lvl1pPr>`;
// White background, black titles and text; the body placeholder is 20 points on the master and 8 on the layout's second one.
const LOOK = (slides) => [
  ...slides.map((s, i) => [`ppt/slides/_rels/slide${i + 1}.xml.rels`, rels(["rId1", "slideLayout", "../slideLayouts/slideLayout1.xml"], ["rId9", "hyperlink", "https://example.org/guide"])]),
  ["ppt/slideLayouts/slideLayout1.xml", `<?xml version="1.0" encoding="UTF-8"?>\n<p:sldLayout ${P}>${tree(shape(2, { ph: TITLE }) + shape(3, { ph: BODY, body: words("Text") }) + shape(4, { ph: '<p:ph type="body" idx="2"/>', at: [0, 6000000, 9000000, 500000], list: styleOf(800, "tx1"), body: words("Note") }))}</p:sldLayout>\n`],
  ["ppt/slideLayouts/_rels/slideLayout1.xml.rels", rels(["rId1", "slideMaster", "../slideMasters/slideMaster1.xml"])],
  ["ppt/slideMasters/slideMaster1.xml", `<?xml version="1.0" encoding="UTF-8"?>\n<p:sldMaster ${P}>${tree(shape(2, { ph: TITLE, at: [0, 0, 9000000, 1000000], body: words("Title") }) + shape(3, { ph: '<p:ph type="body" idx="1"/>', at: [0, 1000000, 9000000, 1000000], body: words("Text") }), `<p:bg><p:bgRef idx="1001">${scheme("bg1")}</p:bgRef></p:bg>`)}<p:clrMap bg1="lt1" tx1="dk1" bg2="lt2" tx2="dk2" accent1="accent1" hlink="hlink"/><p:txStyles><p:titleStyle>${styleOf(4400, "tx1")}</p:titleStyle><p:bodyStyle>${styleOf(2000, "tx1")}</p:bodyStyle><p:otherStyle>${styleOf(1800, "tx1")}</p:otherStyle></p:txStyles></p:sldMaster>\n`],
  ["ppt/slideMasters/_rels/slideMaster1.xml.rels", rels(["rId1", "theme", "../theme/theme1.xml"])],
  ["ppt/theme/theme1.xml", `<?xml version="1.0" encoding="UTF-8"?>\n<a:theme xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" name="Office"><a:themeElements><a:clrScheme name="Office"><a:dk1><a:sysClr val="windowText" lastClr="000000"/></a:dk1><a:lt1><a:sysClr val="window" lastClr="FFFFFF"/></a:lt1><a:dk2><a:srgbClr val="44546A"/></a:dk2><a:lt2><a:srgbClr val="E7E6E6"/></a:lt2><a:accent1><a:srgbClr val="4472C4"/></a:accent1><a:hlink><a:srgbClr val="0563C1"/></a:hlink></a:clrScheme><a:fmtScheme name="Office"><a:bgFillStyleLst>${solid(scheme("phClr"))}</a:bgFillStyleLst></a:fmtScheme></a:themeElements></a:theme>\n`],
];
const LIGHT = scheme("accent1", '<a:lumMod val="40000"/><a:lumOff val="60000"/>'); // PowerPoint's "Blue, Accent 1, Lighter 60%", #B4C6E7
const DARK = scheme("accent1", '<a:lumMod val="50000"/>'); // "Darker 50%", #203864
const deck = (title, ...slides) => pptx(slides, title, LOOK(slides));
const LINK = '<a:hlinkClick r:id="rId9"/>';
const wide = (id, span) => tbl(id, true).replace("<a:tr><a:tc><a:txBody><a:p><a:r><a:t>Ctrl+P", `<a:tr><a:tc${span}><a:txBody><a:p><a:r><a:t>Ctrl+P`);

cases.push({
  id: "pptx-look-clean",
  about: "Slides that look like problems and are not: white words over a dark rectangle that holds them, also in a group with its own measure; dark blue words and a link in the theme's colours; text of exactly 9 points; a real list; two different titles; a transition with no effect; a group that is described, with a picture that is not; an empty text box; and a table with no merged cells.",
  build: {
    "clean.pptx": () =>
      deck(
        "Printing",
        deckSlide(
          shape(2, { ph: TITLE, body: words("Printing") }) +
            shape(3, { ph: BODY, body: words("Paper first", { color: DARK }) + words("How to print", { extra: LINK }) }) +
            shape(4, { at: [0, 3000000, 4000000, 1000000], geom: "rect", fill: DARK, descr: "Blue panel" }) +
            shape(5, { at: [100000, 3100000, 1000000, 500000], textBox: true, body: words("White on blue", { color: scheme("bg1") }) }) +
            `<p:grpSp><p:nvGrpSpPr><p:cNvPr id="6" name="Group 6"/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr><a:xfrm>${box([5000000, 3000000, 2000000, 1000000])}<a:chOff x="0" y="0"/><a:chExt cx="200" cy="100"/></a:xfrm></p:grpSpPr>${shape(7, { at: [0, 0, 200, 100], geom: "rect", fill: "000000", descr: "Black panel" })}${shape(8, { at: [50, 25, 100, 50], textBox: true, body: words("White on black", { color: "FFFFFF" }) })}</p:grpSp>` +
            shape(9, { at: [0, 5000000, 4000000, 500000], textBox: true, body: words("Nine points", { size: 900 }) }),
          '<p:transition spd="slow"/>',
        ),
        deckSlide(
          shape(2, { ph: TITLE, body: words("Choosing paper") }) +
            tbl(3, true) +
            `<p:grpSp><p:nvGrpSpPr><p:cNvPr id="4" name="Group 4" descr="A printer and its paper tray"/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr/>${pic(5, null)}</p:grpSp>` +
            shape(6, { at: [0, 5000000, 4000000, 500000], textBox: true, body: "<a:p/>" }),
        ),
      ),
  },
  input: "clean.pptx",
  expected: {
    kind: "pptx",
    findings: [],
    rules: { "contrast-text": "pass", "text-small": "pass", "link-address": "pass", "list-unmarked": "pass", "slide-title-same": "pass", "slide-transition": "pass", "table-merged": "pass", "alt-missing": "pass", "slide-title": "pass" },
    limits: ["Text in tables, charts and diagrams was not checked for contrast or size."],
  },
});

cases.push({
  id: "pptx-look-problems",
  about: "Slide 1: light blue words in a theme colour on the white of the master (1.72 to 1), white words on it, white words over a picture (not checked, and the limits say so), a link that shows its address, a list typed by hand, and a shape and a line with no description. Slide 2 has slide 1's title, a fade, words of 8 points set by the layout and words of 16 points shrunk to half, and a table with a cell across two columns. Slide 3 moves on after 5 seconds. The presentation says that it is in English and its words are Spanish.",
  build: {
    "problems.pptx": () =>
      deck(
        "Imprimir",
        deckSlide(
          shape(2, { ph: TITLE, body: words("Imprimir") }) +
            shape(3, { ph: BODY, body: words("Azul claro", { color: LIGHT }) }) +
            shape(4, { at: [0, 2000000, 1000000, 500000], textBox: true, body: words("Blanco", { color: scheme("bg1") }) }) +
            `<p:pic><p:nvPicPr><p:cNvPr id="5" name="Picture 5" descr="La puerta de la biblioteca"/><p:cNvPicPr/><p:nvPr/></p:nvPicPr><p:blipFill/><p:spPr><a:xfrm>${box([0, 3000000, 1000000, 500000])}</a:xfrm></p:spPr></p:pic>` +
            shape(6, { at: [0, 3000000, 1000000, 500000], textBox: true, body: words("La puerta", { color: "FFFFFF" }) }) +
            shape(7, { at: [0, 4000000, 4000000, 500000], textBox: true, body: words("https://example.org/guide", { extra: LINK }) }) +
            shape(8, { at: [0, 5000000, 4000000, 900000], textBox: true, body: words("1. Abra el archivo") + words("2. Elija la impresora") }) +
            shape(9, { at: [5000000, 4000000, 1000000, 500000], geom: "rightArrow", fill: "000000" }) +
            '<p:cxnSp><p:nvCxnSpPr><p:cNvPr id="10" name="Line 10"/><p:cNvCxnSpPr/><p:nvPr/></p:nvCxnSpPr><p:spPr/></p:cxnSp>',
        ),
        deckSlide(
          shape(2, { ph: TITLE, body: words("Imprimir") }) +
            shape(3, { ph: BODY, fit: '<a:normAutofit fontScale="50000"/>', body: words("El papel que se usa en la impresora de la biblioteca es el mismo que se usa en las aulas, y por eso no hay que comprar otro para los trabajos de la clase. Si la impresora no tiene papel, pida ayuda en la mesa de la entrada, donde las personas que trabajan en la biblioteca pueden abrir el armario.", { size: 1600 }) }) +
            shape(4, { ph: '<p:ph type="body" idx="2"/>', body: words("Nota") }) +
            wide(5, ' gridSpan="2"'),
          "<p:transition><p:fade/></p:transition>",
        ),
        deckSlide(shape(2, { ph: TITLE, body: words("Fin") }), '<p:transition advTm="5000"/>'),
      ),
  },
  input: "problems.pptx",
  expected: {
    kind: "pptx",
    findings: [
      f("contrast-text", "fail", "contrast-text ppt/slides/slide1.xml#id=3", { params: { foreground: "#B4C6E7", background: "#FFFFFF", ratio: "1.7", minimum: "3", size: "large" } }),
      f("contrast-text", "fail", "contrast-text ppt/slides/slide1.xml#id=4", { params: { foreground: "#FFFFFF", background: "#FFFFFF", ratio: "1.0", minimum: "3", size: "large" } }),
      f("link-address", "needs-review", "link-address ppt/slides/slide1.xml#id=7", { params: { text: "https://example.org/guide" } }),
      f("list-unmarked", "fail", "list-unmarked ppt/slides/slide1.xml#id=8", { params: { items: "2", marker: "1." } }),
      f("alt-missing", "fail", "alt-missing ppt/slides/slide1.xml#id=9"),
      f("alt-missing", "fail", "alt-missing ppt/slides/slide1.xml#id=10"),
      f("slide-title-same", "needs-review", "slide-title-same ppt/slides/slide2.xml#slide=2", { params: { slide: "2", first: "1", title: "Imprimir" } }),
      f("slide-transition", "needs-review", "slide-transition ppt/slides/slide2.xml#slide=2", { params: { slide: "2" } }),
      f("text-small", "needs-review", "text-small ppt/slides/slide2.xml#id=3", { count: 2, params: { size: "8" } }),
      f("table-merged", "needs-review", "table-merged ppt/slides/slide2.xml#id=5"),
      f("slide-transition", "needs-review", "slide-transition ppt/slides/slide3.xml#slide=3", { variant: "timed", params: { slide: "3", seconds: "5" } }),
      f("lang-mismatch", "needs-review", "lang-mismatch ppt/presentation.xml", { params: { lang: "en-US", found: "Spanish" } }),
    ],
    rules: {},
    limits: ["The colours of some text, or of what is behind it (a picture, a gradient), could not be worked out, so its contrast was not checked.", "Text in tables, charts and diagrams was not checked for contrast or size."],
  },
});

// WebVTT.
cases.push({
  id: "vtt-clean",
  about: "A captions file with nothing to find.",
  files: { "clean.vtt": "WEBVTT\n\n00:00.000 --> 00:03.000\nOpen the File menu.\n\n00:03.500 --> 00:07.000\n<v Ana>Choose Print.</v>\n" },
  input: "clean.vtt",
  expected: { kind: "vtt", findings: [], rules: { "captions-format": "pass", "captions-reading": "pass" }, checklist: ["captions-accuracy"] },
});

cases.push({
  id: "vtt-reading",
  about: "Captions that are hard to read in time: a line of 59 characters, a caption of three lines, 34 characters in one second, and a caption that starts before the one before it ends.",
  files: {
    "reading.vtt": "WEBVTT\n\n1\n00:00:00.000 --> 00:00:02.000\nThis caption line is much longer than forty-two characters.\n\n2\n00:00:02.000 --> 00:00:04.000\nOne\nTwo\nThree\n\n3\n00:00:04.000 --> 00:00:05.000\nFar too many words for one second.\n\n4\n00:00:04.500 --> 00:00:07.000\nOverlaps the one before.\n",
  },
  input: "reading.vtt",
  expected: {
    kind: "vtt",
    findings: [
      f("captions-reading", "needs-review", "captions-reading reading.vtt#line=4", { variant: "line", params: { length: "59", limit: "42" } }),
      f("captions-reading", "needs-review", "captions-reading reading.vtt#line=8", { variant: "lines", params: { lines: "3", limit: "2" } }),
      f("captions-reading", "needs-review", "captions-reading reading.vtt#line=14", { params: { rate: "34.0", limit: "20" } }),
      f("captions-reading", "needs-review", "captions-reading reading.vtt#line=18", { variant: "overlap" }),
    ],
    rules: { "captions-format": "pass", "captions-reading": "needs-review" },
  },
});

cases.push({
  id: "vtt-broken",
  about: "A captions file that does not start with WEBVTT.",
  files: { "broken.vtt": "WEBVT\n\n00:00.000 --> 00:01.000\nHello.\n" },
  input: "broken.vtt",
  expected: { kind: "vtt", findings: [f("captions-format", "fail", "captions-format broken.vtt#line=1", { params: { detail: "it does not start with WEBVTT" } })], rules: { "captions-format": "fail" } },
});

cases.push({
  id: "pdf-not-yet",
  about: "A PDF: this revision's engine does not read PDFs, so every PDF rule is not tested and the report says why.",
  files: { "tiny.pdf": "%PDF-1.4\n1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n2 0 obj\n<< /Type /Pages /Kids [] /Count 0 >>\nendobj\ntrailer\n<< /Root 1 0 R >>\n%%EOF\n" },
  input: "tiny.pdf",
  expected: {
    kind: "pdf",
    findings: [],
    rules: { "pdf-tagged": "not-tested", "pdf-title-shown": "not-tested", "alt-missing": "not-tested", "page-lang": "not-tested", "page-title": "not-tested", "bookmarks": "not-tested" },
  },
});

// Write everything.
rmSync(CASES, { recursive: true, force: true });
for (const c of cases) {
  const dir = join(CASES, c.id);
  for (const [name, text] of Object.entries(c.files ?? {})) {
    mkdirSync(dirname(join(dir, name)), { recursive: true });
    writeFileSync(join(dir, name), text);
  }
  for (const [name, make] of Object.entries(c.build ?? {})) {
    mkdirSync(dirname(join(dir, name)), { recursive: true });
    writeFileSync(join(dir, name), make());
  }
  writeFileSync(join(dir, "expected.json"), JSON.stringify({ id: c.id, about: c.about, input: c.input, ...c.expected }, null, 2) + "\n");
}
writeFileSync(join(HERE, "cases.json"), JSON.stringify(cases.map((c) => c.id), null, 2) + "\n");

const all = [];
const walk = (d) => {
  for (const e of readdirSync(d).sort()) {
    const p = join(d, e);
    if (statSync(p).isDirectory()) walk(p);
    else all.push(p);
  }
};
walk(HERE);
const sums = all
  .filter((p) => !p.endsWith("SHA256SUMS.txt"))
  .map((p) => `${createHash("sha256").update(readFileSync(p)).digest("hex")}  ${relative(HERE, p).split("\\").join("/")}`)
  .join("\n");
writeFileSync(join(HERE, "SHA256SUMS.txt"), sums + "\n");
console.log(`${cases.length} cases written`);
