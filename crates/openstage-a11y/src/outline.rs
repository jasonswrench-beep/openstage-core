//! Outlines typed by hand (`I.`, `A.`, `1.`, `a.`, `i.`), read as one list of several levels: which line is under which,
//! and what each typed number is. A level goes on where it was left, also when other levels stand between two of its lines.

use crate::text::{marker, Marker};

/// Two lines that start within this many twentieths of a point of each other start at the same place.
const NEAR: i32 = 100;
/// Word has nine levels.
const DEEPEST: usize = 9;

/// A line as an outline sees it.
#[derive(Debug, Clone)]
pub(crate) enum Line {
    /// A line of text, and where its first character stands, in twentieths of a point from the margin.
    Text { text: String, at: i32 },
    /// Something that can stand between two items without ending the list, such as an item of a real list.
    Between,
    /// Something that ends it: a heading, a table.
    End,
}

/// One line of an outline.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Item {
    /// Its place among the lines given.
    pub line: usize,
    /// From 0.
    pub level: usize,
    pub marker: Marker,
    /// The mark as it is typed.
    pub mark: String,
    /// Lines with the same number are one after another at one level, and count up by one.
    pub run: usize,
    /// When the number does not follow the one before it at its level (`iv.` after `ii.`): that one's mark.
    pub jump: Option<String>,
    /// Typed with a comma for its full stop (`2,`).
    pub mended: bool,
}

/// What a typed mark can be: `i.` is the first of i, ii, iii or the ninth of a, b, c.
#[derive(Debug, Clone)]
struct Mark {
    can: Vec<Marker>,
    text: String,
    mended: bool,
}

fn roman(name: &str) -> Option<u32> {
    let one = |c: char| Some(match c.to_ascii_lowercase() { 'i' => 1, 'v' => 5, 'x' => 10, _ => return None });
    let values: Vec<u32> = name.chars().map(one).collect::<Option<_>>()?;
    let n = values.iter().enumerate().fold(0i32, |n, (i, &v)| if values.get(i + 1).map_or(false, |&w| w > v) { n - v as i32 } else { n + v as i32 });
    let n = u32::try_from(n).ok()?;
    // Only as it is properly written: "iv", never "iiii".
    let units = ["", "i", "ii", "iii", "iv", "v", "vi", "vii", "viii", "ix"];
    let right = format!("{}{}", "x".repeat(n as usize / 10), units[n as usize % 10]);
    ((1..40).contains(&n) && right == name.to_ascii_lowercase()).then_some(n)
}

fn read(text: &str) -> Option<Mark> {
    let known = marker(text);
    if let Some((m @ Marker::Bullet { .. }, mark)) = known {
        return Some(Mark { can: vec![m], text: mark, mended: false });
    }
    let t = text.trim_start();
    let (open, body) = t.strip_prefix('(').map_or(("", t), |b| ("(", b));
    let end = body.find([')', '.', ','])?;
    let (name, close) = (&body[..end], &body[end..end + 1]);
    let rest = &body[end + 1..];
    if name.is_empty() || !rest.starts_with(char::is_whitespace) || rest.trim().is_empty() || (!open.is_empty() && close != ")") {
        return None;
    }
    let mended = close == ",";
    let mut can: Vec<Marker> = known.into_iter().map(|k| k.0).collect();
    if mended {
        if name.len() > 2 || !name.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        can.push(Marker::Count { value: name.parse().ok()?, shape: "1.".into() });
    }
    let kind = if name.bytes().all(|b| b.is_ascii_lowercase()) { "i" } else { "I" };
    if kind == "i" || name.bytes().all(|b| b.is_ascii_uppercase()) {
        can.extend(roman(name).map(|value| Marker::Count { value, shape: format!("{open}{kind}{close}") }));
    }
    (!can.is_empty()).then(|| Mark { can, text: format!("{open}{name}{close}"), mended })
}

/// A level that is open: more lines of it can come.
struct Open {
    /// What its last line can be, given the lines before it.
    last: Vec<Marker>,
    mark: String,
    at: i32,
    run: usize,
    /// Two of its lines have followed each other, so that it is a list and not a line that starts with a number.
    sure: bool,
}

fn value(m: &Marker) -> u32 {
    if let Marker::Count { value, .. } = m { *value } else { 0 }
}

fn shape(m: &Marker) -> &str {
    if let Marker::Count { shape, .. } = m { shape } else { "" }
}

struct Reader {
    open: Vec<Open>,
    /// The lines so far, with what each can be.
    items: Vec<(Item, Vec<Marker>)>,
    runs: usize,
    out: Vec<Vec<Item>>,
}

impl Reader {
    /// Puts a line at `level`, closing the levels under it. Without `of`, it starts a run of its own.
    fn put(&mut self, line: usize, level: usize, m: &Mark, can: Vec<Marker>, at: i32, goes_on: bool, jump: Option<String>) {
        let sure = goes_on || jump.is_some();
        let run = match self.open.get(level).filter(|_| goes_on) {
            Some(o) => o.run,
            None => {
                self.runs += 1;
                self.runs
            }
        };
        self.open.truncate(level);
        self.open.push(Open { last: can.clone(), mark: m.text.clone(), at, run, sure });
        let first = can[0].clone();
        self.items.push((Item { line, level, marker: first, mark: m.text.clone(), run, jump, mended: m.mended }, can));
    }

    fn close(&mut self) {
        self.open.clear();
        let mut items: Vec<Item> = Vec::new();
        for (mut item, can) in std::mem::take(&mut self.items) {
            // The last line of a run has only the readings that all of it allows.
            item.marker = can[0].clone();
            items.push(item);
        }
        // A run is read as its last line is: "i." is a letter once "j." follows it. Alone, it is the first of i, ii, iii.
        let mut kinds: std::collections::BTreeMap<usize, String> = Default::default();
        for i in &items {
            kinds.insert(i.run, shape(&i.marker).to_string());
        }
        for i in &mut items {
            let want = &kinds[&i.run];
            if let Some(m) = read_as(&i.mark, want) {
                i.marker = m;
            }
        }
        // One line alone under another is a list only when it starts one: not a hyphen, nor "C. Smith".
        let lone = |k: usize| {
            let i = &items[k];
            let odd = match &i.marker {
                Marker::Bullet { sure } => !sure,
                Marker::Count { value, .. } => *value != 1 && i.jump.is_none(),
            };
            odd && i.level > 0 && items.iter().filter(|x| x.run == i.run).count() == 1 && items.get(k + 1).map_or(true, |n| n.level <= i.level)
        };
        let keep: Vec<Item> = (0..items.len()).filter(|&k| !lone(k)).map(|k| items[k].clone()).collect();
        // Two lines at least must follow each other.
        if keep.iter().enumerate().any(|(k, i)| keep[..k].iter().any(|o| o.run == i.run)) {
            self.out.push(keep);
        }
    }

    fn bullet(&mut self, line: usize, m: &Mark, at: i32) {
        let is = |o: &Open| matches!(o.last[0], Marker::Bullet { .. });
        let same = self.open.iter().rposition(|o| is(o) && (o.at - at).abs() <= NEAR);
        let level = match (same, self.open.last()) {
            (Some(k), _) => k,
            (None, Some(top)) if at > top.at + NEAR => self.open.len(),
            _ => {
                let above = self.open.iter().rposition(|o| o.at <= at + NEAR).unwrap_or(0);
                match self.open.get(above) {
                    Some(o) if is(o) => above,
                    // Under a number, but only when it is set in.
                    Some(o) if at > o.at + NEAR => above + 1,
                    _ => {
                        self.close();
                        0
                    }
                }
            }
        };
        if level < DEEPEST {
            let goes_on = self.open.get(level).map_or(false, |o| is(o));
            self.put(line, level, m, m.can.clone(), at, goes_on, None);
        }
    }

    fn count(&mut self, line: usize, m: &Mark, at: i32) {
        let near = |o: &Open| (o.at - at).abs() <= NEAR;
        // The readings that go on from a level's last line.
        let next = |o: &Open| -> Vec<Marker> { m.can.iter().filter(|c| o.last.iter().any(|l| shape(l) == shape(c) && !shape(c).is_empty() && value(c) == value(l) + 1)).cloned().collect() };
        let follow = |ok: &dyn Fn(&Open) -> bool| (0..self.open.len()).rev().find(|&k| ok(&self.open[k]) && !next(&self.open[k]).is_empty());
        if let Some(k) = follow(&near) {
            let can = next(&self.open[k]);
            return self.put(line, k, m, can, at, true, None);
        }
        let ones: Vec<Marker> = m.can.iter().filter(|c| value(c) == 1).cloned().collect();
        let deeper = self.open.last().map_or(false, |t| at > t.at + NEAR);
        if !(deeper && !ones.is_empty()) {
            if let Some(k) = follow(&|_| true) {
                let can = next(&self.open[k]);
                return self.put(line, k, m, can, at, true, None);
            }
        }
        if m.mended {
            // "2, 3 and 4" is only a number of a list when it goes on from one.
            return;
        }
        // The same level again, starting over or with a number that does not follow.
        // "i." starts i, ii, iii here, whatever else it could be.
        let can = if ones.is_empty() { m.can.clone() } else { ones.clone() };
        let kind = |o: &Open| shape(o.last.iter().find(|l| value(l) == 1).unwrap_or(&o.last[0])).to_string();
        let again = (0..self.open.len()).rev().find(|&k| near(&self.open[k]) && can.iter().any(|c| !shape(c).is_empty() && shape(c) == kind(&self.open[k])));
        if let Some(k) = again {
            let can: Vec<Marker> = can.into_iter().filter(|c| shape(c) == kind(&self.open[k])).collect();
            let jump = (!can.iter().any(|c| value(c) == 1)).then(|| self.open[k].mark.clone());
            if jump.is_none() || self.open[k].sure {
                return self.put(line, k, m, can, at, false, jump);
            }
        } else if !ones.is_empty() && !self.open.is_empty() {
            // Under the nearest line above that does not stand further in.
            // A bullet has nothing under it that starts where it does.
            let over = |o: &Open| o.at <= at + NEAR && (matches!(o.last[0], Marker::Count { .. }) || at > o.at + NEAR);
            let level = self.open.iter().rposition(over).map_or(0, |k| k + 1);
            if level > 0 && level < DEEPEST {
                return self.put(line, level, m, ones, at, false, None);
            }
        } else if deeper && self.open.len() < DEEPEST {
            return self.put(line, self.open.len(), m, m.can.clone(), at, false, None);
        }
        self.close();
        let can = if ones.is_empty() { m.can.clone() } else { m.can.iter().rev().cloned().collect() };
        self.put(line, 0, m, can, at, false, None);
    }
}

/// A mark read as one kind of number.
fn read_as(mark: &str, want: &str) -> Option<Marker> {
    read(&format!("{mark} x"))?.can.into_iter().find(|c| shape(c) == want && !want.is_empty())
}

/// The outlines typed in some lines, each of two lines or more. Lines with no words are left out before.
pub(crate) fn outlines(lines: &[Line]) -> Vec<Vec<Item>> {
    let mut r = Reader { open: Vec::new(), items: Vec::new(), runs: 0, out: Vec::new() };
    for (i, line) in lines.iter().enumerate() {
        match line {
            Line::Between => {}
            Line::End => r.close(),
            Line::Text { text, at } => match read(text) {
                Some(m) if matches!(m.can[0], Marker::Bullet { .. }) => r.bullet(i, &m, *at),
                Some(m) if !(m.mended && r.open.is_empty()) => r.count(i, &m, *at),
                // More words of the item above stand further in than the outline does.
                _ if r.open.first().map_or(false, |o| *at > o.at + NEAR) => {}
                _ => r.close(),
            },
        }
    }
    r.close();
    r.out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Each line with the steps it is set in by, and what comes of it: level, mark and value, and a `!` where a number
    /// does not follow.
    fn shown(lines: &[&str]) -> Vec<Vec<String>> {
        let given: Vec<Line> = lines.iter().map(|l| match *l {
            "=" => Line::End,
            "~" => Line::Between,
            l => Line::Text { text: format!("{} words", l.trim_start()), at: (l.len() - l.trim_start().len()) as i32 * 360 },
        }).collect();
        outlines(&given).iter().map(|o| o.iter().map(|i| format!("{}{}={}{}", i.level, i.mark, value(&i.marker), if i.jump.is_some() { "!" } else { "" })).collect()).collect()
    }

    fn one(lines: &[&str]) -> String {
        let all = shown(lines);
        assert_eq!(all.len(), 1, "{all:?}");
        all[0].join(" ")
    }

    #[test]
    fn a_level_goes_on_after_the_ones_under_it() {
        assert_eq!(one(&["I.", " A.", " B.", "  1.", "  2.", "II.", " A.", "III."]), "0I.=1 1A.=1 1B.=2 21.=1 22.=2 0II.=2 1A.=1 0III.=3");
        // Also when nothing is set in.
        assert_eq!(one(&["I.", "A.", "1.", "a.", "i.", "ii.", "b.", "2.", "B.", "II."]), "0I.=1 1A.=1 21.=1 3a.=1 4i.=1 4ii.=2 3b.=2 22.=2 1B.=2 0II.=2");
        // The same kind of number at two levels is told apart by where it stands.
        assert_eq!(one(&["a.", " i.", "  a.", "  b.", "   i.", "   ii.", " ii.", "b."]), "0a.=1 1i.=1 2a.=1 2b.=2 3i.=1 3ii.=2 1ii.=2 0b.=2");
    }

    #[test]
    fn i_is_a_letter_or_a_number() {
        assert_eq!(one(&["i.", "ii.", "iii.", "iv.", "v.", "vi."]), "0i.=1 0ii.=2 0iii.=3 0iv.=4 0v.=5 0vi.=6");
        assert_eq!(one(&["g.", "h.", "i.", "j."]), "0g.=7 0h.=8 0i.=9 0j.=10");
        assert_eq!(one(&["h.", " i.", " ii.", "i."]), "0h.=8 1i.=1 1ii.=2 0i.=9");
        assert_eq!(one(&["(i)", "(ii)"]), "0(i)=1 0(ii)=2");
        assert_eq!(roman("iiii"), None);
        assert_eq!(roman("xiv"), Some(14));
    }

    #[test]
    fn a_number_that_does_not_follow_is_kept_and_told() {
        assert_eq!(one(&["III.", "IV.", " A.", "IV.", " A.", "V."]), "0III.=3 0IV.=4 1A.=1 0IV.=4! 1A.=1 0V.=5");
        assert_eq!(one(&["i.", "ii.", "iv.", "v."]), "0i.=1 0ii.=2 0iv.=4! 0v.=5");
        assert_eq!(one(&["1.", " a.", "2,", "3."]), "01.=1 1a.=1 02,=2 03.=3");
    }

    #[test]
    fn what_ends_a_list_and_what_does_not() {
        assert_eq!(shown(&["1.", "2.", "=", "3.", "4."]).len(), 2);
        assert_eq!(one(&["1.", "~", "~", "2."]), "01.=1 02.=2");
        assert_eq!(one(&["1.", "  more", "2."]), "01.=1 02.=2");
        assert_eq!(shown(&["1.", "more", "2."]), Vec::<Vec<String>>::new());
        // A hyphen or a name under a number is not a list.
        assert_eq!(one(&["1.", " -", "2.", " C.", "3."]), "01.=1 02.=2 03.=3");
        assert_eq!(one(&["1.", " -", " -", "2."]), "01.=1 1-=0 1-=0 02.=2");
        assert_eq!(one(&["•", " •", " •", "•"]), "0•=0 1•=0 1•=0 0•=0");
        assert_eq!(shown(&["1.", "2.", "•", "•"]).len(), 2);
        // Lines that only start with a number.
        for not in [&["1.", "4."][..], &["1.", "a."], &["-", "1."], &["I.", "7."]] {
            assert!(shown(not).is_empty(), "{not:?}");
        }
        // Starting over is another list at the same level.
        assert_eq!(one(&["1.", "2.", "1.", "2."]), "01.=1 02.=2 01.=1 02.=2");
    }
}
