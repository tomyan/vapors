//! `[ci.steps]`: each repository's exact steps from its config, and the
//! refusals.

use super::*;
use crate::config::Config;
use crate::steps::{ci_with, deny_steps, lint_steps};

/// touche's shape: the host tier runs, the other four have nothing to
/// check there.
const TOUCHE: &str = "[web]\npackage = \"touche-web\"\n[ci.steps]\n\"nightly\" = \"none: no nightly scaling runner\"\n\"nightly issues\" = \"none: no nightly scaling runner\"\n\"browser profile\" = \"none: no scripts/browser.sh\"\n\"deny starter\" = \"none: no skill starter\"\n\"host\" = \"run\"\n";

/// vapors' shape: every optional step runs.
const VAPORS: &str = "[ci.steps]\n\"nightly\" = \"run\"\n\"nightly issues\" = \"run\"\n\"browser profile\" = \"run\"\n\"deny starter\" = \"run\"\n\"host\" = \"run\"\n";

/// A root holding every file an optional step reads, each empty.
fn root_with_every_file(name: &str) -> crate::scratch::Scratch {
    let root = crate::scratch::dir(name);
    for file in OPTIONAL.iter().flat_map(|step| prerequisites(step)) {
        let path = root.join(file);
        std::fs::create_dir_all(path.parent().expect("a parent")).expect("dir");
        std::fs::write(path, "").expect("file");
    }
    root
}

fn applies(text: &str) -> Result<Applies, String> {
    Applies::from_config(&Config::parse(text).expect("parses"))
}

/// The names `applies` selects from `listed`, at `root`.
fn names(applies: &Applies, listed: Vec<Listed>, root: &Path) -> Vec<String> {
    let steps = applies
        .select(listed, root)
        .unwrap_or_else(|why| panic!("{why}"));
    steps.into_iter().map(|step| step.name).collect()
}

/// This repository's settings and root (the tests run in `xtask/`):
/// vapors' here, touche's in touche's copy.
fn checked_in() -> (Applies, std::path::PathBuf) {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let config = Config::load_from(&root).expect("loads");
    (Applies::from_config(&config).expect("set"), root)
}

#[test]
fn a_config_of_vapors_shape_runs_the_seventeen_ci_steps_in_order() {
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
            "wasm",
            "wasm release",
            "unit",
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

    // Then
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
            "clippy"
        ]
    );
    assert_eq!(deny, ["deny", "deny starter"]);
}

#[test]
fn the_checked_in_settings_select_ci_lint_and_deny_without_a_refusal() {
    // Given
    let (applies, root) = checked_in();

    // When / Then: every file a step set to run reads is here
    for listed in [ci_with("web", None), lint_steps(), deny_steps(None)] {
        assert_eq!(applies.select(listed, &root).err(), None);
    }
}

#[test]
fn the_checked_in_settings_say_none_of_no_step_whose_files_are_all_here() {
    // Given
    let (applies, root) = checked_in();

    // When: the steps set to none though this repository has their files
    let wrongly_none: Vec<&str> = OPTIONAL
        .into_iter()
        .filter(|name| applies.run_at[name].is_none())
        .filter(|name| !prerequisites(name).is_empty())
        .filter(|name| prerequisites(name).iter().all(|f| root.join(f).is_file()))
        .collect();

    // Then
    assert_eq!(wrongly_none, [] as [&str; 0]);
}

#[test]
fn a_config_of_touches_shape_runs_the_twelve_and_the_host_tier() {
    // Given: a root with none of vapors' scripts or starter
    let root = crate::scratch::dir("applies-touche");
    let applies = applies(TOUCHE).expect("set");

    // When
    let ci = names(&applies, ci_with("touche-web", None), &root);
    let lint = names(&applies, lint_steps(), &root);
    let deny = names(&applies, deny_steps(None), &root);

    // Then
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
fn every_optional_step_is_listed_in_ci_and_nothing_else_is_optional() {
    // When
    let listed: Vec<&str> = ci_with("web", None)
        .iter()
        .filter_map(|listed| listed.optional)
        .collect();

    // Then
    assert_eq!(listed, OPTIONAL);
}

#[test]
fn an_optional_step_with_no_entry_is_refused_naming_it() {
    // Given: touche's settings without the host line
    let text = TOUCHE.replace("\"host\" = \"run\"\n", "");

    // When
    let refusal = applies(&text).expect_err("refused");

    // Then
    assert!(
        refusal.starts_with(".config/factory.toml: [ci.steps] has no entry for \"host\"; fix: "),
        "{refusal}"
    );
}

#[test]
fn no_ci_steps_table_at_all_is_refused_too() {
    let refusal = applies("[web]\npackage = \"p\"\n").expect_err("refused");
    assert!(refusal.contains("no entry for \"nightly\""), "{refusal}");
}

#[test]
fn a_value_that_is_neither_run_nor_none_with_a_reason_is_refused_at_its_line() {
    for value in ["yes", "none", "none:", "none:  ", "Run", "skip: no need"] {
        // Given: line 8 holds the host entry
        let text = TOUCHE.replace("\"host\" = \"run\"", &format!("\"host\" = \"{value}\""));

        // When
        let refusal = applies(&text).expect_err(value);

        // Then
        assert!(
            refusal.starts_with(".config/factory.toml:8: [ci.steps] \"host\" = "),
            "{value}: {refusal}"
        );
    }
}

#[test]
fn a_name_that_is_no_optional_step_is_refused_when_the_file_is_read() {
    for name in ["hosts", "fmt", "gpu"] {
        // Given
        let text = format!("{TOUCHE}\"{name}\" = \"run\"\n");
        let config = Config::parse(&text).expect("parses");

        // When
        let refusal = crate::config_schema::check_known(&config)
            .expect_err(name)
            .to_string();

        // Then
        assert!(
            refusal.starts_with(&format!(
                ".config/factory.toml:9: ci.steps.{name} is not a key"
            )),
            "{refusal}"
        );
        assert!(refusal.contains("deny starter, host"), "{refusal}");
    }
}

#[test]
fn a_step_set_to_run_whose_file_is_absent_is_refused_before_any_step() {
    // Given: vapors' settings in a root without one of the issues check's files
    let root = root_with_every_file("applies-absent");
    std::fs::remove_file(root.join("scripts/fixtures/nightly-scaling.log")).expect("removed");
    let applies = applies(VAPORS).expect("set");

    // When
    let refusal = applies.select(lint_steps(), &root).err().expect("refused");

    // Then: line 3 holds the entry
    assert_eq!(
        refusal,
        ".config/factory.toml:3: [ci.steps] \"nightly issues\" = \"run\", but scripts/fixtures/nightly-scaling.log is absent; fix: restore it, or write `none: <reason>` if this repository has nothing for the step to check"
    );
}
