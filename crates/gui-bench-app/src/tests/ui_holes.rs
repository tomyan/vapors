//! The dashboard's order row and message card, as generated (E544):
//! every text hole of theirs is a plain name, so each gets the
//! `Document` check and the sealed check. On `Document` rustc takes the
//! set-once path for `String` values; `hole_rows.rs` runs that path on
//! its own pages, not on these two components. Both are instanceable
//! (E712), so each hole is checked twice: by the instance hand-over,
//! then by the node-by-node code after it.

/// Where a failure here points, and how to rerun it.
const FIX: &str = "the checks are emitted by crates/compiler/src/codegen/text.rs; reproduce: cargo nextest run -p vapors-gui-bench-app ui_holes";

/// The generated Rust of the `ui/` component `module`.
fn generated(module: &str) -> String {
    let path = format!("{}/wisp/{module}.rs", env!("OUT_DIR"));
    std::fs::read_to_string(&path).unwrap_or_else(|e| {
        panic!("{path}: {e}; the build script writes it: cargo build -p vapors-gui-bench-app")
    })
}

/// The names whose holes `code` asks the sealed check of, in order,
/// read with whitespace removed (rustfmt may wrap `Hole(&name)`).
fn checked_names(code: &str) -> Vec<String> {
    let squashed: String = code.split_whitespace().collect();
    let after = squashed.split("text_hole::Hole(&").skip(1);
    after
        .map(|rest| {
            let name = rest.split(')').next().unwrap_or_default();
            name.trim_end_matches(',').to_string()
        })
        .collect()
}

#[test]
fn every_hole_of_the_order_row_takes_the_document_and_sealed_checks() {
    // When
    let code = generated("order_row");

    // Then
    assert_eq!(
        checked_names(&code),
        ["number", "initials", "name", "label", "amount"].repeat(2),
        "{code}; {FIX}"
    );
    assert_eq!(
        code.matches(".text_is_sealed()").count(),
        10,
        "{code}; {FIX}"
    );
}

#[test]
fn every_hole_of_the_message_card_takes_the_document_and_sealed_checks() {
    // When
    let code = generated("message_card");

    // Then
    assert_eq!(
        checked_names(&code),
        ["initials", "author", "time", "body"].repeat(2),
        "{code}; {FIX}"
    );
    assert_eq!(
        code.matches(".text_is_sealed()").count(),
        8,
        "{code}; {FIX}"
    );
}
