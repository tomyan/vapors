//! The wasm-bindgen crate in `Cargo.lock` against the wasm-bindgen CLI
//! `.config/tools.toml` pins. The CLI must be the crate's version: it
//! reads what the crate's macros wrote into the wasm. Trunk is told to
//! run the pinned CLI (`trunk_pins.rs`), so a bump of the crate alone
//! would reach the build with the other version; this check refuses it
//! first, in the tools step and before every trunk run.

/// The crate whose locked version the CLI must equal.
const CRATE: &str = "wasm-bindgen";

/// The `[tools]` entry that pins the CLI.
const CLI: &str = "wasm-bindgen-cli";

/// Refuses unless every `wasm-bindgen` in `lock`, the text of
/// `Cargo.lock`, has the version `cli`, the pinned CLI's. A lock
/// without the crate has nothing to disagree.
///
/// # Errors
///
/// A version that differs, naming both and the fix; or an entry whose
/// version line is not where a lock file puts it, naming the line.
pub fn agree(lock: &str, cli: &str) -> Result<(), String> {
    for locked in versions(lock)? {
        if locked != cli {
            return Err(format!(
                "Cargo.lock holds {CRATE} {locked} and .config/tools.toml pins wasm-bindgen-cli \
                 {cli}; the CLI must be the crate's version; fix: change both in one pull \
                 request (wasm-bindgen-cli in .config/tools.toml and wasm_bindgen in the web \
                 package's Trunk.toml to {locked}, then `cargo xtask setup`), or keep the crate \
                 with `cargo update -p {CRATE} --precise {cli}`"
            ));
        }
    }
    Ok(())
}

/// The version of each `wasm-bindgen` entry in `lock`.
fn versions(lock: &str) -> Result<Vec<&str>, String> {
    let name = format!("name = \"{CRATE}\"");
    let mut found = Vec::new();
    let mut lines = lock.lines().enumerate();
    while let Some((index, line)) = lines.next() {
        if line.trim() != name {
            continue;
        }
        let version = lines.next().and_then(|(_, next)| quoted(next, "version"));
        found.push(version.ok_or_else(|| {
            format!(
                "Cargo.lock:{}: no `version = \"...\"` line follows {CRATE}'s name; fix: \
                 regenerate the lock with `cargo generate-lockfile`",
                index + 2
            )
        })?);
    }
    Ok(found)
}

/// The value of `key = "value"` when `line` is that key's line.
fn quoted<'a>(line: &'a str, key: &str) -> Option<&'a str> {
    let rest = line
        .trim()
        .strip_prefix(key)?
        .trim_start()
        .strip_prefix('=')?;
    rest.trim().strip_prefix('"')?.strip_suffix('"')
}

/// [`agree`] for the lock and the tools file in the current directory,
/// the workspace root. A tools file that pins no wasm-bindgen CLI has
/// nothing for the lock to disagree with (a trunk run refuses it:
/// `trunk_pins::pinned_in`).
///
/// # Errors
///
/// As [`agree`]; or either file unread or the tools file malformed,
/// naming the fix.
pub fn check() -> Result<(), String> {
    let read = |file: &str| {
        std::fs::read_to_string(file)
            .map_err(|e| format!("could not read {file}: {e}; run from the workspace root"))
    };
    let tools = crate::tools::parse(&read(".config/tools.toml")?).map_err(|e| e.to_string())?;
    match tools.iter().find(|tool| tool.crate_name == CLI) {
        Some(cli) => agree(&read("Cargo.lock")?, &cli.version),
        None => Ok(()),
    }
}

#[cfg(test)]
#[path = "trunk_lock_tests.rs"]
mod tests;
