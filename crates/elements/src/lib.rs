//! The element tree: a [`Document`] implements [`vapors_dom::Dom`] over
//! HTML elements, computes their styles with `vapors-css`, lays them out
//! with Taffy and paints them to a [`vapors_scene::Scene`]. Nothing here
//! needs a GPU device. The plan and what each slice adds:
//! `docs/F2c.md`.

mod a11y_act;
mod a11y_drive;
mod a11y_drive_json;
mod a11y_error;
mod a11y_error_message;
mod a11y_find;
mod a11y_mirror;
mod a11y_mirror_bounds;
mod a11y_mirror_counts;
mod a11y_mirror_diff;
mod a11y_mirror_index;
mod a11y_mirror_owner;
mod a11y_mirror_place;
mod a11y_mirror_reach;
mod a11y_mirror_record;
mod a11y_mirror_roles;
mod a11y_mirror_started;
mod a11y_mirror_state;
mod a11y_name;
mod a11y_press;
mod a11y_projection;
mod a11y_roles;
mod a11y_scroll;
mod a11y_set_value;
mod a11y_target;
mod a11y_title;
mod a11y_tree;
mod arena;
mod attributes;
#[cfg(test)]
mod attributes_tests;
mod bidi;
mod blocks;
mod bound_style;
mod canvas;
mod chain;
#[cfg(test)]
mod chain_tests;
mod changed_slots;
mod check;
mod check_answers;
mod check_inputs;
mod checkbox;
mod checkbox_paint;
mod checkbox_tick_checks;
mod checkbox_tick_shape;
mod clip;
mod clip_chain;
mod clip_chain_frames;
mod clip_refusals;
mod clip_refusals_report;
mod clip_rounded;
mod clip_tree;
mod compiled_sheets;
mod corners;
mod css_element;
mod damage;
mod damage_check;
#[cfg(test)]
mod describe_counts_tests;
mod document;
mod document_images;
mod document_shapes;
mod dom_impl;
mod dom_keyed;
mod dom_write;
mod drawn_steps;
mod edit_decline;
mod error;
mod events;
mod few;
mod flag_holders;
mod focus;
mod focus_fixup;
mod focus_move;
mod focus_style;
mod focus_window;
mod font_checks;
mod frame_clock;
mod frame_extents;
mod framed_batches;
mod frames;
mod frames_check;
mod frames_draw;
mod html;
mod images;
mod img_checks;
mod inline_check;
mod instance;
mod instance_materialise;
mod instance_queries;
mod instance_restyle;
mod instance_view;
mod kept_batches;
#[cfg(debug_assertions)]
mod kept_batches_check;
mod kept_batches_keys;
mod kept_box;
#[cfg(test)]
mod kept_box_marks_tests;
#[cfg(test)]
mod kept_box_size_tests;
mod kept_checks;
mod kept_clips;
mod kept_hits;
mod kept_maps;
mod kept_order;
mod kept_order_check;
mod kept_order_splice;
mod kept_paint;
mod kept_paint_check;
mod kept_part;
mod kept_scene_check;
mod kept_shift;
mod kept_shift_items;
mod keyed_texts;
#[cfg(test)]
mod keyed_texts_tests;
mod keys;
mod keys_activate;
mod label_places;
mod lane_decline;
mod lay_out_text;
mod layout;
mod link;
#[cfg(test)]
mod restyle_pass_order_tests;
mod switch;
#[cfg(test)]
mod switch_is_tests;
mod viewport_signals;
pub use link::{Navigation, Opened};
mod media_checks;
mod node;
mod node_map;
mod number;
mod number_committed;
mod number_input;
mod number_scrub;
mod number_shown;
#[cfg(test)]
mod number_shown_tests;
mod number_text;
mod number_validity;
mod once_each;
mod order_splice;
mod order_splice_path;
mod paint;
mod paint_cause;
mod paint_chain_refusals;
mod paint_frames;
mod paint_inline;
mod paint_labels;
mod paint_lane_ink;
mod paint_order;
mod paint_outline;
mod paint_own;
mod paint_partial;
mod paint_partial_damage;
mod paint_partial_drawn;
mod paint_partial_read;
mod paint_refusals;
mod paint_skip;
mod paint_skip_check;
mod paint_skip_far;
mod paint_skip_list;
#[cfg(test)]
mod paint_skip_page;
mod paint_skip_reach;
mod painted;
mod painted_batches;
mod painted_positions;
mod painting;
mod placeholder;
mod placeholder_paint;
mod placement;
mod placement_changes;
mod placement_check;
mod placement_check_page;
mod placement_marks;
mod placement_walk;
mod range;
mod range_drag;
mod range_input;
mod range_paint;
mod reclaim;
// `Calcs::handles` is a debug build's
#[cfg(all(test, debug_assertions))]
mod removal_forgets_tests;
mod repaint;
#[cfg(debug_assertions)]
mod repaint_check;
mod resize_event;
mod restyle;
mod restyle_check;
mod restyle_children;
mod restyle_compiled;
mod restyle_pass;
mod restyle_scene;
mod restyle_share;
mod restyle_used;
mod run_bits;
mod scene_hit;
mod scene_hits;
mod scene_removed;
mod scene_sinks;
mod scene_takes;
mod scene_transforms;
mod scene_view;
mod scroll;
mod scroll_chains;
mod scroll_event;
mod scroll_reveal;
mod scrolling;
mod shortcuts;
mod slab;
mod slot_list;
#[cfg(test)]
mod slot_list_document_tests;
#[cfg(test)]
mod slot_list_inventory_tests;
mod slot_set;
mod splice_decline;
mod stacking;
mod style;
mod style_checks;
mod surfaces;
mod svg;
mod svg_basic_shape_checks;
mod svg_checks;
mod svg_limit;
mod svg_paint;
mod svg_path_checks;
mod svg_route;
mod svg_shape_checks;
mod svg_shapes;
mod svg_shapes_paint;
mod svg_style_checks;
mod tags;
#[cfg(feature = "test-support")]
pub mod test_items;
#[cfg(test)]
mod test_rows;
mod text_bridge;
mod text_counts;
mod text_delete;
mod text_field;
mod text_history;
mod text_input;
mod text_marks;
mod text_paint;
mod text_paste;
mod text_pointer;
mod text_selectionchange;
mod text_undo;
mod text_word;
mod thumb;
mod thumb_order;
mod thumbs_again;
mod tooltip_text;
mod tree;
mod typing;
mod update;
mod update_counts;
mod update_counts_read;
mod update_frame;
mod update_layout;
mod update_paint;

pub use a11y_drive::{Command, Held, Reply};
pub use a11y_error::AxError;
pub use a11y_mirror::{AxMirrorNode, AxPlace, AxRange, AxScroll, AxUpdate};
pub use a11y_mirror_counts::AxTakeCounts;
pub use a11y_mirror_owner::AxTaker;
pub use a11y_projection::{AxNode, chromium_name_for_aria};
pub use a11y_target::{AxTarget, AxWithin};
pub use a11y_tree::{AxElement, AxStates};
pub use canvas::CanvasFrom;
pub use check_inputs::INPUT_TYPES;
pub use clip_chain::{MAX_CLIP_CHAIN, MEASURED_CORPUS_CLIP_CHAIN, MEASURED_DEMOS_CLIP_CHAIN};
pub use damage::DamageDecline;
pub use document::Document;
pub use edit_decline::EditDecline;
pub use error::ElementError;
pub use events::Point;
pub use focus_style::Focus;
pub use frame_clock::{advance_frame_clock, frame_clock_wanted, frame_delta, frame_time};
pub use framed_batches::{BatchRows, FramedBatched, RowsOfBatches};
pub use frames_draw::{BatchFrame, FrameDraw};
pub use kept_batches_keys::{BatchKey, KeptBatched};
pub use keys::{Keystroke, Modifiers};
pub use lane_decline::LaneDecline;
pub use layout::BoxRect;
pub use number_validity::{RangeValidity, SetNumberError};
pub use painted::Painted;
pub use scene_view::SceneView;
pub use shortcuts::ShortcutModifier;
pub use splice_decline::SpliceDecline;
pub use style::{ALL_CURSORS, Cursor, SceneUsed, SheetHash};
pub use tags::FIRED as FIRED_EVENTS;
pub use tags::{LATER as LATER_TAGS, SUPPORTED as SUPPORTED_TAGS};
pub use text_bridge::{TextEdit, TextInput};
pub use update::Viewport;
pub use update_counts::UpdateCounts;
pub use vapors_dom::Rgba;
pub use viewport_signals::{
    Orientation, PrimaryInput, Size, orientation, set_primary_input, set_viewport_size,
    viewport_size,
};

/// What generated `.wisp` code names, so a page's crate need not depend
/// on `vapors-dom` itself. Not for use outside generated code.
#[doc(hidden)]
pub mod __wisp {
    pub use vapors_dom as dom;
}

mod hover_records;
pub use hover_records::FillChange;
