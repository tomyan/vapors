//! Tests' names for the font files they use, read from the bytes: a
//! `const` such as `fonts::GEIST` may be a copy at each use, so its
//! address does not say which file it is.

use crate::fonts::{GEIST, GEIST_MONO};

/// A face whose ascent differs from Geist's (Geist Mono's is Geist's):
/// 267 and 68 of 256 units.
pub(crate) const DROID: &[u8] = include_bytes!("../fonts/test/DroidSansFallback-subset-6F22.ttf");

/// "Geist", "Geist Mono", "Droid" or "another file".
pub(crate) fn name(bytes: &[u8]) -> &'static str {
    match bytes {
        b if b == GEIST => "Geist",
        b if b == GEIST_MONO => "Geist Mono",
        b if b == DROID => "Droid",
        _ => "another file",
    }
}
