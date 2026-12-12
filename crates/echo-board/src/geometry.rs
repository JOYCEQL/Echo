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
    let t = ((offset[0] * d[0] + offset[1] * d[1]) / (d[0] * d[0] + d[1] * d[1]).max(0.0001))
        .clamp(0., 1.);
    length(sub(offset, scale(d, t)))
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
pub fn inside(polygon: &[Point], p: Point) -> bool {
    if polygon.len() < 3 {
        return false;
    }
    let mut inside = false;
    let mut a = polygon[polygon.len() - 1];
    for &b in polygon {
        if (a[1] > p[1]) != (b[1] > p[1])
            && p[0] < (b[0] - a[0]) * (p[1] - a[1]) / (b[1] - a[1]) + a[0]
        {
            inside = !inside;
        }
        a = b;
    }
    inside
}
