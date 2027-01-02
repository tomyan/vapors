//! Tests: the dashboard laid out headless at the spec window size.
mod behaviour;
mod behaviour_top;
mod changed_hover;
mod chart_heights;
mod chart_oracle;
mod chart_rows;
mod compact_expected;
mod compact_rows_run;
mod compare_splice;
mod content_rows;
mod controls_behaviour;
mod data_colours;
mod data_colours_oracle;
mod e712_work;
mod filter_restyles;
mod filter_rows;
mod filter_work;
mod fixed_text;
mod foreign_holes;
mod gpu_compare_pixels;
mod gpu_filter_band_pixels;
mod hole_mount;
mod hole_pages;
mod hole_probe;
mod hole_rows;
mod instance_rows;
#[cfg(feature = "e712-node-free")]
mod instance_rows_glide;
#[cfg(feature = "e712-node-free")]
mod instance_rows_mirror;
#[cfg(feature = "e712-node-free")]
mod instance_rows_mutation;
#[cfg(feature = "e712-node-free")]
mod instance_rows_node_free;
#[cfg(feature = "e712-node-free")]
mod instance_rows_order;
#[cfg(feature = "e712-node-free")]
mod instance_rows_pointer;
#[cfg(feature = "e712-node-free")]
mod instance_rows_queries;
#[cfg(feature = "e712-node-free")]
mod instance_rows_refusals;
#[cfg(feature = "e712-diag")]
mod instance_rows_removed_direct_mount;
#[cfg(feature = "e712-diag")]
mod instance_rows_removed_reuse;
#[cfg(feature = "e712-diag")]
mod instance_rows_removed_runs;
#[cfg(feature = "e712-node-free")]
mod instance_rows_reserved;
#[cfg(feature = "e712-node-free")]
mod instance_rows_sweep_quiet;
#[cfg(feature = "e712-diag")]
mod instance_rows_template_share;
mod lane_rows;
mod layout;
mod layout_work;
mod list_behaviour;
mod list_layout;
mod list_million;
mod list_resize;
mod list_support;
mod listen_rows;
mod live_behaviour;
mod live_rows;
mod live_switch;
mod long_search;
mod menu;
mod menu_anchor;
mod mixed_controls;
mod mixed_css_work;
mod mixed_read;
mod mixed_rows_counts;
mod mixed_rows_parity;
mod mixed_support;
mod node_free_fling;
mod node_free_interactions;
mod order_parts;
mod order_row_wheel;
mod order_rows;
mod orders_behaviour;
mod orders_clip;
mod pages;
mod progress_fill;
mod resize_counts;
mod root_pair_parity;
mod search_hint;
mod search_vacate;
mod sidebar_regions_parity;
mod stale_scroll_target;
mod support;
mod switch_keys;
mod switch_knob;
mod switches;
mod text_flush;
mod text_rows;
mod ui_holes;
mod work_counts;
