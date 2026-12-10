//! The wasm-bindgen crate in `Cargo.lock` against the wasm-bindgen CLI
//! `.config/tools.toml` pins. The CLI must be the crate's version: it
//! reads what the crate's macros wrote into the wasm. Trunk is told to
//! run the pinned CLI (`trunk_pins.rs`), so a bump of the crate alone
//! would reach the build with the other version; this check refuses it
//! first, in the tools step and before every trunk run.

use crate::trunk_pins::WASM_BINDGEN_CLI;

/// The crate whose locked version the CLI must equal.
const CRATE: &str = "wasm-bindgen";

/// The command that moves the crate, and only to the newest:
/// wasm-bindgen-futures, js-sys and web-sys each require one exact
/// wasm-bindgen, so cargo refuses to move it alone or to a chosen
/// version (`cargo update -p wasm-bindgen --precise ...` fails).
const FAMILY: &str = "`cargo update -p wasm-bindgen -p wasm-bindgen-futures -p js-sys -p web-sys`";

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
                "Cargo.lock holds {CRATE} {locked} and .config/tools.toml pins {WASM_BINDGEN_CLI} \
                 {cli}; the CLI must be the crate's version; fix, in one pull request: set \
                 {WASM_BINDGEN_CLI} in .config/tools.toml and wasm_bindgen in the web package's \
                 Trunk.toml to {locked} and run `cargo xtask setup`; or restore a lock that holds \
                 {cli}: `git checkout <commit> -- Cargo.lock`, from a commit whose lock held it \
                 ({FAMILY} moves the four crates only to their newest, so it helps only when the \
                 newest {CRATE} is {cli})"
            ));
        }
    }
    Ok(())
}

/// The version of each `wasm-bindgen` entry in `lock`. A name line is
/// `name = "wasm-bindgen"` with any spacing around the `=`.
fn versions(lock: &str) -> Result<Vec<&str>, String> {
    let mut found = Vec::new();
    let mut lines = lock.lines().enumerate();
    while let Some((index, line)) = lines.next() {
        if quoted(line, "name") != Some(CRATE) {
            continue;
        }
        let version = lines.next().and_then(|(_, next)| quoted(next, "version"));
        found.push(version.ok_or_else(|| {
            format!(
                "Cargo.lock:{}: no `version = \"...\"` line follows {CRATE}'s name; fix: \
                 restore the lock with `git checkout <commit> -- Cargo.lock`",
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

/// [`agree`] for the lock in the current directory, the workspace
/// root, against `cli`, the pinned CLI's version.
///
/// # Errors
///
/// As [`agree`]; or the lock unread, naming the fix.
pub fn check(cli: &str) -> Result<(), String> {
    let file = "Cargo.lock";
    let lock = std::fs::read_to_string(file)
        .map_err(|e| format!("could not read {file}: {e}; run from the workspace root"))?;
    agree(&lock, cli)
}

#[cfg(test)]
#[path = "trunk_lock_tests.rs"]
mod tests;
