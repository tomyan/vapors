//! A built box's child list: exactly its child boxes, in order, in a
//! list made once at that size, whatever was built below or beside it.

use vapors_dom::{Dom, NodeId};
use vapors_text::FontSystem;

use super::{Content, LayoutBox, Source, build};
use crate::document::Document;
use crate::update::Viewport;

const VIEW: Viewport = Viewport {
    width: 200.0,
    height: 100.0,
    scale: 1.0,
};

fn div(doc: &mut Document, parent: NodeId, class: &str) -> NodeId {
    let node = doc.create_element("div");
    doc.set_attribute(node, "class", class);
    doc.append(parent, node);
    node
}

/// The boxes built under `root` in `doc`, styled and updated.
fn built(doc: &mut Document, root: NodeId) -> Vec<LayoutBox> {
    doc.add_stylesheet("page.css", ".gone { display: none; }")
        .expect("parses");
    doc.update(VIEW).expect("updates");
    let kept = doc.kept.as_ref().expect("updated");
    let source = Source {
        arena: &doc.arena,
        used: &kept.used,
        images: &doc.images,
        text_marks: None,
    };
    build(&source, root)
}

#[test]
fn a_box_s_child_list_is_made_once_at_the_size_of_its_children() {
    for count in [1, 4, 5, 9] {
        // Given: a div holding `count` divs
        let mut doc = Document::new(FontSystem::bundle_only());
        let body = doc.body();
        let parent = div(&mut doc, body, "parent");
        for _ in 0..count {
            div(&mut doc, parent, "child");
        }

        // When
        let boxes = built(&mut doc, parent);

        // Then: its list holds them in order, with room for no more
        let children = &boxes[0].children;
        let expected: Vec<usize> = (1..=count).collect();
        assert_eq!(*children, expected, "{count} children");
        assert_eq!(children.capacity(), count, "{count} children");
    }
}

#[test]
fn nested_boxes_each_hold_their_own_children_and_no_others() {
    // Given: a parent holding a div of two divs, a text, a div of one
    // div, and a last text
    let mut doc = Document::new(FontSystem::bundle_only());
    let body = doc.body();
    let parent = div(&mut doc, body, "parent");
    let first = div(&mut doc, parent, "first");
    div(&mut doc, first, "leaf");
    div(&mut doc, first, "leaf");
    let text = doc.create_text("between");
    doc.append(parent, text);
    let second = div(&mut doc, parent, "second");
    div(&mut doc, second, "leaf");
    let last = doc.create_text("after");
    doc.append(parent, last);

    // When
    let boxes = built(&mut doc, parent);

    // Then: in pre-order, the parent holds the first div, the text's
    // run, the second div and the last text's run; each div holds its
    // own leaves
    let children = |index: usize| boxes[index].children.clone();
    assert_eq!(children(0), [1, 4, 5, 7]);
    assert_eq!(children(1), [2, 3]);
    assert!(matches!(boxes[4].content, Content::Text(_)));
    assert_eq!(children(5), [6]);
    assert!(matches!(boxes[7].content, Content::Text(_)));
    for leaf in [2, 3, 4, 6, 7] {
        assert_eq!(children(leaf), [0usize; 0], "box {leaf}");
    }
}

#[test]
fn a_box_whose_children_make_no_box_has_no_list() {
    // Given: a div holding a `display: none` div and blank text
    let mut doc = Document::new(FontSystem::bundle_only());
    let body = doc.body();
    let parent = div(&mut doc, body, "parent");
    div(&mut doc, parent, "gone");
    let blank = doc.create_text("   ");
    doc.append(parent, blank);

    // When
    let boxes = built(&mut doc, parent);

    // Then: one box, with no child and no room held for one
    assert_eq!(boxes.len(), 1);
    assert_eq!(boxes[0].children.capacity(), 0);
}
