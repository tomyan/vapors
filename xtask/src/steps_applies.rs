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
/// vapors-elements built without its `grid` feature.
pub const ELEMENTS_NO_GRID: &str = "elements without grid";
/// vapors-elements and the gui-bench app built with `e712-node-free` and
/// with `e712-diag`.
pub const E712_NODE_FREE: &str = "e712 node-free";

/// Every optional step, by the name `[ci.steps]` gives it, in `ci`'s
/// order: each is a check of files only some repositories have. A
/// tier's own run is never one (the host tier's tests are xtask's own, so
/// every copy has them); a tier may hold one besides, as the unit tier
/// holds `elements without grid`'s tests.
pub const OPTIONAL: [&str; 6] = [
    NIGHTLY,
    NIGHTLY_ISSUES,
    BROWSER_PROFILE,
    DENY_STARTER,
    ELEMENTS_NO_GRID,
    E712_NODE_FREE,
];

/// The files an optional step is checked for before it runs, from the
/// workspace root: the script it starts and what that script is a check
/// of (a step may read more). Every optional step has some.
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
        ELEMENTS_NO_GRID => &["crates/elements/Cargo.toml"],
        E712_NODE_FREE => &[
            "crates/elements/Cargo.toml",
            "crates/gui-bench-app/Cargo.toml",
        ],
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

/// What `[ci.steps]` says of each optional step.
#[derive(Debug, PartialEq, Eq)]
pub struct Applies {
    said: BTreeMap<&'static str, Said>,
}

/// One optional step's entry: its line, and the reason where it says
/// `none: <reason>`.
#[derive(Debug, PartialEq, Eq)]
struct Said {
    line: usize,
    none_because: Option<String>,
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
        let mut said = BTreeMap::new();
        for name in OPTIONAL {
            let value = config.get(&format!("{TABLE}.{name}")).ok_or_else(|| {
                format!(
                    "{FILE}: [{TABLE}] has no entry for \"{name}\"; fix: add `\"{name}\" = \"run\"`, or `\"{name}\" = \"none: <reason>\"` if this repository has nothing for it to check"
                )
            })?;
            let line = config.line_of(TABLE, name).unwrap_or(0);
            let none_because = none_because(value, name, line)?;
            said.insert(name, Said { line, none_because });
        }
        Ok(Self { said })
    }

    /// The steps of `listed` this repository runs, in order: every step
    /// that is not optional, and each optional one set to `run`. One set
    /// to `none` is printed with its reason, as `--except` prints a skip.
    ///
    /// # Errors
    ///
    /// [`Applies::agrees_with`]'s refusal, whichever steps are listed:
    /// before any step starts.
    pub fn select(&self, listed: Vec<Listed>, root: &Path) -> Result<Vec<Step>, String> {
        self.agrees_with(root)?;
        let mut steps = Vec::new();
        for Listed { optional, step } in listed {
            let Some(name) = optional else {
                steps.push(step);
                continue;
            };
            let said = self.said.get(name).ok_or_else(|| {
                format!("\"{name}\" is listed as optional but is not in steps_applies.rs OPTIONAL")
            })?;
            match &said.none_because {
                Some(reason) => println!("{}", none_line(name, reason, said.line)),
                None => steps.push(step),
            }
        }
        Ok(steps)
    }

    /// Every entry agrees with the files under `root`.
    ///
    /// # Errors
    ///
    /// A step set to `run` one of whose files is absent, or one set to
    /// `none` any of whose files is there, naming the line and the file:
    /// so no step quietly checks nothing, and none is left out of a
    /// repository that has what it checks, or its check with the subject
    /// deleted, or the subject with its check deleted.
    fn agrees_with(&self, root: &Path) -> Result<(), String> {
        for name in OPTIONAL {
            let said = self.said.get(name).ok_or_else(|| {
                format!("{FILE}: [{TABLE}] \"{name}\" was not read; fix: steps_applies.rs from_config reads every OPTIONAL step")
            })?;
            match said.none_because {
                Some(_) => nothing_to_check(name, said.line, root)?,
                None => present(name, said.line, root)?,
            }
        }
        Ok(())
    }
}

/// What a command prints for a step this repository does not run.
fn none_line(name: &str, reason: &str, line: usize) -> String {
    format!("none {name}: {reason} ({FILE}:{line})")
}

/// The reason in `none: <reason>`, or `None` for `run`. The fix text's
/// own placeholder is no reason.
fn none_because(value: &str, name: &str, line: usize) -> Result<Option<String>, String> {
    if value == "run" {
        return Ok(None);
    }
    match value.strip_prefix("none:").map(str::trim) {
        Some(reason) if !reason.is_empty() && reason != "<reason>" => Ok(Some(reason.to_owned())),
        _ => Err(format!(
            "{FILE}:{line}: [{TABLE}] \"{name}\" = \"{value}\" is neither `run` nor `none: <reason>`; fix: write `run`, or `none:` and why this repository has nothing for the step to check"
        )),
    }
}

/// Every file the step `name` is checked for is under `root`.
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

/// None of the files the step `name` is checked for is under `root`: a
/// repository with any of them has something for the step to check.
fn nothing_to_check(name: &str, line: usize, root: &Path) -> Result<(), String> {
    match prerequisites(name)
        .iter()
        .find(|file| root.join(file).is_file())
    {
        None => Ok(()),
        Some(file) => Err(format!(
            "{FILE}:{line}: [{TABLE}] \"{name}\" says none, but {file} is here; fix: write `\"{name}\" = \"run\"`"
        )),
    }
}

#[cfg(test)]
#[path = "steps_applies_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "steps_applies_refusal_tests.rs"]
mod refusal_tests;
