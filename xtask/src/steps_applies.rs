//! `[ci.steps]`: which of the optional steps run in this repository.
//!
//! The xtask code is the same in vapors and touche; some steps check
//! what only one of them has (the nightly scaling runner's scripts, the
//! skill starter's lock). Each repository's `.config/factory.toml` names
//! every optional step as `"run"` or `"none: <reason>"`. A step with no
//! entry is refused, so a step added here is decided in each repository
//! and never left out by saying nothing. The other steps are not
//! configurable: no setting drops one.

use std::collections::BTreeMap;
use std::path::Path;

use super::Step;
use super::starter::{STARTER_DENY, STARTER_MANIFEST};
use crate::config::Config;

const FILE: &str = ".config/factory.toml";
const TABLE: &str = "ci.steps";

/// The nightly scaling runner's guards.
pub const NIGHTLY: &str = "nightly";
/// The nightly scaling runner's issues and run markers.
pub const NIGHTLY_ISSUES: &str = "nightly issues";
/// The page checks' browser profiles.
pub const BROWSER_PROFILE: &str = "browser profile";
/// The skill starter's lock, for advisories.
pub const DENY_STARTER: &str = "deny starter";
/// The host tier.
pub const HOST: &str = "host";

/// Every optional step, by the name `[ci.steps]` gives it.
pub const OPTIONAL: [&str; 5] = [NIGHTLY, NIGHTLY_ISSUES, BROWSER_PROFILE, DENY_STARTER, HOST];

/// The files an optional step reads, from the workspace root. The host
/// tier needs bwrap able to make a user namespace, which its tests find
/// out; nextest fails a tier that selects no test.
fn prerequisites(name: &str) -> &'static [&'static str] {
    match name {
        NIGHTLY => &[
            "scripts/nightly-scaling-check.sh",
            "scripts/nightly-scaling.sh",
        ],
        NIGHTLY_ISSUES => &[
            "scripts/nightly-scaling-issues-check.sh",
            "scripts/nightly-scaling-issues.sh",
            "scripts/fixtures/nightly-scaling.log",
        ],
        BROWSER_PROFILE => &["scripts/browser-profile-check.sh", "scripts/browser.sh"],
        DENY_STARTER => &[STARTER_MANIFEST, STARTER_DENY],
        _ => &[],
    }
}

/// A step in a command's list: one every repository runs, or an
/// optional one by its `[ci.steps]` name.
pub struct Listed {
    /// Its `[ci.steps]` name, when optional.
    pub optional: Option<&'static str>,
    /// The step.
    pub step: Step,
}

impl From<Step> for Listed {
    /// A step every repository runs.
    fn from(step: Step) -> Self {
        Self {
            optional: None,
            step,
        }
    }
}

/// `step` as the optional step `[ci.steps]` calls `name`.
pub fn optional(name: &'static str, step: Step) -> Listed {
    Listed {
        optional: Some(name),
        step,
    }
}

/// What `[ci.steps]` says of each optional step: the line that says
/// `run`, or `None` where it says `none: <reason>`.
#[derive(Debug, PartialEq, Eq)]
pub struct Applies {
    run_at: BTreeMap<&'static str, Option<usize>>,
}

impl Applies {
    /// Read `[ci.steps]` from the workspace root.
    ///
    /// # Errors
    ///
    /// The settings file's refusal, or [`Applies::from_config`]'s.
    pub fn load() -> Result<Self, String> {
        Self::from_config(&Config::load().map_err(|e| e.to_string())?)
    }

    /// Read `[ci.steps]`.
    ///
    /// # Errors
    ///
    /// An optional step with no entry, naming it; a value that is neither
    /// `run` nor `none: <reason>`, at its line. A name that is no optional
    /// step is refused when the file is loaded (`config_schema`).
    pub fn from_config(config: &Config) -> Result<Self, String> {
        let mut run_at = BTreeMap::new();
        for name in OPTIONAL {
            let value = config.get(&format!("{TABLE}.{name}")).ok_or_else(|| {
                format!(
                    "{FILE}: [{TABLE}] has no entry for \"{name}\"; fix: add `\"{name}\" = \"run\"`, or `\"{name}\" = \"none: <reason>\"` if this repository has nothing for it to check"
                )
            })?;
            let line = config.line_of(TABLE, name).unwrap_or(0);
            run_at.insert(name, runs(value, name, line)?.then_some(line));
        }
        Ok(Self { run_at })
    }

    /// The steps of `listed` this repository runs, in order: every step
    /// that is not optional, and each optional one set to `run`.
    ///
    /// # Errors
    ///
    /// A step set to `run` one of whose files is absent under `root`,
    /// naming the line and the file: before any step starts, so it is
    /// never a step that quietly checks nothing.
    pub fn select(&self, listed: Vec<Listed>, root: &Path) -> Result<Vec<Step>, String> {
        let mut steps = Vec::new();
        for Listed { optional, step } in listed {
            let Some(name) = optional else {
                steps.push(step);
                continue;
            };
            let run_at = self.run_at.get(name).ok_or_else(|| {
                format!("\"{name}\" is listed as optional but is not in steps_applies.rs OPTIONAL")
            })?;
            if let Some(line) = run_at {
                present(name, *line, root)?;
                steps.push(step);
            }
        }
        Ok(steps)
    }
}

/// Whether `value` says the step runs.
fn runs(value: &str, name: &str, line: usize) -> Result<bool, String> {
    if value == "run" {
        return Ok(true);
    }
    match value.strip_prefix("none:").map(str::trim) {
        Some(reason) if !reason.is_empty() => Ok(false),
        _ => Err(format!(
            "{FILE}:{line}: [{TABLE}] \"{name}\" = \"{value}\" is neither `run` nor `none: <reason>`; fix: write one of them"
        )),
    }
}

/// Every file the step `name` reads is under `root`.
fn present(name: &str, line: usize, root: &Path) -> Result<(), String> {
    match prerequisites(name)
        .iter()
        .find(|file| !root.join(file).is_file())
    {
        None => Ok(()),
        Some(file) => Err(format!(
            "{FILE}:{line}: [{TABLE}] \"{name}\" = \"run\", but {file} is absent; fix: restore it, or write `none: <reason>` if this repository has nothing for the step to check"
        )),
    }
}

#[cfg(test)]
#[path = "steps_applies_tests.rs"]
mod tests;
