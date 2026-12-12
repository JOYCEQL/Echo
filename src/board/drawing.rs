//! Local stroke geometry shared by the interactive view and vector export.
use super::*;
use std::fmt::Write;

pub(super) struct Path {
    pub points: Vec<Point>,
    pub weight: f32,
    pub opacity: f32,
}
pub(super) struct Drawing {
    pub paths: Vec<Path>,
    pub fill: Option<Vec<Point>>,
}
// Slight bow and a second, lighter pass give outlines a stable pencil edge.
fn stroke(paths: &mut Vec<Path>, points: &[Point], zoom: f32) {
    for pass in [0., 1.] {
        let mut line = vec![points[0]];
        for (i, pair) in points.windows(2).enumerate() {
            let d = sub(pair[1], pair[0]);
            let len = length(d).max(0.1);
            let normal = [-d[1] / len, d[0] / len];
            let bow = (len * 0.018).min(1.45 * zoom) * (i as f32 * 4.7 + pass * 2.6 + 1.1).sin();
            for j in 1..=8 {
                let t = j as f32 / 8.;
                let offset = bow * 4. * t * (1. - t) + pass * zoom * 0.55;
                line.push(add(add(pair[0], scale(d, t)), scale(normal, offset)));
            }
        }
        paths.push(Path {
            points: line,
            weight: if pass == 0. { 0.86 } else { 0.52 },
            opacity: if pass == 0. { 0.94 } else { 0.6 },
        });
    }
}
fn outline(kind: Kind, rect: Bounds, zoom: f32) -> Vec<Point> {
    let [l, t, r, b] = rect;
    let (cx, cy) = ((l + r) / 2., (t + b) / 2.);
    match kind {
        Diamond => vec![[cx, t], [r, cy], [cx, b], [l, cy], [cx, t]],
        Ellipse => (0..=80)
            .map(|i| {
                let a = std::f32::consts::TAU * i as f32 / 80.;
                let f = 1. + 0.009 * (a * 3.).sin() + 0.007 * (a * 5.).cos();
                [
                    cx + (r - l) / 2. * a.cos() * f,
                    cy + (b - t) / 2. * a.sin() * f,
                ]
            })
            .collect(),
        Rectangle => {
            let k = (7. * zoom).min((r - l) * 0.25).min((b - t) * 0.25);
            vec![
                [l + k, t],
                [r - k, t],
                [r - k * 0.25, t + k * 0.25],
                [r, t + k],
                [r, b - k],
                [r - k * 0.25, b - k * 0.25],
                [r - k, b],
                [l + k, b],
                [l + k * 0.25, b - k * 0.25],
                [l, b - k],
                [l, t + k],
                [l + k * 0.25, t + k * 0.25],
                [l + k, t],
            ]
        }
        _ => unreachable!(),
    }
}

impl Item {
    pub(super) fn drawing(&self, z: f32) -> Drawing {
        let [l, t, r, b] = self.bounds();
        let w = ((r - l) * z).max(1.);
        let h = ((b - t) * z).max(1.);
        let mut paths = Vec::new();
        let mut fill = None;
        if self.kind.closed() {
            let points = outline(self.kind, [0., 0., w, h], z);
            if self.filled {
                fill = Some(points.clone());
            }
            if self.kind == Ellipse {
                let second = points
                    .iter()
                    .map(|p| {
                        [
                            p[0] + z * (p[1] / h * 6.).sin(),
                            p[1] + z * (p[0] / w * 7.).cos(),
                        ]
                    })
                    .collect();
                paths.push(Path {
                    points,
                    weight: 0.85,
                    opacity: 1.,
                });
                paths.push(Path {
                    points: second,
                    weight: 0.55,
                    opacity: 0.6,
                });
            } else {
                stroke(&mut paths, &points, z);
            }
        } else if self.kind != Text {
            let points: Vec<_> = self
                .points
                .iter()
                .map(|&p| scale(sub(p, [l, t]), z))
                .collect();
            if self.kind == Pen {
                paths.push(Path {
                    points,
                    weight: 1.,
                    opacity: 1.,
                });
            } else {
                stroke(&mut paths, &points, z);
                if self.kind == Arrow {
                    let d = sub(points[0], points[1]);
                    let len = length(d).max(0.01);
                    let v = scale(d, (15. * z).min(len * 0.33) / len);
                    let n = scale([-v[1], v[0]], 0.42);
                    let end = add(points[1], v);
                    stroke(&mut paths, &[add(end, n), points[1], sub(end, n)], z);
                }
            }
        }
        Drawing { paths, fill }
    }
}
impl Scene {
    pub fn svg(&self) -> String {
        let [l, t, r, b] = if self.items.is_empty() {
            [0.; 4]
        } else {
            bounds(self.items.iter().flat_map(|i| corners(i.bounds())))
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
            let color = view::INKS[item.ink].0;
            write!(
                out,
                r##"<g transform="translate({x} {y})" fill="#{color:06x}">"##
            )
            .unwrap();
            if let Some(fill) = drawing.fill {
                write!(
                    out,
                    r#"<polygon points="{}" opacity="0.14"/>"#,
                    coords(fill)
                )
                .unwrap();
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
                let (left, align) = if item.kind == Text {
                    (0., "start")
                } else {
                    ((x2 - x) / 2., "middle")
                };
                write!(out,r#"<text x="{left}" y="{}" text-anchor="{align}" dominant-baseline="central" font-size="{}">{text}</text>"#,(y2-y)/2.,item.font).unwrap();
            }
            out.push_str("</g>");
        }
        out.push_str("</svg>");
        out
    }
}
