use super::*;

pub(super) struct Position {
    id: usize,
    points: Vec<Point>,
    links: [Option<u64>; 2],
}

impl Position {
    fn capture(id: usize, item: &Item) -> Self {
        Self {
            id,
            points: item.points.clone(),
            links: item.links,
        }
    }

    pub fn swap(&mut self, items: &mut [Item]) {
        let item = &mut items[self.id];
        std::mem::swap(&mut item.points, &mut self.points);
        std::mem::swap(&mut item.links, &mut self.links);
    }
}

pub(super) struct Movement {
    before: Vec<Position>,
    count: usize,
    resolve: bool,
    origin: Option<Point>,
    guides: Option<arrangement::Guides>,
}

impl Movement {
    pub fn begin(scene: &Scene, ids: &[usize], snap: bool, guides: bool) -> Self {
        let items = &scene.items;
        let mut before = Vec::with_capacity(ids.len());
        let mut resolve = false;
        for &i in ids {
            let item = &items[i];
            before.push(Position::capture(i, item));
            resolve |= (item.anchor.is_some() && item.bindable()) || item.links != [None; 2];
        }
        // Only bound arrows outside the selection can change when a target moves.
        if resolve {
            for (id, item) in items.iter().enumerate() {
                if item.links != [None; 2] && ids.binary_search(&id).is_err() {
                    before.push(Position::capture(id, item));
                }
            }
        }
        Self {
            before,
            count: ids.len(),
            resolve,
            origin: snap.then(|| {
                let [x, y, _, _] = items[ids[0]].extent();
                [x, y]
            }),
            guides: guides.then(|| arrangement::Guides::new(items, ids)),
        }
    }

    pub fn update(&self, scene: &mut Scene, mut delta: Point, shift: bool) -> [Option<f32>; 2] {
        let detach = self.count == 1 && length(delta) * scene.zoom > 3.;
        if shift {
            delta[usize::from(delta[0].abs() >= delta[1].abs())] = 0.;
        }
        if let Some(origin) = self.origin {
            delta = sub(snap(add(origin, delta)), origin);
        }
        let lines = self
            .guides
            .as_ref()
            .map_or([None; 2], |g| g.align(&mut delta, scene.zoom));
        for old in &self.before[..self.count] {
            let item = &mut scene.items[old.id];
            if detach && item.kind == Arrow {
                item.links = [None; 2];
            }
            for (v, point) in item.points.iter_mut().zip(&old.points) {
                *v = add(*point, delta);
            }
        }
        if self.resolve {
            scene.resolve();
        }
        lines
    }

    pub fn finish(mut self, scene: &Scene) -> Option<History> {
        self.before.retain(|old| {
            let item = &scene.items[old.id];
            item.points != old.points || item.links != old.links
        });
        (!self.before.is_empty()).then_some(History::Move(self.before))
    }
}

// Geometry is fixed for the lifetime of a selection gesture.
pub(super) struct Marquee {
    pub previous: Vec<usize>,
    additive: bool,
    extents: Vec<(usize, Bounds)>,
}

impl Marquee {
    pub fn begin(selection: &mut Vec<usize>, additive: bool) -> Self {
        Self {
            previous: if additive {
                selection.clone()
            } else {
                std::mem::take(selection)
            },
            additive,
            extents: Vec::new(),
        }
    }

    pub fn update(&mut self, scene: &Scene, rect: Option<Bounds>, selection: &mut Vec<usize>) {
        selection.clear();
        if self.additive {
            selection.extend_from_slice(&self.previous);
        }
        let Some(rect) = rect else { return };
        if self.extents.is_empty() {
            self.extents.extend(
                scene
                    .items
                    .iter()
                    .enumerate()
                    .filter(|(_, item)| !item.locked)
                    .map(|(id, item)| (id, item.extent())),
            );
        }
        selection.extend(self.extents.iter().filter_map(|&(id, [l, t, r, b])| {
            (contains(rect, [l, t], 0.) && contains(rect, [r, b], 0.)).then_some(id)
        }));
        if self.additive && !self.previous.is_empty() {
            selection.sort_unstable();
            selection.dedup();
        }
        scene.expand(selection);
    }
}

pub(super) struct LassoPoint {
    id: usize,
    point: Point,
    odd: bool,
}

pub(super) fn extend_lasso(
    points: &mut Vec<LassoPoint>,
    scene: &Scene,
    [start, last, tip]: [Point; 3],
    selection: &mut Vec<usize>,
) {
    if points.is_empty() {
        points.extend(
            scene
                .items
                .iter()
                .enumerate()
                .filter(|(_, item)| !item.locked)
                .map(|(id, item)| LassoPoint {
                    id,
                    point: center(item.extent()),
                    odd: false,
                }),
        );
    }
    // Only the new edge is permanent. Close the polygon at the live tip
    // for this frame, without replaying the entire trace for every item.
    selection.clear();
    for p in points {
        p.odd ^= crosses_ray(last, tip, p.point);
        if p.odd ^ crosses_ray(tip, start, p.point) {
            selection.push(p.id);
        }
    }
    scene.expand(selection);
}
