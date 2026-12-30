//! A template not listed in document order mounts ordinary (N1 §3.1): a
//! compact row reports its members' refusals in template order, which
//! equals selection off's only for a template in preorder.

use vapors_dom::StyleKey;
use vapors_dom::instance::{Template, TemplateNode};

use super::mount_page::{ROW, element, key, record};
use super::mount_tests::mounted_ordinary;

static FIRST: StyleKey = key("span", &["cell", ""]);
static SIBLING: StyleKey = key("i", &["cell", ""]);
static CHILD: StyleKey = key("b", &["cell", ""]);
/// The first member's child listed after the first member's sibling;
/// each refused, with its own tag, so the order shows in the errors.
static OUT_OF_ORDER_ROW: Template = Template {
    site: "crates/elements/tests/instance_mount.wisp",
    nodes: &[
        TemplateNode {
            parent: None,
            kind: element(&ROW),
        },
        TemplateNode {
            parent: Some(0),
            kind: element(&FIRST),
        },
        TemplateNode {
            parent: Some(0),
            kind: element(&SIBLING),
        },
        TemplateNode {
            parent: Some(1),
            kind: element(&CHILD),
        },
    ],
};

#[test]
fn a_template_not_in_document_order_mounts_ordinary() {
    mounted_ordinary(
        &OUT_OF_ORDER_ROW,
        &|| record(""),
        "child after its parent's sibling",
    );
}
