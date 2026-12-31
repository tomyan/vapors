//! The hover under a resting pointer moves once an update, after its
//! last pass, as it does where every box is built.

use vapors_scene::{Color, Item};

use super::*;

const HOVER_CSS: &str = "
    .scroller { height: 220px; overflow-y: auto; }
    .list { overflow: hidden; }
    .head { line-height: 30px; }
    .row { position: relative; height: 20px; }
    .cell { position: absolute; top: 0; left: 4px; width: 100px; height: 19px; font-size: 12px; }
    .foot { height: 20px; } .gone { display: none; }
";

/// A list of a header of auto height, which no expectation passes, with
/// the pointer resting 10 px under it, and 60 rows appended and not yet
/// updated; row 0 has class `b` and row 1 class `a`.
fn rows_put_under_the_pointer(defer: bool, css: &str) -> Page {
    rows_put_in(defer, css, false).0
}

/// That page and the box after its scroller; the pointer rests on that
/// box when `on_foot`.
fn rows_put_in(defer: bool, css: &str, on_foot: bool) -> (Page, NodeId) {
    let mut doc = Document::new(FontSystem::bundle_only());
    let body = doc.body();
    let scroller = element(&mut doc, body, "scroller", None);
    let list = element(&mut doc, scroller, "list", None);
    let head = element(&mut doc, list, "head", Some("Orders"));
    let foot = element(&mut doc, body, "foot", None);
    doc.add_stylesheet("page.css", &format!("{HOVER_CSS} {css}"))
        .expect("parses");
    doc.defer_rows(defer);
    doc.update(VIEWPORT).expect("updates");
    let under = if on_foot {
        rect(&doc, foot).map(|[_, y, _, _]| y + 5.0)
    } else {
        rect(&doc, head).map(|[_, y, _, height]| y + height + 10.0)
    };
    let doc = Rc::new(RefCell::new(doc));
    Document::pointer_moved(&doc, [200.0, under.expect("the box has a rect")]);
    doc.borrow_mut().update(VIEWPORT).expect("updates");
    let rows = (0..ROWS).map(|index| {
        let class = ["row b", "row a"].get(index).copied().unwrap_or("row");
        let row = element(&mut doc.borrow_mut(), list, class, None);
        element(
            &mut doc.borrow_mut(),
            row,
            "cell",
            Some(&format!("#{index}")),
        );
        row
    });
    let rows = rows.collect();
    let page = Page {
        doc,
        scroller,
        list,
        rows,
    };
    (page, foot)
}

/// How many blue quads the page's paint holds.
fn blue_quads(page: &Page) -> usize {
    let blue = Color::from_rgba8(0, 0, 255, 255);
    let doc = page.doc.borrow();
    let items = doc.painted().expect("updated").scene().items();
    items
        .filter(|(item, _)| matches!(item, Item::Quad(quad) if quad.background == blue))
        .count()
}

#[test]
fn a_hover_moved_by_an_update_of_two_passes_is_painted_by_the_next_update() {
    // Given: rows put under a resting pointer, hovered rows blue
    let css = ".row:hover { background-color: #0000ff; }";
    let page = |defer| rows_put_under_the_pointer(defer, css);
    let (mut full, mut skip) = (page(false), page(true));

    // When: the update that shows them, in two passes where rows defer
    both(&mut full, &mut skip, "the rows put in", |_| {});

    // Then: the hover moved to row 0 and no paint shows it yet
    assert_eq!(skip.doc.borrow().updates_repeated(), 1, "two passes");
    assert_eq!(seen(&skip).hovered, Some(skip.rows[0]));
    assert_eq!(blue_quads(&full), 0, "the full build's paint");
    assert_eq!(blue_quads(&skip), 0, "the paint of the update; {FIX}");

    // When, Then: the next update paints it
    both(&mut full, &mut skip, "the next update", |_| {});
    assert_eq!((blue_quads(&full), blue_quads(&skip)), (1, 1), "{FIX}");
}

#[test]
fn a_hover_that_changes_row_heights_moves_once_an_update_and_no_pass_follows_it() {
    // Given: row 0 and row 1 (60 px) lose their height while hovered,
    // so the hover alternates between them, an update each
    let css = ".row.a { height: 60px; } .row.b:hover, .row.a:hover { height: 0; }";
    let page = |defer| rows_put_under_the_pointer(defer, css);
    let (mut full, mut skip) = (page(false), page(true));

    // When, Then: each update is as the full build's, the first in two
    // passes
    for update in 1..=4 {
        both(&mut full, &mut skip, &format!("update {update}"), |_| {});
        assert!(skip.doc.borrow().updates_repeated() >= 1, "two passes");
    }
    assert!(deferred(&skip) > 30, "rows are deferred; {FIX}");
}

#[test]
fn a_hover_whose_box_went_in_the_first_pass_moves_after_the_last() {
    // Given: the pointer resting on a box outside the list
    let page = |defer| rows_put_in(defer, "", true);
    let ((mut full, foot), (mut skip, _)) = (page(false), page(true));
    assert_eq!(seen(&skip).hovered, Some(foot), "the pointer is on the box");

    // When: the box goes in the update that shows the rows; the second
    // pass builds rows and changes nothing where the pointer is
    both(&mut full, &mut skip, "the box gone", |page| {
        let mut doc = page.doc.borrow_mut();
        doc.set_attribute(foot, "class", "foot gone");
    });

    // Then: the hover left it, as the full build's did
    assert_eq!(skip.doc.borrow().updates_repeated(), 1, "two passes");
    assert_ne!(seen(&skip).hovered, Some(foot), "{FIX}");
}
