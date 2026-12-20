use super::*;

// A gesture may remove items in any order. Keep their original paint
// positions so undo can merge all passes in one operation.
#[derive(Default)]
pub(super) struct Erasure {
    positions: Vec<usize>,
    removed: Vec<(usize, Item)>,
    linked_before: Option<Vec<Item>>,
}

impl Erasure {
    pub fn remove(&mut self, scene: &mut Scene, ids: &[usize]) {
        if ids.is_empty() {
            return;
        }
        // Removing an anchor can also move arrow endpoints and detach
        // frame members. Include those changes in the same undo step.
        if self.linked_before.is_none()
            && ids.iter().any(|&i| {
                let item = &scene.items[i];
                item.anchor.is_some() && (item.bindable() || item.kind == Frame)
            })
        {
            let mut original = scene.items.clone();
            restore(&mut original, std::mem::take(&mut self.removed));
            self.linked_before = Some(original);
        }
        if self.linked_before.is_some() {
            extract(&mut scene.items, ids).for_each(drop);
            scene.resolve();
        } else {
            if self.positions.is_empty() {
                self.positions.extend(0..scene.items.len());
            }
            self.removed
                .extend(extract(&mut self.positions, ids).zip(extract(&mut scene.items, ids)));
        }
    }

    pub fn finish(self) -> Option<History> {
        if let Some(before) = self.linked_before {
            Some(History::Snapshot(before))
        } else if self.removed.is_empty() {
            None
        } else {
            Some(History::RestoreErased(self.removed))
        }
    }
}

// ids are sorted, unique indices in the current scene.
pub(super) fn extract<'a, T>(
    items: &'a mut Vec<T>,
    ids: &'a [usize],
) -> impl Iterator<Item = T> + 'a {
    let mut at = 0;
    let mut next = ids.iter().copied().peekable();
    let end = ids.last().map_or(0, |&i| i + 1);
    items.extract_if(..end, move |_| {
        let remove = next.next_if_eq(&at).is_some();
        at += 1;
        remove
    })
}

pub(super) fn restore(items: &mut Vec<Item>, mut removed: Vec<(usize, Item)>) -> Vec<usize> {
    if removed.len() == 1 {
        let (i, item) = removed.pop().unwrap();
        items.insert(i, item);
        return vec![i];
    }
    removed.sort_unstable_by_key(|&(i, _)| i);
    let mut ids = Vec::with_capacity(removed.len());
    if !removed.is_empty() {
        let mut rest = std::mem::take(items).into_iter();
        items.reserve(rest.len() + removed.len());
        for (i, item) in removed {
            items.extend(rest.by_ref().take(i - items.len()));
            items.push(item);
            ids.push(i);
        }
        items.extend(rest);
    }
    ids
}
