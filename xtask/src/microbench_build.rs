//! The two `vapors-microbench` binaries `cargo xtask microbench`
//! compares (`microbench.rs`): the revisions, the base's worktree, and the
//! judged build of each.

use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Duration;

use crate::report::Reporter;
use crate::steps::Step;
use crate::{ci, gate};

/// The judged build of vapors-microbench took 211 s into the base's empty
/// target and 94 s in the tree after a change to vapors-elements
/// (2026-12-18, sccache holding the dependencies); 30 minutes is as
/// `scaling` allows, for a build with an empty cache.
const BUILD_DEADLINE: Duration = Duration::from_mins(30);
/// The base's worktree, reused between runs, under the home directory's
/// `.cache` as every worktree's target is (CLAUDE.md, "Builds").
// Relaxed guard: one path for every run and no lock, so two runs at once
// would build and run each other's base (docs/perf/microbench.md says to
// run one at a time). A lock held for the whole run would retire this.
const BASE_WORKTREE: &str = ".cache/xtask-microbench-base";

/// The base's and the tree's binaries, built: `[("base", ..), ("tree", ..)]`.
///
/// # Errors
/// The base worktree cannot be made or has changes, or a build fails.
pub fn built(base: &str, reporter: &Reporter) -> Result<[(&'static str, PathBuf); 2], String> {
    let base_dir = base_worktree(base)?;
    if ci::run(&builds(&base_dir), reporter) != ExitCode::SUCCESS {
        return Err("a build failed (above); fix it and rerun `cargo xtask microbench`".into());
    }
    Ok([("base", base_exe(&base_dir)), ("tree", tree_exe())])
}

/// The base and tree revisions: the tree is HEAD, clean.
///
/// # Errors
/// The tree has changes, or a revision does not resolve.
pub fn revisions(base: Option<&str>) -> Result<(String, String), String> {
    let head = gate::git(".", &["rev-parse", "HEAD"])?;
    let tree = clean_revision(head.trim(), &gate::git(".", &["status", "--porcelain"])?)?;
    let base = match base {
        Some(given) => gate::git(
            ".",
            &["rev-parse", "--verify", &format!("{given}^{{commit}}")],
        )
        .map_err(|why| {
            format!("--base {given} names no commit ({why}); fix: give a commit, tag or branch")
        })?,
        None => gate::git(".", &["merge-base", "HEAD", "origin/main"]).map_err(|why| {
            format!(
                "no merge-base with origin/main ({why}); fix: `git fetch origin`, or give --base"
            )
        })?,
    };
    Ok((base.trim().to_owned(), tree))
}

/// The base's worktree at `base`: made when missing, else checked out
/// there, refused when it has changes.
fn base_worktree(base: &str) -> Result<PathBuf, String> {
    let home = std::env::var("HOME").map_err(|e| format!("HOME: {e}"))?;
    let dir = Path::new(&home).join(BASE_WORKTREE);
    let shown = dir.display().to_string();
    if !dir.exists() {
        gate::git(".", &["worktree", "add", "--detach", &shown, base]).map_err(|why| {
            format!(
                "the base worktree {shown} could not be made ({why}); fix: if git says it is \
                 already registered, `git worktree prune`, then rerun `cargo xtask microbench`"
            )
        })?;
        return Ok(dir);
    }
    let changes = gate::git(&shown, &["status", "--porcelain"])?;
    if !changes.trim().is_empty() {
        return Err(format!(
            "the base worktree {shown} has changes, which would build into the base; fix: \
             look at them (`git -C {shown} status`), then put them away (`git -C {shown} \
             checkout -- .` for changed files, delete untracked ones by name) and rerun"
        ));
    }
    gate::git(&shown, &["checkout", "--detach", base])?;
    Ok(dir)
}

/// The judged build of `vapors-microbench` in the tree and at the base.
fn builds(base_dir: &Path) -> Vec<Step> {
    let args = [
        "build",
        "--profile",
        "judged",
        "-p",
        "vapors-perf",
        "--bin",
        "vapors-microbench",
    ];
    let mut tree = Step::new("build tree", "cargo", &args, "fix the build error above");
    tree.deadline = Some(BUILD_DEADLINE);
    let mut base = Step::new(
        "build base",
        "cargo",
        &args,
        "fix the base's build, or give another --base",
    );
    base.dir = Some(base_dir.display().to_string());
    base.env.push((
        "CARGO_TARGET_DIR".into(),
        base_target(base_dir).display().to_string(),
    ));
    base.deadline = Some(BUILD_DEADLINE);
    vec![tree, base]
}

fn base_target(base_dir: &Path) -> PathBuf {
    base_dir.join("target")
}

fn base_exe(base_dir: &Path) -> PathBuf {
    base_target(base_dir).join("judged/vapors-microbench")
}

/// The tree's binary, where its build put it: `CARGO_TARGET_DIR` or
/// `target`.
fn tree_exe() -> PathBuf {
    let target = std::env::var_os("CARGO_TARGET_DIR")
        .filter(|dir| !dir.is_empty())
        .map_or_else(|| PathBuf::from("target"), PathBuf::from);
    target.join("judged/vapors-microbench")
}

/// `sha` when `changes` (`git status --porcelain`) is empty: the tree
/// side must be a commit, so a verdict names what it measured.
fn clean_revision(sha: &str, changes: &str) -> Result<String, String> {
    if changes.trim().is_empty() {
        return Ok(sha.to_owned());
    }
    Err(format!(
        "the tree at {sha} has changes, and the microbench compares only commits; fix: commit \
         them, then rerun `cargo xtask microbench`"
    ))
}

#[cfg(test)]
#[path = "microbench_build_tests.rs"]
mod tests;
