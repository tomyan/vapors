//! Clearing regions of the retained image (`retained_frame.rs`) to the
//! canvas colour before they are painted again: a triangle over the
//! whole target drawn under each region's scissor, in the frame's pass,
//! written without blending, as a clear writes. It replaces a second
//! full-size image of the canvas colour copied over each region, which
//! doubled the retained image's memory.

use vapors_renderer::pipelines::{render_pipeline, shader_module};
use vapors_renderer::{Samples, Target};
use vapors_scene::{Color, Scissor};

/// The pipeline, its colour and the colour it was last given.
pub(crate) struct RegionClear {
    pipeline: wgpu::RenderPipeline,
    colour: wgpu::Buffer,
    bind_group: wgpu::BindGroup,
    written: Option<Color>,
}

impl RegionClear {
    /// For targets of `format`, one sample.
    pub(crate) fn new(device: &wgpu::Device, format: wgpu::TextureFormat) -> Self {
        let layout = bind_group_layout(device);
        let colour = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("region clear colour"),
            size: 16,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("region clear"),
            layout: &layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: colour.as_entire_binding(),
            }],
        });
        Self {
            pipeline: pipeline(device, &layout, format),
            colour,
            bind_group,
            written: None,
        }
    }

    /// Overwrites each of `regions` of `target` with `canvas`.
    pub(crate) fn clear(&mut self, target: &Target<'_>, regions: &[Scissor], canvas: Color) {
        if self.written != Some(canvas) {
            let bytes: Vec<u8> = [canvas.r, canvas.g, canvas.b, canvas.a]
                .iter()
                .flat_map(|c| c.to_le_bytes())
                .collect();
            target.queue.write_buffer(&self.colour, 0, &bytes);
            self.written = Some(canvas);
        }
        for &region in regions {
            let target = Target {
                scissor: Some(region),
                ..*target
            };
            target.draw_pass(("region clear", Samples::One), |pass| {
                pass.set_pipeline(&self.pipeline);
                pass.set_bind_group(0, &self.bind_group, &[]);
                pass.draw(0..3, 0..1);
            });
        }
    }
}

fn bind_group_layout(device: &wgpu::Device) -> wgpu::BindGroupLayout {
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("region clear"),
        entries: &[wgpu::BindGroupLayoutEntry {
            binding: 0,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Uniform,
                has_dynamic_offset: false,
                min_binding_size: None,
            },
            count: None,
        }],
    })
}

fn pipeline(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    format: wgpu::TextureFormat,
) -> wgpu::RenderPipeline {
    let shader = shader_module(
        device,
        wgpu::ShaderModuleDescriptor {
            label: Some("region clear"),
            source: wgpu::ShaderSource::Wgsl(include_str!("region_clear.wgsl").into()),
        },
    );
    let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("region clear"),
        bind_group_layouts: &[Some(layout)],
        immediate_size: 0,
    });
    render_pipeline(
        device,
        &wgpu::RenderPipelineDescriptor {
            label: Some("region clear"),
            layout: Some(&layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_main"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                buffers: &[],
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_main"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            multiview_mask: None,
            cache: None,
        },
    )
}
