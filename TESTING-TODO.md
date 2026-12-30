# Checks only the author can make

Everything else is checked by the scripts (`node tools/check_all.mjs`, and the two tool checkers in CORE-NOTES.md).

## Capture on a Mac (started 2026-12-06)

The capture code is being given a Mac side, for OpenStage Recorder's Mac version (Apple silicon, macOS 13 or later).
It is built and its tests run on a GitHub Mac on every change (the "The core on a Mac" check), but a GitHub Mac has
no screen to share and no one to allow screen recording, so nothing below has been seen working yet.

- [ ] **Record a display on a Mac.** Once OpenStage Recorder's Mac test build exists, record the main display for
  about ten seconds. The Mac should first ask to allow screen recording (System Settings, Privacy and Security,
  Screen and System Audio Recording). The video should be sharp (full Retina size) and smooth.
- [ ] **Record one window on a Mac.** Choose a window from the list, record it, then close that window while
  recording: the recording should stop by itself and keep what was recorded.
- [ ] **Choose a window by clicking it on a Mac.** Use "Click a window" and click any window: the click should not
  press anything in that window, and the window should be chosen. Escape should cancel. The Mac asks for
  Accessibility the first time.
- [ ] **Record the microphone and the Mac's own sound.** Speak while a video plays. Both should be heard in the
  recording, in step with the picture. The Mac asks for the microphone the first time; the Mac's own sound uses the
  screen recording permission.
- [ ] **Record the camera on a Mac.** Turn the camera on for a short recording: the camera video should be there and
  as long as the recording. The Mac asks for the camera the first time.
- [ ] **Interaction notes on a Mac.** Record with "Note where the mouse goes and where I click" and the key notes on.
  Clicks should name the button clicked (with Accessibility allowed), keys should be noted (with Input Monitoring
  allowed), and nothing typed into a password field should be noted. Command shows as the Windows key in the notes.
- [ ] **Countdown and cue sounds on a Mac.** The start and stop cues should be heard.
- [ ] **Export a video on a Mac.** Export a recording with a caption or title on it. The MP4 should play in QuickTime
  Player, with the words sharp and in the right place. Pressing Cancel should stop it and remove the half-made file.
- [ ] **A recording cut short on a Mac.** Force-quit OpenStage Recorder while recording, open it again, and recover
  the recording: what was recorded up to about two seconds before should be kept.

## Capture: a click on a button's words (2026-11-27)

- [ ] **Click a button whose content is plain words, with interaction notes on.** For example Tea Timer's Start and
  Stop buttons, recorded with "Note where the mouse goes and where I click" ticked. The recording's notes should say
  role "button" and the name Start (or Stop), not "text". Also try one menu item and one tab, if a program at hand has
  them. The rule is tested only with made-up lists of items, not with Windows' real answers.

## The .pstat format and the item-analysis test set (2026-11-15)

- [ ] **Open one of the test set's files in the PrismStatistics window.** Double-click
  `testsets\item-analysis\cases\small-ties\small-ties.pstat` (or use File, Open project). Data View should show `sheet`,
  `version` (A and B), `q01` to `q06` labelled Question 1 to Question 6, and `total`. Then run Analyze, Scale,
  Reliability on q01 to q06: alpha should be .47 (0.4724 in `reference.json`, `reliability_listwise.alpha`). The files
  have been opened only through the batch runner (`prism.exe run`), not in the window.
- [x] **Decide the two labels.** Kept as written, the author's answer of 2026-11-16. The test set asks OpenAssess to show "Point-biserial (total includes the question)" and
  PrismStatistics "Corrected item-total r (total leaves the item out)". Change the wording here first if you want
  other words.
- [x] **When this repository goes public.** Done by the author on 2026-11-15.
- [ ] **Optional: a second, independent check of the figures.** The reference values come from R 4.6.1 on this PC. If
  you have another statistics program at hand, its reliability output for one case (`class-40`: alpha 0.6131,
  `reliability_listwise.alpha` in `reference.json`) would confirm them from outside R.

## The bank reader, BANK-1 (2026-11-16)

- [x] **Optional: a real bank of yours.** Done 2026-11-16: four banks of yours, made by OpenAssess's PDF import (131
  questions: multiple choice, true or false, essay, matching), read from copies on this computer with no problems.
  Every question, type, key, option, title, note and test (1,670 values) equals an independent read of the same
  files. The banks stay out of this repository.
- [x] **Keep or change the choices made without asking** (BANK-1 section 8.2 says each one). All four kept, the
  author's answer of 2026-11-16:
  - retired questions are given, with their status, and each tool decides whether to offer them;
  - in plain text a picture reads "[Picture: its description]" and an equation "[Equation: its LaTeX]";
  - a question with no title takes the first 64 characters of its question text;
  - an essay counts as having a key when it has a model answer or a rubric.

## The accessibility rules, A11Y-1 (2026-11-16)

- [ ] **Read the rules' words.** `specs\a11y\rules.json` holds every rule's title, message
  and what to do, and `crates\openstage-a11y\target\debug\openstage-a11y.exe rules` lists them. They are what
  every tool will show a person, so change any wording there first (then run `node tools\sync_a11y_rules.mjs`).
- [x] **Keep or change the choices made without asking** (A11Y-1 says each one). All kept, the author's answer of
  2026-11-16:
  - only a finding that fails can block, never one that needs review; a blocker rule is not hidden by "ignore this
    rule", but one place of it can be ignored;
  - captions need review over 42 characters a line, over 2 lines, or over 20 characters a second;
  - a link that says only "click here", "read more", "here" and the like needs review (not a failure, since the
    sentence around it may say where it goes);
  - a picture whose description is "image", "photo", "logo", its file name and the like fails;
  - Word's Title style counts as a level 1 heading;
  - a skipped heading level and a slide with no title are "practice" (good practice that serves WCAG), still shown as
    failures;
  - a language must be two or three letters (`en`, `en-US`), so `english` and `en_US` fail; PDF Remediator accepts
    up to eight letters.
- [ ] **Compare a Word file in Ally and YuJa Panorama** (revision 1.1). Upload `testsets\a11y\cases\docx-clean\clean.docx`
  and a real document to a course that has each, and note anything they report that the engine does not. Try a table with a
  title in its properties and one with a Caption paragraph: `specs\a11y\CHECKERS.md` says why.
- [ ] **Open repaired files in Word** (engine 0.4.0). Run `openstage-a11y repairs <file.docx> --json`, then `openstage-a11y repair
  <file.docx> --to <new.docx>` with a few choices, on `docx-structure-problems` and a real document. Word must open the new
  file with no repair message, lists and headings must look right, and Word's own checker must agree that the problems are gone.
- [x] **Open repaired presentations in PowerPoint** (engine 0.5.0). Done with five real ones on 2026-12-29: no repair message, and
  its own checker names only slides that share a title. PowerPoint must open the new file with no repair message,
  slides must look as they did apart from the repairs, and its own checker must agree that the problems are gone. Made-up
  presentations pass a check against the file format's schema and look right in LibreOffice (2026-12-28).
- [ ] **Compare a presentation and a web page in Ally and YuJa Panorama** (revision 1.2), the same way, with
  `pptx-look-clean\clean.pptx` and `html-structure-clean\clean.html`. Look above all at what Panorama says about slide
  transitions and about contrast in theme colours. The author ran five real presentations through YuJa Panorama on 2026-12-29,
  before and after repair; revision 1.3 comes from what it found. Run again on
  2026-12-30, the repaired files got 100, 100, 99, 100 and 100.
- [ ] **Optional: compare with a checker you trust.** Run `openstage-a11y check <a help site or exported page>` and a
  browser checker you use on the same page; differences are worth a case in `testsets\a11y`.

## The two rulings: PSTAT-1 1.3 and set 2.0.0 (2026-11-16)

- [x] **A credited question left blank counts as credited.** Your ruling of 2026-11-15, now in the spec and the set.
- [x] **Keep or change one choice made without asking.** Kept, the author's answer of 2026-11-16: a short answer written in a box and scored by a person has
  no answer column in the results file at all (OpenAssess's first suggestion), rather than a column of empty cells.
  A column of empty cells looked the same to a person but would make a statistics program that drops incomplete
  rows drop every sheet.

## Second round: profile 2, the case table and set 1.1.0 (2026-11-15)

- [x] **Whether profile 2 may carry a student id.** Answered 2026-11-15: ids and names are both fine, since the files
  stay on the instructor's computer. Revision 1.2 adds `student_name` beside `student_id`.
- [ ] **Optional: open `testsets\item-analysis\cases\letters-60\letters-60.pstat` in the PrismStatistics window.**
  Data View should show `q01` to `q11`, `total`, then `r01` to `r11` holding letters such as `C` and `AC` (some
  empty). It has been opened only through the batch runner.
- [x] **OpenAssess item 9 (short answers).** Answered 2026-11-15: build the boxes now, scored by a person against the
  rubric; reading handwriting with a model waits on C8.
- [x] **When to take C7 (source ledger) and C8 (local AI runtime).** Answered 2026-11-15: on the roadmap, not
  pressing. They are in ROADMAP.md.
- [x] (Settled by going public.) **PrismQDA keeps its own copy of the statistics crate** until this repository is public, because its own
  repository is public and cannot depend on a private one. Going public settles this, R4 (tagged releases) and
  installing `@openstage/pstat` by URL.
