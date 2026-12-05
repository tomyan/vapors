//! The layout corpus: each `fixtures/<name>.wisp` is a component with a
//! `<style>` and static HTML and no script, so the same file is a page
//! Chromium can load. `fixtures/<name>.boxes.json` holds Chromium's
//! border box for every element, written by
//! `cargo run -p vapors-elements-corpus --example layout_oracle`, and
//! `tests/corpus.rs` checks vapors-elements' layout against it.

use std::cell::RefCell;
use std::rc::Rc;

use vapors_dom::NodeId;
use vapors_elements::Document;

include!(concat!(env!("OUT_DIR"), "/wisp.rs"));

pub mod answer_files;
pub mod ax;
pub mod ax_projection;
pub mod ax_tree;
mod ax_value;
mod events_action;
pub mod events_compare;
mod events_expect;
mod events_fields;
pub mod events_input;
pub mod events_oracle;
pub mod events_play;
mod events_recording;
pub mod events_script;
pub mod events_steps;
mod events_unmet;
pub mod events_vapors;
pub mod oracle;
pub mod oracle_files;
pub mod page;
pub mod paint_check;
pub mod paint_reference;
mod paint_reference_capture;
mod paint_reference_states;
pub mod web_input;

/// Mounts a fixture's component into `parent`.
pub type Mount = fn(&Rc<RefCell<Document>>, NodeId);

/// A fixture: its name (the file stem), its `<style>`, and its mount.
pub struct Fixture {
    /// The file stem under `fixtures/`.
    pub name: &'static str,
    /// The component's `<style>` text.
    pub style: &'static str,
    /// Mounts it, leaking the component so it stays mounted.
    pub mount: Mount,
}

macro_rules! fixtures {
    ($($module:ident :: $component:ident),* $(,)?) => {
        /// Every fixture, by name. A `.wisp` under `fixtures/` that is not
        /// listed here fails `every_fixture_file_is_listed`.
        #[must_use]
        pub fn all() -> Vec<Fixture> {
            vec![$(Fixture {
                name: stringify!($module),
                style: $module::STYLE,
                mount: |dom, parent| {
                    std::mem::forget($module::$component::mount(dom, parent, Default::default()));
                },
            }),*]
        }
    };
}

fixtures![
    abs_block_fit_content::AbsBlockFitContent,
    appearance::Appearance,
    block_margins::BlockMargins,
    borders::Borders,
    buttons::Buttons,
    capture::Capture,
    centred_panel::CentredPanel,
    checkbox::Checkbox,
    checkbox_paint::CheckboxPaint,
    clicks::Clicks,
    clipping::Clipping,
    combobox::Combobox,
    cross_drag::CrossDrag,
    flex_row::FlexRow,
    focus::Focus,
    grid_tracks::GridTracks,
    hello_box::HelloBox,
    icon_curves_paint::IconCurvesPaint,
    icon_names::IconNames,
    icon_paint_css::IconPaintCss,
    icons_paint::IconsPaint,
    image_paint::ImagePaint,
    images::Images,
    inline_text::InlineText,
    lane_list_paint::LaneListPaint,
    live_switch::LiveSwitch,
    names::Names,
    number::Number,
    outline_paint::OutlinePaint,
    paint_boxes::PaintBoxes,
    positioned::Positioned,
    progress_fill::ProgressFill,
    range::Range,
    resized_list::ResizedList,
    resized_readers::ResizedReaders,
    roles::Roles,
    rounded_box::RoundedBox,
    rounded_clip::RoundedClip,
    scrolling::Scrolling,
    shell::Shell,
    sizing::Sizing,
    stacking::Stacking,
    svg_shapes_paint::SvgShapesPaint,
    text::Text,
    text_align::TextAlign,
    text_line_box_paint::TextLineBoxPaint,
    text_wrap::TextWrap,
    titles::Titles,
    undo::Undo,
    words::Words,
];
