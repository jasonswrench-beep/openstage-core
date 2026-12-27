//! What the checks of web pages, Word files and slides share about plain text: the marks of a list typed by hand, and
//! the language a text reads as.

use crate::dom::squash;

/// Text smaller than this many points is very small.
pub(crate) const SMALL_POINTS: f64 = 9.0;

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Marker {
    /// A typed bullet; `sure` when it is a bullet character, not a hyphen or an asterisk that may be something else.
    Bullet { sure: bool },
    /// A number or a letter, with what is around it (`1.`, `(a)`), so that 1. and 2) are not one list.
    Count { value: u32, shape: String },
}

/// The list mark a line starts with, and the mark as it is written.
pub(crate) fn marker(text: &str) -> Option<(Marker, String)> {
    let t = text.trim_start();
    let first = t.chars().next()?;
    let rest = &t[first.len_utf8()..];
    let spaced = |r: &str| r.starts_with(char::is_whitespace) && !r.trim().is_empty();
    if "•·▪▫◦‣⁃●○■□►▶▸◆◇❖➢➤✓✔\u{F0B7}\u{F0A7}\u{F076}\u{F0D8}\u{F0FC}".contains(first) && !rest.trim().is_empty() {
        return Some((Marker::Bullet { sure: true }, if ('\u{F000}'..='\u{F0FF}').contains(&first) { "•".into() } else { first.to_string() }));
    }
    if (matches!(first, '-' | '–' | '*') && spaced(rest)) || (first == 'o' && rest.starts_with('\t') && spaced(rest)) {
        return Some((Marker::Bullet { sure: false }, first.to_string()));
    }
    let open = first == '(';
    let body = if open { rest } else { t };
    let end = body.find([')', '.'])?;
    let (name, close) = (&body[..end], &body[end..end + 1]);
    if (open && close != ")") || !spaced(&body[end + 1..]) {
        return None;
    }
    let (value, kind) = if !name.is_empty() && name.len() <= 2 && name.bytes().all(|b| b.is_ascii_digit()) {
        (name.parse().ok()?, "1")
    } else if name.len() == 1 && name.as_bytes()[0].is_ascii_alphabetic() {
        let b = name.as_bytes()[0];
        ((b.to_ascii_lowercase() - b'a') as u32 + 1, if b.is_ascii_lowercase() { "a" } else { "A" })
    } else {
        return None;
    };
    let shape = format!("{}{kind}{close}", if open { "(" } else { "" });
    Some((Marker::Count { value, shape }, format!("{}{name}{close}", if open { "(" } else { "" })))
}

pub(crate) fn follows(a: &Marker, b: &Marker) -> bool {
    match (a, b) {
        (Marker::Bullet { .. }, Marker::Bullet { .. }) => true,
        (Marker::Count { value: x, shape: s }, Marker::Count { value: y, shape: t }) => s == t && *y == x + 1,
        _ => false,
    }
}

/// Up to `max` characters of a text, for a message.
pub(crate) fn short(text: &str, max: usize) -> String {
    let t = squash(text);
    if t.chars().count() <= max {
        t
    } else {
        format!("{}...", t.chars().take(max).collect::<String>().trim_end())
    }
}

/// A list typed by hand among some lines in a row: its first line, how many, its first mark, and whether that mark is
/// surely a list's.
pub(crate) struct Typed {
    pub first: usize,
    pub items: usize,
    pub mark: String,
    pub sure: bool,
}

/// The lists typed by hand in `lines` (`None` for something that ends a list); empty lines are passed over.
pub(crate) fn typed_lists(lines: &[Option<String>]) -> Vec<Typed> {
    let mut out = Vec::new();
    let mut group: Vec<(usize, Marker, String)> = Vec::new();
    let mut close = |g: &mut Vec<(usize, Marker, String)>| {
        if g.len() > 1 {
            out.push(Typed { first: g[0].0, items: g.len(), mark: g[0].2.clone(), sure: !matches!(g[0].1, Marker::Bullet { sure: false }) });
        }
        g.clear();
    };
    for (i, line) in lines.iter().enumerate() {
        if line.as_ref().map_or(false, |l| l.trim().is_empty()) {
            continue;
        }
        let next = line.as_deref().and_then(marker);
        if let (Some(last), Some((m, _))) = (group.last(), &next) {
            if !follows(&last.1, m) {
                close(&mut group);
            }
        } else {
            close(&mut group);
        }
        if let Some((m, mark)) = next {
            group.push((i, m, mark));
        }
    }
    close(&mut group);
    out
}

/// The most common short words of the languages the check can tell apart.
const COMMON: &[(&str, &str, &[&str])] = &[
    ("en", "English", &["the", "of", "and", "to", "in", "is", "that", "for", "with", "are", "this", "be", "it", "you", "your"]),
    ("es", "Spanish", &["el", "la", "los", "las", "de", "que", "y", "en", "un", "una", "por", "con", "para", "es", "del"]),
    ("fr", "French", &["le", "la", "les", "des", "et", "est", "une", "dans", "pour", "que", "qui", "du", "au", "un", "de"]),
    ("de", "German", &["der", "die", "das", "und", "ist", "nicht", "ein", "eine", "mit", "für", "von", "den", "zu", "im", "auf"]),
    ("it", "Italian", &["il", "di", "che", "e", "la", "per", "un", "una", "sono", "non", "con", "del", "della", "le", "gli"]),
    ("pt", "Portuguese", &["o", "a", "os", "as", "de", "que", "e", "do", "da", "em", "um", "uma", "para", "com", "não"]),
];

/// The language tag to suggest for a language [`other_language`] names, with the region most used in the United States.
pub(crate) fn tag_for(name: &str) -> &'static str {
    match name {
        "Spanish" => "es-MX",
        "French" => "fr-FR",
        "German" => "de-DE",
        "Italian" => "it-IT",
        "Portuguese" => "pt-BR",
        _ => "en-US",
    }
}

/// The language most of the text reads as, when that is clear and is not the one the document says.
pub(crate) fn other_language(text: &str, lang: &str) -> Option<&'static str> {
    let words: Vec<String> = text.split(|ch: char| !ch.is_alphabetic()).filter(|x| !x.is_empty()).map(str::to_lowercase).collect();
    if words.len() < 50 {
        return None;
    }
    let count = |list: &[&str]| words.iter().filter(|x| list.contains(&x.as_str())).count();
    let said = lang.split('-').next().unwrap_or("").to_ascii_lowercase();
    let own = COMMON.iter().find(|x| x.0 == said).map_or(0, |x| count(x.2));
    let (id, name, n) = COMMON.iter().map(|x| (x.0, x.1, count(x.2))).max_by_key(|x| x.2)?;
    (id != said && n * 100 >= words.len() * 18 && n >= own * 2).then_some(name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn typed_marks() {
        let mark = |t: &str| marker(t).map(|m| m.1);
        assert_eq!(mark("• Paper").as_deref(), Some("•"));
        assert_eq!(mark("- Paper").as_deref(), Some("-"));
        assert_eq!(mark("(a) Paper").as_deref(), Some("(a)"));
        assert_eq!(mark("12) Paper").as_deref(), Some("12)"));
        for not in ["-5 degrees", "2019. A year", "1.5 litres", "e.g. paper", "on time", "3.", "", "•"] {
            assert_eq!(mark(not), None, "{not}");
        }
        let m = |t: &str| marker(t).unwrap().0;
        assert!(follows(&m("1. a"), &m("2. b")));
        assert!(!follows(&m("1. a"), &m("3. b")));
        assert!(!follows(&m("1. a"), &m("2) b")));
    }

    #[test]
    fn the_language_of_a_text() {
        let es = "La biblioteca de la universidad es un lugar para los estudiantes que buscan libros y artículos. ".repeat(4);
        let en = "The library of the university is a place for the students that look for books and articles. ".repeat(4);
        assert_eq!(other_language(&es, "en-US"), Some("Spanish"));
        assert_eq!(other_language(&es, "es-MX"), None);
        assert_eq!(other_language(&en, "en"), None);
        assert_eq!(other_language(&en, "fr"), Some("English"));
        assert_eq!(other_language("La casa es de los estudiantes", "en"), None);
    }
}
