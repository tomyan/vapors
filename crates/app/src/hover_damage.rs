use vapors_dom::NodeId;
use vapors_elements::{Document, FillChange};
use vapors_renderer::FrameEncoder;
use vapors_scene::{Rect, Scissor, Size};

pub(crate) struct Snapshot {
    node: NodeId,
    epoch: u64,
    rect: Rect,
}
impl Snapshot {
    pub(crate) fn capture(doc: &Document) -> Option<Self> {
        let (node, b) = doc.hover_fill_box()?;
        let p = doc.painted()?;
        if !p.can_retain_hover_backing() {
            return None;
        }
        let s = p.scale();
        Some(Self {
            node,
            epoch: p.paint_epoch(),
            rect: Rect::new(b.x * s, b.y * s, (b.x + b.width) * s, (b.y + b.height) * s),
        })
    }
    pub(crate) fn transition(&self, next: &Self, doc: &Document, size: Size) -> Option<Transition> {
        let fills = doc.painted()?.changed_fills(self.epoch)?;
        if self.node == next.node || fills.len() != 2 {
            return None;
        }
        let old = *fills
            .iter()
            .find(|c| c.node == self.node && c.quad.rect == self.rect)?;
        let new = *fills
            .iter()
            .find(|c| c.node == next.node && c.quad.rect == next.rect)?;
        let clip = |r: Rect| {
            Rect::new(
                r.left.floor(),
                r.top.floor(),
                r.right.ceil(),
                r.bottom.ceil(),
            )
            .scissor(size)
        };
        Some(Transition {
            old,
            new,
            old_region: clip(old.bounds)?,
            new_region: clip(new.bounds)?,
            both: clip(old.bounds.union(new.bounds))?,
        })
    }
}
pub(crate) struct Transition {
    old: FillChange,
    new: FillChange,
    old_region: Scissor,
    new_region: Scissor,
    both: Scissor,
}
pub(crate) struct Saved {
    source: FillChange,
    region: Scissor,
    pixels: wgpu::Texture,
}
fn origin(r: Scissor) -> wgpu::Origin3d {
    wgpu::Origin3d {
        x: r.x,
        y: r.y,
        z: 0,
    }
}
fn copy(
    enc: &FrameEncoder,
    from: (&wgpu::Texture, wgpu::Origin3d),
    to: (&wgpu::Texture, wgpu::Origin3d),
    r: Scissor,
) {
    let mut src = from.0.as_image_copy();
    src.origin = from.1;
    let mut dst = to.0.as_image_copy();
    dst.origin = to.1;
    enc.record(|e| {
        e.copy_texture_to_texture(
            src,
            dst,
            wgpu::Extent3d {
                width: r.width,
                height: r.height,
                depth_or_array_layers: 1,
            },
        )
    });
}
impl Transition {
    pub(crate) fn prepare(
        &self,
        saved: &mut Option<Saved>,
        device: &wgpu::Device,
        enc: &FrameEncoder,
        back: &wgpu::Texture,
    ) -> (Scissor, bool) {
        if !separate(self.old_region, self.new_region) {
            *saved = None;
            return (self.both, false);
        }
        let old = saved.take();
        let compatible = old.as_ref().is_some_and(|s| {
            let mut baseline = self.old.quad;
            baseline.background = self.old.after;
            let mut saved_fill = s.source.quad;
            saved_fill.background = s.source.before;
            s.source.node == self.old.node
                && s.region == self.old_region
                && s.source.clip == self.old.clip
                && baseline == saved_fill
        });
        if compatible {
            copy(
                enc,
                (&old.as_ref().unwrap().pixels, wgpu::Origin3d::ZERO),
                (back, origin(self.old_region)),
                self.old_region,
            );
        }
        let r = self.new_region;
        let pixels = old
            .map(|s| s.pixels)
            .filter(|p| p.width() == r.width && p.height() == r.height)
            .unwrap_or_else(|| {
                device.create_texture(&wgpu::TextureDescriptor {
                    label: Some("unhovered fill region"),
                    size: wgpu::Extent3d {
                        width: r.width,
                        height: r.height,
                        depth_or_array_layers: 1,
                    },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format: back.format(),
                    usage: wgpu::TextureUsages::COPY_SRC | wgpu::TextureUsages::COPY_DST,
                    view_formats: &[],
                })
            });
        copy(enc, (back, origin(r)), (&pixels, wgpu::Origin3d::ZERO), r);
        *saved = Some(Saved {
            source: self.new,
            region: r,
            pixels,
        });
        (if compatible { r } else { self.both }, compatible)
    }
}

fn separate(old: Scissor, new: Scissor) -> bool {
    old.intersect(new).is_none()
}

pub(crate) fn eligible(samples: vapors_renderer::Samples, usage: wgpu::TextureUsages) -> bool {
    samples == vapors_renderer::Samples::One && usage.contains(wgpu::TextureUsages::COPY_DST)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn hover_307_requires_single_sample_copyable_target() {
        use vapors_renderer::Samples;
        let usage = wgpu::TextureUsages::COPY_DST;
        assert!(eligible(Samples::One, usage));
        assert!(!eligible(Samples::Four, usage));
        assert!(!eligible(
            Samples::One,
            wgpu::TextureUsages::RENDER_ATTACHMENT
        ));
    }
    #[test]
    fn hover_307_disables_restoration_when_touching_or_fractional_rows_share_fringe_pixels() {
        let region = |top: f32| {
            Rect::new(0., (top - 1.).floor(), 100., (top + 27.).ceil())
                .scissor(Size {
                    width: 100,
                    height: 200,
                })
                .unwrap()
        };
        assert!(separate(region(20.), region(124.)));
        assert!(!separate(region(20.), region(46.)));
        assert!(!separate(region(20.25), region(46.25)));
    }
}
