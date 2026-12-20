//! One fullscreen pass, scoped to the first-run window and its current GPU.
use crate::model::State;
use rune::compose::{DeviceKey, Frame};
use wgpu::*;

pub const LIGHT: u32 = 0x4c495445;

pub struct Lights {
    key: DeviceKey,
    format: TextureFormat,
    pipeline: RenderPipeline,
    buffer: Buffer,
    bindings: BindGroup,
}

impl Lights {
    fn new(device: &Device, key: DeviceKey, format: TextureFormat) -> Self {
        let module = device.create_shader_module(ShaderModuleDescriptor {
            label: Some("Echo light"),
            source: ShaderSource::Wgsl(
                format!(
                    "{}\n{}",
                    rune::render::CLIP_WGSL,
                    include_str!("light.wgsl")
                )
                .into(),
            ),
        });
        let pipeline = device.create_render_pipeline(&RenderPipelineDescriptor {
            label: Some("First light"),
            layout: None,
            vertex: VertexState {
                module: &module,
                entry_point: Some("vs"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            primitive: PrimitiveState::default(),
            depth_stencil: None,
            multisample: Default::default(),
            fragment: Some(FragmentState {
                module: &module,
                entry_point: Some("fs"),
                compilation_options: Default::default(),
                targets: &[Some(ColorTargetState {
                    format,
                    blend: Some(BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                    write_mask: ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        });
        let buffer = device.create_buffer(&BufferDescriptor {
            label: Some("Light parameters"),
            size: 80,
            usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let bindings = device.create_bind_group(&BindGroupDescriptor {
            label: None,
            layout: &pipeline.get_bind_group_layout(0),
            entries: &[BindGroupEntry {
                binding: 0,
                resource: buffer.as_entire_binding(),
            }],
        });
        Self {
            key,
            format,
            pipeline,
            buffer,
            bindings,
        }
    }

    pub fn render(slot: &mut Option<Self>, f: &mut Frame<'_, State>) {
        let key = f.device_key();
        let clear = f.rt.clear_color();
        f.ui.prepare(
            f.device,
            f.queue,
            &mut f.rt.text.atlas,
            &f.rt.instances,
            f.size,
        );
        f.ui.draw_with(f.encoder, f.target, clear, &mut |pass, site| {
            if site.mark != LIGHT {
                return;
            }
            if slot
                .as_ref()
                .is_none_or(|fx| fx.key != key || fx.format != site.format)
            {
                *slot = Some(Self::new(f.device, key, site.format));
            }
            let fx = slot.as_ref().unwrap();
            let params = [
                site.instance.rect,
                site.instance.clip,
                site.instance.fade.map(f32::from_bits),
                [
                    site.origin[0],
                    site.origin[1],
                    site.srgb_blend as u8 as f32,
                    0.,
                ],
                site.data,
            ];
            let data = params.map(|v| v.map(f32::to_ne_bytes));
            f.queue
                .write_buffer(&fx.buffer, 0, data.as_flattened().as_flattened());
            pass.set_pipeline(&fx.pipeline);
            pass.set_bind_group(0, &fx.bindings, &[]);
            pass.draw(0..3, 0..1);
        });
    }
}
