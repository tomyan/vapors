//! The gate's twin step. touche and vapors keep one xtask, and changes
//! land in vapors first, so only touche checks: `[gate] twin` names the
//! vapors checkout, which `[gate.pinned]` holds at touche's pin. vapors
//! sets no twin and says who checks it.
//!
//! The copy's files are held to vapors' length limit, not touche's own:
//! touche sets `[files] twin_max_lines` (`files.rs`), and this check
//! holds it equal to the twin's `[files] max_lines`, so the copier
//! cannot choose the number.

use std::path::Path;

use crate::config::Config;
use crate::twin::{differences, fix_line};

/// The config key naming the sibling checkout.
pub const KEY: &str = "gate.twin";

/// What to print when `here`'s xtask matches `twin`'s (or no twin is
/// configured), or why not.
pub fn check(here: &Path, twin: Option<&Path>) -> Result<String, String> {
    let Some(twin) = twin else {
        return Ok(
            "twin: not checked here; touche checks its xtask against vapors at its pin".to_owned(),
        );
    };
    let theirs = twin.join("xtask");
    if !theirs.is_dir() {
        return Err(format!(
            "[gate] twin is {}, but {} is absent; fix: check out vapors there at .config/vapors-rev",
            twin.display(),
            theirs.display()
        ));
    }
    let found = differences(&here.join("xtask"), &theirs)?;
    if found.is_empty() {
        limits_agree(here, twin)?;
        return Ok(format!(
            "ok   twin     xtask is the same as {}",
            theirs.display()
        ));
    }
    Err(format!(
        "xtask differs from {}:\n     {}\n     {}",
        theirs.display(),
        found.join("\n     "),
        fix_line(here, twin)
    ))
}

/// Whichever of the two sets `[files] twin_max_lines` sets it to the
/// other's `[files] max_lines`.
fn limits_agree(here: &Path, twin: &Path) -> Result<(), String> {
    for (copy, source) in [(here, twin), (twin, here)] {
        let Some(limit) = setting(copy, "files.twin_max_lines")? else {
            continue;
        };
        let theirs = setting(source, "files.max_lines")?;
        if theirs.as_deref() != Some(limit.as_str()) {
            return Err(format!(
                "{}/.config/factory.toml: [files] twin_max_lines is {limit}, but {}/.config/factory.toml has [files] max_lines {}; fix: set twin_max_lines to that: the copied xtask is held to the limit of the repository it is written in",
                copy.display(),
                source.display(),
                theirs.as_deref().unwrap_or("unset"),
            ));
        }
    }
    Ok(())
}

/// `key` in the settings file under `root`.
fn setting(root: &Path, key: &str) -> Result<Option<String>, String> {
    let config = Config::load_from(root).map_err(|e| {
        format!(
            "{}: {e}; fix: the twin check reads both checkouts' settings: make this one readable (the twin's is at its pin)",
            root.display()
        )
    })?;
    Ok(config.get(key).map(str::to_owned))
}

#[cfg(test)]
#[path = "gate_twin_tests.rs"]
mod tests;
