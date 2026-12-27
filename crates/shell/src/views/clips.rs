//! What was copied: the small panel under Win+V, which opens at the pointer and can be moved about, with
//! emojis, symbols, kaomoji and GIFs next to it; and the card of a screenshot that was just taken.
use super::home::ago;
use crate::icons::{BIG, GIF};
use crate::state::*;
use crate::ui::*;
use styled_compose::{Align, TextStyle};
use styled_core::i18n::{plural, tr};
use styled_core::stash::{Sort, StashItem, StashKind};
use styled_core::{rect, Rect};

const PAD: f32 = 12.0;
/// The part it is moved by: the name, and nothing to click between it and the buttons.
const TITLE: f32 = 32.0;
const TABS: f32 = 38.0;
const FIELD: f32 = 34.0;
/// Between two cards.
const GAP: f32 = 6.0;
const LINE: f32 = 18.0;
/// How many letters fit into a line of a card, about.
const LETTERS: usize = 38;
const PICTURE: f32 = 104.0;
/// Pictures stand next to each other when there is nothing else in the list.
pub const COLS: usize = 2;
const CELL: f32 = 132.0;
/// How large the picture of an emoji is.
pub const FACE: f32 = 36.0;
/// GIFs keep their shapes, side by side in columns.
const GIF_COLS: usize = 3;
/// How wide the list usually is.
pub const GIF_WIDTH: f32 = 344.0;
/// Room for the bar on the right, most of it in the margin.
const BAR: f32 = 9.0;
const HEAD: f32 = 26.0;
/// How many rows Page Up and Page Down go.
pub const PAGE: usize = 4;

pub fn size(ctx: Ctx) -> (f32, f32) {
    (368.0f32.min(ctx.w - 24.0), 456.0f32.min(ctx.h - 24.0))
}
fn grid(st: &State) -> bool {
    st.sort == Sort::Pictures
}
/// Where each GIF is in a list this wide, and how high that gets.
pub fn gif_places(st: &State, width: f32) -> (Vec<Rect>, f32) {
    styled_core::feeds::wall(st.gifs.iter().map(|g| g.shape), GIF_COLS, width, GAP)
}
/// How many characters stand in a row, and how high it is.
pub fn cols(s: Sort) -> usize {
    if s == Sort::Kaomoji { 2 } else { 8 }
}
fn high(s: Sort) -> f32 {
    if s == Sort::Kaomoji { 40.0 } else { 43.0 }
}

pub fn draw(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let mut a = ui.p.area().inset(PAD, 0.0);
    a.cut_top(8.0);
    a.cut_bottom(PAD);

    let mut top = a.cut_top(TITLE);
    // Something to take hold of.
    ui.p.fill(rect(a.cx() - 16.0, top.y - 2.0, 32.0, 3.5), 1.75, c.track);
    ui.icon_button(top.cut_right(30.0).center(28.0, 28.0), g::CLOSE, tr("Close"), Act::Close);
    // What was copied has its name right above the list.
    if !st.sort.copied() {
        ui.text(tab(st.sort).1, top.inset(6.0, 0.0), 13.5, 600, c.text);
    }

    let tabs = a.cut_top(TABS);
    for (s, r) in Sort::ALL.into_iter().zip(tabs.columns(Sort::ALL.len(), 4.0)) {
        let (on, (glyph, name)) = (s == st.sort, tab(s));
        let (q, col) = (rect(r.x, r.y, r.w, r.h - 4.0), if on { c.text } else { c.dim });
        match glyph {
            Ok(gl) => ui.p.icon(gl, q, 16.0, col),
            Err((t, size)) => ui.center(t, q, size, 600, col),
        }
        if on {
            ui.p.fill(rect(r.cx() - 9.0, r.bottom() - 6.0, 18.0, 3.0), 1.5, c.accent);
        }
        let spot = ui.spot(r.inset(2.0, 1.0), name, 10.0, Act::Sort(s));
        spot.role = Role::Radio(on);
        spot.tip = Some(name.into());
    }
    a.cut_top(4.0);
    if st.sort == Sort::Gifs && st.cfg.feeds.giphy.is_empty() {
        return key(ui, a);
    }
    let search = match st.sort {
        Sort::Emoji => tr("Search emojis"),
        Sort::Symbols => tr("Search symbols"),
        Sort::Kaomoji => tr("Search kaomoji"),
        Sort::Gifs => tr("Search GIFs"),
        _ => tr("Search what you copied"),
    };
    ui.field(a.cut_top(FIELD), Field::Clips, search, Some(g::SEARCH), 13.0);
    a.cut_top(8.0);
    // The bar stands in the margin.
    let wide = |a: Rect| rect(a.x, a.y, a.w + BAR, a.h);

    if st.sort == Sort::Gifs {
        let foot = a.cut_bottom(18.0).offset(0.0, 3.0);
        a.cut_bottom(4.0);
        // They ask for this line wherever their GIFs are.
        ui.right("Powered by GIPHY", foot.inset(4.0, 0.0), 10.5, 600, c.faint);
        let more = st.gifs_asked.as_ref().is_some_and(|a| a.1 > 0);
        let said = if st.gif_busy.is_some() { tr("Getting it…") } else if more { tr("Looking…") } else { st.gifs.get(st.selected).map_or("", |g| &g.title) };
        ui.text(said, rect(foot.x + 4.0, foot.y, foot.w - 120.0, foot.h), 11.5, 400, c.dim);
        if let Some(e) = st.gifs_error {
            let why = match e {
                401 | 403 => tr("GIPHY does not know this key"),
                429 => tr("That was enough for this hour, GIPHY says"),
                _ => tr("GIPHY cannot be reached"),
            };
            ui.empty(rect(a.x, a.y, a.w, a.h - 40.0), g::SEARCH, why, "");
            if matches!(e, 401 | 403) {
                ui.button(rect(a.cx() - 80.0, a.cy() + 16.0, 160.0, 32.0), None, tr("Another key"), Kind::Normal, Act::ForgetGiphy);
            }
            return;
        }
        if st.gifs.is_empty() {
            let (what, sub) = if st.gifs_for.is_some() { (tr("Nothing found"), st.draft(Field::Clips)) } else { (tr("Looking…"), "") };
            return ui.empty(a, g::SEARCH, what, sub);
        }
        ui.out.body = Some((wide(a), gif_places(st, a.w).1));
        return;
    }
    if st.sort.set().is_some() {
        // They have names, but no room for them where they are.
        let name = styled_core::emoji::nth(&st.emoji, st.selected).map_or(String::new(), |e| styled_core::i18n::capital(e.name));
        ui.center(&name, a.cut_bottom(18.0).offset(0.0, 3.0), 11.5, 400, c.dim);
        a.cut_bottom(4.0);
        if st.emoji.is_empty() {
            return ui.empty(a, g::SEARCH, tr("Nothing found"), st.draft(Field::Clips));
        }
        let h = st.emoji.iter().map(|g| if g.0.is_empty() { 0.0 } else { HEAD } + g.1.len().div_ceil(cols(st.sort)) as f32 * high(st.sort)).sum();
        ui.out.body = Some((wide(a), h));
        return;
    }
    let mut head = a.cut_top(30.0);
    a.cut_top(6.0);
    // All of it, whatever the list shows right now; what is kept for good stays.
    if st.sort != Sort::Pins {
        let w = ui.p.measure(tr("Clear all"), 12.5, 400) + 24.0;
        let r = head.cut_right(w + 2.0).center(w, 28.0);
        ui.p.fill(r, 7.0, c.track);
        ui.p.stroke(r, 7.0, 1.0, c.line);
        ui.center(tr("Clear all"), r, 12.5, 400, c.text);
        ui.spot(r, tr("Clear all"), 7.0, Act::StashClear);
    }
    ui.text(if st.sort == Sort::Pins { tr("Pinned") } else { tr("Clipboard") }, head.inset(6.0, 0.0), 13.5, 600, c.text);
    if st.clips.is_empty() {
        if !st.draft(Field::Clips).trim().is_empty() {
            return ui.empty(a, g::SEARCH, tr("Nothing found"), st.draft(Field::Clips));
        }
        if st.sort == Sort::Pins {
            return ui.empty(a, g::PIN, tr("Nothing pinned yet"), tr("The pin on an item keeps it here"));
        }
        if !st.cfg.feeds.clipboard {
            ui.empty(rect(a.x, a.y, a.w, a.h - 40.0), g::STASH, tr("What you copy is not remembered"), tr("You decide that in the settings, under Privacy"));
            ui.button(rect(a.cx() - 80.0, a.cy() + 26.0, 160.0, 32.0), None, tr("Open settings"), Kind::Normal, Act::Open(What::Settings(Page::Privacy)));
            return;
        }
        return ui.empty(a, g::STASH, tr("Nothing here yet"), tr("What you copy waits here for you"));
    }
    let h = if grid(st) { st.clips.len().div_ceil(COLS) as f32 * CELL } else { st.clips.iter().filter_map(|id| st.stash.get(*id)).map(|i| height(i) + GAP).sum() };
    ui.out.body = Some((wide(a), h));
}

/// Before the first GIF: where they come from, and the key it takes.
fn key(ui: &mut Ui, a: Rect) {
    let c = ui.c;
    let mut a = a.inset(10.0, 0.0);
    a.cut_top(26.0);
    ui.center("GIF", a.cut_top(34.0), 24.0, 700, c.faint);
    a.cut_top(8.0);
    ui.center(tr("GIFs come from GIPHY"), a.cut_top(22.0), 14.0, 600, c.text);
    a.cut_top(6.0);
    let h = ui.para(tr("It wants a key, which is free. Create an account there, choose Create an API Key, and paste the key here. After that GIPHY gets what you search for in this section, and nothing else."), a, 12.5, c.dim);
    a.cut_top(h + 14.0);
    ui.button(a.cut_top(34.0), Some(g::LINK), tr("Get a key"), Kind::Primary, Act::Url("https://developers.giphy.com/dashboard/".into()));
    a.cut_top(10.0);
    ui.field(a.cut_top(FIELD), Field::Giphy, tr("Paste the key, then press Enter"), Some(g::KEY), 13.0);
}

/// Its picture, or letters and how large they are.
fn tab(s: Sort) -> (Result<char, (&'static str, f32)>, &'static str) {
    match s {
        Sort::All => (Ok(g::PASTE), tr("All")),
        Sort::Pins => (Ok(g::PIN), tr("Pinned")),
        Sort::Pictures => (Ok(g::PICTURE), tr("Pictures")),
        Sort::Texts => (Ok(g::TEXT), tr("Texts")),
        Sort::Files => (Ok(g::FOLDER), tr("Files")),
        Sort::Emoji => (Ok(g::EMOJI), tr("Emoji")),
        Sort::Symbols => (Err(("Ω", 16.0)), tr("Symbols")),
        Sort::Kaomoji => (Err((";-)", 14.0)), tr("Kaomoji")),
        Sort::Gifs => (Err(("GIF", 12.0)), tr("GIFs")),
    }
}
/// Words and nothing else: they get the whole card.
fn plain(i: &StashItem) -> bool {
    matches!(i.kind, StashKind::Text(_)) && i.link().is_none() && i.color().is_none()
}
fn lines(i: &StashItem) -> usize {
    i.line().chars().count().div_ceil(LETTERS).clamp(1, 3)
}
fn height(i: &StashItem) -> f32 {
    match &i.kind {
        StashKind::Image(_) => PICTURE,
        _ if plain(i) => (38.0 + lines(i) as f32 * LINE).max(64.0),
        _ => 64.0,
    }
}

pub fn body(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let mut a = ui.p.area();
    a.cut_right(BAR);
    if st.sort == Sort::Gifs {
        for (n, (g, r)) in st.gifs.iter().zip(gif_places(st, a.w).0).enumerate() {
            let (q, on) = (r.offset(a.x, a.y), n == st.selected);
            if on {
                ui.out.ring = Some((q, 9.0));
            }
            if ui.p.sees(q) {
                ui.p.fill(q, 9.0, c.card);
                if let Some(b) = st.icon(&format!("{GIF}{}", g.still)) {
                    ui.p.image(&b, q, 9.0, if st.gif_busy.as_ref() == Some(&g.id) { 0.5 } else { 1.0 });
                }
            }
            ui.spot(q, &g.title, 9.0, Act::Gif(g.id.clone())).role = Role::Radio(on);
        }
        return;
    }
    if let Some(set) = st.sort.set() {
        use styled_core::emoji::Set;
        let mut n = 0;
        for (name, all) in &st.emoji {
            if !name.is_empty() {
                ui.text(tr(name), a.cut_top(HEAD).inset(6.0, 0.0), 12.0, 600, c.faint);
            }
            for row in all.chunks(cols(st.sort)) {
                for (e, r) in row.iter().zip(a.cut_top(high(st.sort)).columns(cols(st.sort), 0.0)) {
                    let (q, on) = (r.inset(1.5, 1.5), n == st.selected);
                    if on {
                        ui.out.ring = Some((q, 11.0));
                    }
                    match set {
                        // It comes as soon as it is drawn.
                        Set::Emoji => {
                            if let Some(b) = st.faces.get(e.text) {
                                ui.p.image_sharp(b, r, FACE);
                            }
                        }
                        Set::Symbols => ui.center(e.text, r, 19.0, 400, c.text),
                        Set::Kaomoji => ui.center(e.text, q.inset(4.0, 0.0), 13.5, 400, c.text),
                    }
                    ui.spot(q, e.name, 11.0, Act::Emoji(e.text)).role = Role::Radio(on);
                    n += 1;
                }
            }
        }
        return;
    }
    if grid(st) {
        for (n, row) in st.clips.chunks(COLS).enumerate() {
            for (k, (id, r)) in row.iter().zip(a.cut_top(CELL).columns(COLS, GAP)).enumerate() {
                if let Some(i) = st.stash.get(*id) {
                    cell(ui, i, r, n * COLS + k);
                }
            }
        }
        return;
    }
    for (n, id) in st.clips.iter().enumerate() {
        if let Some(i) = st.stash.get(*id) {
            let r = a.cut_top(height(i));
            a.cut_top(GAP);
            card(ui, i, r, n);
        }
    }
}

/// Makes a place in the list behave: choose, paste, menu, drag.
fn choice(ui: &mut Ui, i: &StashItem, q: Rect, radius: f32, n: usize) {
    let on = n == ui.st.selected;
    if on {
        ui.out.ring = Some((q, radius));
    }
    let label = format!("{}, {}", title(i), ago(ui.st, i.at));
    let s = ui.spot(q, &label, radius, Act::Paste(i.id));
    s.role = Role::Radio(on);
    s.alt = Act::Open(What::Menu(Menu::Stash(i.id)));
    s.take = Some(i.id);
}
/// What else can be done with it, on its right side.
fn tools(ui: &mut Ui, i: &StashItem, r: Rect) {
    let b = |y: f32| rect(r.right() - 34.0, y, 28.0, 28.0);
    ui.icon_button(b(r.y + 4.0), g::MORE, tr("More"), Act::Open(What::Menu(Menu::Stash(i.id))));
    let q = b(r.bottom() - 32.0);
    if i.pinned {
        ui.p.fill(q.inset(2.0, 2.0), 12.0, ui.c.accent);
        ui.p.icon(g::PIN, q, 12.0, ui.c.on_accent);
        ui.spot(q, tr("Unpin"), 14.0, Act::StashPin(i.id));
    } else {
        ui.icon_button(q, g::PIN, tr("Keep"), Act::StashPin(i.id));
    }
}
fn card(ui: &mut Ui, i: &StashItem, r: Rect, n: usize) {
    let (st, c) = (ui.st, ui.c);
    let q = r.inset(2.0, 0.0);
    choice(ui, i, q, 13.0, n);
    if ui.p.sees(q) {
        ui.p.fill(q, 13.0, c.card);
        let mut a = q.inset(12.0, 9.0);
        a.cut_right(28.0);
        let sub = [ago(st, i.at), about(i)].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" · ");
        if let StashKind::Image(_) = i.kind {
            let when = a.cut_bottom(15.0);
            a.cut_bottom(4.0);
            match i.face().and_then(|p| st.icon(&format!("preview:{p}"))) {
                Some(b) => {
                    // From the left, like everything else.
                    let k = (a.w / b.w as f32).min(a.h / b.h as f32).min(1.5);
                    let p = rect(a.x, a.y, (b.w as f32 * k).round(), (b.h as f32 * k).round());
                    ui.p.image(&b, p, 7.0f32.min(p.h / 4.0), 1.0);
                    ui.p.stroke(p, 7.0f32.min(p.h / 4.0), 1.0, c.line);
                }
                None => ui.p.icon(g::PICTURE, rect(a.x, a.y, a.h, a.h), 24.0, c.faint),
            }
            ui.text(&sub, when, 11.0, 400, c.faint);
        } else if plain(i) {
            let n = lines(i);
            let all = i.line();
            let mut t: String = all.chars().take(LETTERS * n).collect();
            if t.len() < all.len() {
                t = t.trim_end().to_string() + "…";
            }
            let words = a.cut_top(n as f32 * LINE);
            if n == 1 {
                ui.text(&t, words, 13.0, 400, c.text);
            } else {
                ui.p.clip(words);
                ui.p.text(&t, words, TextStyle { size: 13.0, weight: 400, align: Align::Left, color: c.text, wrap: true });
                ui.p.unclip();
            }
            ui.text(&sub, a.cut_bottom(15.0), 11.0, 400, c.faint);
        } else {
            tile(ui, i, a.cut_left(42.0).center(42.0, 42.0), 10.0);
            a.cut_left(11.0);
            ui.text(&title(i), rect(a.x, a.cy() - 19.0, a.w, 20.0), 13.0, 600, c.text);
            ui.text(&sub, rect(a.x, a.cy() + 2.0, a.w, 16.0), 11.0, 400, c.faint);
        }
    }
    tools(ui, i, q);
}
fn cell(ui: &mut Ui, i: &StashItem, r: Rect, n: usize) {
    let (st, c) = (ui.st, ui.c);
    let q = rect(r.x + 2.0, r.y, r.w - 4.0, r.h - GAP);
    choice(ui, i, q, 13.0, n);
    if ui.p.sees(q) {
        ui.p.fill(q, 13.0, c.card);
        let mut a = q.inset(6.0, 6.0);
        a.cut_right(28.0);
        ui.text(&ago(st, i.at), a.cut_bottom(16.0).inset(3.0, 0.0), 11.0, 400, c.faint);
        a.cut_bottom(2.0);
        tile(ui, i, a, 9.0);
    }
    tools(ui, i, q);
}
fn base(path: &str) -> &str {
    path.trim_end_matches(['\\', '/']).rsplit(['\\', '/']).next().unwrap_or(path)
}
/// What a copied thing is called.
pub fn title(i: &StashItem) -> String {
    match &i.kind {
        StashKind::Text(_) => match i.link() {
            Some(l) => l.split_once("://").map_or(l, |x| x.1).trim_start_matches("www.").trim_end_matches('/').to_string(),
            None => i.line(),
        },
        StashKind::Files(f) => {
            let first = f.first().map(|f| base(f)).unwrap_or_default();
            if f.len() > 1 {
                format!("{first} +{}", f.len() - 1)
            } else {
                first.to_string()
            }
        }
        StashKind::Image(_) if i.shot() => tr("Screenshot").into(),
        StashKind::Image(_) => tr("Picture").into(),
        StashKind::Code { code, .. } => super::bar::spaced(code),
    }
}
/// A few words more.
pub fn about(i: &StashItem) -> String {
    match &i.kind {
        StashKind::Image(_) => i.picture.map_or(String::new(), |p| format!("{} × {}", p.w, p.h)),
        StashKind::Code { from, .. } => format!("{} {from}", tr("Code from")),
        StashKind::Text(t) => match t.chars().filter(|c| !c.is_whitespace()).count() {
            n if n > 60 && i.link().is_none() => plural(n as u64, "character", "characters", ["znak", "znaki", "znaków"]),
            _ => String::new(),
        },
        StashKind::Files(f) => f.first().and_then(|f| f.rsplit_once(['\\', '/'])).map(|(dir, _)| base(dir).to_string()).unwrap_or_default(),
    }
}
/// The small picture of it: itself, its icon, its colour, or a sign.
pub fn tile(ui: &Ui, i: &StashItem, r: Rect, radius: f32) {
    let c = ui.c;
    if !ui.p.sees(r) {
        return;
    }
    let sign = match &i.kind {
        _ if i.face().is_some() => match i.face().and_then(|p| ui.st.icon(&format!("preview:{p}"))) {
            Some(b) => {
                ui.p.image(&b, r, radius, 1.0);
                return ui.p.stroke(r, radius, 1.0, c.line);
            }
            None => g::PICTURE,
        },
        StashKind::Text(_) if i.link().is_some() => g::LINK,
        StashKind::Text(_) => match i.color() {
            Some(col) => {
                ui.p.fill(r, radius, col);
                return ui.p.stroke(r, radius, 1.0, c.line);
            }
            None => g::TEXT,
        },
        StashKind::Code { .. } => g::KEY,
        StashKind::Files(f) => {
            let s = (r.h * 0.74).min(34.0);
            return ui.picture(&IconRef::File(f.first().cloned().unwrap_or_default()), r.center(s, s));
        }
        StashKind::Image(_) => g::PICTURE,
    };
    ui.p.fill(r, radius, c.track);
    ui.p.icon(sign, r, (r.h * 0.4).min(22.0), c.dim);
}

const SHOT_W: f32 = 380.0;
const SHOT_PAD: f32 = 10.0;
const SHOT_FOOT: f32 = 40.0;

fn shot_item(st: &State) -> Option<&StashItem> {
    st.stash.get(st.shot?.id)
}
pub fn shot_size(st: &State) -> (f32, f32) {
    let shape = shot_item(st).and_then(|i| i.picture).map_or(0.6, |p| p.h as f32 / p.w.max(1) as f32);
    (SHOT_W, SHOT_PAD + ((SHOT_W - 2.0 * SHOT_PAD) * shape).clamp(96.0, 250.0).round() + 8.0 + SHOT_FOOT + SHOT_PAD)
}
/// The screenshot preview, ready to drag away, draw on, keep or delete.
pub fn shot(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let Some(i) = shot_item(st) else { return };
    let Some(p) = i.face() else { return };
    let mut a = ui.p.area().inset(SHOT_PAD, SHOT_PAD);
    let mut foot = a.cut_bottom(SHOT_FOOT);
    a.cut_bottom(8.0);
    ui.p.fill(a, 18.0, c.well);
    if let Some(b) = st.icon(&format!("{BIG}{p}")) {
        let (w, h) = (b.w as f32, b.h as f32);
        let k = (a.w / w).min(a.h / h).min(2.0);
        let r = a.center(w * k, h * k);
        ui.p.image(&b, r, if r.h > a.h - 2.0 && r.w > a.w - 2.0 { 18.0 } else { 6.0 }, 1.0);
    }
    let s = ui.spot(a, &format!("{}: {}", tr("Screenshot"), tr("Draw on it")), 18.0, Act::Edit(p.into()));
    s.alt = Act::Open(What::Menu(Menu::Stash(i.id)));
    s.take = Some(i.id);
    // Light over it would only dull the picture.
    s.glow = None;
    let keep = if i.pinned { (g::UNPIN, tr("Unpin")) } else { (g::PIN, tr("Keep")) };
    for (glyph, label, act) in [
        (g::DELETE, tr("Delete"), Act::StashDelete(i.id)),
        (keep.0, keep.1, Act::StashPin(i.id)),
        (g::FOLDER, tr("Show in folder"), Act::Reveal(p.into())),
        (g::EDIT, tr("Draw on it"), Act::Edit(p.into())),
    ] {
        ui.icon_button(foot.cut_right(36.0).center(34.0, 34.0), glyph, label, act);
    }
    foot.cut_left(8.0);
    foot.cut_right(4.0);
    ui.text(tr("Drag it anywhere"), rect(foot.x, foot.y + 3.0, foot.w, 19.0), 13.0, 600, c.text);
    ui.text(&about(i), rect(foot.x, foot.y + 21.0, foot.w, 16.0), 11.5, 400, c.dim);
}
