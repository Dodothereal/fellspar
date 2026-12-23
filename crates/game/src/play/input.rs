//! Raw input gathered between frames.

use glam::{Vec2, vec2};
use rustc_hash::FxHashSet;
use winit::keyboard::KeyCode;

#[derive(Default)]
pub struct Input {
    held: FxHashSet<KeyCode>,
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
