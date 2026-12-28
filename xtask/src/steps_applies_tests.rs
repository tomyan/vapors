//! `[ci.steps]`: each repository's exact steps from its settings.

use super::*;
use crate::config::Config;
use crate::steps::{ci_with, deny_steps, lint_steps, unit_steps};

/// touche's shape: none of the five has anything to check there.
pub(super) const TOUCHE: &str = "[web]\npackage = \"touche-web\"\n[ci.steps]\n\"nightly\" = \"none: no nightly scaling runner\"\n\"nightly issues\" = \"none: no nightly scaling runner\"\n\"browser profile\" = \"none: no scripts/browser.sh\"\n\"deny starter\" = \"none: no skill starter\"\n\"elements without grid\" = \"none: no vapors-elements crate\"\n\"e712 node-free\" = \"none: no vapors-elements crate\"\n";

/// vapors' shape: every optional step runs.
pub(super) const VAPORS: &str = "[ci.steps]\n\"nightly\" = \"run\"\n\"nightly issues\" = \"run\"\n\"browser profile\" = \"run\"\n\"deny starter\" = \"run\"\n\"elements without grid\" = \"run\"\n\"e712 node-free\" = \"run\"\n";

/// A root holding every file an optional step is checked for, each empty.
pub(super) fn root_with_every_file(name: &str) -> crate::scratch::Scratch {
    let root = crate::scratch::dir(name);
    for file in OPTIONAL.iter().flat_map(|step| prerequisites(step)) {
        let path = root.join(file);
        std::fs::create_dir_all(path.parent().expect("a parent")).expect("dir");
        std::fs::write(path, "").expect("file");
    }
    root
}

pub(super) fn applies(text: &str) -> Result<Applies, String> {
    Applies::from_config(&Config::parse(text).expect("parses"))
}

/// The names `applies` selects from `listed`, at `root`.
fn names(applies: &Applies, listed: Vec<Listed>, root: &Path) -> Vec<String> {
    let steps = applies
        .select(listed, root)
        .unwrap_or_else(|why| panic!("{why}"));
    steps.into_iter().map(|step| step.name).collect()
}

/// This repository's settings and root: vapors' here, touche's in
/// touche's copy.
fn checked_in() -> (Applies, std::path::PathBuf) {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let config = Config::load_from(&root).expect("loads");
    (Applies::from_config(&config).expect("set"), root)
}

#[test]
fn a_config_of_vapors_shape_runs_every_ci_step_in_order() {
    // Given
    let root = root_with_every_file("applies-vapors-ci");
    let applies = applies(VAPORS).expect("set");

    // When
    let names = names(&applies, ci_with("vapors-web-demo", None), &root);

    // Then
    assert_eq!(
        names,
        [
            "tools",
            "fmt",
            "files",
            "layers",
            "builds",
            "imports",
            "nightly",
            "nightly issues",
            "browser profile",
            "deny",
            "deny starter",
            "clippy",
            "elements without grid",
            "e712 node-free",
            "e712 node-free diagnostics",
            "wasm",
            "wasm release",
            "unit",
            "elements without grid tests",
            "elements without grid: grid_off",
            "e712 node-free tests",
            "host",
            "gpu"
        ]
    );
}

#[test]
fn a_config_of_vapors_shape_runs_every_lint_and_deny_step() {
    // Given
    let root = root_with_every_file("applies-vapors-lint");
    let applies = applies(VAPORS).expect("set");

    // When
    let lint = names(&applies, lint_steps(), &root);
    let deny = names(&applies, deny_steps(None), &root);
    let unit = names(&applies, unit_steps(), &root);

    // Then
    assert_eq!(
        unit,
        [
            "unit",
            "elements without grid tests",
            "elements without grid: grid_off",
            "e712 node-free tests"
        ]
    );
    assert_eq!(
        lint,
        [
            "fmt",
            "files",
            "layers",
            "builds",
            "imports",
            "nightly",
            "nightly issues",
            "browser profile",
            "clippy",
            "elements without grid",
            "e712 node-free",
            "e712 node-free diagnostics"
        ]
    );
    assert_eq!(deny, ["deny", "deny starter"]);
}

#[test]
fn a_config_of_touches_shape_runs_the_thirteen_every_repository_runs() {
    // Given: a root with none of vapors' scripts or starter
    let root = crate::scratch::dir("applies-touche");
    let applies = applies(TOUCHE).expect("set");

    // When
    let ci = names(&applies, ci_with("touche-web", None), &root);
    let lint = names(&applies, lint_steps(), &root);
    let deny = names(&applies, deny_steps(None), &root);
    let unit = names(&applies, unit_steps(), &root);

    // Then
    assert_eq!(unit, ["unit"]);
    assert_eq!(
        ci,
        [
            "tools",
            "fmt",
            "files",
            "layers",
            "builds",
            "imports",
            "deny",
            "clippy",
            "wasm",
            "wasm release",
            "unit",
            "host",
            "gpu"
        ]
    );
    assert_eq!(
        lint,
        ["fmt", "files", "layers", "builds", "imports", "clippy"]
    );
    assert_eq!(deny, ["deny"]);
}

#[test]
fn the_checked_in_settings_select_ci_lint_and_deny_without_a_refusal() {
    // Given
    let (applies, root) = checked_in();

    // When / Then: each step set to run has its files, and one set to
    // none has none of them
    for listed in [
        ci_with("web", None),
        lint_steps(),
        deny_steps(None),
        unit_steps(),
    ] {
        assert_eq!(applies.select(listed, &root).err(), None);
    }
}

#[test]
fn every_optional_step_is_listed_in_ci_and_nothing_else_is_optional() {
    // When
    let mut listed: Vec<&str> = ci_with("web", None)
        .iter()
        .filter_map(|listed| listed.optional)
        .collect();

    // Then: "elements without grid" names three steps (the lint, the
    // tests, and grid_off's run alone), "e712 node-free" three (the
    // lint of each configuration and the tests); every other optional
    // step names one
    let named = |step: &str| listed.iter().filter(|name| **name == step).count();
    assert_eq!(named(ELEMENTS_NO_GRID), 3, "{listed:?}");
    assert_eq!(named(E712_NODE_FREE), 3, "{listed:?}");
    let mut seen = Vec::new();
    listed.retain(|name| {
        !seen.contains(name) && {
            seen.push(*name);
            true
        }
    });
    assert_eq!(listed, OPTIONAL);
}

#[test]
fn every_optional_step_is_checked_for_a_file_and_for_the_script_it_starts() {
    for Listed { optional, step } in ci_with("web", None) {
        let Some(name) = optional else { continue };

        // When
        let files = prerequisites(name);

        // Then: the script, or for cargo deny the manifest and config it is given
        assert!(!files.is_empty(), "{name}");
        for path in paths_given(&step) {
            assert!(files.contains(&path), "{name}: {path}");
        }
    }
}

/// The words of `step`'s command line that are paths: those holding a
/// slash, but a nextest filter after `-E`, whose regexes hold slashes,
/// and a feature list after `--features`, whose `package/feature` names
/// do.
fn paths_given(step: &Step) -> Vec<&str> {
    let words: Vec<&str> = std::iter::once(&step.program)
        .chain(&step.args)
        .map(String::as_str)
        .collect();
    let after_filter_flag = |at: usize| at > 0 && ["-E", "--features"].contains(&words[at - 1]);
    (0..words.len())
        .filter(|&at| words[at].contains('/') && !after_filter_flag(at))
        .map(|at| words[at])
        .collect()
}

#[test]
fn a_step_left_out_is_said_with_its_reason_and_where_it_is_written() {
    assert_eq!(
        none_line("nightly", "no nightly scaling runner", 4),
        "none nightly: no nightly scaling runner (.config/factory.toml:4)"
    );
}
