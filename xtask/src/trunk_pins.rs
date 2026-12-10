//! Trunk's tools, pinned: `cargo xtask web` runs trunk only when the web
//! package's `Trunk.toml` is offline and requires the wasm-bindgen and
//! wasm-opt versions `.config/tools.toml` pins, and with the
//! hash-checked wasm-opt first on trunk's PATH. Trunk left to itself
//! downloads a wasm-opt, and a wasm-bindgen of whatever version
//! `Cargo.lock` holds, and runs them unchecked (trunk 0.22.0,
//! src/tools.rs `get_info`).

use std::path::Path;
use std::process::Command;

/// The file trunk reads its settings from, in the web package.
pub const TRUNK_FILE: &str = "Trunk.toml";

/// The `[downloads]` entry trunk's wasm-opt comes from, and the name
/// trunk looks the tool up by.
pub const WASM_OPT: &str = "wasm-opt";

/// The trunk version whose behaviour the pins rest on: offline it
/// refuses a missing or mismatched tool, the three variables of
/// [`env_pins`] are all that override the Trunk file, and it fetches
/// missing crates through `cargo metadata` before its offline build
/// (read in its source and seen, docs/web.md "Build"). A test holds
/// `.config/tools.toml`'s trunk to this version; after a change of
/// trunk, repeat the checks docs/web.md lists and then change this.
#[cfg(test)]
pub const TRUNK_PROVEN: &str = "0.22.0";

/// The `[tools]` entry whose version trunk's wasm-bindgen must have.
pub const WASM_BINDGEN_CLI: &str = "wasm-bindgen-cli";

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
/// pinned tools: checks the package's Trunk file against the pins, puts
/// a directory holding the hash-checked `wasm-opt` first on PATH, and
/// sets trunk's own variables so that the caller's cannot undo either.
///
/// # Errors
///
/// The Trunk file missing or disagreeing; wasm-opt not installed or not
/// the pinned binary; each naming the fix.
pub fn apply(command: &mut Command, crate_dir: &Path) -> Result<(), String> {
    let file = ".config/tools.toml";
    let tools = std::fs::read_to_string(file)
        .map_err(|e| format!("could not read {file}: {e}; run from the workspace root"))?;
    let pinned = pinned_in(&tools)?;
    check_file(&crate_dir.join(TRUNK_FILE), &pinned)?;
    crate::trunk_lock::check(&pinned.wasm_bindgen)?;
    let home = std::env::var_os("HOME").ok_or("HOME is unset; fix: set it")?;
    let downloads = crate::downloads::parse(&tools).map_err(|e| e.to_string())?;
    let download = downloads.into_iter().find(|d| d.name == WASM_OPT);
    let download = download.ok_or_else(|| format!("{file} pins no {WASM_OPT}; fix: add it"))?;
    let binary = crate::download_install::verified(&download, Path::new(&home))?;
    let root = std::env::current_dir().map_err(|e| format!("no current directory: {e}"))?;
    let dir = crate::trunk_path::linked(&binary, &root.join(TOOLS_DIR))?;
    let path = crate::trunk_path::path_with(&dir, std::env::var_os("PATH"))?;
    pin(command, &pinned, path);
    Ok(())
}

/// Sets `command`'s environment for a run with the pinned tools: `path`
/// as its PATH, trunk's three variables ([`env_pins`]), and no
/// `TRUNK_CONFIG`, so that the Trunk file checked is the one trunk reads.
pub fn pin(command: &mut Command, pinned: &Pinned, path: std::ffi::OsString) {
    command.env("PATH", path);
    for (name, value) in env_pins(pinned) {
        command.env(name, value);
    }
    command.env_remove("TRUNK_CONFIG");
}

/// Trunk's environment for a run with the pinned tools. Each of these
/// variables, where set, wins over the Trunk file (trunk 0.22.0,
/// src/cmd/build.rs and src/config/models/tools.rs), so a
/// `TRUNK_OFFLINE=false` in the caller's environment would let trunk
/// download; xtask sets all three itself.
#[must_use]
pub fn env_pins(pinned: &Pinned) -> [(&'static str, String); 3] {
    [
        ("TRUNK_OFFLINE", "true".to_owned()),
        ("TRUNK_TOOLS_WASM_BINDGEN", pinned.wasm_bindgen.clone()),
        ("TRUNK_TOOLS_WASM_OPT", pinned.wasm_opt.clone()),
    ]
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

#[cfg(test)]
#[path = "trunk_pins_tests.rs"]
mod tests;
