//! The bench's fonts (`fonts/README.md`): `DejaVu Sans` for `sans-serif`
//! and `DejaVu Sans Mono` for `monospace`, the faces fontconfig gives
//! zgui and Chromium for those generics on the benchmark machine. Geist
//! is not compiled in (vapors-text's `geist` feature is off here).

use vapors_text::{FontBundle, FontSystem};

static SANS: &[u8] = include_bytes!("../fonts/DejaVuSans.ttf");
static SANS_BOLD: &[u8] = include_bytes!("../fonts/DejaVuSans-Bold.ttf");
static MONO: &[u8] = include_bytes!("../fonts/DejaVuSansMono.ttf");

/// The font system every bench document lays its text out with: the
/// `DejaVu` bundle, then the system's fonts as fallback.
pub fn system() -> FontSystem {
    let bundle = FontBundle::new(&[SANS, SANS_BOLD], &[MONO])
        .unwrap_or_else(|e| panic!("the bench's DejaVu files (fonts/README.md): {e}"));
    FontSystem::with_bundle(bundle)
}
