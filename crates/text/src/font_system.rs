//! The fonts a process can shape with: the bundle registered first, then
//! the system's fonts as fallback where there is a system to ask. The
//! bundle ([`FontBundle`]) is what the generic `sans-serif` and
//! `monospace` resolve to; with the `geist` feature Geist and Geist Mono
//! are also registered by name, whatever the bundle, so
//! [`Family::Geist`](crate::Family) always finds them.

use parley::fontique::{Blob, Collection, CollectionOptions, FallbackKey, Script};
use parley::{FontContext, FontData, LayoutContext, RangedBuilder};
use vapors_scene::Color;

use crate::font_bundle::FontBundle;

/// Font collection plus Parley's layout scratch space. One per app.
pub struct FontSystem {
    fonts: FontContext,
    layouts: LayoutContext<Color>,
    bundle: FontBundle,
    registered: crate::font_register::Registered,
    system_fonts: bool,
}

#[cfg(feature = "geist")]
impl FontSystem {
    /// Geist's bundle ([`FontBundle::geist`]), then system fonts as
    /// fallback. On the web there are no system fonts and this is
    /// [`FontSystem::bundle_only`].
    #[must_use]
    pub fn new() -> Self {
        Self::with_bundle(FontBundle::geist())
    }

    /// Geist's bundle alone: what the web gets, and what tests use to
    /// show the web's behaviour on native.
    #[must_use]
    pub fn bundle_only() -> Self {
        Self::bundle_only_with(FontBundle::geist())
    }
}

impl FontSystem {
    /// `bundle`, then system fonts as fallback where there are any.
    #[must_use]
    pub fn with_bundle(bundle: FontBundle) -> Self {
        Self::built(bundle, cfg!(not(target_family = "wasm")))
    }

    /// `bundle` alone, as on the web.
    #[must_use]
    pub fn bundle_only_with(bundle: FontBundle) -> Self {
        Self::built(bundle, false)
    }

    fn built(bundle: FontBundle, system_fonts: bool) -> Self {
        let mut collection = Collection::new(CollectionOptions {
            shared: false,
            system_fonts,
        });
        let registered = crate::font_register::register(&mut collection, &bundle);
        Self {
            fonts: FontContext {
                collection,
                source_cache: parley::fontique::SourceCache::default(),
            },
            layouts: LayoutContext::new(),
            bundle,
            registered,
            system_fonts,
        }
    }

    /// The faces `sans-serif` and `monospace` resolve to, whose metrics
    /// place their text.
    #[must_use]
    pub fn bundle(&self) -> &FontBundle {
        &self.bundle
    }

    /// True when system fonts were asked for and at least one family
    /// beyond the bundle is known.
    #[must_use]
    pub fn has_system_fonts(&mut self) -> bool {
        let bundled = self.registered.families();
        self.system_fonts && self.fonts.collection.family_names().count() > bundled
    }

    /// Register the fonts in `bytes` and make their families the fallback
    /// for `script` (an ISO 15924 tag such as `*b"Hani"`), after any
    /// fallback already there. This is how the web will add a fetched
    /// font for a script the bundle lacks. Returns how many families the
    /// data held; zero means it was not a font.
    pub fn register_fallback(&mut self, bytes: Vec<u8>, script: [u8; 4]) -> usize {
        let families = self
            .fonts
            .collection
            .register_fonts(Blob::from(bytes), None);
        let ids: Vec<_> = families.iter().map(|(id, _)| *id).collect();
        let key = FallbackKey::new(Script::from_bytes(script), None);
        self.fonts
            .collection
            .append_fallbacks(key, ids.iter().copied());
        ids.len()
    }

    /// True when `font` is one of the bundled files.
    #[must_use]
    pub fn is_bundled(&self, font: &FontData) -> bool {
        self.registered.holds(font.data.id())
    }

    pub(crate) fn ranged_builder<'a>(
        &'a mut self,
        text: &'a str,
        scale: f32,
    ) -> RangedBuilder<'a, Color> {
        self.layouts
            .ranged_builder(&mut self.fonts, text, scale, false)
    }
}

impl FontSystem {
    /// A driver for `editor` over this system's fonts and layout
    /// context, for the editing calls that need a layout (E6a).
    pub fn editor_driver<'a>(
        &'a mut self,
        editor: &'a mut parley::PlainEditor<Color>,
    ) -> parley::PlainEditorDriver<'a, Color> {
        editor.driver(&mut self.fonts, &mut self.layouts)
    }
}

#[cfg(feature = "geist")]
impl Default for FontSystem {
    fn default() -> Self {
        Self::new()
    }
}

// The tests make bundles from Geist's files.
#[cfg(all(test, feature = "geist"))]
#[path = "font_system_tests.rs"]
mod tests;
