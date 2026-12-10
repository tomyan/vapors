use super::*;

/// A lock with one entry before wasm-bindgen's and one after.
fn lock(version: &str) -> String {
    format!(
        "version = 4\n\n[[package]]\nname = \"wasm-bindgen-futures\"\nversion = \"0.4.79\"\n\n\
         [[package]]\nname = \"wasm-bindgen\"\nversion = \"{version}\"\nsource = \"registry\"\n\n\
         [[package]]\nname = \"web-sys\"\nversion = \"0.3.106\"\n"
    )
}

#[test]
fn a_lock_whose_wasm_bindgen_is_the_pinned_cli_version_agrees() {
    assert_eq!(agree(&lock("0.2.129"), "0.2.129"), Ok(()));
}

#[test]
fn a_lock_with_another_wasm_bindgen_is_refused_naming_both_and_the_fix() {
    // When
    let refused = agree(&lock("0.2.130"), "0.2.129").expect_err("another version");

    // Then
    assert!(
        refused.contains("Cargo.lock holds wasm-bindgen 0.2.130"),
        "{refused}"
    );
    assert!(
        refused.contains("pins wasm-bindgen-cli 0.2.129"),
        "{refused}"
    );
    assert!(
        refused.contains("set wasm-bindgen-cli in .config/tools.toml"),
        "{refused}"
    );
    assert!(
        refused
            .contains("restore a lock that holds 0.2.129: `git checkout <commit> -- Cargo.lock`"),
        "the fix that takes the lock back to the pin: {refused}"
    );
    assert!(
        refused.contains("helps only when the newest wasm-bindgen is 0.2.129"),
        "the four-crate update is not offered as a fix: {refused}"
    );
}

#[test]
fn only_the_crate_itself_is_compared_not_those_named_after_it() {
    // Given: wasm-bindgen-futures at 0.4.79 beside wasm-bindgen 0.2.129
    let text = lock("0.2.129");

    // When, Then
    assert_eq!(versions(&text), Ok(vec!["0.2.129"]));
}

#[test]
fn a_second_wasm_bindgen_of_another_version_is_refused() {
    // Given: two entries, as a lock holds two versions of one crate
    let text = format!("{}{}", lock("0.2.129"), lock("0.2.130"));

    // When
    let refused = agree(&text, "0.2.129").expect_err("the second differs");

    // Then
    assert!(refused.contains("wasm-bindgen 0.2.130"), "{refused}");
}

#[test]
fn a_first_wasm_bindgen_of_another_version_is_refused() {
    // Given: the differing entry before the agreeing one
    let text = format!("{}{}", lock("0.2.130"), lock("0.2.129"));

    // When
    let refused = agree(&text, "0.2.129").expect_err("the first differs");

    // Then
    assert!(refused.contains("wasm-bindgen 0.2.130"), "{refused}");
}

#[test]
fn a_name_line_spaced_unlike_cargo_writes_it_is_still_compared() {
    // Given
    let text = "[[package]]\nname=\"wasm-bindgen\"\nversion = \"0.2.130\"\n";

    // When
    let refused = agree(text, "0.2.129").expect_err("another version");

    // Then
    assert!(refused.contains("wasm-bindgen 0.2.130"), "{refused}");
}

#[test]
fn a_lock_without_wasm_bindgen_agrees() {
    assert_eq!(agree("version = 4\n", "0.2.129"), Ok(()));
}

#[test]
fn an_entry_with_no_version_line_is_refused_naming_the_line() {
    // Given: the name on line 2, something else on line 3
    let text = "[[package]]\nname = \"wasm-bindgen\"\nsource = \"registry\"\n";

    // When
    let refused = agree(text, "0.2.129").expect_err("no version line");

    // Then
    assert!(refused.contains("Cargo.lock:3:"), "{refused}");
}

#[test]
fn a_name_on_the_last_line_is_refused_naming_the_line_after() {
    // When
    let refused = agree("[[package]]\nname = \"wasm-bindgen\"", "0.2.129").expect_err("cut off");

    // Then
    assert!(refused.contains("Cargo.lock:3:"), "{refused}");
}

/// The checked-in lock agrees with the checked-in tools file.
#[test]
fn the_checked_in_lock_agrees_with_the_checked_in_tools_file() {
    // Given
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let read = |file: &str| std::fs::read_to_string(root.join(file)).expect(file);
    let pinned = crate::trunk_pins::pinned_in(&read(".config/tools.toml")).expect("pins");

    // When, Then
    assert_eq!(agree(&read("Cargo.lock"), &pinned.wasm_bindgen), Ok(()));
}
