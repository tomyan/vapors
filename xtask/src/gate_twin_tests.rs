//! The gate's twin step: xtask against the configured sibling's.

use std::path::{Path, PathBuf};

use super::*;

/// `<scratch>/<repo>/xtask/src/main.rs` holding `main_rs`, or no xtask at
/// all, with a settings file whose `[files] max_lines` is 320.
fn checkout(scratch: &Path, repo: &str, main_rs: Option<&str>) -> PathBuf {
    let root = scratch.join(repo);
    std::fs::create_dir_all(&root).expect("root");
    settings(&root, "[files]\nmax_lines = \"320\"\n");
    if let Some(main_rs) = main_rs {
        std::fs::create_dir_all(root.join("xtask/src")).expect("dirs");
        std::fs::write(root.join("xtask/src/main.rs"), main_rs).expect("file");
    }
    root
}

#[test]
fn without_a_configured_twin_it_says_touche_checks_it() {
    // When
    let said = check(Path::new("."), None);

    // Then
    assert_eq!(
        said,
        Ok("twin: not checked here; touche checks its xtask against vapors at its pin".to_owned())
    );
}

#[test]
fn a_twin_with_the_same_xtask_passes_naming_it() {
    // Given
    let scratch = crate::scratch::dir("gate-twin-same");
    let here = checkout(&scratch, "touche", Some("fn main() {}"));
    let sibling = checkout(&scratch, "vapors", Some("fn main() {}"));

    // When
    let said = check(&here, Some(&sibling)).expect("the same");

    // Then
    assert!(said.starts_with("ok   twin"), "{said}");
}

#[test]
fn an_absent_twin_is_refused_naming_the_config_key() {
    // Given
    let scratch = crate::scratch::dir("gate-twin-absent");
    let here = checkout(&scratch, "touche", Some("fn main() {}"));
    let sibling = checkout(&scratch, "vapors", None);

    // When
    let refusal = check(&here, Some(&sibling)).expect_err("absent");

    // Then
    assert!(refusal.contains("[gate] twin"), "{refusal}");
    assert!(
        refusal.contains(&sibling.join("xtask").display().to_string()),
        "{refusal}"
    );
}

#[test]
fn a_twin_that_differs_is_refused_naming_the_file_and_the_fix() {
    // Given
    let scratch = crate::scratch::dir("gate-twin-differs");
    let here = checkout(&scratch, "touche", Some("fn main() {}"));
    let sibling = checkout(&scratch, "vapors", Some("fn main() { run() }"));

    // When
    let refusal = check(&here, Some(&sibling)).expect_err("differs");

    // Then
    assert!(refusal.contains("differs: src/main.rs"), "{refusal}");
    assert!(refusal.contains("fix: "), "{refusal}");
}

/// Write `root`'s settings file.
fn settings(root: &Path, text: &str) {
    std::fs::create_dir_all(root.join(".config")).expect("dir");
    std::fs::write(root.join(".config/factory.toml"), text).expect("settings");
}

/// touche's settings with `twin_max_lines` as given.
fn copy_settings(twin_max_lines: &str) -> String {
    format!(
        "[files]\nmax_lines = \"220\"\ntwin_max_lines = \"{twin_max_lines}\"\n[gate]\ntwin = \"../vapors\"\n"
    )
}

#[test]
fn a_copy_holding_xtask_to_the_twins_own_limit_passes() {
    // Given
    let scratch = crate::scratch::dir("gate-twin-limit-same");
    let here = checkout(&scratch, "touche", Some("fn main() {}"));
    let sibling = checkout(&scratch, "vapors", Some("fn main() {}"));
    settings(&here, &copy_settings("320"));

    // When
    let said = check(&here, Some(&sibling)).expect("the same");

    // Then
    assert!(said.starts_with("ok   twin"), "{said}");
}

#[test]
fn a_copy_holding_xtask_to_another_limit_is_refused_naming_both() {
    // Given: the copy would let its xtask files reach 400 lines
    let scratch = crate::scratch::dir("gate-twin-limit-differs");
    let here = checkout(&scratch, "touche", Some("fn main() {}"));
    let sibling = checkout(&scratch, "vapors", Some("fn main() {}"));
    settings(&here, &copy_settings("400"));

    // When
    let refusal = check(&here, Some(&sibling)).expect_err("differs");

    // Then
    assert!(
        refusal.contains("[files] twin_max_lines is 400, but"),
        "{refusal}"
    );
    assert!(
        refusal.contains("[files] max_lines 320; fix: "),
        "{refusal}"
    );
}

#[test]
fn the_limits_are_held_equal_from_the_twins_side_too() {
    // Given: vapors checks itself against a touche whose number is wrong
    let scratch = crate::scratch::dir("gate-twin-limit-other-side");
    let here = checkout(&scratch, "vapors", Some("fn main() {}"));
    let sibling = checkout(&scratch, "touche", Some("fn main() {}"));
    settings(&sibling, &copy_settings("400"));

    // When
    let refusal = check(&here, Some(&sibling)).expect_err("differs");

    // Then
    assert!(refusal.contains("twin_max_lines is 400"), "{refusal}");
}

#[test]
fn a_checkout_without_a_settings_file_is_refused_naming_it() {
    // Given
    let scratch = crate::scratch::dir("gate-twin-no-settings");
    let here = checkout(&scratch, "touche", Some("fn main() {}"));
    let sibling = checkout(&scratch, "vapors", Some("fn main() {}"));
    std::fs::remove_file(sibling.join(".config/factory.toml")).expect("removed");

    // When
    let refusal = check(&here, Some(&sibling)).expect_err("no settings");

    // Then
    assert!(refusal.contains("could not read"), "{refusal}");
    assert!(
        refusal.ends_with("the twin check reads [files] from both checkouts' settings: correct this one's as that says"),
        "{refusal}"
    );
    assert!(
        refusal.contains(&sibling.display().to_string()),
        "{refusal}"
    );
}
