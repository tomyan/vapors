//! The counts of an update that took more than one pass
//! (`layout/row_defer.rs`): each pass's work added, so the counts say
//! what the whole update did.

use crate::update_counts::UpdateCounts;

impl UpdateCounts {
    /// These counts, a pass's, after `earlier`, the passes before it in
    /// the same update: work is added, what is counted after the update
    /// is this pass's, and a reason is the first given, an earlier
    /// pass's before this one's. Every field is named, so a new count fails to build here
    /// until it is given a kind.
    #[must_use]
    pub(crate) fn after(self, earlier: Self) -> Self {
        macro_rules! passes {
            (added: [$($added:ident),*] last: [$($last:ident),*] reason: [$($reason:ident),*]) => {
                Self {
                    $($added: self.$added + earlier.$added,)*
                    $($last: self.$last,)*
                    $($reason: earlier.$reason.or(self.$reason),)*
                }
            };
        }
        passes! {
            added: [
                nodes_checked, added_nodes_gathered, elements_visited, elements_restyled,
                styles_shared, styles_computed, styles_unkeyed, styles_unshareable,
                winners_compiled, winners_runtime, winners_component_tag, winners_foreign,
                used_shared, used_derived, boxes_built, children_edited,
                children_edits_declined, layout_calls, boxes_laid_out, lanes, lanes_declined,
                lane_children_asked, lanes_unframed, owners_isolated, owners_resized,
                owners_uncompared, size_answers_disowned, boxes_placed, boxes_moved,
                boxes_lend_visited, boxes_taken, boxes_vacated, children_scanned,
                scroll_ranges_measured, slots_chained, boxes_kept, stackings_computed,
                boxes_painted, boxes_shifted, scroll_frames_worked, parts_visited_kept,
                scene_items_built, map_entries_patched, index_entries_moved, index_rebuilds,
                index_frames_rebuilt, index_afresh_many, order_walks, chain_walks,
                order_splices, order_splices_patched, splices_declined, paint_relabelled,
                paint_relabel_all, batch_steps_sorted_again, clips_redone, hovers_tested,
                shapes_tessellated
            ]
            last: [
                styles_live, lanes_framed, index_blocks, damage_rects, shapes_live, shape_slots
            ]
            reason: [
                children_edit_decline, lane_decline, lane_unframed, splice_decline,
                damage_decline
            ]
        }
    }
}
