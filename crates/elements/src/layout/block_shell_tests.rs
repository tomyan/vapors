//! A block container of only absolute children answers from a shell
//! kept this layout as Taffy's block pass answers it: the whole
//! `LayoutOutput`, its out-of-flow candidates naming its own children,
//! over a table of container styles and asks.

use taffy::{
    AvailableSpace, BlockFormattingContext, Display, JustifySelf, LayoutInput, LayoutOutput, Line,
    NodeId, RequestedAxis, RunMode, Size, SizingMode, compute_block_layout,
};

use super::same_input;
use crate::document::Document;
use crate::layout::lane_page::{VIEWPORT, element, on_box_tree, page};
use crate::layout::tree::BoxTree;

/// Every case's children: one with text, one placed from its right.
const CHILDREN: &str = ".a { position: absolute; left: 10px; top: 5px; }\n\
    .b { position: absolute; right: 4px; top: 0; margin: 2px; }\n";

/// The `.holder` styles the table lays out.
const CONTAINERS: [&str; 8] = [
    "position: relative; height: 52px;",
    "position: relative; height: 52px; padding: 3px 5px; border: 2px solid;",
    "position: relative; height: 40px; overflow: scroll;",
    "position: relative; width: 200px; padding: 4px; border: 1px solid; box-sizing: content-box;",
    "position: relative; height: 50%;",
    "position: relative;",
    "position: relative; margin: 4px 0; height: 10px;",
    "height: 30px; width: 120px;",
];

#[test]
fn a_shell_answers_as_taffys_block_pass_for_each_container_and_ask() {
    for container in CONTAINERS {
        for ask in [layout_ask(), size_ask()] {
            // Given: three rows of one shell
            let (mut doc, holders) = rows(container, 3);

            // When
            let (copied, by_taffy, kept) = on_box_tree(&mut doc, true, |tree| {
                let copied = answers(tree, &holders, ask);
                let by_taffy = taffy_answers(tree, &holders, ask);
                (copied, by_taffy, tree.shells.0.len())
            });

            // Then: the later rows took the first one's shell
            assert_eq!(copied, by_taffy, "{container} {:?}", ask.run_mode);
            assert_eq!(kept, 1, "{container} {:?}", ask.run_mode);
        }
    }
}

#[test]
fn a_container_asked_in_another_block_context_is_laid_out_again() {
    // Given: an empty container, which collapses through only inside its
    // parent's formatting context
    let (mut doc, holders) = rows("position: relative;", 2);

    // When: the first asked as a root, the second inside a context
    let (root, inside, by_taffy) = on_box_tree(&mut doc, true, |tree| {
        let root = tree.block_or_shell(NodeId::from(holders[0]), layout_ask(), None);
        let inside = within_context(tree, holders[1], true);
        let by_taffy = within_context(tree, holders[1], false);
        (root, inside, by_taffy)
    });

    // Then
    assert!(!root.margins_can_collapse_through);
    assert!(by_taffy.margins_can_collapse_through);
    assert_eq!(inside, by_taffy);
}

#[test]
fn a_container_whose_children_are_styled_otherwise_is_laid_out_again() {
    // Given: the second row's first child aligned to the end
    let (mut doc, holders) = rows("position: relative; width: 200px;", 2);

    // When
    let (copied, by_taffy) = on_box_tree(&mut doc, true, |tree| {
        let child = tree.boxes[holders[1]].children[0];
        std::rc::Rc::make_mut(&mut tree.boxes[child].style).justify_self = Some(JustifySelf::END);
        let copied = answers(tree, &holders, layout_ask());
        (copied, taffy_answers(tree, &holders, layout_ask()))
    });

    // Then
    assert_ne!(
        by_taffy[0], by_taffy[1],
        "the alignment moves its static position"
    );
    assert_eq!(copied, by_taffy);
}

#[test]
fn a_container_styled_otherwise_is_laid_out_again() {
    // Given: the second row taller
    let (mut doc, holders) = rows("position: relative; height: 52px;", 2);

    // When
    let (copied, by_taffy) = on_box_tree(&mut doc, true, |tree| {
        let style = std::rc::Rc::make_mut(&mut tree.boxes[holders[1]].style);
        style.size.height = taffy::Dimension::length(60.0);
        let copied = answers(tree, &holders, layout_ask());
        (copied, taffy_answers(tree, &holders, layout_ask()))
    });

    // Then
    assert_ne!(by_taffy[0], by_taffy[1], "the height is the row's size");
    assert_eq!(copied, by_taffy);
}

#[test]
fn a_container_asked_otherwise_is_laid_out_again() {
    // Given: two rows of auto width, the second asked at a narrower one
    let (mut doc, holders) = rows("position: relative; height: 52px; width: auto;", 2);
    let narrow = LayoutInput {
        known_dimensions: Size {
            width: Some(200.0),
            height: None,
        },
        ..layout_ask()
    };

    // When
    let (copied, by_taffy) = on_box_tree(&mut doc, true, |tree| {
        let ids = [NodeId::from(holders[0]), NodeId::from(holders[1])];
        let copied = [
            tree.block_or_shell(ids[0], layout_ask(), None),
            tree.block_or_shell(ids[1], narrow, None),
        ];
        let by_taffy = [
            compute_block_layout(tree, ids[0], layout_ask(), None),
            compute_block_layout(tree, ids[1], narrow, None),
        ];
        (copied, by_taffy)
    });

    // Then
    assert_ne!(by_taffy[0].size, by_taffy[1].size);
    assert_eq!(copied, by_taffy);
}

/// A change to the second child's style, made on its box.
type Restyle = fn(&mut taffy::Style);

#[test]
fn only_a_container_of_absolute_boxes_that_all_generate_one_is_a_shell() {
    let absolute = ".a { position: absolute; } .b { position: absolute; }";
    let cases: [(&str, Restyle, bool); 4] = [
        (absolute, |_| {}, true),
        (
            ".a { position: absolute; } .b { position: static; }",
            |_| {},
            false,
        ),
        // vapors builds no box for an element of `display: none`, so the
        // style is set on the box
        (absolute, |style| style.display = Display::None, false),
        (
            ".a { position: absolute; } .b { position: fixed; }",
            |_| {},
            false,
        ),
    ];
    for (css, restyle, shell) in cases {
        // Given
        let (mut doc, holders) = rows_styled(&format!(".holder {{ height: 5px; }}\n{css}"), 1);

        // When
        let is_shell = on_box_tree(&mut doc, true, |tree| {
            let second = tree.boxes[holders[0]].children[1];
            restyle(std::rc::Rc::make_mut(&mut tree.boxes[second].style));
            tree.is_shell(holders[0])
        });

        // Then
        assert_eq!(is_shell, shell, "{css}");
    }
}

#[test]
fn an_input_of_a_negative_zero_is_another_input() {
    let zero = LayoutInput {
        known_dimensions: Size {
            width: Some(0.0),
            height: None,
        },
        ..layout_ask()
    };
    let negative = LayoutInput {
        known_dimensions: Size {
            width: Some(-0.0),
            height: None,
        },
        ..layout_ask()
    };
    assert_eq!(zero, negative, "taffy's own equality");
    assert!(!same_input(&zero, &negative));
    assert!(same_input(&zero, &zero));
}

/// Each holder's answer from `block_or_shell`, in order, from empty
/// caches.
fn answers(tree: &mut BoxTree<'_>, holders: &[usize], ask: LayoutInput) -> Vec<LayoutOutput> {
    holders
        .iter()
        .map(|&slot| tree.block_or_shell(NodeId::from(slot), ask, None))
        .collect()
}

fn taffy_answers(tree: &mut BoxTree<'_>, holders: &[usize], ask: LayoutInput) -> Vec<LayoutOutput> {
    holders
        .iter()
        .map(|&slot| compute_block_layout(tree, NodeId::from(slot), ask, None))
        .collect()
}

/// The holder in `slot` asked for its layout inside a block formatting
/// context, by `block_or_shell` where `shell`, else by Taffy.
fn within_context(tree: &mut BoxTree<'_>, slot: usize, shell: bool) -> LayoutOutput {
    let mut formatting = BlockFormattingContext::new();
    let mut root = formatting.root_block_context();
    let mut context = root.sub_context(0.0, [0.0, 0.0]);
    let id = NodeId::from(slot);
    if shell {
        tree.block_or_shell(id, layout_ask(), Some(&mut context))
    } else {
        compute_block_layout(tree, id, layout_ask(), Some(&mut context))
    }
}

/// `count` holders styled by `container`, each holding `.a` and `.b`,
/// laid out, and their slots.
fn rows(container: &str, count: usize) -> (Document, Vec<usize>) {
    rows_styled(&format!(".holder {{ {container} }}\n{CHILDREN}"), count)
}

fn rows_styled(css: &str, count: usize) -> (Document, Vec<usize>) {
    let mut built = Vec::new();
    let doc = page(css, |doc, body| {
        for _ in 0..count {
            let holder = element(doc, body, "holder", None);
            element(doc, holder, "a", Some("Refunded"));
            element(doc, holder, "b", None);
            built.push(holder);
        }
    });
    let slots = built
        .iter()
        .map(|&node| doc.boxes.slot_of(node).expect("a box"))
        .collect();
    (doc, slots)
}

fn layout_ask() -> LayoutInput {
    let viewport = Size {
        width: VIEWPORT.width,
        height: VIEWPORT.height,
    };
    LayoutInput {
        known_dimensions: Size {
            width: Some(VIEWPORT.width),
            height: None,
        },
        known_dimensions_are_definite: Size {
            width: true,
            height: true,
        },
        parent_size: viewport.map(Some),
        available_space: viewport.map(AvailableSpace::Definite),
        sizing_mode: SizingMode::InherentSize,
        axis: RequestedAxis::Both,
        run_mode: RunMode::PerformLayout,
        vertical_margins_are_collapsible: Line::FALSE,
    }
}

fn size_ask() -> LayoutInput {
    LayoutInput {
        known_dimensions: Size::NONE,
        run_mode: RunMode::ComputeSize,
        ..layout_ask()
    }
}

#[path = "block_shell_ratio_tests.rs"]
mod ratio;
