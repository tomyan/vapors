//! The skill starter's own lock, checked for advisories.
//!
//! The starter (`plugins/vapors/skills/vapors/starter`) is a package
//! outside the workspace that people copy, lock included. The workspace's
//! deny step never read that lock: it kept `serde_json` 1.0.154 after two
//! advisories covered it and #679 had moved the workspace (entry 310).
//!
//! The check reads `.config/deny-starter.toml`, not `deny.toml`. The
//! starter can pin only a rev already on main, so the pull request that
//! fixes an advisory in the workspace cannot also move the starter: that
//! file holds the two-step procedure and the ignore that covers the gap.

use crate::step::Step;
use crate::steps::DENY_OFFLINE;

/// The starter's manifest, from the workspace root.
pub const STARTER_MANIFEST: &str = "plugins/vapors/skills/vapors/starter/Cargo.toml";

/// The step's name where it checks nothing, so a passing report line
/// still says so.
const NOT_CHECKED: &str = "deny starter (not checked: offline)";

/// The starter's own cargo-deny config, from the workspace root.
pub const STARTER_DENY: &str = ".config/deny-starter.toml";

/// cargo-deny's advisories for the starter's lock, by [`STARTER_DENY`],
/// for [`DENY_OFFLINE`]'s value, read as the deny step reads it: unset
/// checks, `1` does not ([`not_checked_offline`]), anything else is
/// refused. Advisories only: the starter's vapors crates are git
/// dependencies, which the sources check refuses, and its bans and
/// licences are the workspace's crates' again. `--locked`: a rev moved
/// without its lock fails here, where cargo would otherwise re-resolve
/// and the check would pass on a lock nobody committed.
/// `-D advisory-not-detected`: an ignore in [`STARTER_DENY`] that matches
/// nothing in the lock fails the step, where cargo-deny only warns and
/// the report hides a passing step's output, so an ignore left behind
/// after the pin moved cannot stay. `-D yanked-not-detected` does the
/// same for a crate-spec ignore of a yanked version: cargo-deny 0.20.2
/// reports one that matches nothing under that code, not under
/// advisory-not-detected (2026-12-09, serde 1.0.229). cargo fetches the
/// starter's vapors rev and crates to read its manifest; from an empty
/// cargo home that and the check took 7.6 s here, 1.3 s with them
/// fetched (2026-12-08), so 60 s, as the deny step's own fetch.
pub(crate) fn deny_starter_with(offline: Option<&std::ffi::OsStr>) -> Step {
    match offline.map(|value| value.to_str()) {
        None => {}
        Some(Some("1")) => return not_checked_offline(),
        Some(_) => {
            let mut refused = super::refused_deny(offline.unwrap_or_default());
            "deny starter".clone_into(&mut refused.name);
            refused.fix = format!(
                "unset {DENY_OFFLINE} to check the starter's lock; 1 is the sandbox's value, where it is not checked"
            );
            return refused;
        }
    }
    let mut step = Step::new(
        "deny starter",
        "cargo",
        &[
            "deny",
            "--locked",
            "--manifest-path",
            STARTER_MANIFEST,
            "--config",
            STARTER_DENY,
            "check",
            "-D",
            "advisory-not-detected",
            "-D",
            "yanked-not-detected",
            "advisories",
        ],
        "move the starter's vapors rev (its Cargo.toml) to one whose dependencies are patched, or off the yanked version, and update its Cargo.lock; if that rev is not on main yet, follow the two steps in .config/deny-starter.toml; for advisory-not-detected or yanked-not-detected, remove that entry from its ignore list; if the advisory database or the rev could not be fetched (offline), connect and rerun `cargo xtask deny`",
    );
    step.deadline = Some(std::time::Duration::from_secs(60));
    step
}

/// Relaxed guard, declared: with [`DENY_OFFLINE`] set to `1` (the API builder's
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
