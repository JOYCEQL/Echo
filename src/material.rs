//! Static, device-pixel grain in Rune's painter stream; no bitmap or idle animation.
use rune::compose::{Compositor, DeviceKey, Frame};
use rune::render::KIND_EFFECT;
use rune_fx::{Fx, FxFrame, FxOptions, FxRenderer, FxSlot, GrainParams, Shape};

#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Settings {
    pub grain: u8,
    #[serde(default)]
    pub mode: LookMode,
    #[serde(default)]
    pub palette: SidebarPalette,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum LookMode {
    Auto,
    #[default]
    Light,
    Dark,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum SidebarPalette {
    #[default]
    Apricot,
    Peach,
    Wisteria,
    SeaSalt,
    Celadon,
    Cloud,
}

impl SidebarPalette {
    pub const ALL: [(Self, &'static str, &'static str); 6] = [
        (Self::Apricot, "奶杏", "sidebar-apricot"),
        (Self::Peach, "白桃", "sidebar-peach"),
        (Self::Wisteria, "藤雾", "sidebar-wisteria"),
        (Self::SeaSalt, "海盐", "sidebar-sea-salt"),
        (Self::Celadon, "青瓷", "sidebar-celadon"),
        (Self::Cloud, "云灰", "sidebar-cloud"),
    ];

    // Store a single choice. A system appearance change only swaps the stops.
    pub fn stops(self, dark: bool) -> [(f32, rune::Color); 3] {
        use crate::ui::c;
        let (day, night) = match self {
            Self::Apricot => ([0xf8debe, 0xfff4df, 0xf7e6d5], [0x58463b, 0x3e3937, 0x493d37]),
            Self::Peach => ([0xf8d9d6, 0xfff1e7, 0xfadfc4], [0x584048, 0x42363a, 0x524039]),
            Self::Wisteria => ([0xdedbf7, 0xf2eefa, 0xf3dfe8], [0x494663, 0x393849, 0x493d4d]),
            Self::SeaSalt => ([0xcee1f9, 0xe8f0fa, 0xf5f0e7], [0x354c66, 0x303c50, 0x40414a]),
            Self::Celadon => ([0xcfe7dd, 0xedf4e9, 0xf5ebd6], [0x334e4a, 0x333f40, 0x414337]),
            Self::Cloud => ([0xdddfe2, 0xf2f3f3, 0xeae8e5], [0x44484e, 0x373a40, 0x3b3a3d]),
        };
        let [top, middle, bottom] = if dark { night } else { day };
        [(0., c(top).alpha(0.87)), (0.46, c(middle).alpha(0.78)), (1., c(bottom).alpha(0.86))]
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
    lights: Option<crate::onboarding::Lights>,
}

impl Compositor<crate::model::State> for MaterialCompositor {
    fn render(&mut self, f: &mut Frame<'_, crate::model::State>) {
        if f.rt.state.onboarding.is_some() {
            crate::onboarding::Lights::render(&mut self.lights, f);
            return;
        }
        self.lights = None;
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
