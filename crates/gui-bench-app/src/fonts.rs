//! The bench's fonts (`fonts/README.md`): `DejaVu Sans` for `sans-serif`,
//! the face fontconfig gives zgui and Chromium for it on the benchmark
//! machine. The bench draws no monospace and binds none, so a
//! `font-family: monospace` would be refused, naming its element. Geist
//! is not compiled in (vapors-text's `geist` feature is off here).

use vapors_text::{FontBundle, FontSystem};

static SANS: &[u8] = include_bytes!("../fonts/DejaVuSans.ttf");
static SANS_BOLD: &[u8] = include_bytes!("../fonts/DejaVuSans-Bold.ttf");

/// The font system every bench document lays its text out with: the
/// `DejaVu` bundle, then the system's fonts as fallback.
pub fn system() -> FontSystem {
    let bundle = FontBundle::new(&[SANS, SANS_BOLD])
        .unwrap_or_else(|e| panic!("the bench's DejaVu files (fonts/README.md): {e}"));
    FontSystem::with_bundle(bundle)
}
