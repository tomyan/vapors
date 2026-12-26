//! The faces of one generic as a text bound reads them: which
//! characters every face maps, and how far any glyph can reach from the
//! baseline (the `head` table's box).

use skrifa::MetadataProvider;
use skrifa::raw::TableProvider;

/// The faces of one generic, as read once.
pub(crate) struct FaceSet {
    /// Each face's bytes' address: what the set is found by.
    pub(crate) files: Vec<usize>,
    charmaps: Vec<skrifa::charmap::Charmap<'static>>,
    /// Bit `c` set when every face maps the ASCII character `c`.
    ascii: u128,
    /// The union of the faces' `head` boxes, per em: above and below
    /// the baseline.
    pub(crate) above: f32,
    pub(crate) below: f32,
}

impl FaceSet {
    /// The tables of `faces`: whichever face the layout selects for a
    /// weight or a style, its glyphs come from one of these.
    pub(crate) fn read(faces: &[&'static [u8]]) -> Result<Self, &'static str> {
        if faces.is_empty() {
            return Err("a generic with no face");
        }
        let mut set = Self {
            files: faces.iter().map(|face| face.as_ptr() as usize).collect(),
            charmaps: Vec::new(),
            ascii: u128::MAX,
            above: f32::NEG_INFINITY,
            below: f32::NEG_INFINITY,
        };
        for bytes in faces {
            let font = skrifa::FontRef::new(bytes).map_err(|_| "a face that does not parse")?;
            let head = font.head().map_err(|_| "a face with no head table")?;
            let units = f32::from(head.units_per_em());
            if units == 0.0 {
                return Err("a face with no units per em");
            }
            set.above = set.above.max(f32::from(head.y_max()) / units);
            set.below = set.below.max(-f32::from(head.y_min()) / units);
            let charmap = font.charmap();
            for c in 0..128_u8 {
                if charmap.map(char::from(c)).is_none() {
                    set.ascii &= !(1 << c);
                }
            }
            set.charmaps.push(charmap);
        }
        Ok(set)
    }

    /// Whether every face maps every character of `text`.
    pub(crate) fn maps(&self, text: &str) -> bool {
        text.chars().all(|c| {
            if c.is_ascii() {
                self.ascii & (1 << (c as u32)) != 0
            } else {
                self.charmaps.iter().all(|charmap| charmap.map(c).is_some())
            }
        })
    }
}
