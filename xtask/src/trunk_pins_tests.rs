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
fn a_trunk_file_that_is_not_there_is_refused_naming_the_fix() {
    // Given
    let scratch = tempfile::tempdir().expect("a scratch directory");

    // When
    let refused = check_file(&scratch.path().join(TRUNK_FILE), &pinned()).expect_err("no file");

    // Then
    assert!(
        refused.contains("fix: add it with [build] offline = true"),
        "{refused}"
    );
}

#[test]
fn trunk_is_told_offline_and_both_versions_whatever_its_environment_holds() {
    // When
    let env = env_pins(&pinned());

    // Then
    assert_eq!(
        env,
        [
            ("TRUNK_OFFLINE", "true".to_owned()),
            ("TRUNK_TOOLS_WASM_BINDGEN", "0.2.1".to_owned()),
            ("TRUNK_TOOLS_WASM_OPT", "version_9".to_owned()),
        ]
    );
}

#[test]
fn the_trunk_command_gets_the_path_the_three_variables_and_no_trunk_config() {
    // Given: a command that inherits a TRUNK_CONFIG and sets its own offline
    let mut command = Command::new("trunk");
    command.env("TRUNK_OFFLINE", "false");

    // When
    pin(&mut command, &pinned(), "/pinned:/usr/bin".into());

    // Then
    let set = |name: &str| {
        let found = command.get_envs().find(|(key, _)| *key == name);
        found.map(|(_, value)| value.map(|v| v.to_string_lossy().into_owned()))
    };
    assert_eq!(set("PATH"), Some(Some("/pinned:/usr/bin".to_owned())));
    assert_eq!(set("TRUNK_OFFLINE"), Some(Some("true".to_owned())));
    assert_eq!(
        set("TRUNK_TOOLS_WASM_BINDGEN"),
        Some(Some("0.2.1".to_owned()))
    );
    assert_eq!(
        set("TRUNK_TOOLS_WASM_OPT"),
        Some(Some("version_9".to_owned()))
    );
    assert_eq!(set("TRUNK_CONFIG"), Some(None), "removed, not inherited");
}

/// Every pin here is trunk's behaviour at one version. A change of
/// trunk's version stops at this test until the checks are repeated.
#[test]
fn the_pinned_trunk_is_the_version_the_pins_were_proven_with() {
    // Given
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let text = std::fs::read_to_string(root.join(".config/tools.toml")).expect("the tools file");
    let tools = crate::tools::parse(&text).expect("valid");

    // When
    let trunk = tools.iter().find(|tool| tool.crate_name == "trunk");

    // Then
    assert_eq!(
        trunk.map(|tool| tool.version.as_str()),
        Some(TRUNK_PROVEN),
        "trunk's version changed, and the web build's pins rest on trunk {TRUNK_PROVEN}'s \
         behaviour; fix: repeat the checks under \"When trunk's version changes\" in \
         docs/web.md, then set TRUNK_PROVEN in xtask/src/trunk_pins.rs to the new version"
    );
}
