//! Which dashboard rows and regions mount compact, counted on a run
//! (`Document::compact_counts`): every order row mounts compact and
//! stays so through a search that hides every row and its clearing,
//! beside the sidebar's two compact regions, as the fixture's dashboard
//! line says at the benchmark's 3000 rows (`compact_expected.rs`).

use vapors_elements::CompactCounts;

use super::work_counts::{FEW, MANY};
use crate::app::{Mounted, mount};
use crate::headless::refresh;

const FIX: &str = "an order row no longer mounts compact (elements instance_mount_compact.rs, \
                   compiler codegen/instance_judge.rs); reproduce: \
                   cargo nextest run -p vapors-gui-bench-app compact_rows_run";

/// The dashboard of `rows` orders laid out.
fn laid_out(rows: usize) -> Mounted {
    let mounted = mount(rows);
    refresh(&mounted);
    mounted
}

/// `query` typed into `mounted`'s search, laid out.
fn typed(mounted: &Mounted, query: &str) -> CompactCounts {
    mounted.search.set(query.into());
    refresh(mounted);
    mounted.document.borrow().compact_counts()
}

/// The compact regions the dashboard holds beside its order rows: the
/// sidebar's brand and user cells (`ui/sidebar.wisp`), which mount
/// compact beside its nav block.
const SIDEBAR_REGIONS: usize = 2;

/// The counts of `rows` order rows and the sidebar's regions all
/// mounted compact, none refused.
fn all_compact(rows: usize) -> CompactCounts {
    let regions = rows + SIDEBAR_REGIONS;
    CompactCounts {
        instances: regions,
        mounted: regions,
        live: regions,
        ..CompactCounts::default()
    }
}

#[test]
fn every_order_row_of_the_dashboard_mounts_compact() {
    for rows in [FEW, MANY] {
        // Given, When
        let mounted = laid_out(rows);

        // Then
        let counts = mounted.document.borrow().compact_counts();
        assert_eq!(counts, all_compact(rows), "at {rows} orders\n{FIX}");
    }
}

#[test]
fn a_search_hiding_every_order_leaves_the_sidebars_regions_alone_compact() {
    // Given
    let mounted = laid_out(FEW);

    // When: no customer's name holds a z
    let counts = typed(&mounted, "z");

    // Then
    assert_eq!(
        counts,
        CompactCounts {
            live: SIDEBAR_REGIONS,
            ..all_compact(FEW)
        },
        "{FIX}"
    );
}

#[test]
fn clearing_that_search_mounts_every_order_row_compact_again() {
    // Given
    let mounted = laid_out(FEW);
    typed(&mounted, "z");

    // When
    let counts = typed(&mounted, "");

    // Then
    let again = CompactCounts {
        instances: 2 * FEW + SIDEBAR_REGIONS,
        mounted: 2 * FEW + SIDEBAR_REGIONS,
        ..all_compact(FEW)
    };
    assert_eq!(counts, again, "{FIX}");
}

#[test]
fn the_fixture_says_every_order_row_and_the_sidebars_regions_mount_compact_at_the_benchmarks_rows()
{
    // Given
    let expected = super::compact_expected::parse(
        super::compact_expected::FIXTURE_TEXT,
        super::compact_expected::FIXTURE,
    )
    .unwrap_or_else(|why| panic!("{why}"));

    // When
    let dashboard = &expected[&("dashboard".to_owned(), 3000)];

    // Then: instances, mounted and live 3000 rows and the sidebar's 2
    // regions, every other counter 0
    let count = super::compact_expected::Value::Count;
    let wanted = [3002, 3002, 0, 0, 0, 0, 0, 3002].map(count);
    assert_eq!(dashboard, &wanted, "{FIX}");
}

#[test]
fn the_messages_page_keeps_the_sidebars_regions_compact_beside_its_refused_rows() {
    // Given
    let mounted = laid_out(FEW);
    let before = mounted.document.borrow().compact_counts();

    // When: the nav item that shows the messages feed is clicked
    let item = (0..crate::dashboard::NAV_ITEMS.len())
        .find(|&item| crate::dashboard::page(item) == crate::dashboard::Page::Messages)
        .expect("a nav item shows the messages page");
    let at = crate::headless::centre_of(&mounted, "item", item);
    vapors_elements::Document::pointer_moved(&mounted.document, at);
    vapors_elements::Document::pointer_pressed(&mounted.document, at);
    vapors_elements::Document::pointer_released(&mounted.document, at);
    refresh(&mounted);

    // Then: each message row is refused for its style, as the fixture's
    // messages line says, and only the sidebar's regions stay compact
    let after = mounted.document.borrow().compact_counts();
    let refused = after.refused_style - before.refused_style;
    assert_eq!(
        (refused, after.live),
        (FEW, SIDEBAR_REGIONS),
        "{after:?}\n{FIX}"
    );
}
