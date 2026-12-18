//! A container with a zero aspect ratio is laid out by Taffy's block
//! pass whatever the zero's sign, never answered from a shell: the pass
//! divides a known width by the ratio, so `0.0` and `-0.0`, equal as
//! styles, answer `+inf` and `-inf`. A page cannot be laid out with
//! either (paint refuses the coordinate a `+inf` height puts in it), so
//! the ratios are set on the styles after the page's update.

use super::{answers, layout_ask, rows, taffy_answers};

#[test]
fn containers_whose_aspect_ratios_are_zeros_of_either_sign_are_each_laid_out_by_taffy() {
    for ratios in [[-0.0, 0.0], [0.0, -0.0]] {
        // Given
        let (mut doc, holders) = rows("position: relative; width: 200px;", 2);

        // When
        let (copied, by_taffy) = super::on_box_tree(&mut doc, true, |tree| {
            for (&slot, ratio) in holders.iter().zip(ratios) {
                std::rc::Rc::make_mut(&mut tree.boxes[slot].style).aspect_ratio = Some(ratio);
            }
            let copied = answers(tree, &holders, layout_ask());
            (copied, taffy_answers(tree, &holders, layout_ask()))
        });

        // Then
        assert_eq!(copied, by_taffy, "{ratios:?}");
    }
}
