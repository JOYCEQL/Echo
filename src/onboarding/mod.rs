//! A first-run sequence for new libraries. It never creates or edits a note.
mod lights;
mod music;
mod view;
use crate::{i18n::Language, material::LookMode, model::State};
pub use lights::Lights;
use rune::{Key, KeyEvent, Tx};
use std::{cell::Cell, time::Duration};
pub use view::view;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Stage {
    Welcome,
    Language,
    Appearance,
    Palette,
    Reveal,
}

pub struct Intro {
    stage: Stage,
    previous: Stage,
    phase: f32,
    changed: f64,
    settled: bool,
    reduced: Cell<bool>,
    music: Option<music::Music>,
    muted: bool,
    music_end: f64,
}

const REVEAL: f32 = 0.9;
const FLOW: f32 = 12.;

impl Intro {
    fn elapsed(&self, now: f64) -> f32 {
        if self.reduced.get() {
            return FLOW;
        }
        (now - self.changed).clamp(0., FLOW as f64) as f32
    }

    // Let movement settle without a permanent render loop. Resume at the same phase.
    fn flow(&self, now: f64) -> f32 {
        if self.reduced.get() {
            return 1.8;
        }
        let t = self.elapsed(now);
        self.phase + t * (1. - t / (2. * FLOW))
    }

    fn change(&mut self, stage: Stage, tx: &mut Tx) {
        self.phase = if stage == Stage::Welcome {
            0.
        } else {
            self.flow(tx.clock())
        };
        self.previous = self.stage;
        self.stage = stage;
        self.changed = tx.clock();
        self.settled = false;
        tx.blur();
        tx.instant();
        tx.wake_after(Duration::ZERO);
    }

    fn play(&mut self, tx: &mut Tx) {
        self.music = None;
        if !self.muted && !cfg!(test) && !rune::is_headless() {
            self.music = music::Music::play();
            if self.music.is_some() {
                self.music_end = tx.clock() + music::DURATION;
                tx.wake_at(self.music_end);
            }
        }
    }
}

pub fn begin(s: &mut State) {
    if !s.show_welcome_actions
        || s.welcome_after_install
        || s.current != crate::welcome::DOCUMENT_ID
    {
        return;
    }
    s.onboarding = Some(Intro {
        stage: Stage::Welcome,
        previous: Stage::Welcome,
        phase: 0.,
        changed: s.clock,
        settled: false,
        reduced: Cell::new(false),
        music: None,
        muted: false,
        music_end: 0.,
    });
}

pub fn poll(s: &mut State, tx: &mut Tx) -> bool {
    let Some(intro) = &mut s.onboarding else {
        return false;
    };
    let ended = intro.music.is_some() && s.clock >= intro.music_end;
    if ended {
        intro.music = None;
    }
    if intro.settled {
        return ended;
    }
    let t = intro.elapsed(s.clock);
    tx.instant();
    if intro.stage == Stage::Welcome && t >= 4.38 {
        intro.change(Stage::Language, tx);
        return true;
    }
    if intro.stage == Stage::Reveal {
        #[cfg(target_os = "macos")]
        if let Some(music) = &intro.music {
            music.fade(1. - ease(t / REVEAL));
        }
        if t >= REVEAL {
            s.onboarding = None;
            return true;
        }
    }
    intro.settled = t >= FLOW;
    if !intro.settled {
        tx.wake_after(if t < 3. || intro.stage == Stage::Reveal {
            Duration::ZERO
        } else {
            Duration::from_millis(32)
        });
    }
    true
}

fn ease(x: f32) -> f32 {
    let x = x.clamp(0., 1.);
    x * x * (3. - 2. * x)
}

fn replay(s: &mut State, tx: &mut Tx) {
    let intro = s.onboarding.as_mut().unwrap();
    intro.play(tx);
    intro.change(Stage::Welcome, tx);
}

fn select_language(s: &mut State, lang: Language, tx: &mut Tx) {
    s.set_language(lang);
    if s.language == lang {
        s.onboarding.as_mut().unwrap().change(Stage::Appearance, tx);
    }
}

fn select_look(s: &mut State, look: LookMode, tx: &mut Tx) {
    s.set_look_mode(look);
    s.onboarding.as_mut().unwrap().change(Stage::Palette, tx);
}

fn enter(s: &mut State, tx: &mut Tx) {
    s.dismiss_welcome();
    s.onboarding.as_mut().unwrap().change(Stage::Reveal, tx);
}

fn skip(s: &mut State, tx: &mut Tx) {
    s.dismiss_welcome();
    s.onboarding = None;
    tx.blur();
    tx.instant();
}

pub fn key(s: &mut State, e: &KeyEvent, tx: &mut Tx) -> bool {
    if e.key == Key::Enter && s.onboarding.as_ref().unwrap().stage == Stage::Welcome {
        s.onboarding.as_mut().unwrap().change(Stage::Language, tx);
        return true;
    }
    if e.key == Key::Escape {
        skip(s, tx);
        return true;
    }
    false
}

pub fn ready(s: &mut State, tx: &mut Tx) {
    if let Some(intro) = &mut s.onboarding
        && intro.stage == Stage::Welcome
    {
        intro.phase = 0.;
        intro.changed = tx.clock();
        intro.settled = false;
        intro.play(tx);
        tx.wake_after(Duration::ZERO);
    }
}
