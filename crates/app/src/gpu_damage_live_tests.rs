//! A frame that keeps its paint but renders live content again shows
//! the new render: a `gpu-surface` invalidated on an app whose target
//! keeps a retained image (`retained_frame.rs`) equals a full draw.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use vapors_dom::Dom;
use vapors_elements::Document;
use vapors_gpu_harness::gpu;
use vapors_text::FontSystem;

use crate::gpu_hover_tests::draw;
use crate::{ElementsApp, SurfaceError, SurfaceFrame, SurfaceHandle, SurfaceRenderer, SurfaceSize};

const SIZE: u32 = 64;
const RED: [u8; 4] = [255, 0, 0, 255];
const BLUE: [u8; 4] = [0, 0, 255, 255];

/// Fills its surface with whatever colour `rgba` holds when it renders.
struct Shifting {
    rgba: Rc<Cell<[u8; 4]>>,
}

impl SurfaceRenderer for Shifting {
    fn mount(&mut self, _device: &wgpu::Device) -> Result<(), SurfaceError> {
        Ok(())
    }

    fn resize(&mut self, _device: &wgpu::Device, _size: SurfaceSize) -> Result<(), SurfaceError> {
        Ok(())
    }

    fn render(&mut self, frame: SurfaceFrame<'_>) -> Result<(), SurfaceError> {
        let [r, g, b, a] = self.rgba.get().map(|c| f64::from(c) / 255.0);
        frame
            .encoder
            .begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("shifting"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: frame.view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color { r, g, b, a }),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                ..Default::default()
            });
        Ok(())
    }
}

/// A page showing one 16 x 16 surface named `track`.
fn page() -> Rc<RefCell<Document>> {
    let mut doc = Document::new(FontSystem::bundle_only());
    let css = "html, body { margin: 0; background-color: #ffffff; } \
        .track { display: block; width: 16px; height: 16px; margin: 8px; }";
    doc.add_stylesheet("live.css", css).expect("parses");
    let track = doc.create_element("gpu-surface");
    doc.set_attribute(track, "class", "track");
    doc.set_attribute(track, "name", "track");
    let body = doc.body();
    doc.append(body, track);
    Rc::new(RefCell::new(doc))
}

/// An app on `doc` with a `Shifting` renderer mounted, its handle and
/// its colour.
fn mounted(
    doc: &Rc<RefCell<Document>>,
    rgba: [u8; 4],
) -> (ElementsApp, SurfaceHandle, Rc<Cell<[u8; 4]>>) {
    let mut app = ElementsApp::new(doc.clone());
    let colour = Rc::new(Cell::new(rgba));
    let renderer = Shifting {
        rgba: Rc::clone(&colour),
    };
    let handle = app.mount("track", Box::new(renderer)).expect("mounts");
    (app, handle, colour)
}

#[test]
fn gpu_a_surface_invalidated_on_a_kept_paint_shows_its_new_render() {
    // Given: an app that has drawn its surface red
    let gpu = gpu();
    let (mut app, handle, colour) = mounted(&page(), RED);
    draw(&mut app, &gpu, SIZE);

    // When: the surface renders blue on a frame that changes no box
    colour.set(BLUE);
    handle.invalidate().expect("mounted");
    let pixels = draw(&mut app, &gpu, SIZE);

    // Then: the frame equals a full draw of the surface blue
    let twin = page();
    let (mut full, _, _) = mounted(&twin, BLUE);
    assert!(
        pixels == draw(&mut full, &gpu, SIZE),
        "the frame shows the surface's last render, not its new one"
    );
}
