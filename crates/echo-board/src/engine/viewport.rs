//! Canvas navigation. World-space artwork stays put when the viewport hits an edge.
use super::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BoardChange {
    None,
    Camera,
    Content,
}

fn content_bounds(scene: &Scene) -> Option<Bounds> {
    scene.items.iter().map(Item::extent).reduce(|a, b| {
        [
            a[0].min(b[0]),
            a[1].min(b[1]),
            a[2].max(b[2]),
            a[3].max(b[3]),
        ]
    })
}

struct PanLimits {
    min: Point,
    max: Point,
}

impl PanLimits {
    fn new(scene: &Scene, size: Point) -> Self {
        // The empty board has no content anchors. Keep the initial viewport
        // centered and allow an eighth of a screen of travel past each edge.
        let Some(area) = content_bounds(scene) else {
            let center = scale(size, (1. - scene.zoom) * 0.5);
            let travel = scale(size, (scene.zoom - 1.).max(0.) * 0.5 + 0.125);
            return Self {
                min: sub(center, travel),
                max: add(center, travel),
            };
        };

        // Keep the top tools and bottom controls clear. Reduce the insets on
        // small windows so there is always a usable drawing area.
        let side = (size[0] * 0.1).min(32.);
        let start = [side, (size[1] * 0.25).min(112.)];
        let end = [size[0] - side, size[1] - (size[1] * 0.15).min(68.)];
        let mut min = [0.; 2];
        let mut max = [0.; 2];
        for axis in 0..2 {
            // A drawing that fits can move within the available space. A
            // larger drawing can scroll between its two edges on this axis.
            let first = start[axis] - area[axis] * scene.zoom;
            let last = end[axis] - area[axis + 2] * scene.zoom;
            min[axis] = first.min(last);
            max[axis] = first.max(last);
        }
        Self { min, max }
    }

    fn clamp(&self, pan: Point) -> Point {
        std::array::from_fn(|i| pan[i].clamp(self.min[i], self.max[i]))
    }
}

pub(super) struct PanDrag {
    pub origin: Point,
    last: Point,
    limits: PanLimits,
}

impl PanDrag {
    pub fn new(scene: &Scene, size: Point) -> Self {
        Self {
            origin: scene.pan,
            last: [0.; 2],
            limits: PanLimits::new(scene, size),
        }
    }

    pub fn motion(&mut self, pan: Point, delta: Point) -> Point {
        // Rune reports cumulative displacement. Consume overshoot at the edge
        // so a reversal moves the viewport immediately.
        let step = sub(delta, self.last);
        self.last = delta;
        self.limits.clamp(add(pan, step))
    }
}

impl Engine {
    pub fn camera(&self, scene: &Scene) -> Camera {
        match self.preview_camera {
            Some(camera) => camera,
            None => scene.camera(),
        }
    }

    /// Recompute from the saved view, never from the previous window's
    /// clamped coordinates. Re-expanding the window restores the original pan.
    pub fn preview_layout(&mut self, scene: &Scene, size: Point) -> bool {
        let Some(next) = self.layout_camera(scene, size) else {
            return false;
        };
        let changed = next != self.camera(scene);
        self.preview_camera = (self.auto_fit || next != scene.camera()).then_some(next);
        changed
    }

    pub fn reveal_caret(&mut self, scene: &Scene, delta: Point) {
        let mut camera = self.camera(scene);
        camera.pan = add(camera.pan, delta);
        self.preview_camera = Some(camera);
    }

    /// Hit testing, drawing and text editing use exactly the projection that
    /// was painted. Commit it on an edit or a deliberate camera move only.
    pub fn input(
        &mut self,
        scene: &mut Scene,
        event: impl FnOnce(&mut Self, &mut Scene),
    ) -> BoardChange {
        let saved = scene.camera();
        if let Some(camera) = self.preview_camera.take() {
            camera.apply(scene);
        }
        let mut start = scene.camera();
        if let Some(Gesture {
            action: Action::Pan(pan),
            ..
        }) = &self.drag
        {
            start.pan = pan.origin;
        }
        event(self, scene);
        if self.take_change(false) {
            self.auto_fit = false;
            return BoardChange::Content;
        }
        let next = scene.camera();
        if !self.busy() && next != start {
            self.auto_fit = false;
            return BoardChange::Camera;
        }
        // Keep an uncommitted pan outside the note until pointer-up. Escape
        // returns to the gesture's origin, including an auto-fitted view.
        saved.apply(scene);
        self.preview_camera = (self.auto_fit || next != saved).then_some(next);
        BoardChange::None
    }

    pub fn pan_by(&self, scene: &mut Scene, delta: Point) {
        scene.pan = add(scene.pan, delta);
        self.constrain_pan(scene);
    }

    pub fn zoom_at(&self, scene: &mut Scene, point: Point, factor: f32) {
        scene.zoom_at(point, factor);
        self.constrain_pan(scene);
    }

    pub fn reset_view(&self, scene: &mut Scene) {
        scene.zoom = 1.;
        scene.pan = [0.; 2];
        self.constrain_pan(scene);
    }

    fn constrain_pan(&self, scene: &mut Scene) -> bool {
        if self.viewport[0] <= 0. || self.viewport[1] <= 0. {
            return false;
        }
        let previous = scene.pan;
        scene.pan = PanLimits::new(scene, self.viewport).clamp(previous);
        scene.pan != previous
    }

    pub fn request_fit(&mut self) {
        self.auto_fit = true;
        self.preview_camera = None;
    }

    fn layout_camera(&mut self, scene: &Scene, size: Point) -> Option<Camera> {
        let size = size.map(|v| v.max(0.));
        let resized = self.viewport != size;
        self.viewport = size;
        if size.contains(&0.) || self.busy() {
            return None;
        }
        if self.auto_fit {
            return (resized || self.preview_camera.is_none()).then(|| self.fitted_camera(scene));
        }
        resized.then(|| Camera {
            zoom: scene.zoom,
            pan: PanLimits::new(scene, size).clamp(scene.pan),
        })
    }

    /// For standalone consumers that keep the view in the scene itself.
    pub fn layout(&mut self, scene: &mut Scene, size: Point) -> bool {
        let Some(next) = self.layout_camera(scene, size) else {
            return false;
        };
        let changed = self.auto_fit || next != scene.camera();
        self.preview_camera = None;
        self.auto_fit = false;
        next.apply(scene);
        changed
    }

    pub fn fit(&self, scene: &mut Scene) {
        self.fitted_camera(scene).apply(scene);
    }

    fn fitted_camera(&self, scene: &Scene) -> Camera {
        let Some([l, t, r, b]) = content_bounds(scene) else {
            return Camera {
                pan: [0.; 2],
                zoom: 1.,
            };
        };
        let [w, h] = self.viewport;
        let zoom = ((w - 90.) / (r - l).max(1.))
            .min((h - 226.) / (b - t).max(1.))
            .clamp(0.15, 2.);
        let pan = sub([w / 2., h / 2. + 25.], scale([l + r, t + b], zoom / 2.));
        Camera { pan, zoom }
    }
}
