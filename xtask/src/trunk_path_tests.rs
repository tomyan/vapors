use super::*;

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

#[test]
fn a_link_to_another_binary_is_replaced() {
    // Given: the link points at the binary of an earlier pin
    let scratch = tempfile::tempdir().expect("a scratch directory");
    let (old, new) = (scratch.path().join("old"), scratch.path().join("new"));
    let dir = scratch.path().join("tools");
    linked(&old, &dir).expect("linked to the old binary");

    // When
    linked(&new, &dir).expect("linked to the new binary");

    // Then
    assert_eq!(std::fs::read_link(dir.join(WASM_OPT)).expect("a link"), new);
    let left: Vec<_> = std::fs::read_dir(scratch.path()).expect("listed").collect();
    assert_eq!(left.len(), 1, "only the tools directory: {left:?}");
}

#[test]
fn another_tool_in_the_directory_is_refused_naming_it() {
    // Given: a wasm-bindgen that trunk would find before the pinned one
    let scratch = tempfile::tempdir().expect("a scratch directory");
    std::fs::write(scratch.path().join("wasm-bindgen"), "other").expect("the other tool");

    // When
    let refused = linked(Path::new("/pinned/wasm-opt"), scratch.path()).expect_err("a stranger");

    // Then
    assert!(refused.contains("holds wasm-bindgen"), "{refused}");
    assert!(refused.contains("fix: delete it"), "{refused}");
}

#[test]
fn with_no_path_the_tools_directory_is_the_whole_path() {
    // When
    let path = path_with(Path::new("/pinned"), None).expect("a path");

    // Then: no empty entry, which would mean the current directory
    assert_eq!(path, OsString::from("/pinned"));
}
