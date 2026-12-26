//! The row bound over a sweep of generated rows: alignment, height,
//! position, width and content, at three scales.

use super::*;

fn close(a: [f32; 2], b: [f32; 2]) -> bool {
    (a[0] - b[0]).abs() <= ROUNDING && (a[1] - b[1]).abs() <= ROUNDING
}

const SWEEP_CSS: &str = "
    .r { position: relative; height: 40px; }
    .flex { display: flex; } .block { display: block; }
    .a-start { align-items: flex-start; } .a-end { align-items: flex-end; } .a-center { align-items: center; }
    .h-def { height: 30px; }
    .p-top { position: absolute; top: 2px; } .p-bottom { position: absolute; bottom: 3px; }
    .p-both { position: absolute; top: 4px; bottom: 6px; }
    .w-1 { width: 1px; } .w-60 { width: 60px; }
    .m5 { margin: 5px 0; }
    .k-h10 { height: 10px; width: 8px; } .k-h60 { height: 60px; width: 8px; }
    .k-pad { padding: 4px; border: 1px solid #000; }
    .k-padh { padding: 4px; height: 12px; box-sizing: border-box; font-size: 20px; }
    .k-nest { display: flex; align-items: center; } .k-20 { height: 20px; width: 5px; }
    .k-self { align-self: flex-end; font-weight: 700; }
    .k-lh { line-height: 1.5; font-size: 13px; }
    .k-ls { letter-spacing: 2px; font-style: italic; line-height: 24px; font-size: 18px; }
    .k-mono { font-family: monospace; font-size: 15px; }
";

fn sweep_kinds(margin: &'static str) -> Vec<Vec<Spec>> {
    let class = |kind: &'static str| -> &'static str {
        Box::leak(format!("{kind} {margin}").into_boxed_str())
    };
    vec![
        vec![Tx("alpha beta gamma")],
        vec![El(class("k-h10"), vec![])],
        vec![El(class("k-h60"), vec![])],
        vec![El(class(""), vec![Tx("alpha beta gamma")])],
        vec![El(class("k-pad"), vec![Tx("alpha beta")])],
        vec![El(class("k-padh"), vec![Tx("alpha beta")])],
        vec![El(class("k-nest"), vec![Tx("one two"), El("k-20", vec![])])],
        vec![El(class("k-self"), vec![Tx("$9,876.54")]), Tx("tail text")],
        vec![El(class("k-lh"), vec![Tx("alpha beta")])],
        vec![El(
            class("k-ls"),
            vec![Tx("Jay fly (gyp) \u{c5}ngstr\u{f6}m")],
        )],
        vec![El(class("k-mono"), vec![Tx("fn main() {}")])],
    ]
}

/// One row per combination of the sweep, with each row's name.
fn sweep_rows() -> (Vec<Spec>, Vec<String>) {
    let mut rows = Vec::new();
    let mut names = Vec::new();
    for display in ["flex", "block"] {
        for align in ["", "a-start", "a-end", "a-center"] {
            for height in ["", "h-def"] {
                for position in ["", "p-top", "p-bottom", "p-both"] {
                    for width in ["", "w-1", "w-60"] {
                        for margin in ["", "m5"] {
                            for (kind, content) in sweep_kinds(margin).into_iter().enumerate() {
                                let name = format!("{display} {align} {height} {position} {width}");
                                let cell: &'static str = Box::leak(name.clone().into_boxed_str());
                                names.push(format!("{name} {margin} kind {kind}"));
                                rows.push(El("r", vec![El(cell, content)]));
                            }
                        }
                    }
                }
            }
        }
    }
    (rows, names)
}

#[test]
fn every_row_of_a_sweep_over_alignment_height_position_width_and_content_is_held_or_refused() {
    // Given: one row per combination
    let (rows, names) = sweep_rows();
    assert_eq!(rows.len(), 4224);
    for scale in [1.0, 1.5, 2.0] {
        // When: pages of 8 rows
        let mut refused = std::collections::BTreeMap::<&str, usize>::new();
        let (mut held, mut past, mut tight) = (0, 0, 0);
        for (rows, names) in rows.chunks(8).zip(names.chunks(8)) {
            let (mut doc, nodes) = page(SWEEP_CSS, scale, rows);
            for (&row, name) in nodes.iter().zip(names) {
                match checked(&mut doc, row, name) {
                    Ok((bound, actual)) => {
                        held += 1;
                        past += usize::from(!close(bound.boxes, [0.0, 40.0]));
                        tight += usize::from(close(bound.boxes, actual.boxes));
                    }
                    Err(why) => *refused.entry(why).or_default() += 1,
                }
            }
        }

        // Then: most are answered, some reach past their row, some
        // bounds are the layout's own extent
        eprintln!(
            "row bound sweep at scale {scale}: {} rows, {held} held ({past} past the row, {tight} equal to the layout's boxes), refused {refused:?}",
            rows.len()
        );
        assert!(held > 1000 && past > 200 && tight > 200, "{FIX}");
    }
}
