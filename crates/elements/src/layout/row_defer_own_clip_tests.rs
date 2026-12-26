//! A list that is its own scroller: its box bounds its rows when what
//! holds it sets its height.

use super::*;

const ROW_CSS: &str = "
    .row { position: relative; height: 40px; }
    .cell { position: absolute; top: 0; height: 39px; font-size: 12px; }
    .a { left: 4px; } .b { left: 120px; } .wide { left: 380px; width: 300px; }
";

/// Lists of no height of their own, 220 px tall by a greatest height, as
/// a flex item, and held at the top and the bottom of a box.
const SIZED: [&str; 3] = [
    ".list { max-height: 220px; overflow-x: hidden; overflow-y: auto; }",
    ".scroller { display: flex; flex-direction: column; height: 220px; }
     .list { flex: 1; min-height: 0; overflow-x: hidden; overflow-y: auto; }",
    ".scroller { position: relative; height: 220px; }
     .list { position: absolute; top: 0; bottom: 0; left: 0; width: 380px;
             overflow-x: hidden; overflow-y: auto; }",
];

#[test]
fn a_list_sized_by_what_holds_it_defers_the_rows_outside_its_own_box() {
    for sized in SIZED {
        // Given, When: the list the only box that clips its rows
        let css = format!("{ROW_CSS} {sized}");
        let page = |defer| {
            let mut page = page_of(defer, &css, row);
            page.scroller = page.list;
            page
        };
        let (mut full, mut skip) = (page(false), page(true));

        // Then: the rows past it are deferred, and the page scrolls as
        // the full build's does
        let off_screen = deferred(&skip);
        assert!(
            off_screen > 40,
            "{off_screen} rows deferred, {sized}; {FIX}"
        );
        both(&mut full, &mut skip, "a scroll", |page| scroll(page, 900.0));
    }
}
