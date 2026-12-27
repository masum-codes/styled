//! The dynamic island while somebody speaks: that it listens, what it has understood, and what that is in English.
use crate::dictate::Mood;
use crate::state::*;
use crate::ui::*;
use styled_compose::parts::Busy;
use styled_core::i18n::tr;
use styled_core::live::tail;
use styled_core::{rect, Rect};
use styled_platform::audio::Of;

/// Whether there are words to show yet.
fn words(st: &State) -> bool {
    !(st.speech.heard.trim().is_empty() && st.speech.english.trim().is_empty())
}
/// Another key, another page. New words are none: they come several times a second.
pub fn key(st: &State) -> String {
    format!("v{}{}", st.speech.mood == Mood::Listen, words(st))
}
pub fn size(st: &State) -> (f32, f32) {
    if words(st) { (410.0, 58.0) } else { (240.0, 42.0) }
}
pub fn draw(ui: &mut Ui, a: Rect) {
    let (st, c) = (ui.st, ui.c);
    let mut q = a.inset(14.0, 0.0);
    let sign = q.cut_left(26.0).center(24.0, 20.0);
    match st.speech.mood {
        Mood::Listen => ui.out.waves.push((Of::Voice, sign, c.accent)),
        _ => ui.out.loaders.push((Busy::Dots, sign.center(24.0, 14.0), c.accent)),
    }
    q.cut_left(10.0);
    let stop = q.cut_right(28.0).center(28.0, 28.0);
    ui.p.icon(g::STOP, stop, 11.0, c.dim);
    ui.spot(stop, tr("Stop"), 14.0, Act::Dictate);
    q.cut_right(6.0);
    if !words(st) {
        let t = match st.speech.mood {
            Mood::Open => tr("Connecting. You can speak already…"),
            _ => tr("Speak now…"),
        };
        return ui.text(t, q, 13.0, 600, c.text);
    }
    let (top, low) = (rect(q.x, q.cy() - 21.0, q.w, 20.0), rect(q.x, q.cy(), q.w, 20.0));
    // The end counts: that is where somebody is just now.
    ui.text(&end(ui, &st.speech.heard, q.w, 12.0, 400), top, 12.0, 400, c.dim);
    ui.text(&end(ui, &st.speech.english, q.w, 13.5, 600), low, 13.5, 600, c.text);
}
/// As much of the end as there is room for.
fn end(ui: &Ui, t: &str, wide: f32, size: f32, weight: u16) -> String {
    (1..=16).rev().map(|n| tail(t, n * 5)).find(|t| ui.p.measure(t, size, weight as _) <= wide).unwrap_or_default()
}
