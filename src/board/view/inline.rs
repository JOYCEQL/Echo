//! One layout for hit testing, the live text field and committed free text.
use super::*;
use rune::text::doc_text;

struct Layout {
    style: rune::TextStyle,
    align: rune::Align,
    size: Point,
}

impl Layout {
    fn new(item: &Item, text: &str, zoom: f32) -> Self {
        let size = (item.font * zoom).max(1.);
        let style =
            font(size, weight::REGULAR).family(rune::Family::Named(item.style.face.family()));
        let align = alignment(item.style.justify);
        let wrap = item.kind.closed().then(|| {
            let [l, _, r, _] = item.bounds();
            ((r - l - 8.) * zoom).max(1.)
        });
        let metrics = doc_text::measure_lines(text, &[], style, wrap, align);
        let width = wrap.unwrap_or_else(|| (metrics.width + 8. * zoom).max(size * 0.6));
        Self {
            style,
            align,
            size: [width, metrics.height.max(style.line_px())],
        }
    }

    fn origin(&self, camera: Camera, item: &Item) -> Point {
        let [l, t, r, b] = item.bounds();
        let [x, y] = camera.screen([l, t]);
        match item.kind {
            Text => [x, y],
            Frame => [x + 4., y - item.font * camera.zoom * 1.5],
            _ => sub(camera.screen(center([l, t, r, b])), scale(self.size, 0.5)),
        }
    }

    fn local(&self, camera: Camera, item: &Item, screen: Point) -> Point {
        let offset = sub(screen, self.origin(camera, item));
        rotate(offset, scale(self.size, 0.5), -item.angle)
    }
}

pub(in crate::board) fn text_size(item: &Item) -> Point {
    Layout::new(item, &item.text, 1.).size
}

pub(in crate::board) fn caret_at(camera: Camera, item: &Item, screen: Point) -> usize {
    let layout = Layout::new(item, &item.text, camera.zoom);
    let [x, y] = layout.local(camera, item, screen);
    doc_text::hit_test(
        &item.text,
        &[],
        layout.style,
        Some(layout.size[0]),
        layout.align,
        x,
        y,
    )
}

// Only pointer input can bind a label. Pasting text always inserts a new item.
pub(in crate::board) fn text_target(scene: &Scene, screen: Point, bind: bool) -> Option<usize> {
    let p = scene.world(screen);
    let id = scene.hit(p)?;
    let item = &scene.items[id];
    if item.locked || !item.kind.accepts_text() {
        return None;
    }
    if item.kind == Text {
        return Some(id);
    }
    if item.text.is_empty() {
        let distance = length(sub(screen, scene.screen(center(item.bounds()))));
        return (bind && distance <= 24.).then_some(id);
    }
    let layout = Layout::new(item, &item.text, scene.zoom);
    let [w, h] = layout.size;
    contains(
        [0., 0., w, h],
        layout.local(scene.camera(), item, screen),
        2.,
    )
    .then_some(id)
}

pub(super) fn field(s: &State, camera: Camera, item: &Item, id: usize, w: f32, h: f32) -> El {
    let (display, composing) = s.board_text.display();
    let layout = Layout::new(item, &display, camera.zoom);
    let [x, y] = layout.origin(camera, item);
    let [width, height] = layout.size;
    let color = accent(s);
    let mut field = text_input(&s.board_text, layout.style)
        .key("board-text")
        .label(tr(s, "文字", "Text"))
        .absolute(x, y)
        .size(width, height)
        .align(layout.align)
        .no_focus_ring()
        .rotate(item.angle)
        .color(text_ink(s, item).alpha(item.style.opacity as f32 / 100.))
        .caret(color, color.alpha(0.2))
        .on_edit(|s: &mut State| &mut s.board_text)
        .on_submit(|s: &mut State, tx| {
            s.board_text.insert("\n");
            tx.instant();
        })
        .on_input_key(|s: &mut State, e, tx| {
            let submit =
                e.key == Key::Escape || (e.key == Key::Enter && (e.mods.cmd || e.mods.ctrl));
            if !submit || s.board_text.is_composing() {
                return false;
            }
            finish_text(s);
            tx.blur();
            tx.instant();
            true
        });

    // Reveal the insertion point by moving the viewport, never the text object.
    let index = composing.map_or(s.board_text.focus, |(_, end)| end);
    let [cx, cy, _, ch] = doc_text::caret_rect(
        &display,
        &[],
        layout.style,
        Some(width),
        layout.align,
        index,
    );
    let [px, py] = rotate(
        [x + cx, y + cy + ch / 2.],
        [x + width / 2., y + height / 2.],
        item.angle,
    );
    let left = if !s.board.compact && w > 260. {
        218.
    } else {
        8.
    };
    let top = (106. + ch / 2.).min(h / 2.);
    let delta = [
        px.clamp(left, (w - 12.).max(left)) - px,
        py.clamp(top, (h - 62. - ch / 2.).max(top)) - py,
    ];
    if delta[0].abs() > 0.5 || delta[1].abs() > 0.5 {
        field = field.on_layout_tx(move |s: &mut State, _, tx| {
            if s.board.editing() == Some(id)
                && let Some(scene) = s
                    .notes
                    .iter()
                    .find(|n| n.id == s.current)
                    .and_then(|n| n.board.as_ref())
            {
                s.board.reveal_caret(scene, delta);
                tx.instant();
            }
        });
    }
    field
}
