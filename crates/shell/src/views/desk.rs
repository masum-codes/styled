//! The menu of files, folders and the desktop: what Windows has in it, in our looks.
use crate::state::*;
use crate::ui::*;
use styled_compose::painter::{Bitmap, Shared};
use styled_core::i18n::tr;
use styled_core::rect;
use styled_platform::context::Entry;
use std::rc::Rc;

const ROW: f32 = 32.0;
/// On a low screen the rows move closer together.
const LEAST: f32 = 22.0;
const GAP: f32 = 9.0;
const TEXT: f32 = 13.0;

type Row = (Entry, Option<Rc<Bitmap>>);

fn part(w: &What) -> (u32, Option<u32>) {
    match w {
        What::Menu(Menu::DeskPart(_, p, back)) => (*p, *back),
        _ => (0, None),
    }
}
fn rows<'a>(st: &'a State, w: &What) -> &'a [Row] {
    st.desk.parts.get(&part(w).0).map_or(&[], |v| v)
}
/// What Windows leaves to the desktop has no name from Windows.
fn name(e: &Entry) -> &str {
    if e.id < 0x8000 && e.more.is_none_or(|m| m < 0x8000) {
        return &e.label;
    }
    match e.label.as_str() {
        "View" => tr("View"),
        "Sort by" => tr("Sort by"),
        "Refresh" => tr("Refresh"),
        "Paste" => tr("Paste"),
        "Paste shortcut" => tr("Paste shortcut"),
        "Hidden files" => tr("Hidden files"),
        "Large icons" => tr("Large icons"),
        "Medium icons" => tr("Medium icons"),
        "Small icons" => tr("Small icons"),
        "Auto arrange icons" => tr("Auto arrange icons"),
        "Align icons to grid" => tr("Align icons to grid"),
        "Show desktop icons" => tr("Show desktop icons"),
        "Name" => tr("Name"),
        "Size" => tr("Size"),
        "Item type" => tr("Item type"),
        "Date modified" => tr("Date modified"),
        "Extra large icons" => tr("Extra large icons"),
        "List" => tr("List"),
        "Details" => tr("Details"),
        "Tiles" => tr("Tiles"),
        "Content" => tr("Content"),
        "Group by" => tr("Group by"),
        "Ascending" => tr("Ascending"),
        "Descending" => tr("Descending"),
        "None" => tr("None"),
        "Try again" => tr("Try again"),
        "Show the menu of Windows" => tr("Show the menu of Windows"),
        s => s,
    }
}
fn glyph(e: &Entry) -> Option<char> {
    if e.checked {
        return Some(g::CHECK);
    }
    if let Some(g) = crate::explorer::glyph(e.id) {
        return Some(g);
    }
    Some(match (e.label.as_str(), e.verb.as_str()) {
        ("View", "") if e.more == Some(0x8000) => '\u{E8A9}',
        ("Sort by", "") if e.more == Some(0x8001) => '\u{E8CB}',
        ("Group by", "") if e.more == Some(0x8002) => '\u{F168}',
        ("Refresh", _) if e.id > 0x8000 => '\u{E72C}',
        ("Paste", _) if e.id > 0x8000 => g::PASTE,
        ("Paste shortcut", _) if e.id > 0x8000 => g::LINK,
        (_, "open") => g::WINDOW,
        (_, "cut") => '\u{E8C6}',
        (_, "copy") => g::COPY,
        (_, "paste") => g::PASTE,
        (_, "link") => g::LINK,
        (_, "delete") => g::DELETE,
        (_, "rename") => '\u{E8AC}',
        (_, "properties") => g::INFO,
        (_, "print") => '\u{E749}',
        (_, "display") => g::SCREEN,
        (_, "personalize") => g::BRUSH,
        _ => return None,
    })
}
fn row_height(ctx: Ctx, all: &[Row], back: bool) -> f32 {
    let lines = all.iter().filter(|r| r.0.line).count();
    let n = (all.len() - lines + back as usize).max(1) as f32;
    ((ctx.h - 30.0 - 14.0 - lines as f32 * GAP) / n).clamp(LEAST, ROW)
}

pub fn size(st: &State, sh: &Shared, ctx: Ctx, w: &What) -> (f32, f32) {
    let all = rows(st, w);
    let back = part(w).1.is_some();
    let wide = all.iter().map(|r| sh.measure(name(&r.0), TEXT, 400, None).0).fold(110.0, f32::max).min(330.0);
    let arrow = if all.iter().any(|r| r.0.more.is_some()) { 22.0 } else { 0.0 };
    let row = row_height(ctx, all, back);
    let h: f32 = all.iter().map(|r| if r.0.line { GAP } else { row }).sum();
    (wide.ceil() + 68.0 + arrow, h + if back { row } else { 0.0 } + 14.0)
}

pub fn draw(ui: &mut Ui, w: &What) {
    let c = ui.c;
    let st = ui.st;
    let (here, back) = part(w);
    let all = rows(st, w);
    let row = row_height(ui.ctx, all, back.is_some());
    let mut a = ui.p.area().inset(7.0, 7.0);
    if let Some(to) = back {
        let r = a.cut_top(row);
        ui.spot(r, tr("Back"), 11.0, Act::DeskMore(to, None));
        let mut q = r.inset(11.0, 0.0);
        ui.p.icon(g::BACK, q.cut_left(16.0), 13.0, c.dim);
        q.cut_left(12.0);
        ui.text(tr("Back"), q, TEXT, 400, c.dim);
    }
    for (e, pic) in all {
        if e.line {
            let r = a.cut_top(GAP);
            ui.p.fill(rect(r.x + 8.0, r.cy() - 0.5, r.w - 16.0, 1.0), 0.0, c.line);
            continue;
        }
        let r = a.cut_top(row);
        let label = name(e);
        if !e.off {
            if here == 0 && e.more.is_some() && e.more == st.desk.open {
                ui.p.fill(r, 11.0, c.track);
            }
            let act = match e.more {
                Some(p) => Act::DeskMore(p, (here != 0).then_some(here)),
                None => Act::Desk(e.id),
            };
            let s = ui.spot(r, label, 11.0, act);
            if e.radio {
                s.role = Role::Radio(e.checked);
            } else if here == 0x8000 {
                s.role = Role::Toggle(e.checked);
            }
        }
        let bad = (e.verb == "delete" || crate::explorer::is_bad(e.id)) && !e.off;
        let mut q = r.inset(11.0, 0.0);
        let at = q.cut_left(16.0);
        // What makes new things is known by what is behind it.
        let new = || e.more.and_then(|m| st.desk.parts.get(&m)).is_some_and(|v| v.iter().any(|x| x.0.verb == "newfolder")).then_some(g::ADD);
        match (glyph(e).or_else(new), pic) {
            (Some(gl), _) => ui.p.icon(gl, at, 14.0, if e.off { c.faint } else if bad { c.bad } else { c.dim }),
            (None, Some(b)) => ui.p.image_fit(b, at.center(16.0, 16.0), if e.off { 0.4 } else { 1.0 }),
            _ => {}
        }
        q.cut_left(12.0);
        if e.more.is_some() {
            ui.p.icon(g::RIGHT, q.cut_right(12.0), 10.0, c.dim);
            q.cut_right(6.0);
        }
        ui.text(label, q, TEXT, 400, if e.off { c.faint } else if bad { c.bad } else { c.text });
    }
}
