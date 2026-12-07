// SPDX-License-Identifier: Apache-2.0
//! Breaking runs of text into lines no wider than a given width, at the places Unicode allows a break (UAX #14). A word wider than
//! the whole line is broken between letters. Spaces stay in the text at the end of each line, so a screen reader and copying both
//! keep the words apart.

use unicode_linebreak::{linebreaks, BreakOpportunity};

use crate::fonts::{self, Style};
use crate::model::Run;

/// A piece of one run on one line.
#[derive(Debug, Clone, PartialEq)]
pub struct Frag {
    pub text: String,
    pub style: Style,
    /// Which run of the paragraph it comes from, so a link or a code mark that wraps onto two lines stays one thing.
    pub run: usize,
    /// Its left edge, from the line's start.
    pub x: f32,
    pub width: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Line {
    pub frags: Vec<Frag>,
    /// The width of the ink, leaving out spaces at the end.
    pub width: f32,
}

/// A piece of text between two places a line may break, in one run.
struct Piece {
    text: String,
    run: usize,
    style: Style,
    width: f32,
    /// Its width without spaces at its end.
    ink: f32,
    /// A line may break after it.
    break_after: bool,
    /// A line must break after it (a new line in the text).
    must_break: bool,
}

fn style_of(run: &Run, base: Style) -> Style {
    Style { bold: run.bold || base.bold, italic: run.italic || base.italic }
}

fn pieces(runs: &[Run], base: Style, size: f32) -> Vec<Piece> {
    // The whole paragraph's text, and where each run starts in it, so breaks are found across runs.
    let mut text = String::new();
    let mut starts = Vec::new();
    for r in runs {
        starts.push(text.len());
        text.push_str(&r.text);
    }
    // Every place the text is cut: where a run starts (no break there) and where a line may or must break.
    let mut cuts: std::collections::BTreeMap<usize, Option<bool>> = starts.iter().skip(1).map(|s| (*s, None)).collect();
    for (at, op) in linebreaks(&text) {
        cuts.insert(at, Some(op == BreakOpportunity::Mandatory && at < text.len()));
    }
    let mut out: Vec<Piece> = Vec::new();
    let mut from = 0;
    for (at, brk) in cuts {
        if at > from {
            let run = starts.iter().rposition(|s| *s <= from).unwrap_or(0);
            let style = style_of(&runs[run], base);
            let shown = text[from..at].trim_end_matches(['\n', '\r']);
            let ink = shown.trim_end_matches([' ', '\t']);
            out.push(Piece {
                text: shown.to_string(),
                run,
                style,
                width: fonts::width(style, size, shown),
                ink: fonts::width(style, size, ink),
                break_after: false,
                must_break: false,
            });
            from = at;
        }
        if let (Some(must), Some(last)) = (brk, out.last_mut()) {
            last.break_after = true;
            last.must_break = must;
        }
    }
    out
}

/// Splits a piece that is wider than the whole line into pieces that each fit, between characters.
fn split_wide(p: Piece, max: f32, size: f32) -> Vec<Piece> {
    let mut out = Vec::new();
    let mut current = String::new();
    for c in p.text.chars() {
        let mut next = current.clone();
        next.push(c);
        if !current.is_empty() && fonts::width(p.style, size, &next) > max {
            let w = fonts::width(p.style, size, &current);
            out.push(Piece { text: std::mem::take(&mut current), run: p.run, style: p.style, width: w, ink: w, break_after: true, must_break: false });
            current.push(c);
        } else {
            current = next;
        }
    }
    let w = fonts::width(p.style, size, &current);
    let ink = fonts::width(p.style, size, current.trim_end());
    out.push(Piece { text: current, run: p.run, style: p.style, width: w, ink, break_after: p.break_after, must_break: p.must_break });
    out
}

/// The runs broken into lines no wider than `max` points, in a base style (bold for a heading) at `size` points.
pub fn break_lines(runs: &[Run], base: Style, size: f32, max: f32) -> Vec<Line> {
    let mut all = Vec::new();
    for p in pieces(runs, base, size) {
        if p.ink > max {
            all.extend(split_wide(p, max, size));
        } else {
            all.push(p);
        }
    }
    // Group pieces into words: a line can only break after a piece that allows it.
    let mut lines = Vec::new();
    let mut line: Vec<Piece> = Vec::new();
    let mut line_width = 0.0f32;
    let mut word: Vec<Piece> = Vec::new();
    for p in all {
        let ends_word = p.break_after;
        word.push(p);
        if !ends_word {
            continue;
        }
        let word_width: f32 = word.iter().map(|p| p.width).sum();
        let last = word.last().expect("a word has a piece");
        let word_ink = word_width - last.width + last.ink;
        let must = last.must_break;
        if !line.is_empty() && line_width + word_ink > max {
            lines.push(finish(std::mem::take(&mut line)));
            line_width = 0.0;
        }
        line_width += word_width;
        line.append(&mut word);
        if must {
            lines.push(finish(std::mem::take(&mut line)));
            line_width = 0.0;
        }
    }
    if !word.is_empty() {
        let word_width: f32 = word.iter().map(|p| p.width).sum();
        if !line.is_empty() && line_width + word_width > max {
            lines.push(finish(std::mem::take(&mut line)));
        }
        line.append(&mut word);
    }
    if !line.is_empty() || lines.is_empty() {
        lines.push(finish(line));
    }
    lines
}

/// One line's pieces, joined into one fragment for each run, with their places.
fn finish(pieces: Vec<Piece>) -> Line {
    let mut frags: Vec<Frag> = Vec::new();
    let mut x = 0.0;
    let ink_end = {
        let mut end = 0.0;
        let mut at = 0.0;
        for p in &pieces {
            end = at + p.ink;
            at += p.width;
        }
        end
    };
    for p in pieces {
        match frags.last_mut() {
            Some(f) if f.run == p.run && f.style == p.style => {
                f.text.push_str(&p.text);
                f.width += p.width;
            }
            _ => frags.push(Frag { text: p.text, style: p.style, run: p.run, x, width: p.width }),
        }
        x += p.width;
    }
    frags.retain(|f| !f.text.is_empty());
    // A fragment's width is measured again whole, so kerning across pieces is counted the way krilla will draw it.
    Line { frags, width: ink_end }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(lines: &[Line]) -> Vec<String> {
        lines.iter().map(|l| l.frags.iter().map(|f| f.text.as_str()).collect::<String>()).collect()
    }

    #[test]
    fn short_text_is_one_line_and_long_text_wraps_at_spaces() {
        let runs = [Run::plain("A short line.")];
        assert_eq!(text(&break_lines(&runs, Style::PLAIN, 11.0, 400.0)), ["A short line."]);
        let runs = [Run::plain("one two three four five six seven eight nine ten eleven twelve")];
        let lines = break_lines(&runs, Style::PLAIN, 11.0, 120.0);
        assert!(lines.len() > 1);
        for l in &lines {
            assert!(l.width <= 120.0 + 0.01, "{l:?}");
        }
        // Nothing is lost and the spaces stay between the words.
        assert_eq!(text(&lines).concat(), "one two three four five six seven eight nine ten eleven twelve");
    }

    #[test]
    fn a_new_line_in_the_text_starts_a_new_line() {
        let runs = [Run::plain("first\nsecond")];
        assert_eq!(text(&break_lines(&runs, Style::PLAIN, 11.0, 400.0)), ["first", "second"]);
    }

    #[test]
    fn runs_keep_their_styles_and_a_word_split_across_runs_is_not_broken() {
        let runs = [Run::plain("Press "), Run { text: "Save".into(), bold: true, ..Run::default() }, Run::plain("s now.")];
        let lines = break_lines(&runs, Style::PLAIN, 11.0, 400.0);
        assert_eq!(lines.len(), 1);
        let f = &lines[0].frags;
        assert_eq!(f.len(), 3);
        assert!(f[1].style.bold && !f[0].style.bold);
        assert!((f[1].x - f[0].width).abs() < 0.01);
        // "Saves" cannot break between the bold and the plain part.
        let narrow = break_lines(&runs, Style::PLAIN, 11.0, fonts::width(Style::PLAIN, 11.0, "Press Save"));
        assert_eq!(text(&narrow)[0], "Press ");
    }

    #[test]
    fn a_word_wider_than_the_line_is_broken_between_letters() {
        let runs = [Run::plain("Supercalifragilisticexpialidocious")];
        let lines = break_lines(&runs, Style::PLAIN, 11.0, 60.0);
        assert!(lines.len() > 1);
        assert_eq!(text(&lines).concat(), "Supercalifragilisticexpialidocious");
        for l in &lines {
            assert!(l.width <= 60.0 + 0.01);
        }
    }

    #[test]
    fn empty_text_is_one_empty_line() {
        assert_eq!(break_lines(&[], Style::PLAIN, 11.0, 100.0).len(), 1);
    }
}
