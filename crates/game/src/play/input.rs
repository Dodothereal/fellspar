//! Raw input gathered between frames.

use glam::{Vec2, vec2};
use rustc_hash::FxHashSet;
use winit::keyboard::{Key, KeyCode};

#[derive(Default)]
pub struct Input {
    held: FxHashSet<KeyCode>,
    /// What a remapped key meant at key-down. The layout can change
    /// before the matching key-up event.
    shortcuts: [Option<KeyCode>; 5],
    pressed: Vec<KeyCode>,
    /// Mouse travel for looking around.
    pub look: Vec2,
    /// Pointer in window pixels.
    pub cursor: Vec2,
    pub buttons: [bool; 3],
    pub clicked: [bool; 3],
    pub released: [bool; 3],
    pub wheel: f32,
    pub text: String,
}

impl Input {
    pub fn shortcut(&mut self, physical: KeyCode, label: &Key, down: bool) -> KeyCode {
        // Keep the advertised Z lens and WASD movement distinct on
        // QWERTZ (Y/Z) and AZERTY (W/Z and A/Q). Unrelated layouts
        // can still play using the physical keys.
        let slot = match physical {
            KeyCode::KeyY => &mut self.shortcuts[0],
            KeyCode::KeyZ => &mut self.shortcuts[1],
            KeyCode::KeyW => &mut self.shortcuts[2],
            KeyCode::KeyA => &mut self.shortcuts[3],
            KeyCode::KeyQ => &mut self.shortcuts[4],
            _ => return physical,
        };
        if !down { return slot.take().unwrap_or(physical); }
        *slot.get_or_insert_with(|| match (physical, label) {
            (KeyCode::KeyY | KeyCode::KeyW, Key::Character(c)) if c.eq_ignore_ascii_case("z") => KeyCode::KeyZ,
            (KeyCode::KeyZ, Key::Character(c)) if c.eq_ignore_ascii_case("y") => KeyCode::KeyY,
            (KeyCode::KeyZ, Key::Character(c)) if c.eq_ignore_ascii_case("w") => KeyCode::KeyW,
            (KeyCode::KeyA, Key::Character(c)) if c.eq_ignore_ascii_case("q") => KeyCode::KeyQ,
            (KeyCode::KeyQ, Key::Character(c)) if c.eq_ignore_ascii_case("a") => KeyCode::KeyA,
            _ => physical,
        })
    }

    pub fn key(&mut self, k: KeyCode, down: bool) {
        if down {
            if self.held.insert(k) {
                self.pressed.push(k);
            }
        } else {
            self.held.remove(&k);
        }
    }
    /// Key repeat, used only by text fields.
    pub fn repeat(&mut self, k: KeyCode) {
        if matches!(k, KeyCode::Backspace) {
            self.pressed.push(k);
        }
    }
    pub fn button(&mut self, i: usize, down: bool) {
        if i < 3 {
            if down && !self.buttons[i] {
                self.clicked[i] = true;
            }
            if !down && self.buttons[i] {
                self.released[i] = true;
            }
            self.buttons[i] = down;
        }
    }
    pub fn down(&self, k: KeyCode) -> bool {
        self.held.contains(&k)
    }
    pub fn hit(&self, k: KeyCode) -> bool {
        self.pressed.contains(&k)
    }
    /// Consume a press so nothing else reacts to it this frame.
    pub fn take(&mut self, k: KeyCode) -> bool {
        let n = self.pressed.len();
        self.pressed.retain(|&p| p != k);
        self.pressed.len() != n
    }
    pub fn axis(&self, neg: KeyCode, pos: KeyCode) -> f64 {
        self.down(pos) as i32 as f64 - self.down(neg) as i32 as f64
    }
    /// The number row picks belt slots: 1..9, then 0.
    pub fn digit(&self) -> Option<usize> {
        use KeyCode::*;
        [Digit1, Digit2, Digit3, Digit4, Digit5, Digit6, Digit7, Digit8, Digit9, Digit0].iter().position(|&k| self.hit(k))
    }
    /// Forget everything held, for when the window loses focus.
    pub fn release_all(&mut self) {
        self.held.clear();
        self.shortcuts.fill(None);
        self.buttons = [false; 3];
    }
    pub fn end_frame(&mut self) {
        self.pressed.clear();
        self.look = vec2(0.0, 0.0);
        self.clicked = [false; 3];
        self.released = [false; 3];
        self.wheel = 0.0;
        self.text.clear();
    }
}

#[test]
fn zoom_follows_the_z_label_until_release_or_blur() {
    use KeyCode::*;
    let mut keys = Input::default();
    let (z, y) = (Key::Character("z".into()), Key::Character("Y".into()));
    for physical in [KeyY, KeyZ, KeyW] {
        let k = keys.shortcut(physical, &z, true);
        assert_eq!(k, KeyZ);
        keys.key(k, true);
        assert_eq!(keys.shortcut(physical, &y, true), KeyZ);
        let release = keys.shortcut(physical, &y, false);
        keys.key(release, false);
        assert!(!keys.down(KeyZ));
        keys.release_all();
    }
    assert_eq!(keys.shortcut(KeyZ, &y, true), KeyY);
    keys.release_all();
    assert_eq!(keys.shortcut(KeyZ, &z, true), KeyZ);
}

#[test]
fn azerty_can_walk_zoom_and_release_independently() {
    use KeyCode::*;
    let mut keys = Input::default();
    for (code, label, action) in [(KeyW, "z", KeyZ), (KeyZ, "W", KeyW), (KeyA, "q", KeyQ), (KeyQ, "a", KeyA)] {
        let k = keys.shortcut(code, &Key::Character(label.into()), true);
        assert_eq!(k, action);
        keys.key(k, true);
    }
    let k = keys.shortcut(KeyW, &Key::Character("w".into()), false);
    keys.key(k, false);
    assert!(!keys.down(KeyZ) && keys.down(KeyW));
    keys.release_all();
    assert_eq!(keys.shortcut(KeyW, &Key::Character("ц".into()), true), KeyW);
}
