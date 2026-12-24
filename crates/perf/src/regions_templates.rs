//! The templates `vapors-regions-measure` mounts, by name: the bench's
//! order row and message card, and plain cards of 3 to 8 elements, flat
//! and nested, near the region selection's boundary (E627/E628 D3).

use std::any::Any;
use std::cell::RefCell;
use std::rc::Rc;

use vapors_dom::NodeId;
use vapors_elements::Document;

use crate::region_message_card::{RegionMessageCard, RegionMessageCardProps};
use crate::region_order_row::{RegionOrderRow, RegionOrderRowProps};
use crate::shape_deep4::{ShapeDeep4, ShapeDeep4Props};
use crate::shape_deep6::{ShapeDeep6, ShapeDeep6Props};
use crate::shape_flat3::{ShapeFlat3, ShapeFlat3Props};
use crate::shape_flat4::{ShapeFlat4, ShapeFlat4Props};
use crate::shape_flat5::{ShapeFlat5, ShapeFlat5Props};
use crate::shape_flat6::{ShapeFlat6, ShapeFlat6Props};
use crate::shape_flat8::{ShapeFlat8, ShapeFlat8Props};

/// The template names `mount_one` knows.
pub const NAMES: [&str; 9] = [
    "orders", "messages", "flat3", "flat4", "flat5", "flat6", "flat8", "deep4", "deep6",
];

/// One instance of the template `name` under `body`.
///
/// # Panics
/// On a name not in [`NAMES`], naming it.
pub fn mount_one(doc: &Rc<RefCell<Document>>, body: NodeId, name: &str) -> Box<dyn Any> {
    match name {
        "orders" => Box::new(RegionOrderRow::mount(
            doc,
            body,
            RegionOrderRowProps::default(),
        )),
        "messages" => Box::new(RegionMessageCard::mount(
            doc,
            body,
            RegionMessageCardProps::default(),
        )),
        "flat3" => Box::new(ShapeFlat3::mount(doc, body, ShapeFlat3Props::default())),
        "flat4" => Box::new(ShapeFlat4::mount(doc, body, ShapeFlat4Props::default())),
        "flat5" => Box::new(ShapeFlat5::mount(doc, body, ShapeFlat5Props::default())),
        "flat6" => Box::new(ShapeFlat6::mount(doc, body, ShapeFlat6Props::default())),
        "flat8" => Box::new(ShapeFlat8::mount(doc, body, ShapeFlat8Props::default())),
        "deep4" => Box::new(ShapeDeep4::mount(doc, body, ShapeDeep4Props::default())),
        "deep6" => Box::new(ShapeDeep6::mount(doc, body, ShapeDeep6Props::default())),
        other => panic!("template {other}: not one of {NAMES:?} (regions_templates.rs)"),
    }
}
