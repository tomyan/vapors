use super::*;

const TRUNK: &str = "# a comment\n[build]\noffline = true\n\n[tools]\nwasm_bindgen = \"0.2.1\"\nwasm_opt = \"version_9\"\n";

fn pinned() -> Pinned {
    Pinned {
        wasm_bindgen: "0.2.1".into(),
        wasm_opt: "version_9".into(),
    }
}

#[test]
fn a_trunk_file_offline_with_both_pinned_versions_agrees() {
    assert_eq!(agree(TRUNK, &pinned()), Ok(()));
}

#[test]
fn a_trunk_file_that_is_not_offline_is_refused_naming_the_setting() {
    for text in [
        TRUNK.replace("offline = true", "offline = false"),
        TRUNK.replace("offline = true\n", ""),
    ] {
        // When
        let refused = agree(&text, &pinned()).expect_err("not offline");

        // Then
        assert!(refused.contains("[build] offline"), "{refused}");
        assert!(refused.contains("fix: write `offline = true`"), "{refused}");
    }
}

#[test]
fn a_tool_version_other_than_the_pinned_one_is_refused_naming_both() {
    // Given
    let text = TRUNK.replace("0.2.1", "0.2.2");

    // When
    let refused = agree(&text, &pinned()).expect_err("another wasm-bindgen");

    // Then
    assert!(
        refused.contains("wasm_bindgen is \"0.2.2\", not \"0.2.1\""),
        "{refused}"
    );
}

#[test]
fn a_tool_with_no_required_version_is_refused() {
    // Given: trunk would take any wasm-opt on PATH
    let text = TRUNK.replace("wasm_opt = \"version_9\"\n", "");

    // When
    let refused = agree(&text, &pinned()).expect_err("no wasm-opt version");

    // Then
    assert!(refused.contains("wasm_opt is nothing"), "{refused}");
}

#[test]
fn a_setting_under_another_table_does_not_count() {
    // Given: offline written under [tools], where trunk does not read it
    let text =
        "[build]\n[tools]\noffline = true\nwasm_bindgen = \"0.2.1\"\nwasm_opt = \"version_9\"\n";

    // When
    let refused = agree(text, &pinned()).expect_err("offline is not under [build]");

    // Then
    assert!(refused.contains("[build] offline is nothing"), "{refused}");
}

#[test]
fn the_pinned_versions_are_read_from_the_tools_file() {
    // Given
    let tools = "[tools]\nwasm-bindgen-cli = \"0.2.1\"\n\n[binaries]\nwasm-bindgen-cli = \"wasm-bindgen\"\n\n[downloads]\nwasm-opt.version = \"version_9\"\nwasm-opt.url = \"https://example.org/b.tar.gz\"\nwasm-opt.sha256 = \"a71fb43143d0964f82417178fa56d8f6ee4b33f49ddde4b2263d97404fdfbbc4\"\nwasm-opt.member = \"b/bin/wasm-opt\"\nwasm-opt.binary_sha256 = \"4b39efe44e995bfb1a19517079046490ccc9b4e9907bf924ec46bef3197be56b\"\n";

    // When, Then
    assert_eq!(pinned_in(tools), Ok(pinned()));
}

#[test]
fn a_tools_file_without_wasm_opt_is_refused_naming_the_fix() {
    // When
    let refused = pinned_in("[tools]\nwasm-bindgen-cli = \"0.2.1\"\n").expect_err("no wasm-opt");

    // Then
    assert!(
        refused.contains("pins no wasm-opt under [downloads]; fix: add it"),
        "{refused}"
    );
}

/// The checked-in Trunk file of this repository's web package agrees
/// with the checked-in tools file. A copy of xtask in a repository
/// without `crates/web-demo` has no such file to hold here; `apply`
/// holds its web package's file on every `cargo xtask web`.
#[test]
fn the_checked_in_trunk_file_agrees_with_the_checked_in_tools_file() {
    // Given
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let package = root.join("crates/web-demo");
    if !package.join("Cargo.toml").is_file() {
        return;
    }
    let tools = std::fs::read_to_string(root.join(".config/tools.toml")).expect("the tools file");

    // When
    let checked = check_file(&package.join(TRUNK_FILE), &pinned_in(&tools).expect("pins"));

    // Then
    assert_eq!(checked, Ok(()));
}

#[test]
fn the_link_is_named_wasm_opt_and_replaces_what_was_there() {
    // Given: a stale entry where the link goes
    let scratch = tempfile::tempdir().expect("a scratch directory");
    let binary = scratch.path().join("wasm-opt-version_9");
    std::fs::write(&binary, "binary").expect("the binary");
    let dir = scratch.path().join("tools");
    std::fs::create_dir_all(&dir).expect("the directory");
    std::fs::write(dir.join(WASM_OPT), "stale").expect("the stale entry");

    // When: linked twice, the second finding the link in place
    linked(&binary, &dir).expect("linked");
    let returned = linked(&binary, &dir).expect("linked again");

    // Then
    assert_eq!(returned, dir);
    assert_eq!(
        std::fs::read_link(dir.join(WASM_OPT)).expect("a link"),
        binary
    );
}

#[test]
fn the_tools_directory_comes_first_on_the_path() {
    // When
    let path = path_with(Path::new("/pinned"), Some("/usr/bin:/bin".into())).expect("a path");

    // Then
    assert_eq!(path, OsString::from("/pinned:/usr/bin:/bin"));
}
