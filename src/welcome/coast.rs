//! The panorama is the only bitmap. Everything else is editable board geometry.
use crate::i18n::Language;
use echo_board::{Face, Item, Justify, Kind, Kind::*, PictureData, Point, Scene, add, center, rotate, sub};

pub(super) const ART: &[u8] = include_bytes!("../../assets/welcome-coast.jpg");
const INK: u32 = 0x233d53;
const SEA: u32 = 0x248eaf;

fn lettering(a: Point, b: Point, font: f32, text: &str) -> Item {
    let mut label = Item::new(Text, a, b);
    label.font = font;
    label.style.face = Face::Hand;
    label.text = text.into();
    label
}

fn shape(kind: Kind, a: Point, b: Point, stroke: u32, fill: u32) -> Item {
    let mut item = Item::new(kind, a, b);
    item.filled = true;
    item.foreground = Some(stroke);
    item.background = Some(fill);
    item
}

fn line(color: u32, width: f32, points: &[Point]) -> Item {
    let mut stroke = Item::new(Pen, points[0], points[1]);
    stroke.points = points.to_vec();
    stroke.foreground = Some(color);
    stroke.width = width;
    stroke.style.pressure = false;
    stroke.style.rough = 0;
    stroke
}

// Place a small sketch as a group. Rotate each item's center around the group's
// origin so the individual shapes remain editable in their local coordinates.
fn paste(scene: &mut Scene, group: u64, at: Point, angle: f32, parts: Vec<Item>) {
    for mut item in parts {
        let mid = center(item.bounds());
        let offset = add(at, sub(rotate(mid, [0., 0.], angle), mid));
        for p in &mut item.points {
            *p = add(*p, offset);
        }
        item.angle += angle;
        item.groups.push(group);
        scene.items.push(item);
    }
}

fn title(scene: &mut Scene, zh: bool) {
    let gold = 0xe4972e;
    let mut sun = vec![shape(Ellipse, [-15., -15.], [15., 15.], gold, 0xffd666)];
    for i in 0..8 {
        let (y, x) = (i as f32 * std::f32::consts::FRAC_PI_4).sin_cos();
        sun.push(line(gold, 3.5, &[[x * 22., y * 22.], [x * 29., y * 29.]]));
    }
    paste(scene, 10, [32., 34.], -0.12, sun);
    let heading = if zh { "坐慢车去看海" } else { "A walk to the sea" };
    scene.items.push(lettering([85., 0.], [640., 67.], 49., heading));
    let x = if zh { 277. } else { 331. };
    scene.items.push(line(SEA, 4., &[[x, 64.], [x + 32., 60.], [x + 72., 59.], [x + 106., 61.]]));
    let mut date = lettering(
        [720., 12.],
        [1102., 62.],
        21.,
        if zh { "SAT  /  14:00 — 18:00" } else { "SAT  /  17:00 — 18:00" },
    );
    date.style.face = Face::Mono;
    date.style.justify = Justify::Right;
    date.ink = 3;
    scene.items.push(date);
}

fn itinerary(scene: &mut Scene, zh: bool) {
    let stops = if zh {
        ["搭上电车", "海边书店", "走到灯塔", "等一场日落"]
    } else {
        ["Bookshop", "Riverside", "Bakery", "Sunset"]
    };
    let colors = [(0x255b83, 0xdceffd), (0x226756, 0xd9f4e7), (0x805424, 0xffefc6), (0x924436, 0xffdfd6)];
    for (index, ((name, time), (ink, paper))) in stops
        .into_iter()
        .zip(if zh { ["14:00", "14:40", "16:00", "18:00"] } else { ["17:00", "17:15", "17:45", "18:00"] })
        .zip(colors)
        .enumerate()
    {
        let x = 2. + index as f32 * 298.;
        let id = index as u64 + 1;
        let mut stop = shape(Rectangle, [x, 480.], [x + 206., 580.], ink, paper);
        stop.anchor = Some(id);
        stop.style.face = Face::Hand;
        stop.text = format!("{time}\n{name}");
        stop.font = 27.;
        stop.width = 2.6;
        scene.items.push(stop);
        if id > 1 {
            let mut arrow = Item::new(Arrow, [x - 86., 530.], [x - 6., 530.]);
            arrow.links = [Some(id - 1), Some(id)];
            arrow.width = 3.;
            scene.items.push(arrow);
        }
    }
    scene.resolve();
}

fn camera() -> Vec<Item> {
    vec![
        shape(Rectangle, [-16., -73.], [11., -60.], INK, 0x597c86),
        shape(Rectangle, [-35., -64.], [35., -21.], INK, 0x91d2ca),
        shape(Ellipse, [-17., -60.], [17., -26.], INK, 0xfff9e8),
        shape(Ellipse, [-10., -53.], [10., -33.], INK, 0x385e78),
        shape(Ellipse, [-6., -49.], [-2., -45.], 0xffffff, 0xffffff),
        line(INK, 3., &[[21., -55.], [27., -55.]]),
    ]
}

fn letter() -> Vec<Item> {
    vec![
        shape(Rectangle, [-34., -66.], [34., -20.], INK, 0xfffdf6),
        line(INK, 2., &[[-31., -62.], [0., -39.], [31., -62.]]),
        line(INK, 2., &[[-31., -24.], [-10., -45.]]),
        line(INK, 2., &[[31., -24.], [10., -45.]]),
        shape(Ellipse, [-7., -47.], [7., -33.], 0xd46050, 0xff8875),
    ]
}

fn sailboat() -> Vec<Item> {
    vec![
        line(INK, 2.5, &[[-4., -75.], [-4., -35.]]),
        line(INK, 2.5, &[[-4., -73.], [20., -43.], [-4., -43.]]),
        line(SEA, 3., &[[-10., -61.], [-25., -43.], [-10., -43.]]),
        line(0xda6141, 5., &[[-31., -34.], [-21., -25.], [20., -25.], [31., -34.], [-31., -34.]]),
        line(
            SEA,
            2.7,
            &[
                [-42., -19.],
                [-32., -14.],
                [-22., -19.],
                [-11., -14.],
                [0., -19.],
                [11., -14.],
                [22., -19.],
                [32., -14.],
                [42., -19.],
            ],
        ),
    ]
}

fn postcards(scene: &mut Scene, zh: bool) {
    let captions = if zh {
        ["带上胶片机\n第一张留给车窗", "寄张明信片\n写给明年的自己", "到海边以后\n录一分钟浪声"]
    } else {
        [
            "Bring a camera\nSave a shot for dusk",
            "Send a postcard\nTo my future self",
            "Down by the sea\nRecord the waves",
        ]
    };
    let cards = [
        ([172., 721.], -0.052, 0xffefb7, 0xe8c884, camera()),
        ([552., 729.], 0.035, 0xffdedd, 0xe2acb0, letter()),
        ([932., 719.], -0.036, 0xd9effa, 0x9ccedc, sailboat()),
    ];
    for (index, (at, angle, paper, tape, sketch)) in cards.into_iter().enumerate() {
        let mut card = shape(Sticky, [-157., -94.], [157., 94.], paper, paper);
        card.style.rounded = false;
        let mut strip = shape(Rectangle, [-47., -105.], [47., -83.], tape, tape);
        strip.style.rounded = false;
        strip.angle = -0.045;
        strip.style.opacity = 74;
        let mut caption = lettering([-152., -6.], [152., 78.], 26., captions[index]);
        caption.style.justify = Justify::Center;
        caption.foreground = Some(INK);
        let mut parts = vec![card, strip, caption];
        parts.extend(sketch);
        paste(scene, 11 + index as u64, at, angle, parts);
    }
}

pub(super) fn board(language: Language) -> Scene {
    let mut scene = Scene::default();
    let zh = language == Language::Chinese;
    title(&mut scene, zh);
    let mut cover = Item::new(Picture, [0., 82.], [1104., 450.]);
    cover.picture = Some(PictureData::new("image/jpeg", ART).into());
    scene.items.push(cover);
    itinerary(&mut scene, zh);
    postcards(&mut scene, zh);
    scene
}
