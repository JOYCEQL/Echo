//! Tool presets and per-element attributes. No UI callbacks in this module.
use super::*;
#[derive(Clone, Copy, Debug, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Pattern {
    #[default]
    Solid,
    Hachure,
    #[serde(rename = "cross-hatch")]
    CrossHatch,
    Zigzag,
}
#[derive(Clone, Copy, Debug, PartialEq, Default, Serialize, Deserialize)]
pub enum Route {
    #[default]
    Straight,
    Curve,
    Elbow,
}
#[derive(Clone, Copy, Debug, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Tip {
    #[default]
    Arrow,
    Triangle,
    Bar,
    Dot,
    Diamond,
    #[serde(rename = "circle_outline")]
    Circle,
}
#[derive(Clone, Copy, Debug, PartialEq, Default, Serialize, Deserialize)]
pub enum Face {
    #[default]
    Sans,
    Hand,
    Serif,
    Mono,
}
#[derive(Clone, Copy, Debug, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Justify {
    Left,
    #[default]
    Center,
    Right,
}
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Appearance {
    pub pattern: Pattern,
    pub rough: u8,
    pub rounded: bool,
    pub opacity: u8,
    pub route: Route,
    pub tips: [Option<Tip>; 2],
    pub face: Face,
    pub justify: Justify,
    pub pressure: bool,
}
impl Default for Appearance {
    fn default() -> Self {
        Self {
            pattern: Pattern::Solid,
            rough: 1,
            rounded: true,
            opacity: 100,
            route: Route::Straight,
            tips: [None, Some(Tip::Arrow)],
            face: Face::Sans,
            justify: Justify::Center,
            pressure: true,
        }
    }
}
#[derive(Clone, Copy, PartialEq)]
pub enum Property {
    Ink(usize),
    Color(u32),
    Background(Option<u32>),
    Width(f32),
    Stroke(Stroke),
    Pattern(Pattern),
    Rough(u8),
    Rounded(bool),
    Opacity(u8),
    Route(Route),
    Tip(usize, Option<Tip>),
    Face(Face),
    Size(f32),
    Justify(Justify),
    Pressure(bool),
}
impl Item {
    pub fn set(&mut self, attr: Property) {
        use Property::*;
        match attr {
            Ink(index) => {
                if index < INKS.len() {
                    self.ink = index;
                    self.foreground = None;
                }
            }
            Color(rgb) => self.foreground = Some(rgb),
            Background(rgb) => {
                self.background = rgb;
                self.filled = rgb.is_some();
            }
            Width(width) => self.width = width.clamp(0.5, 12.),
            Stroke(style) => self.stroke = style,
            Pattern(pattern) => {
                self.style.pattern = pattern;
                self.filled = true;
            }
            Rough(n) => self.style.rough = n.min(2),
            Rounded(on) => self.style.rounded = on,
            Opacity(value) => self.style.opacity = value.min(100),
            Route(route) => self.style.route = route,
            Tip(side, tip) => {
                if side < 2 {
                    self.style.tips[side] = tip
                }
            }
            Face(face) => self.style.face = face,
            Size(size) => {
                let size = size.clamp(4., 256.);
                let ratio = size / self.font;
                self.font = size;
                if self.kind == Text && self.picture.is_none() {
                    self.points[1] = add(
                        self.points[0],
                        scale(sub(self.points[1], self.points[0]), ratio),
                    );
                }
            }
            Justify(align) => self.style.justify = align,
            Pressure(on) => self.style.pressure = on,
        }
    }
    pub fn copy_paint(&mut self, other: &Item) {
        self.ink = other.ink;
        self.foreground = other.foreground;
        self.background = other.background;
        self.stroke = other.stroke;
        self.width = other.width;
        let tips = self.style.tips;
        self.style = other.style;
        if self.kind == Arrow && other.kind != Arrow {
            self.style.tips = tips;
        }
        self.filled = other.filled;
        self.set(Property::Size(other.font));
    }
    pub fn brush(&self) -> Item {
        let mut brush = Item::new(self.kind, [0.; 2], [0.; 2]);
        brush.copy_paint(self);
        brush
    }
}
impl Default for Item {
    fn default() -> Self {
        Item::new(Rectangle, [0.; 2], [0.; 2])
    }
}

impl Face {
    pub fn family(self) -> &'static str {
        match self {
            Face::Hand => "Kaiti SC",
            Face::Serif => "Songti SC",
            Face::Mono => "Menlo",
            Face::Sans => "PingFang SC",
        }
    }
}
