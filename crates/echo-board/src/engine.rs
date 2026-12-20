use super::*;
mod arrangement;
mod erase;
mod select;
mod viewport;
use crate::relations::remap_copies;
pub use arrangement::Layout;
pub use viewport::BoardChange;
use viewport::PanDrag;
enum Action {
    Pan(PanDrag),
    Marquee(select::Marquee),
    Move(Option<select::Movement>),
    Resize(Bounds, usize),
    Rotate(Point, f32),
    Endpoint(usize, usize, bool),
    Paint(Kind),
    Erase(erase::Erasure),
    Lasso(Vec<select::LassoPoint>),
    Laser,
}
struct Gesture {
    action: Action,
    start: Point,
    last: Point,
    before: Vec<Item>,
}
struct Editing {
    index: usize,
    before: Vec<Item>,
}
// A pen gesture only appends an unbound stroke. Its inverse can move that
// stroke between the scene and redo history without copying the rest.
enum History {
    Snapshot(Vec<Item>),
    RemoveStroke,
    RestoreStroke(Box<Item>),
    RestoreErased(Vec<(usize, Item)>),
    RemoveErased(Vec<usize>),
    Move(Vec<select::Position>),
}

impl History {
    fn apply(self, items: &mut Vec<Item>) -> Self {
        match self {
            Self::Snapshot(previous) => Self::Snapshot(std::mem::replace(items, previous)),
            Self::Move(mut positions) => {
                for position in &mut positions {
                    position.swap(items);
                }
                Self::Move(positions)
            }
            Self::RestoreErased(removed) => Self::RemoveErased(erase::restore(items, removed)),
            Self::RemoveErased(ids) => Self::RestoreErased(
                ids.iter()
                    .copied()
                    .zip(erase::extract(items, &ids))
                    .collect(),
            ),
            Self::RemoveStroke => {
                let stroke = items
                    .pop()
                    .expect("a completed stroke is last in paint order");
                debug_assert_eq!(stroke.kind, Pen);
                Self::RestoreStroke(Box::new(stroke))
            }
            Self::RestoreStroke(stroke) => {
                items.push(*stroke);
                Self::RemoveStroke
            }
        }
    }
}

#[derive(Default)]
pub struct Engine {
    tool: Tool,
    brush: Item,
    copied_style: Option<Item>,
    pub pin_tool: bool,
    pub snap: bool,
    pub guides: bool,
    pub guide: [Option<f32>; 2],
    pub trace: Vec<Point>,
    pub laser_end: Option<std::time::Instant>,
    pub compact: bool,
    pub palette: Option<bool>,
    pub grid_hidden: bool,
    pub zen: bool,
    pub view_only: bool,
    pub searching: bool,
    opacity_start: Option<Vec<Item>>,

    selected: Vec<usize>,
    drag: Option<Gesture>,
    editing: Option<Editing>,
    undo: Vec<History>,
    redo: Vec<History>,
    viewport: Point,
    // A projection for this window only. Never enters scene snapshots or history.
    preview_camera: Option<Camera>,
    changed: bool,
    auto_fit: bool,
}

impl Engine {
    pub fn tool(&self) -> Tool {
        self.tool
    }
    pub fn preset(&self, scene: &Scene) -> Item {
        if let Some(&id) = self.selected.first() {
            return scene.items[id].brush();
        }
        let mut i = self.brush.brush();
        if let Draw(k) = self.tool {
            i.kind = k;
        }
        i
    }
    pub fn shows_properties(&self) -> bool {
        self.editing.is_some() || !self.selected.is_empty() || matches!(self.tool, Draw(_) | Bucket)
    }
    pub fn has_style(&self) -> bool {
        self.copied_style.is_some()
    }
    pub fn locked(&self, scene: &Scene) -> bool {
        self.selected.iter().any(|&id| scene.items[id].locked)
    }
    pub fn opacity_drag(&mut self, scene: &mut Scene, value: u8, end: bool, cancel: bool) {
        if self.locked(scene) || self.view_only {
            return;
        }
        if self.selected.is_empty() {
            self.brush.set(Property::Opacity(value));
            return;
        }
        self.opacity_start
            .get_or_insert_with(|| scene.items.clone());
        for &id in &self.selected {
            scene.items[id].set(Property::Opacity(value));
        }
        if end && let Some(before) = self.opacity_start.take() {
            if cancel {
                scene.items = before;
            } else if self.editing.is_none() {
                self.brush.set(Property::Opacity(value));
                if before != scene.items {
                    self.remember(before);
                }
            }
        }
    }
    pub fn set_style(&mut self, scene: &mut Scene, property: Property) {
        if self.locked(scene) || self.dragging() || self.view_only {
            return;
        }
        // Inline text and its style form a single undoable edit, including Escape.
        if let Some(index) = self.editing() {
            scene.items[index].set(property);
            return;
        }
        self.brush.set(property);
        if self.selected.is_empty() {
            return;
        }
        self.change(scene, |c, items| {
            for &id in &c.selected {
                items[id].set(property);
            }
        });
    }
    pub fn select_at(&mut self, scene: &Scene, p: Point) {
        match scene.hit(scene.world(p)) {
            Some(i) if !self.selected.contains(&i) => self.selected = scene.related(i),
            None => self.selected.clear(),
            _ => {}
        }
        self.tool = Select;
    }
    pub fn zoom_selection(&self, scene: &mut Scene) {
        let Some([l, t, r, b]) = self.selection(scene) else {
            return;
        };
        let [w, h] = self.viewport;
        scene.zoom = ((w - 268.) / (r - l).max(1.))
            .min((h - 210.) / (b - t).max(1.))
            .clamp(0.15, 5.);
        scene.pan = sub(
            [w * 0.5 + 100., h * 0.5 + 24.],
            scale([(l + r) * 0.5, (t + b) * 0.5], scene.zoom),
        );
    }
    pub fn selected(&self) -> &[usize] {
        &self.selected
    }
    pub fn zoom(&self, scene: &mut Scene, factor: f32) {
        self.zoom_at(scene, scale(self.viewport, 0.5), factor);
    }
    pub fn edit_selected(&mut self, scene: &Scene) {
        if let &[i] = self.selected.as_slice() {
            self.edit_text(scene, i);
        }
    }
    pub fn edit_text(&mut self, scene: &Scene, index: usize) {
        let item = &scene.items[index];
        if !self.busy() && !self.view_only && !item.locked && item.kind.accepts_text() {
            self.begin_text(index, scene.items.clone());
        }
    }
    pub fn busy(&self) -> bool {
        self.drag.is_some() || self.editing.is_some()
    }
    pub fn selection(&self, scene: &Scene) -> Option<Bounds> {
        if self.selected.is_empty() {
            return None;
        }
        Some(bounds(
            self.selected
                .iter()
                .flat_map(|&i| corners(scene.items[i].extent())),
        ))
    }
    pub fn set_tool(&mut self, tool: Tool) {
        if self.busy()
            || tool == Draw(Picture)
            || self.view_only && !matches!(tool, Hand | Select | Laser)
        {
            return;
        }
        self.tool = tool;
        self.palette = None;
        self.trace.clear();
        if let Draw(kind) = tool
            && self.brush.kind != kind
        {
            self.brush.kind = kind;
            self.brush.style.tips = Item::new(kind, [0.; 2], [0.; 2]).style.tips;
            self.brush.style.justify = if matches!(kind, Text | Frame) {
                Justify::Left
            } else {
                Justify::Center
            };
        }
        if tool == Bucket && self.brush.background.is_none() {
            self.brush.set(Property::Background(Some(0xb2f2bb)));
        }
        self.selected.clear();
    }
    fn remember(&mut self, before: Vec<Item>) {
        self.record(History::Snapshot(before));
    }
    fn record(&mut self, change: History) {
        if self.undo.len() >= 80 {
            self.undo.remove(0);
        }
        self.changed = true;
        self.undo.push(change);
        self.redo.clear();
    }
    fn change(&mut self, scene: &mut Scene, edit: impl FnOnce(&mut Self, &mut Vec<Item>)) {
        let before = scene.items.clone();
        edit(self, &mut scene.items);
        scene.resolve();
        if before != scene.items {
            self.remember(before)
        }
    }
    pub fn undo(&mut self, scene: &mut Scene, redo: bool) {
        if self.view_only || self.busy() {
            return;
        }
        let (from, to) = if redo {
            (&mut self.redo, &mut self.undo)
        } else {
            (&mut self.undo, &mut self.redo)
        };
        if let Some(previous) = from.pop() {
            self.changed = true;
            to.push(previous.apply(&mut scene.items));
            self.selected.clear();
        }
    }
    pub fn delete(&mut self, scene: &mut Scene) {
        if self.locked(scene) || self.view_only || self.busy() {
            return;
        }
        self.change(scene, |c, items| {
            c.selected.sort_unstable();
            for i in c.selected.drain(..).rev() {
                items.remove(i);
            }
        });
    }
    pub fn subset(&self, scene: &Scene) -> Scene {
        let mut ids = self.selected.clone();
        ids.sort_unstable();
        let mut data = Scene {
            items: ids.iter().map(|&id| scene.items[id].clone()).collect(),
            ..Scene::default()
        };
        data.resolve();
        data
    }
    pub fn paste(&mut self, scene: &mut Scene, data: Scene) {
        if self.view_only || self.busy() || data.items.is_empty() {
            return;
        }
        self.set_tool(Select);
        self.duplicate(scene, data.items);
    }
    pub fn find(&mut self, scene: &mut Scene, query: &str, reverse: bool) -> bool {
        if self.busy() || query.is_empty() {
            return false;
        }
        let q = query.to_lowercase();
        let n = scene.items.len();
        let current = self.selected.first().copied();
        for step in 0..n {
            let i = if reverse {
                (current.unwrap_or(n) + n - 1 - step) % n
            } else {
                (current.map_or(0, |i| i + 1) + step) % n
            };
            if scene.items[i].text.to_lowercase().contains(&q) {
                self.set_tool(Select);
                self.selected = vec![i];
                let [w, h] = self.viewport;
                scene.pan = sub(
                    [w * 0.5 + 90., h * 0.5],
                    scale(center(scene.items[i].bounds()), scene.zoom),
                );
                return true;
            }
        }
        false
    }
    fn duplicate(&mut self, scene: &mut Scene, copies: Vec<Item>) {
        self.change(scene, |c, items| {
            c.selected = (items.len()..items.len() + copies.len()).collect();
            for mut item in remap_copies(items, copies) {
                for p in &mut item.points {
                    *p = add(*p, [18., 18.]);
                }
                items.push(item);
            }
        });
    }
    fn begin_text(&mut self, index: usize, before: Vec<Item>) {
        self.selected = vec![index];
        if !self.pin_tool || self.tool != Draw(Text) {
            self.tool = Select;
        }
        self.editing = Some(Editing { index, before });
    }
    pub fn finish_text(
        &mut self,
        scene: &mut Scene,
        value: &str,
        measure: impl FnOnce(&Item) -> Point,
    ) {
        let Some(edit) = self.editing.take() else {
            return;
        };
        let item = &mut scene.items[edit.index];
        item.text = value.to_owned();
        if item.kind == Text && value.trim().is_empty() {
            scene.items.remove(edit.index);
            self.selected.clear();
        } else {
            // The host supplies font metrics in canvas units. Merely entering and
            // leaving an existing text must not resize it or create undo history.
            if item.kind == Text && edit.before.get(edit.index) != Some(item) {
                item.points[1] = add(item.points[0], measure(item));
            }
            self.brush = item.brush();
        }
        if self.tool == Draw(Text) {
            self.set_tool(Draw(Text));
        }
        scene.resolve();
        if scene.items != edit.before {
            self.remember(edit.before)
        }
    }
    pub fn begin(&mut self, scene: &mut Scene, screen: Point, clicks: u32, shift: bool) {
        if self.busy() {
            return;
        }
        let mut p = scene.world(screen);
        let tool = if self.view_only && self.tool != Laser {
            Hand
        } else {
            self.tool
        };
        if self.snap && matches!(tool, Draw(k) if k!=Pen) {
            p = snap(p);
        }
        let mut before = Vec::new();
        let action = match tool {
            Laser | Lasso => {
                self.trace = vec![p];
                self.laser_end = None;
                if tool == Laser {
                    Action::Laser
                } else {
                    self.selected.clear();
                    Action::Lasso(Vec::new())
                }
            }
            Bucket => {
                if let Some(id) = scene.hit(p)
                    && scene.items[id].kind.closed()
                    && !scene.items[id].locked
                {
                    before = scene.items.clone();
                    let item = &mut scene.items[id];
                    item.filled = self.brush.filled;
                    item.background = self.brush.background;
                    item.style.pattern = self.brush.style.pattern;
                    if scene.items != before {
                        self.remember(before);
                    }
                }
                return;
            }
            Hand => Action::Pan(PanDrag::new(scene, self.viewport)),
            Eraser => {
                let mut erasure = erase::Erasure::default();
                self.selected.clear();
                if let Some(i) = scene.hit(p)
                    && !scene.items[i].locked
                {
                    erasure.remove(scene, &[i]);
                }
                Action::Erase(erasure)
            }
            Draw(kind) => {
                if kind != Pen {
                    before = scene.items.clone();
                }
                let i = scene.items.len();
                let mut item = Item::new(kind, p, p);
                item.copy_paint(&self.brush);

                item.seed = (i as u32 + 1).wrapping_mul(2654435761);
                if kind == Sticky {
                    item.filled = true;
                }
                scene.items.push(item);
                if kind == Text {
                    self.begin_text(i, before);
                    return;
                }
                self.selected = vec![i];
                if kind == Arrow {
                    scene.bind(i, 0, p);
                }
                Action::Paint(kind)
            }
            Select => {
                self.palette = None;
                if self.locked(scene) {
                    self.selected.clear();
                }
                let endpoint = self
                    .handles(scene)
                    .into_iter()
                    .find(|&(q, _, _)| length(sub(q, p)) * scene.zoom <= 7.);
                let turn = self
                    .rotation_handle(scene)
                    .filter(|h| length(sub(*h, p)) * scene.zoom <= 9.);
                let handle = self.selection(scene).and_then(|rect| {
                    corners(rect)
                        .iter()
                        .position(|&c| length(sub(scene.screen(c), screen)) <= 8.)
                        .map(|k| (rect, k))
                });
                if let Some((_, k, insert)) = endpoint {
                    let id = self.selected[0];
                    before = scene.items.clone();
                    if clicks >= 2 && !insert && k > 0 && k + 1 < scene.items[id].points.len() {
                        scene.items[id].points.remove(k);
                        scene.resolve();
                        self.remember(before);
                        return;
                    }
                    Action::Endpoint(id, k, insert)
                } else if turn.is_some() {
                    before = scene.items.clone();
                    let pivot = center(self.selection(scene).unwrap());
                    let [x, y] = sub(p, pivot);
                    Action::Rotate(pivot, y.atan2(x))
                } else if let Some((rect, corner)) = handle {
                    before = scene.items.clone();
                    Action::Resize(rect, corner)
                } else if let Some(i) = scene.hit(p) {
                    if scene.items[i].locked {
                        self.selected = vec![i];
                        return;
                    }
                    if clicks == 2 && scene.items[i].kind.accepts_text() {
                        self.begin_text(i, scene.items.clone());
                        return;
                    }
                    if shift {
                        let group = scene.related(i);
                        if self.selected.contains(&i) {
                            self.selected.retain(|id| !group.contains(id));
                        } else {
                            self.selected.extend(group);
                            self.selected.sort_unstable();
                            self.selected.dedup();
                        }
                    } else if !self.selected.contains(&i) {
                        self.selected = scene.related(i);
                    }
                    if self.locked(scene) {
                        return;
                    }
                    self.brush = scene.items[i].brush();
                    Action::Move(None)
                } else {
                    if clicks == 2 {
                        self.set_tool(Draw(Text));
                        self.begin(scene, screen, 1, shift);
                        return;
                    }
                    Action::Marquee(select::Marquee::begin(&mut self.selected, shift))
                }
            }
        };
        self.drag = Some(Gesture {
            action,
            start: p,
            last: p,
            before,
        });
    }
    pub fn motion(&mut self, scene: &mut Scene, screen: Point, delta: Point, shift: bool) {
        let Some(g) = &mut self.drag else { return };
        let mut p = scene.world(screen);
        if self.snap
            && matches!(
                g.action,
                Action::Endpoint(..)
                    | Action::Resize(..)
                    | Action::Paint(Rectangle | Ellipse | Diamond | Line | Arrow | Sticky | Frame)
            )
        {
            p = snap(p);
        }
        match g.action {
            Action::Lasso(_) | Action::Laser => {
                if length(sub(p, g.last)) * scene.zoom < 1.5 {
                    return;
                }
                self.trace.push(p);
                if let Action::Lasso(points) = &mut g.action {
                    select::extend_lasso(points, scene, [g.start, g.last, p], &mut self.selected);
                }
                g.last = p;
                return;
            }
            Action::Pan(ref mut pan) => scene.pan = pan.motion(scene.pan, delta),
            Action::Marquee(ref mut area) => {
                if p == g.last {
                    return;
                }
                let moved = length(sub(g.start, p)) * scene.zoom >= 3.;
                area.update(
                    scene,
                    moved.then(|| bounds([g.start, p])),
                    &mut self.selected,
                );
                g.last = if moved { p } else { g.start };
                return;
            }
            Action::Endpoint(i, k, insert) => {
                if insert && scene.items[i].points.len() == g.before[i].points.len() {
                    if length(sub(p, g.start)) * scene.zoom < 2. {
                        return;
                    }
                    scene.items[i].points.insert(k, p);
                }
                scene.items[i].points[k] = p;
                if scene.items[i].kind == Arrow && (k == 0 || k + 1 == scene.items[i].points.len())
                {
                    scene.bind(i, k, p);
                }
            }
            Action::Rotate(pivot, start) => {
                let [x, y] = sub(p, pivot);
                let mut angle = y.atan2(x) - start;
                if shift {
                    let step = std::f32::consts::PI / 12.;
                    angle = (angle / step).round() * step;
                }
                for &i in &self.selected {
                    let old = &g.before[i];
                    let item = &mut scene.items[i];
                    if matches!(item.kind, Arrow | Line | Pen) {
                        for (p, old) in item.points.iter_mut().zip(&old.points) {
                            *p = rotate(*old, pivot, angle);
                        }
                    } else {
                        let mid = center(old.bounds());
                        let delta = sub(rotate(mid, pivot, angle), mid);
                        for (p, old) in item.points.iter_mut().zip(&old.points) {
                            *p = add(*old, delta);
                        }
                        item.angle = old.angle + angle;
                    }
                }
            }
            Action::Move(ref mut movement) => {
                if movement.is_none() && (p == g.start || self.selected.is_empty()) {
                    return;
                }
                let motion = movement.get_or_insert_with(|| {
                    select::Movement::begin(scene, &self.selected, self.snap, self.guides)
                });
                self.guide = motion.update(scene, sub(p, g.start), shift);
                return;
            }
            Action::Resize(rect, k) => {
                let origin = corners(rect)[(k + 2) % 4];
                let size = sub(corners(rect)[k], origin);
                let ratio = |d: usize| {
                    if size[d].abs() < 0.001 {
                        1.
                    } else {
                        ((p[d] - origin[d]) / size[d]).max(0.04)
                    }
                };
                let (x, y) = (ratio(0), ratio(1));
                for &i in &self.selected {
                    let item = &mut scene.items[i];
                    for (v, old) in item.points.iter_mut().zip(&g.before[i].points) {
                        let q = sub(*old, origin);
                        *v = add(origin, [q[0] * x, q[1] * y]);
                    }
                    item.font = (g.before[i].font * x.min(y)).clamp(4., 256.);
                }
            }
            Action::Paint(Pen) => {
                if p == g.last {
                    return;
                }
                // Keep one live tip even below the sampling distance. Once
                // it travels a screen point, retain it and begin a new tip.
                let points = &mut scene.items.last_mut().unwrap().points;
                let tip = points.len() - 1;
                if length(sub(points[tip], points[tip - 1])) * scene.zoom >= 1. {
                    points.push(p);
                } else if tip > 1 && p == points[tip - 1] {
                    points.pop();
                } else {
                    points[tip] = p;
                }
                g.last = p;
                return;
            }
            Action::Paint(kind) => {
                let item = scene.items.last_mut().unwrap();
                let [x, y] = sub(p, g.start);
                item.points[1] = if shift && kind.closed() {
                    let size = x.abs().max(y.abs());
                    add(g.start, [size.copysign(x), size.copysign(y)])
                } else if shift {
                    let step = std::f32::consts::FRAC_PI_4;
                    let angle = (y.atan2(x) / step).round() * step;
                    add(g.start, scale([angle.cos(), angle.sin()], x.hypot(y)))
                } else {
                    p
                };
            }
            Action::Erase(ref mut erasure) => {
                if p != g.last {
                    let pad = 5. / scene.zoom;
                    let hits: Vec<_> = scene
                        .items
                        .iter()
                        .enumerate()
                        .filter(|(_, item)| !item.locked && item.hit_segment(g.last, p, pad))
                        .map(|(i, _)| i)
                        .collect();
                    erasure.remove(scene, &hits);
                    g.last = p;
                }
                return;
            }
        }
        if matches!(g.action, Action::Paint(Arrow)) {
            let i = scene.items.len() - 1;
            let end = scene.items[i].points[1];
            scene.bind(i, 1, end);
        }
        if !matches!(g.action, Action::Pan(_)) {
            scene.resolve();
        }
        g.last = p;
    }
    fn finish_change(&mut self, scene: &mut Scene, change: Option<History>, cancel: bool) {
        if let Some(change) = change {
            if cancel {
                change.apply(&mut scene.items);
            } else {
                self.record(change);
            }
        }
    }
    pub fn end(&mut self, scene: &mut Scene, cancel: bool) {
        let Some(g) = self.drag.take() else { return };
        self.guide = [None; 2];
        if matches!(g.action, Action::Lasso(_) | Action::Laser) {
            if matches!(g.action, Action::Laser) && !cancel {
                self.laser_end = Some(std::time::Instant::now());
            } else {
                self.trace.clear();
                if cancel {
                    self.selected.clear();
                } else if !self.pin_tool {
                    self.tool = Select;
                }
            }
            return;
        }
        if let Action::Pan(pan) = g.action {
            if cancel {
                scene.pan = pan.origin;
            }
            return;
        }
        if let Action::Marquee(area) = g.action {
            if cancel {
                self.selected = area.previous;
            }
            return;
        }
        if let Action::Erase(erasure) = g.action {
            self.finish_change(scene, erasure.finish(), cancel);
            return;
        }
        if let Action::Move(movement) = g.action {
            let change = movement.and_then(|m| m.finish(scene));
            self.finish_change(scene, change, cancel);
            if cancel {
                self.selected.clear();
            }
            return;
        }
        if matches!(g.action, Action::Paint(Pen)) {
            self.selected.clear();
            if cancel {
                scene.items.pop();
            } else {
                self.record(History::RemoveStroke);
            }
            return;
        }
        if cancel {
            scene.items = g.before;
            self.selected.clear();
            return;
        }
        if let Action::Paint(kind) = g.action {
            let item = scene.items.last_mut().unwrap();
            if length(sub(item.points[1], item.points[0])) * scene.zoom < 3. {
                if matches!(kind, Rectangle | Diamond | Ellipse | Frame) {
                    scene.items = g.before;
                    self.selected.clear();
                    return;
                }
                let size = if kind == Sticky {
                    [170., 170.]
                } else {
                    [112., 0.]
                };
                item.points[1] = add(item.points[0], scale(size, 1. / scene.zoom));
            }
            if self.pin_tool {
                self.selected.clear();
            } else {
                self.tool = Select;
            }
        }
        if matches!(g.action, Action::Paint(Frame)) {
            scene.capture_frame();
        }
        if scene.items != g.before {
            scene.resolve();
        }
        if scene.items != g.before {
            self.remember(g.before)
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
pub enum Command {
    Arrange(Layout),
    Lock,
    Mirror(usize),
    Step(bool),
    CopyStyle,
    PasteStyle,
    Clear,
    Convert(Kind),
    Group,
    Ungroup,
    Front,
    Back,
    Duplicate,
    Delete,
    Nudge(Point),
    SelectAll,
    RotateQuarter,
}

impl Engine {
    pub fn editing(&self) -> Option<usize> {
        self.editing.as_ref().map(|e| e.index)
    }
    pub fn dragging(&self) -> bool {
        self.drag.is_some()
    }
    pub fn can_undo(&self, redo: bool) -> bool {
        if redo {
            !self.redo.is_empty()
        } else {
            !self.undo.is_empty()
        }
    }
    pub fn marquee(&self) -> Option<[Point; 2]> {
        self.drag.as_ref().and_then(|g| {
            (matches!(g.action, Action::Marquee(_)) && g.last != g.start)
                .then_some([g.start, g.last])
        })
    }
    pub fn take_change(&mut self, view_changed: bool) -> bool {
        self.changed |= view_changed;
        !self.busy() && std::mem::take(&mut self.changed)
    }
    pub fn endpoints(&self, scene: &Scene) -> Option<[Point; 2]> {
        let &[i] = self.selected.as_slice() else {
            return None;
        };
        let item = &scene.items[i];
        matches!(item.kind, Arrow | Line)
            .then(|| [item.points[0], item.points[item.points.len() - 1]])
    }
    pub fn handles(&self, scene: &Scene) -> Vec<(Point, usize, bool)> {
        if self.endpoints(scene).is_none() {
            return vec![];
        }
        let item = &scene.items[self.selected[0]];
        let mut handles: Vec<_> = item
            .points
            .iter()
            .enumerate()
            .map(|(n, &p)| (p, n, false))
            .collect();
        for (n, w) in item.points.windows(2).enumerate() {
            if length(sub(w[0], w[1])) * self.camera(scene).zoom > 40. {
                let mid = if item.style.route == Route::Curve && item.points.len() == 2 {
                    let curve = item.route_points();
                    curve[curve.len() / 2]
                } else {
                    scale(add(w[0], w[1]), 0.5)
                };
                handles.push((mid, n + 1, true));
            }
        }
        handles
    }
    pub fn rotation_handle(&self, scene: &Scene) -> Option<Point> {
        if self.endpoints(scene).is_some() {
            return None;
        }
        let [l, t, r, _] = self.selection(scene)?;
        Some([(l + r) * 0.5, t - 26. / self.camera(scene).zoom])
    }
    pub fn grouped(&self, scene: &Scene) -> bool {
        self.selected
            .first()
            .and_then(|&i| scene.items[i].groups.last())
            .is_some_and(|g| {
                self.selected
                    .iter()
                    .all(|&i| scene.items[i].groups.last() == Some(g))
            })
    }
    pub fn insert_text(
        &mut self,
        scene: &mut Scene,
        text: &str,
        measure: impl FnOnce(&Item) -> Point,
    ) {
        if self.busy() || self.view_only {
            return;
        }
        self.set_tool(Draw(Text));
        self.begin(scene, scale(self.viewport, 0.5), 1, false);
        self.finish_text(scene, text, measure);
    }
    pub fn insert_picture(&mut self, scene: &mut Scene, data: PictureData, size: Point) {
        if self.view_only || self.busy() {
            return;
        }
        let ratio = (self.viewport[0] * 0.6 / size[0])
            .min(self.viewport[1] * 0.6 / size[1])
            .min(1.);
        let half = scale(size, ratio * 0.5);
        let mid = scene.world(scale(self.viewport, 0.5));
        let mut item = Item::new(Picture, sub(mid, half), add(mid, half));
        item.picture = Some(std::sync::Arc::new(data));
        self.change(scene, |c, items| {
            c.tool = Select;
            c.selected = vec![items.len()];
            items.push(item);
        });
    }
    pub fn apply(&mut self, scene: &mut Scene, cmd: Command) {
        if self.busy() {
            return;
        }
        use Command::*;
        if self.view_only
            || (self.locked(scene) && !matches!(cmd, CopyStyle | SelectAll | Lock | Clear))
        {
            return;
        }
        match cmd {
            CopyStyle => self.copied_style = Some(self.preset(scene)),
            PasteStyle => {
                if let Some(style) = self.copied_style.clone() {
                    self.brush = style.clone();
                    self.change(scene, |c, items| {
                        for &i in &c.selected {
                            items[i].copy_paint(&style)
                        }
                    });
                }
            }
            Clear => self.change(scene, |c, items| {
                c.selected.clear();
                items.retain(|i| i.locked);
            }),
            Lock => {
                let locked = !self.locked(scene);
                self.change(scene, |c, items| {
                    for &i in &c.selected {
                        items[i].locked = locked;
                    }
                });
            }
            Arrange(layout) => self.change(scene, |c, items| {
                arrangement::arrange(items, &c.selected, layout)
            }),
            Step(front) => self.change(scene, |c, items| {
                arrangement::step(items, &mut c.selected, front)
            }),
            Mirror(axis) => self.change(scene, |c, items| {
                arrangement::mirror(items, &c.selected, axis)
            }),
            Convert(kind) => self.change(scene, |c, items| {
                for &id in &c.selected {
                    if items[id].kind.closed() && kind.closed() {
                        items[id].kind = kind;
                    }
                }
            }),

            Delete => self.delete(scene),
            SelectAll => {
                self.tool = Select;
                self.selected = (0..scene.items.len())
                    .filter(|&i| !scene.items[i].locked)
                    .collect();
            }
            Duplicate => {
                let data = self.subset(scene);
                self.duplicate(scene, data.items);
            }
            Group if self.selected.len() < 2 || self.grouped(scene) => {}
            Ungroup if !self.grouped(scene) => {}
            _ => self.change(scene, |c, items| {
                match cmd {
                    Group => crate::relations::group(items, &c.selected),
                    Ungroup => {
                        for &i in &c.selected {
                            items[i].groups.pop();
                        }
                    }
                    Front | Back => {
                        let mut ids = c.selected.clone();
                        ids.sort_unstable();
                        let mut selected = Vec::new();
                        for &id in ids.iter().rev() {
                            selected.push(items.remove(id));
                        }
                        let at = if cmd == Front { items.len() } else { 0 };
                        c.selected = (at..at + ids.len()).collect();
                        items.splice(at..at, selected.into_iter().rev());
                    }
                    _ => {}
                }
                let pivot = center(bounds(
                    c.selected.iter().flat_map(|&i| corners(items[i].extent())),
                ));
                for &id in &c.selected {
                    let i = &mut items[id];
                    match cmd {
                        Nudge(d) => {
                            for p in &mut i.points {
                                *p = add(*p, d);
                            }
                        }
                        RotateQuarter => {
                            let a = -std::f32::consts::FRAC_PI_2;
                            if matches!(i.kind, Arrow | Line | Pen) {
                                for p in &mut i.points {
                                    *p = rotate(*p, pivot, a);
                                }
                            } else {
                                let mid = center(i.bounds());
                                let d = sub(rotate(mid, pivot, a), mid);
                                for p in &mut i.points {
                                    *p = add(*p, d);
                                }
                                i.angle += a;
                            }
                        }
                        _ => {}
                    }
                }
            }),
        }
    }
}
