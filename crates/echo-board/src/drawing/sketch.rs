//! Sample in document space. Panning, zooming and exporting keep the same ink.
use super::*;

fn mix(a: Point, b: Point, t: f32) -> Point {
    add(a, scale(sub(b, a), t))
}
fn round(path: &[Point], radius: f32, closed: bool) -> Vec<Point> {
    let n = path.len();
    let mut out = vec![];
    for (i, &p) in path.iter().enumerate() {
        if radius == 0. || !closed && (i == 0 || i + 1 == n) {
            out.push(p);
            continue;
        }
        let edge = |q| mix(p, q, (radius / length(sub(q, p)).max(0.001)).min(0.45));
        let a = edge(path[(i + n - 1) % n]);
        let b = edge(path[(i + 1) % n]);
        for j in 0..=6 {
            let t = j as f32 / 6.;
            out.push(mix(mix(a, p, t), mix(p, b, t), t));
        }
    }
    if closed {
        out.push(out[0]);
    }
    out
}
pub(super) fn outline(kind: Kind, w: f32, h: f32, rounded: bool) -> Vec<Point> {
    let x = w * 0.5;
    let y = h * 0.5;
    if kind == Ellipse {
        return (0..=96)
            .map(|i| {
                let (s, c) = (std::f32::consts::TAU * i as f32 / 96.).sin_cos();
                [x + x * c, y + y * s]
            })
            .collect();
    }
    let vertices = if kind == Diamond {
        [[x, 0.], [w, y], [x, h], [0., y]]
    } else {
        corners([0., 0., w, h])
    };
    round(
        &vertices,
        if rounded {
            (w.min(h) * 0.22).min(22.)
        } else {
            0.
        },
        true,
    )
}

// Smooth ink displacement along arc length, with separate grain and bow frequencies.
fn noise(seed: u32, t: f32) -> f32 {
    let sample = |n: u32| {
        let mut x = seed ^ n.wrapping_mul(0x9e3779b9);
        x = (x ^ (x >> 16)).wrapping_mul(0x7feb352d);
        x = (x ^ (x >> 15)).wrapping_mul(0x846ca68b);
        (x ^ (x >> 16)) as f32 / (u32::MAX as f32) * 2. - 1.
    };
    let f = t.fract();
    let a = sample(t as u32);
    a + (sample((t as u32).wrapping_add(1)) - a) * f * f * (3. - 2. * f)
}
pub(super) fn pencil(path: &[Point], rough: u8, seed: u32) -> Vec<Path> {
    if rough == 0 {
        return vec![Path {
            points: path.to_vec(),
            weight: 1.,
            opacity: 1.,
        }];
    }
    let amp = if rough == 1 { 1.35 } else { 3.2 };
    [0, 1]
        .into_iter()
        .map(|pass| {
            let seed = seed ^ ((pass + 1) * 0x514cc1b7u32);
            let mut points = vec![];
            let mut distance = 0.;
            for pair in path.windows(2) {
                let len = length(sub(pair[1], pair[0]));
                let steps = (len / 6.).ceil().clamp(1., 256.) as usize;
                for j in 0..steps {
                    let t = j as f32 / steps as f32;
                    let at = distance + t * len;
                    let drift = |key| amp * (noise(key, at / 85.) + 0.24 * noise(!key, at / 23.));
                    points.push(add(
                        mix(pair[0], pair[1], t),
                        [drift(seed), drift(seed ^ 0xb7bc277d)],
                    ));
                }
                distance += len;
            }
            let end = path[path.len() - 1];
            points.push(if path[0] == end { points[0] } else { end });
            Path {
                points,
                weight: if pass == 0 { 0.84 } else { 0.54 },
                opacity: if pass == 0 { 0.97 } else { 0.68 },
            }
        })
        .collect()
}
pub(super) fn hatch(poly: &[Point], item: &Item) -> Vec<Vec<Point>> {
    let mut lines = vec![];
    let angle = if item.style.pattern == Pattern::Zigzag {
        0.18
    } else {
        0.84
    };
    for angle in [angle, -angle] {
        let edges: Vec<_> = poly.iter().map(|&p| rotate(p, [0.; 2], angle)).collect();
        let [_, top, _, bottom] = bounds(edges.iter().copied());
        let spacing = (4. + item.width * 1.35).max((bottom - top) / 1200.);
        for k in 0..((bottom - top) / spacing).ceil() as usize {
            let y = top + (k as f32 + 0.5) * spacing;
            let mut hits = edges.windows(2).filter_map(|e| {
                let [x0, y0] = e[0];
                let [x1, y1] = e[1];
                ((y0 > y) != (y1 > y)).then(|| x0 + (y - y0) * (x1 - x0) / (y1 - y0))
            });
            let (Some(a), Some(b)) = (hits.next(), hits.next()) else {
                continue;
            };
            let (left, right) = (a.min(b), a.max(b));
            let zig = item.style.pattern == Pattern::Zigzag;
            let n = ((right - left) / if zig { spacing * 0.65 } else { 22. })
                .ceil()
                .clamp(1., 512.) as usize;
            lines.push(
                (0..=n)
                    .map(|j| {
                        let x = left + (right - left) * j as f32 / n as f32;
                        let dy = if j == 0 || j == n {
                            0.
                        } else if zig {
                            (j % 2) as f32 * spacing * 0.72 - spacing * 0.36
                        } else {
                            noise(item.seed ^ k as u32, x.abs() / 75.)
                                * item.style.rough as f32
                                * 0.68
                        };
                        rotate([x, y + dy], [0.; 2], -angle)
                    })
                    .collect(),
            );
        }
        if item.style.pattern != Pattern::CrossHatch {
            break;
        }
    }
    lines
}
pub(super) fn pen(path: &[Point]) -> Vec<Path> {
    let mut w = 0.45;
    path.windows(2)
        .enumerate()
        .map(|(i, p)| {
            let speed = length(sub(p[0], p[1]));
            w = w * 0.68 + 0.32 * (0.45 + 1.35 / (1. + speed * 0.35));
            let taper = ((path.len() - i - 1).min(i + 1) as f32 / 5.).min(1.).sqrt();
            Path {
                points: p.to_vec(),
                opacity: 1.,
                weight: w * taper,
            }
        })
        .collect()
}

pub(super) fn cap(d: &mut Drawing, path: &[Point], side: usize, tip: Tip, width: f32) {
    let at = |k| {
        if side == 0 {
            path[k]
        } else {
            path[path.len() - 1 - k]
        }
    };
    let p = at(0);
    let Some(q) = (1..path.len()).map(at).find(|&v| length(sub(v, p)) > 0.01) else {
        return;
    };
    let a = sub(q, p);
    let len = length(sub(path[0], path[path.len() - 1]));
    let v = scale(a, (11. + 2. * width).min(len * 0.42) / length(a));
    let n = scale([-v[1], v[0]], 0.44);
    let e = add(p, v);
    let points = match tip {
        Tip::Arrow | Tip::Triangle => vec![add(e, n), p, sub(e, n)],
        Tip::Bar => vec![add(p, n), sub(p, n)],
        Tip::Diamond => vec![p, add(mix(p, e, 0.5), n), e, sub(mix(p, e, 0.5), n)],
        Tip::Dot | Tip::Circle => outline(Ellipse, length(n) * 2., length(n) * 2., true)
            .into_iter()
            .map(|q| add(sub(p, [length(n); 2]), q))
            .collect(),
    };
    if matches!(tip, Tip::Triangle | Tip::Dot | Tip::Diamond) {
        d.solids.push(points);
    } else {
        d.paths.push(Path {
            points,
            weight: 1.,
            opacity: 1.,
        });
    }
}
impl Item {
    pub fn route_points(&self) -> Vec<Point> {
        let p = &self.points;
        if self.kind == Pen {
            let mut path = vec![p[0]];
            for pair in p.windows(2) {
                path.extend([mix(pair[0], pair[1], 0.25), mix(pair[0], pair[1], 0.75)]);
            }
            path.push(p[p.len() - 1]);
            return path;
        }
        match self.style.route {
            Route::Straight => p.clone(),
            Route::Curve if p.len() == 2 => {
                let d = sub(p[1], p[0]);
                let m = add(mix(p[0], p[1], 0.5), scale([-d[1], d[0]], 0.25));
                (0..=36)
                    .map(|i| {
                        let t = i as f32 / 36.;
                        mix(mix(p[0], m, t), mix(m, p[1], t), t)
                    })
                    .collect()
            }
            Route::Curve => round(p, 120., false),
            Route::Elbow => {
                let mut path = vec![p[0]];
                for edge in p.windows(2) {
                    let [dx, dy] = sub(edge[1], edge[0]);
                    let axis = usize::from(dx.abs() < dy.abs());
                    let mut a = edge[0];
                    let mut b = edge[1];
                    a[axis] = (a[axis] + b[axis]) * 0.5;
                    b[axis] = a[axis];
                    path.extend([a, b, edge[1]]);
                }
                path.dedup();
                if path.len() < 2 {
                    return p.clone();
                }
                round(&path, if self.style.rounded { 14. } else { 0. }, false)
            }
        }
    }
}
