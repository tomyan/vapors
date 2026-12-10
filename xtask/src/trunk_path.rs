//! The directory `cargo xtask web` puts first on trunk's PATH
//! (`trunk_pins.rs`): it holds `wasm-opt`, a link to the hash-checked
//! binary, and nothing else.

use std::ffi::OsString;
use std::path::{Path, PathBuf};

use crate::trunk_pins::WASM_OPT;

/// `dir` holding one entry, `wasm-opt`, a link to `binary`: trunk looks
/// the tool up by that name. A link to another binary is replaced in
/// one step (a rename), so a build running beside this one finds the
/// old link or the new.
///
/// # Errors
///
/// Another entry in `dir` (trunk would find it on PATH before the
/// pinned tools), or the directory or the link not made; each naming
/// the fix.
pub fn linked(binary: &Path, dir: &Path) -> Result<PathBuf, String> {
    let named = |e: std::io::Error| format!("{}: {e}", dir.display());
    std::fs::create_dir_all(dir).map_err(named)?;
    refuse_others(dir)?;
    let link = dir.join(WASM_OPT);
    if std::fs::read_link(&link).is_ok_and(|to| to == binary) {
        return Ok(dir.to_owned());
    }
    let fresh = dir.with_extension(format!("link-{}", std::process::id()));
    let _ = std::fs::remove_file(&fresh);
    std::os::unix::fs::symlink(binary, &fresh).map_err(named)?;
    std::fs::rename(&fresh, &link).map_err(|e| {
        let _ = std::fs::remove_file(&fresh);
        format!(
            "{} could not be made a link to {}: {e}; fix: delete it",
            link.display(),
            binary.display()
        )
    })?;
    Ok(dir.to_owned())
}

/// Refuses `dir` when it holds anything but `wasm-opt`.
fn refuse_others(dir: &Path) -> Result<(), String> {
    let named = |e: std::io::Error| format!("{}: {e}", dir.display());
    for entry in std::fs::read_dir(dir).map_err(named)? {
        let name = entry.map_err(named)?.file_name();
        if name != WASM_OPT {
            return Err(format!(
                "{} holds {}, which trunk would find on PATH before the pinned tools; fix: \
                 delete it",
                dir.display(),
                name.to_string_lossy()
            ));
        }
    }
    Ok(())
}

/// `path` with `dir` before everything in it; `dir` alone when there
/// is no PATH (an empty entry would mean the current directory).
///
/// # Errors
///
/// An entry that cannot be joined into a PATH.
pub fn path_with(dir: &Path, path: Option<OsString>) -> Result<OsString, String> {
    let rest = path.unwrap_or_default();
    let all = std::iter::once(dir.to_owned()).chain(std::env::split_paths(&rest));
    let all = all.filter(|entry| !entry.as_os_str().is_empty());
    std::env::join_paths(all).map_err(|e| format!("PATH with {}: {e}", dir.display()))
}

#[cfg(test)]
#[path = "trunk_path_tests.rs"]
mod tests;
