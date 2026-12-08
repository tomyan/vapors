//! The skill starter's own lock, checked for advisories.
//!
//! The starter (`plugins/vapors/skills/vapors/starter`) is a package
//! outside the workspace that people copy, lock included. The workspace's
//! deny step never read that lock: it kept `serde_json` 1.0.154 after two
//! advisories covered it and #679 had moved the workspace (entry 310).

use crate::step::Step;
use crate::steps::DENY_OFFLINE;

/// The starter's manifest, from the workspace root.
pub const STARTER_MANIFEST: &str = "plugins/vapors/skills/vapors/starter/Cargo.toml";

/// The step's name where it checks nothing, so a passing report line
/// still says so.
const NOT_CHECKED: &str = "deny starter (not checked: offline)";

/// The starter's advisory check for [`DENY_OFFLINE`] as the environment
/// has it.
pub fn deny_starter() -> Step {
    deny_starter_with(std::env::var_os(DENY_OFFLINE).as_deref())
}

/// cargo-deny's advisories for the starter's lock, by the workspace's
/// deny.toml. Advisories only: the starter's vapors crates are git
/// dependencies, which the sources check refuses, and its bans and
/// licences are the workspace's crates' again. cargo fetches the
/// starter's vapors rev and crates to read its manifest; from an empty
/// cargo home that and the check took 7.6 s here, 1.3 s with them
/// fetched (2026-12-08), so 60 s, as the deny step's own fetch.
pub(crate) fn deny_starter_with(offline: Option<&std::ffi::OsStr>) -> Step {
    if offline.is_some() {
        return not_checked_offline();
    }
    let mut step = Step::new(
        "deny starter",
        "cargo",
        &[
            "deny",
            "--manifest-path",
            STARTER_MANIFEST,
            "--config",
            "deny.toml",
            "check",
            "advisories",
        ],
        "move the starter's vapors rev (its Cargo.toml) to one whose dependencies are patched and update its Cargo.lock, or record a reasoned exception in deny.toml; if the advisory database or the rev could not be fetched (offline), connect and rerun `cargo xtask deny`",
    );
    step.deadline = Some(std::time::Duration::from_secs(60));
    step
}

/// Relaxed guard, declared: with [`DENY_OFFLINE`] set (the API builder's
/// sandbox, which has no network and no cargo git checkouts bound) the
/// starter's rev cannot be fetched, so its lock is not checked there and
/// the step's name in the report says so. The gate refuses to run while the variable is set
/// (`refuse_deny_offline`), so a merge always checks it. Retired when the
/// sandbox binds the host's fetched checkout of the starter's rev.
fn not_checked_offline() -> Step {
    let said = format!(
        "deny starter: not checked, {DENY_OFFLINE} is set and the starter's vapors rev cannot be fetched; the gate checks it"
    );
    Step::new(
        NOT_CHECKED,
        "sh",
        &["-c", "printf '%s\\n' \"$1\" >&2", "deny-starter", &said],
        "unset it where there is a network",
    )
}

#[cfg(test)]
#[path = "steps_starter_tests.rs"]
mod tests;
