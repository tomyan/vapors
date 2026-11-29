//! The faces a font system binds CSS's generic `sans-serif` and
//! `monospace` to (action 56). Each generic is one family's files, its
//! regular face first: that face's metrics are what `line-height:
//! normal`, baselines and inline boxes are worked out from.
//!
//! With the `geist` feature (default) [`FontBundle::geist`] binds both
//! to the bundled Geist and Geist Mono, and an app may replace either.
//! Without it the Geist files are not compiled in and the only way to
//! make a bundle is [`FontBundle::new`], which takes both generics: a
//! build that replaces one and not the other does not compile.

/// The files of `sans-serif` and of `monospace`.
#[derive(Clone)]
pub struct FontBundle {
    sans_serif: Vec<&'static [u8]>,
    monospace: Vec<&'static [u8]>,
}

/// A generic family a bundle binds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Generic {
    SansSerif,
    Monospace,
}

/// Why a bundle was refused.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FontBundleError {
    /// A generic was given no files.
    NoFaces(&'static str),
    /// A generic's file at `index` does not parse as a font.
    NotAFont {
        /// `sans-serif` or `monospace`.
        generic: &'static str,
        /// Its position in the list given.
        index: usize,
    },
}

/// Each file's size, not its bytes.
impl std::fmt::Debug for FontBundle {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let sizes = |faces: &[&[u8]]| faces.iter().map(|face| face.len()).collect::<Vec<_>>();
        f.debug_struct("FontBundle")
            .field("sans_serif_bytes", &sizes(&self.sans_serif))
            .field("monospace_bytes", &sizes(&self.monospace))
            .finish()
    }
}

impl std::fmt::Display for FontBundleError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NoFaces(generic) => write!(
                f,
                "{generic} was given no font files; give its regular face first"
            ),
            Self::NotAFont { generic, index } => {
                write!(f, "{generic}'s file {index} does not parse as a font")
            }
        }
    }
}

impl std::error::Error for FontBundleError {}

impl FontBundle {
    /// `sans-serif` from `sans_serif`'s files and `monospace` from
    /// `monospace`'s, each its regular face first.
    ///
    /// # Errors
    ///
    /// When either list is empty or holds a file that is not a font.
    pub fn new(
        sans_serif: &[&'static [u8]],
        monospace: &[&'static [u8]],
    ) -> Result<Self, FontBundleError> {
        Ok(Self {
            sans_serif: checked(Generic::SansSerif, sans_serif)?,
            monospace: checked(Generic::Monospace, monospace)?,
        })
    }

    /// Geist for `sans-serif` and Geist Mono for `monospace`: what an
    /// app that gives no bundle gets.
    #[cfg(feature = "geist")]
    #[must_use]
    pub fn geist() -> Self {
        Self {
            sans_serif: vec![crate::fonts::GEIST],
            monospace: vec![crate::fonts::GEIST_MONO],
        }
    }

    /// This bundle with `sans-serif` from `faces`, regular first.
    ///
    /// # Errors
    ///
    /// As [`FontBundle::new`].
    #[cfg(feature = "geist")]
    pub fn with_sans_serif(self, faces: &[&'static [u8]]) -> Result<Self, FontBundleError> {
        Self::new(faces, &self.monospace)
    }

    /// This bundle with `monospace` from `faces`, regular first.
    ///
    /// # Errors
    ///
    /// As [`FontBundle::new`].
    #[cfg(feature = "geist")]
    pub fn with_monospace(self, faces: &[&'static [u8]]) -> Result<Self, FontBundleError> {
        Self::new(&self.sans_serif, faces)
    }

    /// `generic`'s files, regular first.
    pub(crate) fn faces(&self, generic: Generic) -> &[&'static [u8]] {
        match generic {
            Generic::SansSerif => &self.sans_serif,
            Generic::Monospace => &self.monospace,
        }
    }

    /// `generic`'s regular face, whose metrics its text is placed by.
    pub(crate) fn primary(&self, generic: Generic) -> &'static [u8] {
        self.faces(generic)[0]
    }
}

impl Generic {
    pub(crate) fn css(self) -> &'static str {
        match self {
            Self::SansSerif => "sans-serif",
            Self::Monospace => "monospace",
        }
    }
}

fn checked(
    generic: Generic,
    faces: &[&'static [u8]],
) -> Result<Vec<&'static [u8]>, FontBundleError> {
    if faces.is_empty() {
        return Err(FontBundleError::NoFaces(generic.css()));
    }
    if let Some(index) = faces.iter().position(|f| skrifa::FontRef::new(f).is_err()) {
        return Err(FontBundleError::NotAFont {
            generic: generic.css(),
            index,
        });
    }
    Ok(faces.to_vec())
}

// The tests make bundles from Geist's files.
#[cfg(all(test, feature = "geist"))]
#[path = "font_bundle_tests.rs"]
mod tests;
