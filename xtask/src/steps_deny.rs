//! cargo-deny on the workspace's lock, and the variable that takes it
//! offline in the API builder's sandbox.

use super::Step;

/// The variable that turns off cargo deny's fetching: set to `1` by the
/// API builder's sandbox, which has no network and binds the advisory
/// database its host fetched, read-only (`docs/plans/api-builder.md`,
/// slice 4; the lead, L43). Every check still runs, on that database.
/// The gate refuses to run while it is set (`refuse_deny_offline`), so a
/// merge always checks a database fetched that run. Relaxed guard,
/// declared: inside the sandbox the database is as fresh as the host's
/// fetch just before (`request_push`); retired when the sandbox can reach
/// the advisory database itself.
pub const DENY_OFFLINE: &str = "VAPORS_DENY_OFFLINE";

/// Refuses [`DENY_OFFLINE`] set at all, naming it: for the gate.
///
/// # Errors
///
/// The variable set, with its value.
#[allow(
    clippy::unnecessary_debug_formatting,
    reason = "Debug quotes the value and escapes its control and non-UTF-8 bytes"
)]
pub fn refuse_deny_offline(value: Option<&std::ffi::OsStr>) -> Result<(), String> {
    match value {
        None => Ok(()),
        Some(value) => Err(format!(
            "{DENY_OFFLINE}={value:?} is set: the gate's deny step must fetch the advisory database; fix: unset {DENY_OFFLINE}"
        )),
    }
}

/// cargo-deny's advisories, bans, licences and sources, by deny.toml,
/// for [`DENY_OFFLINE`]'s value: unset fetches the advisory database
/// every run and fails when it cannot, with a database cached or not;
/// `1` reads the one on disk (`--offline`); any other value, a non-UTF-8
/// one included, is refused by a step that fails naming it. A cold fetch
/// and check took 1.2 to 1.4 s here (2026-10-23), and `--offline` 1.5 s
/// (2026-11-17, mostly cargo's start); 60 s leaves room for a slow
/// network before the fetch is declared hung.
pub(super) fn deny_with(offline: Option<&std::ffi::OsStr>) -> Step {
    let args: &[&str] = match offline.map(|value| value.to_str()) {
        None => &["deny", "check"],
        Some(Some("1")) => &["deny", "--offline", "check"],
        Some(_) => return refused_deny(offline.unwrap_or_default()),
    };
    let mut step = Step::new(
        "deny",
        "cargo",
        args,
        "fix the dependency, or record a reasoned exception in deny.toml; if the advisory database could not be fetched (offline), connect and rerun `cargo xtask deny`: it is never skipped",
    );
    step.deadline = Some(std::time::Duration::from_secs(60));
    step
}

/// A step that prints why it refuses and exits 1, its fix naming the
/// value refused.
#[allow(
    clippy::unnecessary_debug_formatting,
    reason = "Debug quotes the value and escapes its control and non-UTF-8 bytes"
)]
pub(super) fn refused_deny(value: &std::ffi::OsStr) -> Step {
    let said = format!("{DENY_OFFLINE}={value:?} is neither unset nor 1");
    let fix = format!("{said}: unset it, or set it to 1 where the advisory database is bound");
    Step::new(
        "deny",
        "sh",
        &["-c", "printf '%s\\n' \"$1\" >&2; exit 1", "deny", &said],
        &fix,
    )
}
