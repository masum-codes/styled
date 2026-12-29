//! What a mate looks like. How it behaves towards windows and the mouse is the same for all of them.
use crate::climb::{Build, Step};
use windows::core::Result;
use windows::Win32::Foundation::HWND;

/// The music: whether a player plays, 1 on a beat of it and then quickly less, and how strong it is, from 0 to 1.
#[derive(Clone, Copy, Debug, Default)]
pub struct Heard {
    pub plays: bool,
    pub hit: f32,
    pub force: f32,
}
/// All a body needs to know for one picture. Lengths are in pixels, heights counted from the feet upwards.
#[derive(Clone, Copy, Debug, Default)]
pub struct Moment {
    pub t: f32,
    pub gone: f32,
    pub step: Step,
    pub sits: f32,
    /// How high an edge is that it climbs over.
    pub edge: Option<f32>,
    /// The mouse, if it is looked at.
    pub sees: Option<(f32, f32)>,
    pub moved: (f32, f32),
    pub tall: f32,
    /// The picture, and how far the feet are over its lower edge.
    pub size: (u32, u32),
    pub lift: f32,
    /// A window it is behind, in the picture.
    pub cut: Option<[f32; 4]>,
    /// Is the mouse on it here?
    pub look: Option<(u32, u32)>,
    pub every: u32,
    pub drags: bool,
    /// How often it was clicked just now.
    pub clicks: u32,
    /// How often twice with the right button, where one of its buttons was pressed, and whether somebody pressed elsewhere.
    pub doubles: u32,
    pub press: Option<(i32, i32)>,
    pub out: bool,
    /// How far the screen goes from its feet: to the left, up, to the right and down.
    pub room: [f32; 4],
    /// Nothing of it is seen under this line of the picture.
    pub floor: Option<f32>,
    /// Seconds since somebody touched the mouse or the keyboard.
    pub idle: f32,
    pub heard: Heard,
}
/// What it asks Styled for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wish {
    Change(crate::cast::Who),
    Answer,
    Decline,
    HangUp,
    /// The message with this number.
    Open(u32),
    /// The timer is over.
    Sound,
}
pub trait Body {
    /// How high it really is when it is asked to be so large.
    fn tall(&self, size: f32) -> f32 {
        size.max(1.0).round()
    }
    /// The window around it: width, height, and the room under its feet.
    fn frame(&self, tall: f32) -> (u32, u32, f32);
    fn build(&self, tall: f32) -> Build;
    /// To which side it turns when it sits.
    fn side(&mut self, _: f32) {}
    /// How far it is let down with bent knees.
    fn dip(&mut self, _: Step, _: f32, _: f32) -> f32 {
        0.0
    }
    /// Gets what it needs to draw, unless it has it.
    fn ready(&mut self, window: HWND, size: (u32, u32)) -> Result<()>;
    /// The graphics card went away.
    fn lost(&mut self);
    fn paint(&mut self, m: &Moment) -> Result<()>;
    /// Was it under the mouse in the last picture?
    fn solid(&self) -> bool;
    /// Where it is held, over its feet; or just where it was taken.
    fn handle(&self, _: f32) -> Option<f32> {
        None
    }
    /// Takes a walk now and then.
    fn strolls(&self) -> bool {
        false
    }
    /// How fast it goes, against the usual.
    fn hurry(&self) -> f32 {
        1.0
    }
    /// Is the mouse on a button of it?
    fn hot(&self) -> bool {
        false
    }
    /// It shows something that nothing should be before.
    fn shows(&self) -> bool {
        false
    }
    fn wishes(&mut self) -> Vec<Wish> {
        vec![]
    }
    /// Styled says something.
    fn told(&mut self, _: &str, _: f32) {}
}
