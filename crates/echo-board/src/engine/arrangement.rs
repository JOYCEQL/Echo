use super::*;

#[derive(Clone, Copy, PartialEq)]
pub enum Layout {
    Align(usize, f32),
    Distribute(usize),
}

fn region(items: &[Item], ids: &[usize]) -> Bounds {
    bounds(ids.iter().flat_map(|&i| corners(items[i].extent())))
}
pub(super) fn arrange(items: &mut [Item], ids: &[usize], layout: Layout) {
    let axis = match layout {
        Layout::Align(a, _) | Layout::Distribute(a) => a,
    };
    if ids.len() < 2 || axis > 1 {
        return;
    }
    let mut groups = std::collections::BTreeMap::new();
    for &id in ids {
        let key = items[id].groups.last().map(|g| Ok(*g)).unwrap_or(Err(id));
        groups.entry(key).or_insert_with(Vec::new).push(id);
    }
    if groups.len() < 2 {
        return;
    }
    let mut units: Vec<_> = groups
        .into_values()
        .map(|members| (region(items, &members), members))
        .collect();
    units.sort_by(|a, b| a.0[axis].total_cmp(&b.0[axis]));
    let all = region(items, ids);
    let width = |r: Bounds| r[axis + 2] - r[axis];
    let gap =
        (width(all) - units.iter().map(|(r, _)| width(*r)).sum::<f32>()) / (units.len() - 1) as f32;
    let mut at = all[axis];
    for (rect, members) in units {
        let offset = match layout {
            Layout::Align(_, t) => all[axis] + t * (width(all) - width(rect)),
            Layout::Distribute(_) => at,
        } - rect[axis];
        for i in members {
            for p in &mut items[i].points {
                p[axis] += offset;
            }
        }
        at += width(rect) + gap;
    }
}
pub(super) fn step(items: &mut [Item], ids: &mut [usize], front: bool) {
    ids.sort_unstable();
    if front {
        ids.reverse();
    }
    let mut prev = None;
    for id in ids.iter_mut() {
        if let Some(next) = id.checked_add_signed(if front { 1 } else { -1 })
            && next < items.len()
            && Some(next) != prev
        {
            items.swap(*id, next);
            *id = next;
        }
        prev = Some(*id);
    }
    ids.sort_unstable();
}
pub(super) fn mirror(items: &mut [Item], ids: &[usize], axis: usize) {
    if ids.is_empty() || axis > 1 {
        return;
    }
    let mid = center(region(items, ids))[axis];
    for &i in ids {
        for p in &mut items[i].points {
            p[axis] = 2. * mid - p[axis];
        }
        items[i].angle = -items[i].angle;
    }
}
pub(super) struct Guides {
    moving: Bounds,
    others: Vec<Bounds>,
}

impl Guides {
    pub fn new(items: &[Item], ids: &[usize]) -> Self {
        // Selection indices are in paint order. Walk them once alongside
        // the scene, keeping the same target order for equal distances.
        debug_assert!(ids.windows(2).all(|w| w[0] < w[1]));
        let mut selected = ids.iter().copied().peekable();
        let mut others = Vec::with_capacity(items.len() - ids.len());
        for (i, item) in items.iter().enumerate() {
            if selected.next_if_eq(&i).is_none() {
                others.push(item.extent());
            }
        }
        Self {
            moving: region(items, ids),
            others,
        }
    }

    pub fn align(&self, delta: &mut Point, zoom: f32) -> [Option<f32>; 2] {
        let mut line = [None; 2];
        let mut adjust = [0.; 2];
        let mut best = [6. / zoom; 2];
        for &other in &self.others {
            for a in 0..2 {
                let marks = |r: Bounds| [r[a], center(r)[a], r[a + 2]];
                for src in marks(self.moving) {
                    for target in marks(other) {
                        let d = target - src - delta[a];
                        if d.abs() < best[a] {
                            best[a] = d.abs();
                            line[a] = Some(target);
                            adjust[a] = d;
                        }
                    }
                }
            }
        }
        *delta = add(*delta, adjust);
        line
    }
}
