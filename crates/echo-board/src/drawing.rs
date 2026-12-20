//! Local stroke geometry shared by the interactive view and vector export.
use super::*;
use std::fmt::Write;

pub struct Path {
    pub points: Vec<Point>,
    pub weight: f32,
    pub opacity: f32,
}
pub struct Drawing {
    pub paths: Vec<Path>,
    pub hatches: Vec<Vec<Point>>,
    pub solids: Vec<Vec<Point>>,
    pub fill: Option<Vec<Point>>,
}
mod sketch;
use sketch::*;
// Follow arc length across the sampled path so dashes don't restart at each vertex.
fn segments(paths: Vec<Path>, style: Stroke, continuous: bool) -> Vec<Path> {
    let (on, off) = if style == Stroke::Dashed {
        (10., 6.)
    } else {
        (0.4, 5.)
    };
    let mut out = Vec::new();
    let mut phase: f32 = 0.;
    for path in paths {
        if !continuous {
            phase = 0.;
        }
        let mut run = Vec::new();
        for pair in path.points.windows(2) {
            let delta = sub(pair[1], pair[0]);
            let len = length(delta);
            if len < 0.001 {
                continue;
            }
            let mut at = 0.;
            while at < len {
                let visible = phase < on;
                let limit = if visible { on } else { on + off };
                let step = (limit - phase).min(len - at);
                if step <= 0. || at + step == at || out.len() >= 16384 {
                    break;
                }
                if visible {
                    if run.is_empty() {
                        run.push(add(pair[0], scale(delta, at / len)));
                    }
                    run.push(add(pair[0], scale(delta, (at + step) / len)));
                }
                at += step;
                phase += step;
                if phase >= limit - 0.0001 {
                    if visible {
                        out.push(Path {
                            points: std::mem::take(&mut run),
                            weight: path.weight,
                            opacity: path.opacity,
                        });
                        phase = on;
                    } else {
                        phase = 0.;
                    }
                }
            }
        }
        if run.len() > 1 {
            out.push(Path {
                points: run,
                weight: path.weight,
                opacity: path.opacity,
            });
        }
    }
    out
}

impl Item {
    /// Minimum painted width in screen points, including a pen tap.
    pub const MIN_STROKE_WIDTH: f32 = 0.6;

    pub fn drawing(&self, z: f32) -> Drawing {
        let [l, t, r, b] = self.bounds();
        let mut d = Drawing {
            paths: vec![],
            fill: None,
            hatches: vec![],
            solids: vec![],
        };
        if matches!(self.kind, Text | Picture) {
            return d;
        }
        if self.kind == Pen && self.points.len() == 2 && self.points[0] == self.points[1] {
            // Touchdown and a tap have no direction. Draw the round nib at
            // the contact point, without offsetting either stored endpoint.
            let diameter = (self.width * z).max(Self::MIN_STROKE_WIDTH);
            d.solids.push(
                outline(Ellipse, diameter, diameter, true)
                    .into_iter()
                    .map(|p| sub(p, [diameter * 0.5; 2]))
                    .collect(),
            );
            return d;
        }
        let path = if self.kind.closed() || self.kind == Frame {
            let polygon = outline(
                self.kind,
                (r - l).max(1.),
                (b - t).max(1.),
                self.style.rounded,
            );
            if self.filled && self.kind != Frame {
                if self.style.pattern == Pattern::Solid {
                    d.fill = Some(polygon.clone());
                } else {
                    d.hatches = hatch(&polygon, self);
                }
            }
            polygon
        } else {
            self.route_points()
                .into_iter()
                .map(|p| sub(p, [l, t]))
                .collect()
        };
        if self.kind == Pen && self.style.pressure {
            d.paths = pen(&path);
        } else {
            d.paths = pencil(&path, self.style.rough, self.seed);
        }
        if self.stroke != Stroke::Solid {
            d.paths = segments(
                d.paths,
                self.stroke,
                self.kind == Pen && self.style.pressure,
            );
        }
        if self.kind == Arrow {
            for (side, tip) in self.style.tips.into_iter().enumerate() {
                if let Some(tip) = tip {
                    cap(&mut d, &path, side, tip, self.width);
                }
            }
        }
        for points in d
            .paths
            .iter_mut()
            .map(|path| &mut path.points)
            .chain(d.hatches.iter_mut())
            .chain(d.solids.iter_mut())
            .chain(d.fill.iter_mut())
        {
            for p in points {
                *p = scale(*p, z);
            }
        }
        d
    }
    pub fn hatch_opacity(&self, dark: bool) -> f32 {
        match (self.text.is_empty(), dark, self.background.is_some()) {
            (false, true, _) => 0.34,
            (false, false, false) => 0.35,
            (false, false, true) => 0.78,
            (true, true, _) => 0.72,
            (true, false, _) => 1.,
        }
    }
    pub fn hatch_weight(&self) -> f32 {
        (self.width * 0.65).clamp(1.15, 3.)
    }
}
impl Scene {
    pub fn svg(&self) -> String {
        let [l, t, r, b] = if self.items.is_empty() {
            [0.; 4]
        } else {
            bounds(self.items.iter().flat_map(|i| corners(i.extent())))
        };
        let mut out = format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="{} {} {} {}" stroke-linecap="round" stroke-linejoin="round" font-family="sans-serif">"#,
            l - 32.,
            t - 32.,
            r - l + 64.,
            b - t + 64.
        );
        let coords = |points: Vec<Point>| {
            points
                .into_iter()
                .map(|[x, y]| format!("{x:.2},{y:.2}"))
                .collect::<Vec<_>>()
                .join(" ")
        };
        for item in &self.items {
            let [x, y, x2, y2] = item.bounds();
            let drawing = item.drawing(1.);
            let color = item.color();
            write!(
                out,
                r##"<g transform="translate({x} {y}) rotate({} {} {})" fill="#{color:06x}" opacity="{}">"##,
                item.angle.to_degrees(),
                (x2 - x) / 2.,
                (y2 - y) / 2.,item.style.opacity as f32/100.
            )
            .unwrap();
            if let Some(pic) = &item.picture {
                write!(
                    out,
                    r#"<image width="{}" height="{}" href="{}"/>"#,
                    x2 - x,
                    y2 - y,
                    pic.data_url()
                )
                .unwrap();
            }
            if let Some(fill) = drawing.fill {
                write!(
                    out,
                    r##"<polygon points="{}" fill="#{:06x}" opacity="{}"/>"##,
                    coords(fill),
                    item.fill_color(),
                    item.fill_opacity()
                )
                .unwrap();
            }
            for points in drawing.hatches {
                write!(
                    out,
                    r##"<polyline points="{}" fill="none" stroke="#{:06x}" stroke-width="{}" opacity="{}" />"##,
                    coords(points),
                    item.fill_color(),
                    item.hatch_weight(),item.hatch_opacity(false)
                )
                .unwrap();
            }
            for polygon in drawing.solids {
                write!(out, r#"<polygon points="{}"/>"#, coords(polygon)).unwrap();
            }
            for path in drawing.paths {
                write!(out,r##"<polyline points="{}" fill="none" stroke="#{color:06x}" stroke-width="{}" opacity="{}"/>"##,coords(path.points),item.width*path.weight,path.opacity).unwrap();
            }
            if !item.text.is_empty() {
                let text = item
                    .text
                    .replace('&', "&amp;")
                    .replace('<', "&lt;")
                    .replace('>', "&gt;");
                let (left, align) = match item.style.justify {
                    Justify::Left => (0., "start"),
                    Justify::Center => ((x2 - x) / 2., "middle"),
                    Justify::Right => (x2 - x, "end"),
                };
                let family = item.style.face.family();
                let step = item.font * 1.25;
                let mid = if item.kind == Frame {
                    -item.font
                } else {
                    (y2 - y) / 2.
                };
                let top = mid - step * (text.lines().count() as f32 - 1.) * 0.5;
                for (n, line) in text.lines().enumerate() {
                    write!(out,r#"<text font-family="{family}" x="{left}" y="{}" text-anchor="{align}" dominant-baseline="central" font-size="{}">{line}</text>"#,top+step*n as f32,item.font).unwrap();
                }
            }
            out.push_str("</g>");
        }
        out.push_str("</svg>");
        out
    }
}
