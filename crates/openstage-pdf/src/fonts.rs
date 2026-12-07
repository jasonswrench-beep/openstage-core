// SPDX-License-Identifier: Apache-2.0
//! The fonts: Source Sans 3 in four styles (SIL Open Font License 1.1, `fonts/LICENSE-SourceSans3.md`), built into the writer so a
//! PDF looks the same on every computer and needs nothing installed. The same shaping library krilla draws with measures the text,
//! so a line is exactly as wide as it was measured.

use std::sync::{Arc, OnceLock};

use krilla::text::Font;

static REGULAR: &[u8] = include_bytes!("../fonts/SourceSans3-Regular.ttf");
static ITALIC: &[u8] = include_bytes!("../fonts/SourceSans3-It.ttf");
static BOLD: &[u8] = include_bytes!("../fonts/SourceSans3-Bold.ttf");
static BOLD_ITALIC: &[u8] = include_bytes!("../fonts/SourceSans3-BoldIt.ttf");

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Style {
    pub bold: bool,
    pub italic: bool,
}

impl Style {
    pub const PLAIN: Style = Style { bold: false, italic: false };
    pub const BOLD: Style = Style { bold: true, italic: false };
    pub const ITALIC: Style = Style { bold: false, italic: true };

    fn bytes(self) -> &'static [u8] {
        match (self.bold, self.italic) {
            (false, false) => REGULAR,
            (false, true) => ITALIC,
            (true, false) => BOLD,
            (true, true) => BOLD_ITALIC,
        }
    }

    fn index(self) -> usize {
        (self.bold as usize) * 2 + self.italic as usize
    }
}

struct Loaded {
    fonts: [Font; 4],
    /// Units per em, ascender and descender (positive, downward) of each style.
    metrics: [(f32, f32, f32); 4],
}

fn loaded() -> &'static Loaded {
    static LOADED: OnceLock<Loaded> = OnceLock::new();
    LOADED.get_or_init(|| {
        let styles = [Style::PLAIN, Style::ITALIC, Style::BOLD, Style { bold: true, italic: true }];
        let mut fonts = Vec::new();
        let mut metrics = [(1000.0, 800.0, 200.0); 4];
        for s in styles {
            let font = Font::new(Arc::new(s.bytes().to_vec()).into(), 0).expect("the built-in font loads");
            let face = rustybuzz::Face::from_slice(s.bytes(), 0).expect("the built-in font reads");
            metrics[s.index()] = (face.units_per_em() as f32, face.ascender() as f32, -(face.descender() as f32));
            fonts.push((s.index(), font));
        }
        fonts.sort_by_key(|(i, _)| *i);
        let fonts: Vec<Font> = fonts.into_iter().map(|(_, f)| f).collect();
        let Ok(fonts) = <[Font; 4]>::try_from(fonts) else { unreachable!("four styles make four fonts") };
        Loaded { fonts, metrics }
    })
}

/// The font to draw a style with.
pub fn font(style: Style) -> Font {
    loaded().fonts[style.index()].clone()
}

/// How far above the baseline the tallest letters go, at this size.
pub fn ascent(style: Style, size: f32) -> f32 {
    let (upem, asc, _) = loaded().metrics[style.index()];
    asc / upem * size
}

/// How far below the baseline the lowest letters go, at this size.
pub fn descent(style: Style, size: f32) -> f32 {
    let (upem, _, desc) = loaded().metrics[style.index()];
    desc / upem * size
}

/// How wide some text is, in points, shaped as krilla shapes it.
pub fn width(style: Style, size: f32, text: &str) -> f32 {
    if text.is_empty() {
        return 0.0;
    }
    thread_local! {
        static FACES: std::cell::RefCell<Vec<rustybuzz::Face<'static>>> = const { std::cell::RefCell::new(Vec::new()) };
    }
    FACES.with(|faces| {
        let mut faces = faces.borrow_mut();
        if faces.is_empty() {
            for s in [Style::PLAIN, Style::ITALIC, Style::BOLD, Style { bold: true, italic: true }] {
                faces.push(rustybuzz::Face::from_slice(s.bytes(), 0).expect("the built-in font reads"));
            }
        }
        let face = &faces[style.index()];
        let mut buffer = rustybuzz::UnicodeBuffer::new();
        buffer.push_str(text);
        let glyphs = rustybuzz::shape(face, &[], buffer);
        let units: i32 = glyphs.glyph_positions().iter().map(|p| p.x_advance).sum();
        units as f32 / face.units_per_em() as f32 * size
    })
}

/// Can the built-in fonts show this character? A character they cannot is still kept in the text (so it is read and can be copied),
/// but the caller is told, so a missing script is not a surprise.
pub fn covers(c: char) -> bool {
    thread_local! {
        static FACE: rustybuzz::Face<'static> = rustybuzz::Face::from_slice(REGULAR, 0).expect("the built-in font reads");
    }
    c.is_whitespace() || c.is_control() || FACE.with(|f| f.glyph_index(c).is_some())
}
