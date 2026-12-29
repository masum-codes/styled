//! The Run window: a line to type, what was typed before, and what Windows has against it.
use crate::state::*;
use crate::ui::*;
use styled_compose::painter::Shared;
use styled_core::i18n::tr;
use styled_core::rect;

const W: f32 = 372.0;
const PAD: f32 = 16.0;
const HEAD: f32 = 24.0;
const FIELD: f32 = 32.0;
const FOOT: f32 = 28.0;
const ROW: f32 = 28.0;
/// So many of what was typed before are shown.
const ROWS: usize = 6;

fn about() -> &'static str {
    tr("Type a program, folder, document or website to open.")
}
/// Which of them are shown: always the chosen one too.
fn shown(st: &State) -> std::ops::Range<usize> {
    let from = st.run.at.map_or(0, |i| (i + 1).saturating_sub(ROWS));
    from..st.run.list.len().min(from + ROWS)
}
fn list(st: &State) -> f32 {
    if st.run.open { shown(st).len() as f32 * ROW + 8.0 } else { 0.0 }
}
fn failed(st: &State, sh: &Shared) -> f32 {
    if st.run.failed.is_empty() { 0.0 } else { 12.0 + sh.measure(&st.run.failed, 12.5, 400, Some(W - 2.0 * PAD)).1.ceil().min(68.0) }
}
pub fn size(st: &State, sh: &Shared) -> (f32, f32) {
    let text = sh.measure(about(), 12.5, 400, Some(W - 2.0 * PAD)).1.ceil();
    (W, PAD + HEAD + 8.0 + text + 10.0 + FIELD + list(st) + failed(st, sh) + 14.0 + FOOT + PAD)
}

pub fn draw(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let mut a = ui.p.area().inset(PAD, PAD);
    let mut head = a.cut_top(HEAD);
    ui.icon_button(rect(head.right() - 22.0, head.y - 1.0, 26.0, 26.0), g::CLOSE, tr("Close"), Act::Close);
    let icon = head.cut_left(HEAD);
    match st.icon(crate::icons::RUN) {
        Some(b) => ui.p.image_fit(&b, icon, 1.0),
        None => ui.p.icon(g::WINDOW, icon, 17.0, c.accent),
    }
    head.cut_left(9.0);
    ui.text(tr("Run"), head, 15.0, 600, c.text);
    a.cut_top(8.0);
    let used = ui.para(about(), a, 12.5, c.dim);
    a.cut_top(used.ceil() + 10.0);

    let mut foot = a.cut_bottom(FOOT);
    a.cut_bottom(14.0);
    let mut line = a.cut_top(FIELD);
    let arrow = if st.run.list.is_empty() { None } else { Some(line.cut_right(FIELD)) };
    if arrow.is_some() {
        line.cut_right(6.0);
    }
    ui.field(line, Field::Run, tr("Open"), None, 13.0);
    if let Some(r) = arrow {
        let label = if st.run.open { tr("Hide what you ran before") } else { tr("Show what you ran before") };
        ui.p.fill(r, 13.0, c.well);
        ui.icon_button(r, if st.run.open { g::UP } else { g::DOWN }, label, Act::RunList);
    }
    if st.run.open {
        a.cut_top(8.0);
        for i in shown(st) {
            let r = a.cut_top(ROW);
            let on = st.run.at == Some(i);
            if on {
                ui.p.fill(r, 10.0, c.raised);
            }
            let text = &st.run.list[i];
            ui.text(text, r.inset(14.0, 0.0), 13.0, 400, c.text);
            ui.spot(r, text, 10.0, Act::RunPick(i)).role = Role::Radio(on);
        }
    }
    if !st.run.failed.is_empty() {
        a.cut_top(12.0);
        ui.para(&st.run.failed, a, 12.5, c.bad);
    }
    let can = !st.draft(Field::Run).trim().is_empty();
    let go = if can { (Kind::Primary, Act::RunGo) } else { (Kind::Normal, Act::None) };
    // From the right.
    let mut last = |label: &str, (kind, act)| {
        let w = (ui.p.measure(label, 13.0, 600) + 26.0).max(70.0);
        ui.button(foot.cut_right(w), None, label, kind, act);
        foot.cut_right(6.0);
    };
    last(tr("Browse…"), (Kind::Normal, Act::RunBrowse));
    last(tr("Cancel"), (Kind::Normal, Act::Close));
    last(tr("OK"), go);
}
