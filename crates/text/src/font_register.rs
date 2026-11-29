//! Registering a bundle's files in a font collection: each file once,
//! however many roles it has, and each generic bound to its families.
//! With the `geist` feature Geist and Geist Mono are registered by name
//! first, whatever the bundle.

use std::sync::Arc;

use parley::fontique::{Blob, Collection, FamilyId, GenericFamily};

use crate::font_bundle::{FontBundle, Generic};

/// The files registered: each one's bytes, its blob, and the families
/// it holds. A file is known by its bytes, not its address: a `const`
/// such as `fonts::GEIST` may be a copy at each use.
pub(crate) struct Registered {
    files: Vec<File>,
}

struct File {
    bytes: &'static [u8],
    blob: u64,
    families: Vec<FamilyId>,
}

impl Registered {
    /// Whether `blob` is a registered file's.
    pub(crate) fn holds(&self, blob: u64) -> bool {
        self.files.iter().any(|file| file.blob == blob)
    }

    /// How many families the files hold between them.
    pub(crate) fn families(&self) -> usize {
        let mut all: Vec<FamilyId> = Vec::new();
        for id in self.files.iter().flat_map(|file| &file.families) {
            if !all.contains(id) {
                all.push(*id);
            }
        }
        all.len()
    }

    /// `bytes`' families, registering it the first time it is asked for.
    fn of(&mut self, collection: &mut Collection, bytes: &'static [u8]) -> Vec<FamilyId> {
        if let Some(file) = self.files.iter().find(|file| file.bytes == bytes) {
            return file.families.clone();
        }
        let blob = Blob::new(Arc::new(bytes));
        let id = blob.id();
        let families: Vec<FamilyId> = (collection.register_fonts(blob, None).iter())
            .map(|(family, _)| *family)
            .collect();
        self.files.push(File {
            bytes,
            blob: id,
            families: families.clone(),
        });
        families
    }
}

/// Registers `bundle`'s files in `collection` and binds `sans-serif` and
/// `monospace` to their families.
pub(crate) fn register(collection: &mut Collection, bundle: &FontBundle) -> Registered {
    let mut registered = Registered { files: Vec::new() };
    #[cfg(feature = "geist")]
    for bytes in [crate::fonts::GEIST, crate::fonts::GEIST_MONO] {
        registered.of(collection, bytes);
    }
    for (generic, css) in [
        (Generic::SansSerif, GenericFamily::SansSerif),
        (Generic::Monospace, GenericFamily::Monospace),
    ] {
        let mut ids: Vec<FamilyId> = Vec::new();
        for &bytes in bundle.faces(generic) {
            for id in registered.of(collection, bytes) {
                if !ids.contains(&id) {
                    ids.push(id);
                }
            }
        }
        collection.set_generic_families(css, ids.into_iter());
    }
    registered
}
