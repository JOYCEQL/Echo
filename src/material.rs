//! Static, device-pixel grain in Rune's painter stream; no bitmap or idle animation.
use rune::compose::{Compositor, DeviceKey, Frame};
use rune::render::KIND_EFFECT;
use rune_fx::{Fx, FxFrame, FxOptions, FxRenderer, FxSlot, GrainParams, Shape};

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Settings {
    pub grain: u8,
    #[serde(default)]
    pub mode: LookMode,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum LookMode {
    Auto,
    #[default]
    Light,
    Dark,
}
impl Default for Settings {
    fn default() -> Self {
        Self { grain: 0, mode: LookMode::Light }
    }
}
impl Settings {
    // The editor has its own white sheet above the shared glass.
    pub fn sheet_opacity(&self, system_dark: bool) -> f32 {
        if self.is_dark(system_dark) { 0.73 } else { 0.75 }
    }

    pub fn coating_opacity(&self, system_dark: bool) -> f32 {
        if self.is_dark(system_dark) { 0.68 } else { 0.38 }
    }

    pub fn is_dark(&self, system_dark: bool) -> bool {
        match self.mode {
            LookMode::Light => false,
            LookMode::Dark => true,
            LookMode::Auto => system_dark,
        }
    }

    pub fn tint(&self, system_dark: bool) -> rune::Color {
        let dark = self.is_dark(system_dark);
        crate::ui::c(if dark { 0x1f2022 } else { 0xfffeff })
    }

    #[cfg(target_os = "macos")]
    pub fn native_backdrop(&self, system_dark: bool) -> rune::SystemMaterial {
        let dark = self.is_dark(system_dark);
        let glass = !dark && objc2::runtime::AnyClass::get(c"NSGlassEffectView").is_some();
        rune::SystemMaterial::WindowBackdrop(rune::WindowBackdrop::new(
            &[self.tint(system_dark)], self.coating_opacity(system_dark), dark, glass,
        ))
    }
}

pub const GRAIN: u32 = 0x4543484f;

#[derive(Default)]
pub struct MaterialCompositor {
    renderer: Option<(DeviceKey, FxRenderer)>,
}

impl Compositor<crate::model::State> for MaterialCompositor {
    fn render(&mut self, f: &mut Frame<'_, crate::model::State>) {
        let slots: Vec<_> =
            f.rt.instances
                .iter()
                .enumerate()
                .filter(|(n, i)| i.params[1] == KIND_EFFECT && f.rt.marks.get(*n) == Some(&GRAIN))
                .map(|(n, i)| (n as u32, *i))
                .collect();
        if slots.is_empty() {
            self.renderer = None;
            f.draw_ui();
            return;
        }
        let key = f.device_key();
        if self.renderer.as_ref().is_none_or(|(old, _)| *old != key) {
            self.renderer = Some((
                key,
                FxRenderer::new(f.device, f.format, FxOptions::default()),
            ));
        }
        let (_, fx) = self
            .renderer
            .as_mut()
            .expect("material renderer initialized for this device");
        fx.set_srgb_blend(f.srgb_blend());
        fx.add_format(f.device, f.format);
        fx.add_format(f.device, wgpu::TextureFormat::Rgba16Float);
        let layers: Vec<_> = slots
            .iter()
            .map(|(_, i)| {
                let scale = i.params[3];
                let [x, y, w, h] = i.rect.map(|v| v / scale);
                let radius = i.radii.iter().fold(0.0_f32, |r, v| r.max(v.abs())) / scale;
                Fx::grain(GrainParams {
                    // 100% is the previously calibrated strong grain; the default is softer.
                    amount: 0.18 * f.rt.state.sidebar_material.grain as f32 / 100.
                        * f.rt.state.sidebar_material.sheet_opacity(f.rt.state.system_dark.get()),
                    fps: 0.0,
                    feather: 0.0,
                })
                .on(Shape::rounded(x, y, w, h, radius))
                .seed(42)
                .at(0.0)
            })
            .collect();
        let placements: Vec<_> = slots
            .iter()
            .map(|(_, i)| FxSlot::default().scale(i.params[3]).clip(i.clip, i.fade))
            .collect();
        fx.prepare_with_slots(
            f.device,
            f.queue,
            &FxFrame {
                viewport: [f.size.0, f.size.1],
                scale: 1.0,
                layers: &layers,
                backdrop: None,
                sources: &[],
            },
            &placements,
        );
        let clear = f.rt.clear_color();
        f.ui.prepare(
            f.device,
            f.queue,
            &mut f.rt.text.atlas,
            &f.rt.instances,
            f.size,
        );
        f.ui.draw_with(f.encoder, f.target, clear, &mut |pass, site| {
            if site.mark == GRAIN {
                let idx = slots
                    .iter()
                    .position(|(n, _)| *n == site.index)
                    .expect("grain slot was prepared");
                fx.draw_layer_in(pass, site.format, site.origin, idx);
            }
        });
    }
}
