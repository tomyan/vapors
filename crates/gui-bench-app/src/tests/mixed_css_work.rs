//! A measurement: mixed rows whose cell rules read the row's class, its
//! hover and the previous cell (`tests/pages/mixed_css.wisp`), mounted
//! with instances on and off. Each cell mounts compact and is made
//! ordinary at its first restyle, so this counts what mounting it
//! compact first costs against building it node by node. Run under
//! Callgrind with `--toggle-collect` on `e712_measured`: one dump per
//! part (mount, first update, hover a row, idle update).

use vapors_elements::{Document, Viewport};
use vapors_signals::Signal;

use super::e712_work::e712_measured;
use super::hole_mount::document;
use super::hole_pages::mixed_css_rows::{MixedCssRows, MixedCssRowsProps};
use super::mixed_controls::MixedControls;

const VIEW: Viewport = Viewport {
    width: 900.0,
    height: 4000.0,
    scale: 1.0,
};

#[test]
#[ignore = "measurement: run with --include-ignored under Callgrind, CSS_ROWS and CSS_INSTANCES set"]
fn mixed_css_work() {
    let rows: usize = std::env::var("CSS_ROWS").map_or(100, |r| r.parse().expect("CSS_ROWS"));
    let instances = std::env::var("CSS_INSTANCES").map_or(true, |v| v != "0");
    let (dom, body) = document();
    dom.borrow_mut().set_instances(instances);
    let props = MixedCssRowsProps {
        keys: Signal::new((0..rows).collect()),
        controls: vapors_dom::Required::Given(MixedControls::new()),
    };
    let (mut props, mut page) = (Some(props), None);
    e712_measured(&mut || {
        let props = props.take().expect("mounted once");
        page = Some(MixedCssRows::mount(&dom, body, props));
    });
    let update = || {
        dom.borrow_mut().update(VIEW).expect("the rows lay out");
    };
    e712_measured(&mut || update());
    report(&dom.borrow(), "first update");
    e712_measured(&mut || {
        Document::pointer_moved(&dom, [20.0, 15.0]);
        update();
    });
    report(&dom.borrow(), "hover");
    e712_measured(&mut || update());
    drop(page);
}

fn report(doc: &Document, step: &str) {
    eprintln!("mixed-css step {step} compact {:?}", doc.compact_counts());
}
