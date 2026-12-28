//! The region marks on the two gui-bench templates the census counted
//! (E559 P2 slice 2), judged with the crate's other sheets: each must
//! equal the regions the run-time chooser forms there (P1 census: two
//! cells of an order row, the text column of a message card), and the
//! marks lost to the rule refusing guard longhands decided at run time
//! (E600-S2b) are printed for the report.

use super::RegionMarks;
use super::tests::marks_in;

/// Where a failure here points, and how to rerun it.
const FIX: &str = "see crates/compiler/src/codegen/region_select.rs; reproduce: cargo nextest run -p vapors-compiler region_select_bench --no-capture";

/// The gui-bench app's `.wisp` files, `first` first.
fn bench_files(first: &str) -> Vec<(String, String)> {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../gui-bench-app/ui");
    let mut files: Vec<(String, String)> = std::fs::read_dir(&dir)
        .unwrap_or_else(|err| panic!("{}: {err}; {FIX}", dir.display()))
        .map(|entry| entry.expect("an entry").path())
        .filter(|path| path.extension().is_some_and(|e| e == "wisp"))
        .map(|path| {
            (
                path.file_name()
                    .expect("named")
                    .to_string_lossy()
                    .into_owned(),
                std::fs::read_to_string(&path).expect("reads"),
            )
        })
        .collect();
    files.sort_by_key(|(name, _)| name != first);
    assert_eq!(
        files[0].0,
        first,
        "{first} missing from {}; {FIX}",
        dir.display()
    );
    files
}

fn bench_marks(name: &str) -> RegionMarks {
    let files = bench_files(name);
    let borrowed: Vec<(&str, &str)> = files
        .iter()
        .map(|(n, t)| (n.as_str(), t.as_str()))
        .collect();
    let found = marks_in(&borrowed);
    eprintln!("{name}: {:?}", found.counts);
    found
}

#[test]
fn an_order_row_marks_its_number_status_and_amount_cells() {
    // When
    let found = bench_marks("order_row.wisp");

    // Then: the cells holding one span each and the status cell, whose
    // rounded pill is in the row program's shape; the customer cell's
    // rounded avatar (a width, its text justified) and the positioned
    // track are refused
    assert_eq!(found.counts.marked, 3, "{:?}; {FIX}", found.counts);
}

#[test]
fn a_message_card_marks_its_text_column() {
    // When
    let found = bench_marks("message_card.wisp");

    // Then: the rounded, shadowed card and its avatar keep their boxes
    assert_eq!(found.counts.marked, 1, "{:?}; {FIX}", found.counts);
}

#[test]
fn the_elements_tests_copies_keep_the_bench_templates_style_and_template() {
    for name in ["order_row.wisp", "message_card.wisp"] {
        // Given: the copy elements' region tests mount (compiler-examples)
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
        let read = |path: std::path::PathBuf| {
            std::fs::read_to_string(&path)
                .unwrap_or_else(|err| panic!("{}: {err}; {FIX}", path.display()))
        };
        let bench = read(root.join("gui-bench-app/ui").join(name));
        let copy = read(
            root.join("compiler-examples/src")
                .join(format!("region_{name}")),
        );

        // Then: all after the script is the same text
        let after = |text: &str| text[text.find("</script>").expect("a script")..].to_owned();
        assert_eq!(
            after(&copy),
            after(&bench),
            "copy region_{name} has drifted: copy the bench's style and template into it; {FIX}"
        );
    }
}
