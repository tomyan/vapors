//! A deferred row whose descendants' places depend on the row's size, a
//! row that scrolls, and a check's build: each as the full build has it.

use super::*;

const SIZED_CSS: &str = "
    .scroller { height: 220px; overflow-y: auto; }
    .list { overflow: hidden; }
    .row { position: relative; height: 40px; }
    .cell { position: absolute; top: 0; height: 39px; font-size: 12px; }
    .a { right: 4px; width: 30px; } .b { left: 50%; width: 25%; }
    .wide { left: 380px; width: 300px; } .pill { margin-left: 5px; }
";

const SCROLLING_CSS: &str = "
    .scroller { height: 220px; overflow-y: auto; }
    .list { overflow: hidden; }
    .row { position: relative; height: 40px; overflow-x: auto; }
    .cell { position: absolute; top: 0; height: 20px; font-size: 12px; }
    .a { left: 4px; } .b { left: 120px; } .wide { left: 380px; width: 300px; }
";

fn narrow() -> Viewport {
    Viewport {
        width: 200.0,
        ..VIEWPORT
    }
}

#[test]
fn a_row_read_at_one_width_is_laid_out_again_when_read_at_another() {
    // Given: both pages read at 400 px, which lays each deferred row out
    let (mut full, mut skip) = (
        page_of(false, SIZED_CSS, row),
        page_of(true, SIZED_CSS, row),
    );
    assert!(
        deferred(&skip) >= ROWS - 8,
        "the rows off screen are deferred"
    );
    assert_same(VIEWPORT, &full, &skip, "the first update");

    // When: the window is narrower, and no style or box is marked
    // Then: a cell placed from the row's right edge or by a share of its
    // width is where the full build has it
    both_at(narrow(), &mut full, &mut skip, "a narrower window", |_| {});
    both_at(
        VIEWPORT,
        &mut full,
        &mut skip,
        "the first width again",
        |_| {},
    );
}

#[test]
fn a_row_that_scrolls_keeps_its_boxes_and_its_offset_off_screen() {
    // Given
    let (mut full, mut skip) = (
        page_of(false, SCROLLING_CSS, row),
        page_of(true, SCROLLING_CSS, row),
    );
    assert_eq!(deferred(&skip), 0, "a row that scrolls is built");
    let offset_of = |page: &Page| page.doc.borrow().scroll_offset(page.rows[1]);

    // When: row 1 is scrolled across, then the list scrolled past it
    both(&mut full, &mut skip, "a row scrolled across", |page| {
        page.doc.borrow_mut().scroll_to(page.rows[1], [100.0, 0.0]);
    });
    both(
        &mut full,
        &mut skip,
        "the list scrolled past the row",
        |page| {
            scroll(page, 900.0);
        },
    );

    // Then
    assert_eq!(
        offset_of(&full),
        Some([100.0, 0.0]),
        "the full build's offset"
    );
    assert_eq!(
        offset_of(&skip),
        offset_of(&full),
        "the row's offset; {FIX}"
    );
}

#[test]
fn an_update_decides_each_row_once_however_many_builds_check_it() {
    // Given: a page whose first update is done
    let skip = page(true);
    let decided = skip.doc.borrow().rows_decided();

    // When: a text on screen changes; a debug build checks the update's
    // layout against a fresh build of the whole page
    let text = text_of(&skip, 0, 1);
    skip.doc.borrow_mut().set_text(text, "Charles Dunn");
    skip.doc.borrow_mut().update(VIEWPORT).expect("updates");

    // Then: no row off screen was decided again
    assert_eq!(
        skip.doc.borrow().rows_decided(),
        decided,
        "a check's build reads the rows the update deferred and writes none; {FIX}"
    );
}
