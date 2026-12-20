pub type Point = [f32; 2];
pub type Bounds = [f32; 4];
pub fn add(a: Point, b: Point) -> Point {
    [a[0] + b[0], a[1] + b[1]]
}
pub fn sub(a: Point, b: Point) -> Point {
    [a[0] - b[0], a[1] - b[1]]
}
pub fn scale(a: Point, k: f32) -> Point {
    [a[0] * k, a[1] * k]
}
pub fn length(p: Point) -> f32 {
    p[0].hypot(p[1])
}
pub fn corners([l, t, r, b]: Bounds) -> [Point; 4] {
    [[l, t], [r, t], [r, b], [l, b]]
}
pub fn bounds(points: impl IntoIterator<Item = Point>) -> Bounds {
    points.into_iter().fold(
        [f32::MAX, f32::MAX, f32::MIN, f32::MIN],
        |[l, t, r, b], [x, y]| [l.min(x), t.min(y), r.max(x), b.max(y)],
    )
}
pub fn contains([l, t, r, b]: Bounds, [x, y]: Point, pad: f32) -> bool {
    x >= l - pad && y >= t - pad && x <= r + pad && y <= b + pad
}
pub fn segment_distance(p: Point, a: Point, b: Point) -> f32 {
    let d = sub(b, a);
    let offset = sub(p, a);
    let squared = d[0] * d[0] + d[1] * d[1];
    if squared == 0. {
        return length(offset);
    }
    let t = ((offset[0] * d[0] + offset[1] * d[1]) / squared).clamp(0., 1.);
    length(sub(offset, scale(d, t)))
}

fn cross(a: Point, b: Point) -> f32 {
    a[0] * b[1] - a[1] * b[0]
}

pub(crate) fn intersects_rect(a: Point, b: Point, [l, t, r, bottom]: Bounds, pad: f32) -> bool {
    if a[0].max(b[0]) < l - pad
        || a[1].max(b[1]) < t - pad
        || a[0].min(b[0]) > r + pad
        || a[1].min(b[1]) > bottom + pad
    {
        return false;
    }
    if a == b {
        return true;
    }
    // After testing the box axes, the only remaining separating axis
    // is the normal to the sweep.
    let d = sub(b, a);
    let mid = center([l, t, r, bottom]);
    cross(d, sub(mid, a)).abs()
        <= d[1].abs() * ((r - l) * 0.5 + pad) + d[0].abs() * ((bottom - t) * 0.5 + pad)
}

pub(crate) fn touches_stroke(a: Point, b: Point, p: Point, q: Point, radius: f32) -> bool {
    if a == b {
        return segment_distance(a, p, q) < radius;
    }
    let ab = sub(b, a);
    let pq = sub(q, p);
    let side = |v, u, w| cross(v, u).is_sign_positive() != cross(v, w).is_sign_positive();
    // Interior crossings can have all four endpoints far apart.
    if cross(ab, pq) != 0. && side(ab, sub(p, a), sub(q, a)) && side(pq, sub(a, p), sub(b, p)) {
        return true;
    }
    segment_distance(a, p, q) < radius
        || segment_distance(b, p, q) < radius
        || segment_distance(p, a, b) < radius
        || segment_distance(q, a, b) < radius
}

pub fn center([l, t, r, b]: Bounds) -> Point {
    [(l + r) * 0.5, (t + b) * 0.5]
}
pub fn rotate(p: Point, origin: Point, angle: f32) -> Point {
    let [x, y] = sub(p, origin);
    let (s, c) = angle.sin_cos();
    add(origin, [x * c - y * s, x * s + y * c])
}

pub fn snap(p: Point) -> Point {
    p.map(|v| (v / 24.).round() * 24.)
}
pub(crate) fn crosses_ray(a: Point, b: Point, p: Point) -> bool {
    (a[1] > p[1]) != (b[1] > p[1]) && p[0] < (b[0] - a[0]) * (p[1] - a[1]) / (b[1] - a[1]) + a[0]
}
pub fn inside(polygon: &[Point], p: Point) -> bool {
    if polygon.len() < 3 {
        return false;
    }
    let mut inside = false;
    let mut a = polygon[polygon.len() - 1];
    for &b in polygon {
        inside ^= crosses_ray(a, b, p);
        a = b;
    }
    inside
}
