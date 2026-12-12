//! Whiteboard coordinates are independent of the window and display scale.
mod drawing;
mod view;
use crate::model::{State, WorkspaceMode};
use rune::{Key, KeyEvent, Phase, TextEdit, Tx};
use serde::{Deserialize, Serialize};
pub use view::{options, view};

type Point = [f32; 2];
type Bounds = [f32; 4];
fn add(a: Point, b: Point) -> Point {
    [a[0] + b[0], a[1] + b[1]]
}
fn sub(a: Point, b: Point) -> Point {
    [a[0] - b[0], a[1] - b[1]]
}
fn scale(a: Point, k: f32) -> Point {
    [a[0] * k, a[1] * k]
}
fn length(p: Point) -> f32 {
    p[0].hypot(p[1])
}
fn corners([l, t, r, b]: Bounds) -> [Point; 4] {
    [[l, t], [r, t], [r, b], [l, b]]
}
fn bounds(points: impl IntoIterator<Item = Point>) -> Bounds {
    points.into_iter().fold(
        [f32::MAX, f32::MAX, f32::MIN, f32::MIN],
        |[l, t, r, b], [x, y]| [l.min(x), t.min(y), r.max(x), b.max(y)],
    )
}
fn contains([l, t, r, b]: Bounds, [x, y]: Point, pad: f32) -> bool {
    x >= l - pad && y >= t - pad && x <= r + pad && y <= b + pad
}
fn segment_distance(p: Point, a: Point, b: Point) -> f32 {
    let d = sub(b, a);
    let offset = sub(p, a);
    let t = ((offset[0] * d[0] + offset[1] * d[1]) / (d[0] * d[0] + d[1] * d[1]).max(0.0001))
        .clamp(0., 1.);
    length(sub(offset, scale(d, t)))
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
enum Kind {
    Rectangle,
    Diamond,
    Ellipse,
    Arrow,
    Line,
    Pen,
    Text,
}
impl Kind {
    fn closed(self) -> bool {
        matches!(self, Self::Rectangle | Self::Diamond | Self::Ellipse)
    }
}
#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum Tool {
    #[default]
    Select,
    Hand,
    Draw(Kind),
    Eraser,
}
use Kind::*;
use Tool::*;
const TOOLS: [(Tool, &str, &str, &str); 10] = [
    (Hand, "平移", "Hand", "h"),
    (Select, "选择", "Select", "v"),
    (Draw(Rectangle), "矩形", "Rectangle", "r"),
    (Draw(Diamond), "菱形", "Diamond", "d"),
    (Draw(Ellipse), "椭圆", "Ellipse", "o"),
    (Draw(Arrow), "箭头", "Arrow", "a"),
    (Draw(Line), "线段", "Line", "l"),
    (Draw(Pen), "画笔", "Draw", "p"),
    (Draw(Text), "文字", "Text", "t"),
    (Eraser, "橡皮擦", "Eraser", "e"),
];
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Item {
    kind: Kind,
    points: Vec<Point>,
    ink: usize,
    filled: bool,
    width: f32,
    font: f32,
    pub text: String,
}
impl Item {
    fn bounds(&self) -> Bounds {
        bounds(self.points.iter().copied())
    }
    fn hit(&self, p: Point, tolerance: f32) -> bool {
        let rect = self.bounds();
        if !contains(rect, p, tolerance) {
            return false;
        }
        let [l, t, r, b] = rect;
        let u = (2. * p[0] - l - r).abs() / ((r - l) + 2. * tolerance);
        let v = (2. * p[1] - t - b).abs() / ((b - t) + 2. * tolerance);
        match self.kind {
            Pen | Line | Arrow => self
                .points
                .windows(2)
                .any(|w| segment_distance(p, w[0], w[1]) < tolerance + self.width / 2.),
            Diamond => u + v <= 1.,
            Ellipse => u * u + v * v <= 1.,
            _ => true,
        }
    }
}
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Scene {
    pub items: Vec<Item>,
    zoom: f32,
    pan: Point,
}
impl Default for Scene {
    fn default() -> Self {
        Self {
            items: vec![],
            zoom: 1.,
            pan: [0.; 2],
        }
    }
}
impl Scene {
    pub fn validate(&self) -> Result<(), String> {
        if !(0.15..=5.).contains(&self.zoom)
            || self.items.iter().any(|item| {
                item.ink >= view::INKS.len()
                    || item.points.len() < 2
                    || (item.kind != Pen && item.points.len() != 2)
                    || !(0.5..=12.).contains(&item.width)
                    || !(4.0..=256.).contains(&item.font)
            })
        {
            return Err("Invalid whiteboard geometry".into());
        }
        Ok(())
    }
    fn screen(&self, p: Point) -> Point {
        add(scale(p, self.zoom), self.pan)
    }
    fn world(&self, p: Point) -> Point {
        scale(sub(p, self.pan), 1. / self.zoom)
    }
    fn hit(&self, p: Point) -> Option<usize> {
        self.items.iter().rposition(|i| i.hit(p, 5. / self.zoom))
    }
    fn zoom_at(&mut self, p: Point, factor: f32) {
        let world = self.world(p);
        self.zoom = (self.zoom * factor).clamp(0.15, 5.);
        self.pan = sub(p, scale(world, self.zoom));
    }
}

enum Action {
    Pan(Point),
    Marquee,
    Move,
    Resize(Bounds, usize),
    Paint(Kind),
    Erase,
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
#[derive(Default)]
pub struct Controller {
    tool: Tool,
    ink: usize,
    filled: bool,
    thick: bool,
    selected: Vec<usize>,
    drag: Option<Gesture>,
    editing: Option<Editing>,
    input: TextEdit,
    undo: Vec<Vec<Item>>,
    redo: Vec<Vec<Item>>,
    clipboard: Vec<Item>,
    viewport: Point,
    changed: bool,
}

impl Controller {
    pub fn busy(&self) -> bool {
        self.drag.is_some() || self.editing.is_some()
    }
    fn selection(&self, scene: &Scene) -> Option<Bounds> {
        if self.selected.is_empty() {
            return None;
        }
        Some(bounds(
            self.selected
                .iter()
                .flat_map(|&i| corners(scene.items[i].bounds())),
        ))
    }
    fn set_tool(&mut self, tool: Tool) {
        self.tool = tool;
        self.selected.clear();
    }
    fn remember(&mut self, before: Vec<Item>) {
        if self.undo.len() >= 80 {
            self.undo.remove(0);
        }
        self.changed = true;
        self.undo.push(before);
        self.redo.clear();
    }
    fn change(&mut self, scene: &mut Scene, edit: impl FnOnce(&mut Self, &mut Vec<Item>)) {
        let before = scene.items.clone();
        edit(self, &mut scene.items);
        if before != scene.items {
            self.remember(before)
        }
    }
    fn undo(&mut self, scene: &mut Scene, redo: bool) {
        let (from, to) = if redo {
            (&mut self.redo, &mut self.undo)
        } else {
            (&mut self.undo, &mut self.redo)
        };
        if let Some(previous) = from.pop() {
            self.changed = true;
            to.push(std::mem::replace(&mut scene.items, previous));
            self.selected.clear();
        }
    }
    fn delete(&mut self, scene: &mut Scene) {
        self.change(scene, |c, items| {
            c.selected.sort_unstable();
            for i in c.selected.drain(..).rev() {
                items.remove(i);
            }
        });
    }
    fn duplicate(&mut self, scene: &mut Scene, copies: Vec<Item>) {
        self.change(scene, |c, items| {
            c.selected = (items.len()..items.len() + copies.len()).collect();
            for mut item in copies {
                for p in &mut item.points {
                    *p = add(*p, [18., 18.]);
                }
                items.push(item);
            }
        });
    }
    fn fit(&self, scene: &mut Scene) {
        if scene.items.is_empty() {
            scene.pan = [0.; 2];
            scene.zoom = 1.;
            return;
        }
        let [l, t, r, b] = bounds(scene.items.iter().flat_map(|i| corners(i.bounds())));
        let [w, h] = self.viewport;
        scene.zoom = ((w - 90.) / (r - l).max(1.))
            .min((h - 226.) / (b - t).max(1.))
            .clamp(0.15, 2.);
        scene.pan = sub(
            [w / 2., h / 2. + 25.],
            scale([l + r, t + b], scene.zoom / 2.),
        );
    }
    fn begin_text(&mut self, scene: &mut Scene, index: usize, before: Vec<Item>, tx: &mut Tx) {
        self.selected = vec![index];
        self.tool = Select;
        self.input = TextEdit::new(&scene.items[index].text);
        self.editing = Some(Editing { index, before });
        tx.focus("board-text", false);
    }
    fn finish_text(&mut self, scene: &mut Scene, cancel: bool) {
        let Some(edit) = self.editing.take() else {
            return;
        };
        if cancel {
            scene.items = edit.before;
            self.selected.clear();
            return;
        }
        let item = &mut scene.items[edit.index];
        item.text = self.input.text.trim().to_owned();
        if item.kind == Text {
            if item.text.is_empty() {
                scene.items.remove(edit.index);
                self.selected.clear();
            } else {
                let em: f32 = item
                    .text
                    .chars()
                    .map(|ch| if ch.is_ascii() { 0.59 } else { 1. })
                    .sum();
                item.points[1] = add(item.points[0], [em * item.font + 8., item.font * 1.45]);
            }
        }
        if scene.items != edit.before {
            self.remember(edit.before)
        }
    }
    fn begin(&mut self, scene: &mut Scene, screen: Point, clicks: u32, tx: &mut Tx) {
        self.finish_text(scene, false);
        tx.blur();
        let p = scene.world(screen);
        let before = scene.items.clone();
        let action = match self.tool {
            Hand => Action::Pan(scene.pan),
            Eraser => {
                self.selected.clear();
                if let Some(i) = scene.hit(p) {
                    scene.items.remove(i);
                }
                Action::Erase
            }
            Draw(kind) => {
                let i = scene.items.len();
                scene.items.push(Item {
                    kind,
                    points: vec![p, p],
                    ink: self.ink,
                    filled: self.filled,
                    width: if self.thick { 3.8 } else { 2. },
                    font: 19.,
                    text: String::new(),
                });
                if kind == Text {
                    self.begin_text(scene, i, before, tx);
                    return;
                }
                self.selected = vec![i];
                Action::Paint(kind)
            }
            Select => {
                let handle = self.selection(scene).and_then(|rect| {
                    corners(rect)
                        .iter()
                        .position(|&c| length(sub(scene.screen(c), screen)) <= 8.)
                        .map(|k| (rect, k))
                });
                if let Some((rect, corner)) = handle {
                    Action::Resize(rect, corner)
                } else if let Some(i) = scene.hit(p) {
                    if clicks == 2 && (scene.items[i].kind.closed() || scene.items[i].kind == Text)
                    {
                        self.begin_text(scene, i, before, tx);
                        return;
                    }
                    if tx.mods().shift {
                        if self.selected.contains(&i) {
                            self.selected.retain(|&id| id != i);
                        } else {
                            self.selected.push(i);
                        }
                    } else if !self.selected.contains(&i) {
                        self.selected = vec![i];
                    }
                    let item = &scene.items[i];
                    self.ink = item.ink;
                    self.thick = item.width > 3.;
                    self.filled = item.filled;
                    Action::Move
                } else {
                    self.selected.clear();
                    if clicks == 2 {
                        self.tool = Draw(Text);
                        self.begin(scene, screen, 1, tx);
                        return;
                    }
                    Action::Marquee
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
    fn motion(&mut self, scene: &mut Scene, screen: Point, delta: Point, shift: bool) {
        let Some(g) = &mut self.drag else { return };
        let p = scene.world(screen);
        match g.action {
            Action::Pan(origin) => scene.pan = add(origin, delta),
            Action::Marquee => {
                let rect = bounds([g.start, p]);
                self.selected = scene
                    .items
                    .iter()
                    .enumerate()
                    .filter_map(|(i, item)| {
                        corners(item.bounds())
                            .iter()
                            .all(|&v| contains(rect, v, 0.))
                            .then_some(i)
                    })
                    .collect();
            }
            Action::Move => {
                for &i in &self.selected {
                    for (v, old) in scene.items[i].points.iter_mut().zip(&g.before[i].points) {
                        *v = add(*old, sub(p, g.start));
                    }
                }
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
            Action::Paint(kind) => {
                let item = scene.items.last_mut().unwrap();
                if kind == Pen {
                    if length(sub(p, g.last)) * scene.zoom > 1. {
                        item.points.push(p);
                    } else {
                        return;
                    }
                } else {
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
            }
            Action::Erase => {
                let steps = (length(sub(p, g.last)) * scene.zoom / 5.)
                    .ceil()
                    .clamp(1., 256.) as usize;
                scene.items.retain(|item| {
                    !(1..=steps).any(|j| {
                        item.hit(
                            add(g.last, scale(sub(p, g.last), j as f32 / steps as f32)),
                            5. / scene.zoom,
                        )
                    })
                });
            }
        }
        g.last = p;
    }
    fn end(&mut self, scene: &mut Scene, cancel: bool) {
        let Some(g) = self.drag.take() else { return };
        if cancel {
            scene.items = g.before;
            if let Action::Pan(old) = g.action {
                scene.pan = old;
            }
            self.selected.clear();
            return;
        }
        if let Action::Paint(kind) = g.action {
            let item = scene.items.last_mut().unwrap();
            if kind == Pen {
                if item.points.len() == 2 {
                    item.points[1][0] += 0.5;
                }
                self.selected.clear();
            } else {
                if length(sub(item.points[1], item.points[0])) * scene.zoom < 3. {
                    let size = if kind.closed() {
                        [136., 84.]
                    } else {
                        [112., 0.]
                    };
                    item.points[1] = add(item.points[0], scale(size, 1. / scene.zoom));
                }
                self.tool = Select;
            }
        }
        if scene.items != g.before {
            self.remember(g.before)
        }
    }
}

fn update(s: &mut State, edit: impl FnOnce(&mut Controller, &mut Scene)) {
    let Some(note) = s.notes.iter_mut().find(|n| n.id == s.current) else {
        return;
    };
    let Some(scene) = note.board.as_mut() else {
        return;
    };
    let view = (scene.pan, scene.zoom);
    edit(&mut s.board, scene);
    s.board.changed |= view != (scene.pan, scene.zoom);
    if !s.board.busy() && std::mem::take(&mut s.board.changed) {
        note.updated = crate::model::now();
        note.stamp = "刚刚".into();
        note.preview = scene
            .items
            .iter()
            .filter(|item| !item.text.is_empty())
            .map(|item| item.text.as_str())
            .take(4)
            .collect::<Vec<_>>()
            .join(" · ");
        s.queue_document_save();
    }
}
pub fn finish(s: &mut State) {
    if s.board.busy() {
        update(s, |c, scene| {
            c.end(scene, false);
            c.finish_text(scene, false);
        });
    }
}
pub fn poll(s: &mut State) -> bool {
    if s.mode == WorkspaceMode::Whiteboard && s.board.editing.is_some() && !s.board.input.focused {
        finish(s);
        true
    } else {
        false
    }
}
fn drag(s: &mut State, d: &mut rune::Drag, tx: &mut Tx) {
    let p = [d.x, d.y];
    update(s, |c, scene| match d.phase {
        Phase::Down => c.begin(scene, p, d.clicks, tx),
        Phase::Move => c.motion(scene, p, [d.dx, d.dy], tx.mods().shift),
        Phase::Up => {
            if !d.cancelled() && (d.dx != 0. || d.dy != 0.) {
                c.motion(scene, p, [d.dx, d.dy], tx.mods().shift);
            }
            c.end(scene, d.cancelled());
        }
    });
    tx.instant();
}
pub fn key(s: &mut State, e: &KeyEvent, tx: &mut Tx) -> bool {
    if s.board.editing.is_some() {
        return false;
    }
    if e.key == Key::Escape {
        update(s, |c, scene| {
            c.end(scene, true);
            c.set_tool(Select)
        });
    } else if s.board.drag.is_some() {
        return false;
    } else if e.is_command('z') || e.is_command('y') {
        update(s, |c, scene| {
            c.undo(scene, e.mods.shift || e.is_command('y'))
        });
    } else if e.is_command('a') {
        update(s, |c, scene| {
            c.tool = Select;
            c.selected = (0..scene.items.len()).collect();
        });
    } else if e.is_command('c') || e.is_command('x') || e.is_command('d') {
        update(s, |c, scene| {
            let mut ids = c.selected.clone();
            ids.sort_unstable();
            let copies = ids.iter().map(|&i| scene.items[i].clone()).collect();
            if e.is_command('d') {
                c.duplicate(scene, copies);
            } else {
                c.clipboard = copies;
                if e.is_command('x') {
                    c.delete(scene);
                }
            }
        });
    } else if e.is_command('v') {
        update(s, |c, scene| c.duplicate(scene, c.clipboard.clone()));
    } else if e.is_command('0') {
        update(s, |_, scene| {
            scene.zoom = 1.;
            scene.pan = [0.; 2]
        });
    } else if e.is_command('1') {
        update(s, |c, scene| c.fit(scene));
    } else if e.is_command('=') || e.is_command('+') || e.is_command('-') {
        update(s, |c, scene| {
            scene.zoom_at(
                scale(c.viewport, 0.5),
                if e.is_command('-') { 0.8 } else { 1.25 },
            )
        });
    } else if e.mods.cmd || e.mods.alt {
        return false;
    } else if let Key::Text(key) = &e.key {
        let Some((tool, ..)) = TOOLS
            .iter()
            .find(|(_, _, _, k)| key.eq_ignore_ascii_case(k))
        else {
            return false;
        };
        s.board.set_tool(*tool);
    } else if matches!(e.key, Key::Delete | Key::Backspace) {
        update(s, |c, scene| c.delete(scene));
    } else if e.key == Key::Enter && s.board.selected.len() == 1 {
        update(s, |c, scene| {
            let i = c.selected[0];
            if scene.items[i].kind.closed() || scene.items[i].kind == Text {
                c.begin_text(scene, i, scene.items.clone(), tx);
            }
        });
    } else if !s.board.selected.is_empty()
        && matches!(e.key, Key::Left | Key::Right | Key::Up | Key::Down)
    {
        let step = if e.mods.shift { 10. } else { 1. };
        let d = match e.key {
            Key::Left => [-step, 0.],
            Key::Right => [step, 0.],
            Key::Up => [0., -step],
            _ => [0., step],
        };
        update(s, |c, scene| {
            c.change(scene, |c, items| {
                for &i in &c.selected {
                    for p in &mut items[i].points {
                        *p = add(*p, d);
                    }
                }
            })
        });
    } else {
        return false;
    }
    tx.instant();
    true
}
pub fn example() -> Scene {
    let mut scene = Scene::default();
    let mut push = |kind, a, b, ink, text: &str| {
        scene.items.push(Item {
            kind,
            points: vec![a, b],
            ink,
            filled: true,
            width: 2.,
            font: 18.,
            text: text.into(),
        });
    };
    push(
        Text,
        [88., 138.],
        [340., 172.],
        0,
        "A Saturday by the river",
    );
    push(Rectangle, [82., 252.], [244., 332.], 3, "Bookshop");
    push(Arrow, [260., 290.], [340., 290.], 0, "");
    push(Ellipse, [356., 239.], [524., 342.], 2, "Riverside");
    push(Arrow, [540., 290.], [620., 290.], 0, "");
    push(Rectangle, [636., 252.], [792., 332.], 4, "Bakery");
    push(Arrow, [440., 364.], [440., 441.], 0, "");
    push(Diamond, [329., 460.], [550., 584.], 5, "Picnic?");
    scene
}
