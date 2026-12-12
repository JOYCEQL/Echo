//! Echo whiteboard domain. Coordinates are in logical points. No window or file IO.
use Kind::*;
use Tool::*;
mod style;
pub use style::*;
mod drawing;
mod engine;
mod exchange;
mod geometry;
mod relations;
pub use drawing::{Drawing, Path};
pub use engine::{Command, Engine, Layout};
pub use exchange::PictureData;
pub use geometry::*;
use serde::{Deserialize, Serialize};
pub const INKS: [(u32, u32); 6] = [
    (0x262932, 0xf1f2f6),
    (0xde5359, 0xff999c),
    (0x158063, 0x68d9b6),
    (0x3369c9, 0x8bb9ff),
    (0xc57318, 0xffc16b),
    (0x7954cc, 0xb89afa),
];
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Kind {
    Rectangle,
    Diamond,
    Ellipse,
    Arrow,
    Line,
    Pen,
    Text,
    Sticky,
    Frame,
    Picture,
}
impl Kind {
    pub fn accepts_text(self) -> bool {
        self.closed() || matches!(self, Self::Text | Self::Arrow | Self::Line | Self::Frame)
    }
    pub fn closed(self) -> bool {
        matches!(
            self,
            Self::Rectangle | Self::Diamond | Self::Ellipse | Self::Sticky
        )
    }
}
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Tool {
    #[default]
    Select,
    Hand,
    Draw(Kind),
    Eraser,
    Lasso,
    Bucket,
    Laser,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Stroke {
    #[default]
    Solid,
    Dashed,
    Dotted,
}
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Item {
    pub kind: Kind,
    #[serde(default)]
    pub style: Appearance,
    #[serde(default)]
    pub locked: bool,
    #[serde(default)]
    pub seed: u32,
    pub points: Vec<Point>,
    pub ink: usize,
    pub filled: bool,
    pub width: f32,
    #[serde(default)]
    pub stroke: Stroke,
    pub font: f32,
    pub text: String,
    /// Anchors identify shapes independently of stacking order.
    pub anchor: Option<u64>,
    #[serde(default)]
    pub links: [Option<u64>; 2],
    #[serde(default)]
    pub groups: Vec<u64>,
    #[serde(default)]
    pub angle: f32,
    pub background: Option<u32>,
    pub foreground: Option<u32>,
    pub picture: Option<std::sync::Arc<PictureData>>,
    pub frame: Option<u64>,
}
impl Item {
    pub fn new(kind: Kind, a: Point, b: Point) -> Self {
        Self {
            kind,
            style: Appearance {
                justify: if matches!(kind, Text | Frame) {
                    Justify::Left
                } else {
                    Justify::Center
                },
                tips: if kind == Arrow {
                    [None, Some(Tip::Arrow)]
                } else {
                    [None; 2]
                },
                ..Appearance::default()
            },
            locked: false,
            seed: 0,
            stroke: Stroke::Solid,
            points: vec![a, b],
            ink: 0,
            filled: kind == Sticky,
            width: 2.,
            font: 19.,
            text: String::new(),
            angle: 0.,
            anchor: None,
            links: [None; 2],
            groups: vec![],
            foreground: None,
            background: None,
            picture: None,
            frame: None,
        }
    }
    pub fn extent(&self) -> Bounds {
        let rect = self.bounds();
        if self.angle == 0. {
            return rect;
        }
        bounds(corners(rect).map(|p| rotate(p, center(rect), self.angle)))
    }
    pub fn bindable(&self) -> bool {
        self.kind.closed() || matches!(self.kind, Text | Picture)
    }
    pub fn color(&self) -> u32 {
        self.foreground.unwrap_or(INKS[self.ink].0)
    }
    pub fn fill_color(&self) -> u32 {
        self.background.unwrap_or(if self.kind == Sticky {
            0xffe599
        } else {
            self.color()
        })
    }
    pub fn fill_opacity(&self) -> f32 {
        if self.kind == Sticky || self.background.is_some() {
            1.
        } else {
            0.14
        }
    }

    pub fn bounds(&self) -> Bounds {
        if matches!(self.kind, Arrow | Line) && self.style.route == Route::Curve {
            return bounds(self.route_points());
        }
        bounds(self.points.iter().copied())
    }
    pub fn hit(&self, p: Point, tolerance: f32) -> bool {
        let rect = self.bounds();
        let p = rotate(p, center(rect), -self.angle);
        if !contains(rect, p, tolerance) {
            return false;
        }
        let [l, t, r, b] = rect;
        let u = (2. * p[0] - l - r).abs() / ((r - l) + 2. * tolerance);
        let v = (2. * p[1] - t - b).abs() / ((b - t) + 2. * tolerance);
        match self.kind {
            Pen | Line | Arrow => self
                .route_points()
                .windows(2)
                .any(|w| segment_distance(p, w[0], w[1]) < tolerance + self.width / 2.),
            Frame => {
                (p[0] - l)
                    .abs()
                    .min((p[0] - r).abs())
                    .min((p[1] - t).abs())
                    .min((p[1] - b).abs())
                    < tolerance + 2.
            }
            Diamond => u + v <= 1.,
            Ellipse => u * u + v * v <= 1.,
            _ => true,
        }
    }
}
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Scene {
    pub items: Vec<Item>,
    pub zoom: f32,
    pub pan: Point,
}
impl Default for Scene {
    fn default() -> Self {
        Self {
            items: vec![],
            zoom: 1.,
            pan: [0.; 2],
        }
    }
}
impl Scene {
    pub fn validate(&self) -> Result<(), String> {
        if !self.pan.iter().all(|v| v.is_finite())
            || !(0.15..=5.).contains(&self.zoom)
            || self.items.iter().any(|item| {
                item.ink >= INKS.len()
                    || item.style.opacity > 100
                    || item.style.rough > 2
                    || !item.angle.is_finite()
                    || item
                        .points
                        .iter()
                        .flatten()
                        .any(|v| !v.is_finite() || v.abs() > 1e8)
                    || (item.kind == Picture) != item.picture.is_some()
                    || item.kind != Arrow && item.links != [None; 2]
                    || item.points.len() < 2
                    || (!matches!(item.kind, Pen | Line | Arrow) && item.points.len() != 2)
                    || !(0.5..=12.).contains(&item.width)
                    || !(4.0..=256.).contains(&item.font)
            })
        {
            return Err("Invalid whiteboard geometry".into());
        }
        self.validate_links()
    }
    pub fn screen(&self, p: Point) -> Point {
        add(scale(p, self.zoom), self.pan)
    }
    pub fn world(&self, p: Point) -> Point {
        scale(sub(p, self.pan), 1. / self.zoom)
    }
    pub fn hit(&self, p: Point) -> Option<usize> {
        self.items.iter().rposition(|i| i.hit(p, 5. / self.zoom))
    }
    pub fn zoom_at(&mut self, p: Point, factor: f32) {
        let world = self.world(p);
        self.zoom = (self.zoom * factor).clamp(0.15, 5.);
        self.pan = sub(p, scale(world, self.zoom));
    }
}
