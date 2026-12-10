//! Trunk's tools, pinned: `cargo xtask web` runs trunk only when the web
//! package's `Trunk.toml` is offline and requires the wasm-bindgen and
//! wasm-opt versions `.config/tools.toml` pins, and with the
//! hash-checked wasm-opt first on trunk's PATH. Trunk left to itself
//! downloads a wasm-opt, and a wasm-bindgen of whatever version
//! `Cargo.lock` holds, and runs them unchecked (trunk 0.22.0,
//! src/tools.rs `get_info`).

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::Command;

/// The file trunk reads its settings from, in the web package.
pub const TRUNK_FILE: &str = "Trunk.toml";

/// The `[downloads]` entry trunk's wasm-opt comes from.
pub const WASM_OPT: &str = "wasm-opt";

/// The `[tools]` entry whose version trunk's wasm-bindgen must have.
const WASM_BINDGEN_CLI: &str = "wasm-bindgen-cli";

/// Where the directory holding `wasm-opt` for trunk goes, relative to
/// the workspace root.
const TOOLS_DIR: &str = "target/trunk-tools";

/// The versions `.config/tools.toml` pins for trunk's two tools.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pinned {
    pub wasm_bindgen: String,
    pub wasm_opt: String,
}

/// Refuses `trunk_toml`, the text of the web package's Trunk file,
/// unless it is offline and requires exactly `pinned`'s versions.
///
/// # Errors
///
/// The setting that is missing or differs, with both values and the fix.
pub fn agree(trunk_toml: &str, pinned: &Pinned) -> Result<(), String> {
    let pins = "the version .config/tools.toml pins";
    let wanted = [
        (
            "build",
            "offline",
            "true".to_owned(),
            "so that trunk downloads no tool",
        ),
        (
            "tools",
            "wasm_bindgen",
            format!("\"{}\"", pinned.wasm_bindgen),
            pins,
        ),
        (
            "tools",
            "wasm_opt",
            format!("\"{}\"", pinned.wasm_opt),
            pins,
        ),
    ];
    for (table, key, value, why) in wanted {
        let found = setting(trunk_toml, table, key);
        if found.as_deref() != Some(value.as_str()) {
            return Err(format!(
                "[{table}] {key} is {}, not {value}, {why}; fix: write `{key} = {value}` under \
                 [{table}]",
                found.as_deref().unwrap_or("nothing")
            ));
        }
    }
    Ok(())
}

/// The value written for `key` under `[table]`, as written, quotes
/// included; `None` when the table or the key is not there.
fn setting(text: &str, table: &str, key: &str) -> Option<String> {
    let header = format!("[{table}]");
    let mut inside = false;
    for line in text.lines().map(str::trim) {
        if line.starts_with('[') {
            inside = line == header;
        } else if inside && !line.starts_with('#') {
            let written = line.split_once('=').filter(|(k, _)| k.trim() == key);
            if let Some((_, value)) = written {
                return Some(value.trim().to_owned());
            }
        }
    }
    None
}

/// Makes `command`, a trunk run in the web package `crate_dir`, use the
/// pinned tools: checks the package's Trunk file against the pins, and
/// puts a directory holding the hash-checked `wasm-opt` first on PATH.
///
/// # Errors
///
/// The Trunk file missing or disagreeing; wasm-opt not installed or not
/// the pinned binary; each naming the fix.
pub fn apply(command: &mut Command, crate_dir: &Path) -> Result<(), String> {
    let file = ".config/tools.toml";
    let tools = std::fs::read_to_string(file)
        .map_err(|e| format!("could not read {file}: {e}; run from the workspace root"))?;
    check_file(&crate_dir.join(TRUNK_FILE), &pinned_in(&tools)?)?;
    let home = std::env::var_os("HOME").ok_or("HOME is unset; fix: set it")?;
    let download = crate::downloads::pinned(WASM_OPT)?;
    let binary = crate::download_install::verified(&download, Path::new(&home))?;
    let root = std::env::current_dir().map_err(|e| format!("no current directory: {e}"))?;
    let dir = linked(&binary, &root.join(TOOLS_DIR))?;
    command.env("PATH", path_with(&dir, std::env::var_os("PATH"))?);
    Ok(())
}

/// Refuses the Trunk file at `file` unless it is there and agrees with
/// `pinned`.
///
/// # Errors
///
/// As [`agree`], naming the file; or the file unread, naming the fix.
pub fn check_file(file: &Path, pinned: &Pinned) -> Result<(), String> {
    let text = std::fs::read_to_string(file).map_err(|e| {
        format!(
            "could not read {}: {e}; fix: add it with [build] offline = true and the [tools] \
             versions .config/tools.toml pins",
            file.display()
        )
    })?;
    agree(&text, pinned).map_err(|why| format!("{}: {why}", file.display()))
}

/// The two versions `tools`, the text of `.config/tools.toml`, pins.
///
/// # Errors
///
/// The text malformed, or without either entry, naming the fix.
pub fn pinned_in(tools: &str) -> Result<Pinned, String> {
    let missing = |table: &str, name: &str| {
        format!(".config/tools.toml pins no {name} under [{table}]; fix: add it")
    };
    let cli = crate::tools::parse(tools).map_err(|e| e.to_string())?;
    let cli = cli.into_iter().find(|t| t.crate_name == WASM_BINDGEN_CLI);
    let downloads = crate::downloads::parse(tools).map_err(|e| e.to_string())?;
    let wasm_opt = downloads.into_iter().find(|d| d.name == WASM_OPT);
    Ok(Pinned {
        wasm_bindgen: cli
            .ok_or_else(|| missing("tools", WASM_BINDGEN_CLI))?
            .version,
        wasm_opt: wasm_opt
            .ok_or_else(|| missing("downloads", WASM_OPT))?
            .version,
    })
}

/// `dir` holding one entry, `wasm-opt`, a link to `binary`: trunk looks
/// the tool up by that name. An entry there already is replaced.
///
/// # Errors
///
/// The directory or the link not made.
pub fn linked(binary: &Path, dir: &Path) -> Result<PathBuf, String> {
    let named = |e: std::io::Error| format!("{}: {e}", dir.display());
    std::fs::create_dir_all(dir).map_err(named)?;
    let link = dir.join(WASM_OPT);
    if std::fs::read_link(&link).is_ok_and(|to| to == binary) {
        return Ok(dir.to_owned());
    }
    match std::fs::remove_file(&link) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(named(e)),
        _ => {}
    }
    std::os::unix::fs::symlink(binary, &link).map_err(named)?;
    Ok(dir.to_owned())
}

/// `path` with `dir` before everything in it.
fn path_with(dir: &Path, path: Option<OsString>) -> Result<OsString, String> {
    let rest = path.unwrap_or_default();
    let all = std::iter::once(dir.to_owned()).chain(std::env::split_paths(&rest));
    std::env::join_paths(all).map_err(|e| format!("PATH with {}: {e}", dir.display()))
}

#[cfg(test)]
#[path = "trunk_pins_tests.rs"]
mod tests;
