//! Shape relationships use stable anchor keys, never paint-order indices.
use super::*;
use std::collections::{HashMap, HashSet};

fn next_key(items: &[Item]) -> u64 {
    1 + items
        .iter()
        .flat_map(|i| i.anchor.into_iter().chain(i.groups.iter().copied()))
        .max()
        .unwrap_or(0)
}

pub(crate) fn remap_copies(items: &[Item], mut copies: Vec<Item>) -> Vec<Item> {
    let mut next = next_key(items);
    let mut ids = HashMap::new();
    for i in &mut copies {
        for key in i.anchor.iter_mut().chain(i.groups.iter_mut()) {
            *key = *ids.entry(*key).or_insert_with(|| {
                next += 1;
                next
            });
        }
    }
    for i in &mut copies {
        for key in i.links.iter_mut().chain([&mut i.frame]) {
            *key = key.and_then(|k| ids.get(&k).copied());
        }
    }
    copies
}

#[derive(Clone, Copy)]
struct Target {
    kind: Kind,
    rect: Bounds,
    angle: f32,
}
impl Target {
    // Intersect the center ray with the shape in its own coordinate system.
    fn edge(self, toward: Point) -> Point {
        let mid = center(self.rect);
        let v = sub(rotate(toward, mid, -self.angle), mid);
        if length(v) < 0.001 {
            return mid;
        }
        let [l, t, r, b] = self.rect;
        let x = v[0].abs() / ((r - l) * 0.5).max(0.5);
        let y = v[1].abs() / ((b - t) * 0.5).max(0.5);
        let d = match self.kind {
            Ellipse => x.hypot(y),
            Diamond => x + y,
            _ => x.max(y),
        };
        rotate(add(mid, scale(v, 1. / d + 6. / length(v))), mid, self.angle)
    }
}
impl Scene {
    pub(crate) fn validate_links(&self) -> Result<(), String> {
        let mut ids = HashMap::new();
        for i in &self.items {
            if let Some(pic) = &i.picture {
                pic.validate()?;
            }
            if let Some(key) = i.anchor
                && (key > u32::MAX as u64 || ids.insert(key, i).is_some())
            {
                return Err("Invalid anchor ID".into());
            }
            if i.groups.iter().any(|id| *id > u32::MAX as u64) {
                return Err("Invalid group ID".into());
            }
        }
        for i in &self.items {
            if i.links
                .iter()
                .flatten()
                .any(|id| !ids.get(id).is_some_and(|v| v.bindable()))
                || i.frame.is_some_and(|id| {
                    i.kind == Frame || !ids.get(&id).is_some_and(|f| f.kind == Frame)
                })
            {
                return Err("Invalid connector or frame reference".into());
            }
        }
        Ok(())
    }
    pub fn bind(&mut self, arrow: usize, k: usize, point: Point) {
        let side = usize::from(k != 0);
        let other = self.items[arrow].links[1 - side];
        let hit = self.items.iter().rposition(|i| {
            i.bindable() && (other.is_none() || other != i.anchor) && i.hit(point, 14. / self.zoom)
        });
        let key = hit.map(|id| self.anchor(id));
        self.items[arrow].links[side] = key;
    }
    pub(crate) fn anchor(&mut self, id: usize) -> u64 {
        if let Some(k) = self.items[id].anchor {
            return k;
        }
        let key = next_key(&self.items);
        self.items[id].anchor = Some(key);
        key
    }
    pub(crate) fn capture_frame(&mut self) {
        let id = self.items.len() - 1;
        let key = self.anchor(id);
        let rect = self.items[id].bounds();
        for i in &mut self.items[..id] {
            if i.kind != Frame && corners(i.extent()).iter().all(|p| contains(rect, *p, 0.)) {
                i.frame = Some(key);
            }
        }
    }
    pub fn resolve(&mut self) {
        let targets: HashMap<_, _> = self
            .items
            .iter()
            .filter_map(|i| {
                Some((
                    i.anchor?,
                    Target {
                        kind: i.kind,
                        rect: i.bounds(),
                        angle: i.angle,
                    },
                ))
            })
            .collect();
        for i in &mut self.items {
            if i.frame.is_some_and(|k| !targets.contains_key(&k)) {
                i.frame = None;
            }
            if i.kind != Arrow {
                continue;
            }
            for link in &mut i.links {
                if link.is_some_and(|k| !targets.contains_key(&k)) {
                    *link = None;
                }
            }
            let [a, b] = i.links.map(|k| k.map(|k| targets[&k]));
            let last = i.points.len() - 1;
            let mut start = i.points[1];
            let mut end = i.points[last - 1];
            if last == 1 {
                if let Some(target) = b {
                    start = center(target.rect);
                }
                if let Some(target) = a {
                    end = center(target.rect);
                }
            }
            if let Some(target) = a {
                i.points[0] = target.edge(start);
            }
            if let Some(target) = b {
                i.points[last] = target.edge(end);
            }
        }
    }
    pub(crate) fn expand(&self, selection: &mut Vec<usize>) {
        let groups: HashSet<_> = selection
            .iter()
            .filter_map(|&i| self.items[i].groups.last())
            .copied()
            .collect();
        let frames: HashSet<_> = selection
            .iter()
            .filter_map(|&i| {
                let item = &self.items[i];
                if item.kind == Frame {
                    item.anchor
                } else {
                    None
                }
            })
            .collect();
        if groups.is_empty() && frames.is_empty() {
            return;
        }
        selection.extend(self.items.iter().enumerate().filter_map(|(i, v)| {
            (v.groups.last().is_some_and(|k| groups.contains(k))
                || v.frame.is_some_and(|k| frames.contains(&k)))
            .then_some(i)
        }));
        selection.sort_unstable();
        selection.dedup();
    }
    pub(crate) fn related(&self, id: usize) -> Vec<usize> {
        let mut selection = vec![id];
        self.expand(&mut selection);
        selection
    }
    pub fn preview(&self) -> String {
        self.items
            .iter()
            .filter(|i| !i.text.is_empty())
            .take(4)
            .map(|i| i.text.as_str())
            .collect::<Vec<_>>()
            .join(" · ")
    }
}
pub(crate) fn group(items: &mut [Item], ids: &[usize]) {
    let key = next_key(items);
    for &id in ids {
        items[id].groups.push(key);
    }
}
