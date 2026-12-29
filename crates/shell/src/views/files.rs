//! The file explorer: places on the left, one row on top, the files, and what can be done with the chosen ones.
use crate::state::*;
use crate::ui::*;
use styled_compose::painter::{Align, Shared, TextStyle};
use styled_compose::parts::Busy;
use styled_core::i18n::{plural, tr};
use styled_core::{date, rect, Rect};
use styled_platform::drives::Drive;
use styled_platform::folder::{same, Item, Sort, BIN, MOST};
use std::collections::{BTreeSet, HashMap};

pub const NAV: f32 = 218.0;
pub const HEAD: f32 = 58.0;
/// One file in the grid, at least.
const CELL: (f32, f32) = (122.0, 136.0);
const ROW: f32 = 38.0;
const HEADING: f32 = 36.0;
/// Names of the columns in the list.
const COLUMNS: f32 = 30.0;
/// The bar with what can be done.
pub const BAR: f32 = 46.0;
/// A drive at home, at least.
const TILE: (f32, f32) = (250.0, 88.0);
/// How far a search has got, above what it found.
const STATUS: f32 = 28.0;
/// Room for that bar under the last file, so that nothing stays hidden behind it.
const FOOT: f32 = 62.0;

/// Where one begins: every drive, and phones.
pub const HOME: &str = "home";

/// A closer look at one file.
#[derive(Clone, Default)]
pub struct Look {
    pub item: Item,
    pub text: Option<String>,
}
/// What the explorer shows.
#[derive(Clone, Default)]
pub struct Files {
    /// It is open to choose a file, or several. Those of other kinds are not there then; no kinds are all of them.
    pub choosing: bool,
    pub many: bool,
    pub kinds: Vec<String>,
    /// `HOME`, the Recycle Bin, or a path.
    pub at: String,
    pub trail: Vec<(String, String)>,
    pub list: bool,
    pub sort: Sort,
    pub down: bool,
    pub entries: Vec<Item>,
    /// How much is in folders, as far as it was counted, and when they were changed then. Nothing for those that do not open.
    pub sizes: HashMap<String, (Option<u64>, i64)>,
    /// Folders are being counted.
    pub counts: bool,
    /// Headings, and before which file they stand.
    pub groups: Vec<(usize, String)>,
    pub chosen: BTreeSet<usize>,
    /// The one the keyboard is at.
    pub lead: Option<usize>,
    /// What Windows has pinned to Quick access: names and paths.
    pub pins: Vec<(String, String)>,
    /// Cut, and not pasted yet.
    pub cut: Vec<String>,
    /// The question whether these are to be deleted for good.
    pub sure: Option<BTreeSet<usize>>,
    pub drives: Vec<Drive>,
    /// Phones and cameras.
    pub devices: Vec<Drive>,
    /// Hidden files are shown.
    pub secret: bool,
    /// The folder a search is in now.
    pub looking: String,
    pub busy: bool,
    pub wrong: Option<String>,
    /// These are what was found for this.
    pub query: String,
    /// Grows with every list that has nothing to do with the one before.
    pub turn: u32,
    pub naming: Option<usize>,
    /// Something is dragged over this folder.
    pub over: Option<String>,
    pub maxed: bool,
    pub can_back: bool,
    pub look: Option<Look>,
}
impl Files {
    /// Whether it can be chosen. What is on a phone has no path another program could open.
    pub fn fits(&self, path: &str) -> bool {
        let low = path.to_lowercase();
        !styled_platform::drives::is_shell(path) && (self.kinds.is_empty() || self.kinds.iter().any(|k| low.ends_with(&format!(".{}", k.to_lowercase()))))
    }
    pub fn in_bin(&self) -> bool {
        self.at == BIN
    }
    /// The drives are on show, not files.
    pub fn home(&self) -> bool {
        self.at == HOME && self.query.is_empty()
    }
    /// One below the other. What was found always is, since it matters where it was.
    pub fn rows(&self) -> bool {
        self.list || !self.query.is_empty()
    }
    pub fn drive(&self, path: &str) -> Option<&Drive> {
        self.drives.iter().chain(&self.devices).find(|d| d.path == path)
    }
    pub fn pinned(&self, path: &str) -> bool {
        self.pins.iter().any(|p| same(&p.1, path))
    }
    /// It is asked whether what is chosen shall be gone for good.
    pub fn asks(&self) -> bool {
        !self.chosen.is_empty() && self.sure.as_ref() == Some(&self.chosen)
    }
    /// What to write as its size.
    fn size(&self, e: &Item) -> String {
        match self.sizes.get(&e.path) {
            _ if !e.folder || e.size > 0 => bytes(e.size),
            Some((n, _)) => n.map(bytes).unwrap_or_default(),
            None if self.counts => "…".into(),
            None => String::new(),
        }
    }
    pub fn picked(&self) -> Vec<&Item> {
        self.chosen.iter().filter_map(|i| self.entries.get(*i)).collect()
    }
}

pub fn size(ctx: Ctx) -> (f32, f32) {
    (980.0f32.min(ctx.w - 24.0), 620.0f32.min(ctx.h - 110.0))
}

/// Where the files are in the scrolled part, which is this wide.
pub struct Cells {
    pub at: Vec<Rect>,
    heads: Vec<(Rect, usize)>,
    pub total: f32,
    pub across: usize,
}
pub fn cells(f: &Files, w: f32) -> Cells {
    let rows = f.rows();
    let cell = if f.home() { TILE } else { CELL };
    let across = if rows { 1 } else { (w / cell.0).floor().max(1.0) as usize };
    let (cw, ch) = if rows { (w, ROW) } else { (w / across as f32, cell.1) };
    let (mut at, mut heads) = (Vec::with_capacity(f.entries.len()), vec![]);
    let (mut y, mut col) = (0.0, 0);
    for i in 0..f.entries.len() {
        if let Some(g) = f.groups.iter().position(|g| g.0 == i) {
            if col > 0 {
                (y, col) = (y + ch, 0);
            }
            heads.push((rect(0.0, y, w, HEADING), g));
            y += HEADING;
        }
        at.push(rect(col as f32 * cw, y, cw, ch).inset(if rows { 0.0 } else { 3.0 }, if rows { 1.0 } else { 3.0 }));
        col += 1;
        if col == across {
            (y, col) = (y + ch, 0);
        }
    }
    if col > 0 {
        y += ch;
    }
    Cells { at, heads, total: y + FOOT, across }
}
/// Whether this point of the scrolled part is on a file, but on neither its name nor its picture.
pub fn bare(f: &Files, c: Rect, x: f32, y: f32) -> bool {
    if f.home() {
        return false;
    }
    if f.rows() {
        let (d, k, s) = widths(f, c.w);
        return x > c.right() - 11.0 - d - k - s;
    }
    y < c.y + 71.0 && (x - c.cx()).abs() > 36.0
}
/// The scrolled part on the page.
pub fn area(f: &Files, page: Rect) -> Rect {
    let mut a = page;
    a.cut_left(NAV);
    let mut a = a.inset(12.0, 0.0);
    a.cut_top(HEAD);
    if !f.query.is_empty() {
        a.cut_top(STATUS);
    }
    if f.rows() {
        a.cut_top(COLUMNS);
    }
    a.cut_bottom(10.0);
    a
}

fn go(act: FileAct) -> Act {
    Act::Files(act)
}

/// When it was, short enough for a column.
pub fn when(st: &State, utc: i64) -> String {
    if utc <= 0 {
        return String::new();
    }
    let t = styled_platform::util::to_local(utc);
    let (d, now) = (date::Date::of(t), date::Date::of(st.now));
    let time = date::clock(date::minutes(t), st.h24());
    match now.days() - d.days() {
        0 => format!("{} {time}", tr("Today")),
        1 => format!("{} {time}", tr("Yesterday")),
        _ => {
            let long = styled_core::i18n::long_date(d);
            // Without the day of the week.
            let short = long.split_once(", ").map_or(long.as_str(), |s| s.1);
            if d.y == now.y { format!("{short}, {time}") } else { format!("{short}, {}", d.y) }
        }
    }
}

pub fn draw(ui: &mut Ui) {
    let (c, st) = (ui.c, ui.st);
    let f = &st.files;
    let page = ui.p.area();
    let mut a = page;
    places(ui, a.cut_left(NAV).inset(12.0, 14.0));
    ui.p.fill(rect(a.x, a.y + 16.0, 1.0, a.h - 32.0), 0.0, c.line);
    let mut head = a.inset(12.0, 0.0).cut_top(HEAD).inset(0.0, 11.0);
    let s = ui.icon_button(head.cut_left(34.0).center(32.0, 32.0), g::BACK, tr("Back"), go(FileAct::Back));
    s.tip = Some(tr("Back").into());
    if !f.can_back {
        ui.out.spots.pop();
    }
    ui.icon_button(head.cut_left(34.0).center(32.0, 32.0), g::UP, tr("Up"), go(FileAct::Up));
    head.cut_left(6.0);
    ui.icon_button(head.cut_right(34.0).center(32.0, 32.0), g::CLOSE, tr("Close"), Act::Close);
    ui.icon_button(head.cut_right(34.0).center(32.0, 32.0), if f.maxed { '\u{E923}' } else { g::MAXIMIZE }, tr("Maximise"), go(FileAct::Maximize));
    ui.icon_button(head.cut_right(34.0).center(32.0, 32.0), g::MINIMIZE, tr("Minimise"), go(FileAct::Minimize));
    head.cut_right(8.0);
    if f.in_bin() {
        ui.icon_button(head.cut_right(34.0).center(32.0, 32.0), g::DELETE, tr("Empty the Recycle Bin"), go(FileAct::Empty));
    } else if f.at != HOME {
        ui.icon_button(head.cut_right(34.0).center(32.0, 32.0), g::ADD, tr("New folder"), go(FileAct::NewFolder));
    }
    ui.icon_button(head.cut_right(34.0).center(32.0, 32.0), if f.list { g::LIST } else { g::GRID }, tr("View"), go(FileAct::Looks));
    head.cut_right(8.0);
    field(ui, head);

    let mut below = area(f, page);
    if f.rows() {
        columns(ui, rect(below.x, below.y - COLUMNS, below.w, COLUMNS));
    }
    if !f.query.is_empty() {
        status(ui, rect(below.x + 11.0, below.y - if f.rows() { COLUMNS } else { 0.0 } - STATUS, below.w - 22.0, STATUS));
    }
    if f.busy && (f.query.is_empty() || f.entries.is_empty()) {
        let r = if f.entries.is_empty() { below.center(34.0, 34.0) } else { rect(below.right() - 26.0, below.bottom() - 26.0, 20.0, 20.0) };
        ui.out.loaders.push((Busy::Ring, r, c.accent));
    }
    if f.entries.is_empty() {
        if !f.busy {
            match &f.wrong {
                Some(w) => ui.empty(below, g::INFO, tr("This folder does not open"), w),
                None if !f.query.is_empty() => ui.empty(below, g::SEARCH, tr("Nothing found"), &f.query),
                None if f.in_bin() => ui.empty(below, g::DELETE, tr("The Recycle Bin is empty"), ""),
                None if f.choosing => ui.empty(below, g::FOLDER, tr("There is nothing to choose here"), ""),
                None => ui.empty(below, g::FOLDER, tr("This folder is empty"), tr("Drop files here or paste them")),
            }
        }
        return;
    }
    below.w += 8.0;
    let total = cells(f, below.w - 8.0).total;
    ui.out.body = Some((below, total));
}

/// How much was found, and where it is looking.
fn status(ui: &mut Ui, mut r: Rect) {
    let (c, f) = (ui.c, &ui.st.files);
    if f.busy {
        ui.out.loaders.push((Busy::Ring, r.cut_left(16.0).center(14.0, 14.0), c.accent));
        r.cut_left(10.0);
    }
    let n = f.entries.len();
    let found = if n >= MOST { tr("The first {} are shown").replace("{}", &n.to_string()) } else { tr("{} found").replace("{}", &n.to_string()) };
    let w = ui.p.measure(&found, 12.5, 600) + 2.0;
    ui.text(&found, r.cut_left(w), 12.5, 600, c.text);
    if f.busy && !f.looking.is_empty() {
        r.cut_left(12.0);
        ui.text(&tr("Searching in {}").replace("{}", &f.looking), r, 12.0, 400, c.dim);
    }
}
/// Which button the menu for the view comes from.
pub fn view_button(f: &Files, page: Rect) -> Rect {
    let more = if f.in_bin() || f.at != HOME { 34.0 } else { 0.0 };
    rect(page.right() - 12.0 - 34.0 * 3.0 - 8.0 - more - 34.0, page.y + 12.0, 34.0, 34.0)
}
fn free(d: &Drive) -> String {
    tr("{} free of {}").replacen("{}", &bytes(d.free), 1).replacen("{}", &bytes(d.total), 1)
}
/// How full a drive is.
fn fill(ui: &Ui, d: &Drive, b: Rect) {
    let c = ui.c;
    let used = 1.0 - d.free as f32 / d.total.max(1) as f32;
    ui.p.fill(b, b.h / 2.0, c.track);
    ui.p.fill(rect(b.x, b.y, (b.w * used).max(b.h.min(b.w)), b.h), b.h / 2.0, if used > 0.92 { c.bad } else { c.accent });
}

/// Where it is, and the search: two fields side by side.
fn field(ui: &mut Ui, mut r: Rect) {
    let find = r.cut_right((r.w * 0.36).clamp(96.0, 240.0));
    r.cut_right(8.0);
    search(ui, find);
    address(ui, r);
}
fn search(ui: &mut Ui, r: Rect) {
    let (c, st) = (ui.c, ui.st);
    ui.p.fill(r, 14.0, if st.field == Some(Field::Files) { c.raised } else { c.well });
    let mut s = r.inset(13.0, 0.0);
    let clear = !st.draft(Field::Files).is_empty();
    let x = s.cut_right(18.0);
    ui.p.icon(if clear { g::CLOSE } else { g::SEARCH }, x, if clear { 11.0 } else { 14.0 }, c.dim);
    let spot = ui.spot(r, tr("Search"), 14.0, Act::Field(Field::Files));
    (spot.role, spot.glow) = (Role::Field, None);
    if clear {
        ui.spot(x.center(24.0, 24.0), tr("Clear"), 12.0, go(FileAct::Clear));
    }
    s.cut_right(8.0);
    ui.edit(s, Field::Files, tr("Search"), 13.0);
}
/// The folders on the way here. Beside them a path can be written.
fn address(ui: &mut Ui, r: Rect) {
    let (c, st) = (ui.c, ui.st);
    let f = &st.files;
    let typing = st.field == Some(Field::FilePath);
    ui.p.fill(r, 14.0, if typing { c.raised } else { c.well });
    let mut q = r.inset(14.0, 0.0);
    if typing {
        let s = ui.spot(q, tr("Path"), 14.0, Act::Field(Field::FilePath));
        (s.role, s.glow) = (Role::Field, None);
        return ui.edit(q, Field::FilePath, "", 13.0);
    }
    let spot = ui.spot(r, tr("Path"), 14.0, go(FileAct::Path));
    spot.glow = None;
    let sh = ui.p.shared();
    let width = |i: usize, s: &str| sh.measure(s, 13.0, if i + 1 == f.trail.len() { 600 } else { 400 }, None).0 + 1.0;
    // What does not fit goes from the front.
    let mut from = 0;
    while from + 1 < f.trail.len() && f.trail.iter().enumerate().skip(from).map(|(i, t)| width(i, &t.0) + 20.0).sum::<f32>() + if from > 0 { 16.0 } else { -20.0 } > q.w {
        from += 1;
    }
    if from > 0 {
        ui.text("…", q.cut_left(16.0), 13.0, 400, c.faint);
    }
    for (i, (name, path)) in f.trail.iter().enumerate().skip(from) {
        if i > 0 {
            ui.p.icon(g::RIGHT, q.cut_left(20.0), 9.0, c.faint);
        }
        let last = i + 1 == f.trail.len();
        let w = width(i, name).min(q.w);
        let t = q.cut_left(w);
        ui.text(name, t, 13.0, if last { 600 } else { 400 }, if last { c.text } else { c.dim });
        if !last {
            ui.spot(rect(t.x - 6.0, r.y + 5.0, t.w + 12.0, r.h - 10.0), name, 9.0, go(FileAct::Go(path.clone())));
        }
    }
}

/// One of the places on the left. Its pictures are those of Windows.
fn place(ui: &mut Ui, r: Rect, name: &str, path: &str, picture: IconRef) {
    let c = ui.c;
    let on = same(&ui.st.files.at, path);
    if on {
        ui.here(r);
    }
    if ui.st.files.over.as_deref().is_some_and(|o| same(o, path)) {
        ui.p.fill(r, 12.0, c.accent.alpha(0.28));
    }
    let s = ui.spot(r, name, 12.0, go(FileAct::Go(path.into())));
    s.role = Role::Radio(on);
    let mut q = r.inset(10.0, 0.0);
    match picture {
        IconRef::Glyph(gl) => ui.p.icon(gl, q.cut_left(20.0), 15.0, if on { c.accent } else { c.dim }),
        i => ui.picture(&i, q.cut_left(20.0).center(20.0, 20.0)),
    }
    q.cut_left(11.0);
    ui.text(name, q, 13.0, if on { 600 } else { 400 }, c.text);
}

/// The name of a drive and how much is free on it, side by side in `w`. Where that is too little the number gets
/// shorter, and then the name, but its letter stays.
fn beside(name: &str, free: u64, w: f32, measure: impl Fn(&str, f32) -> f32) -> (String, String) {
    let full = bytes(free);
    let fits = |name: &str, left: &str| measure(name, 13.0) + measure(left, 11.5) <= w;
    if fits(name, &full) {
        return (name.into(), full);
    }
    // Without what is behind the point: never more than there is.
    let short = match (full.split_once(['.', ',']), full.split_once(' ')) {
        (Some((whole, _)), Some((_, unit))) if whole != "0" => format!("{whole} {unit}"),
        _ => full,
    };
    if fits(name, &short) {
        return (name.into(), short);
    }
    let (label, letter) = name.rfind(" (").map_or((name, ""), |i| name.split_at(i));
    let mut label: Vec<char> = label.chars().collect();
    while label.pop().is_some() {
        let s = format!("{}\u{2026}{letter}", label.iter().collect::<String>().trim_end());
        if fits(&s, &short) {
            return (s, short);
        }
    }
    (letter.trim().into(), short)
}
fn places(ui: &mut Ui, mut a: Rect) {
    let (c, st) = (ui.c, ui.st);
    let f = &st.files;
    // Every drive has its place. Where there are many, or the window is low, everything moves closer together.
    let all: Vec<&Drive> = f.drives.iter().chain(&f.devices).collect();
    let lines = f.pins.len() as f32 + 2.0;
    let tall = if all.len() as f32 * 52.0 + lines * 28.0 + 40.0 > a.h { 36.0 } else { 52.0 };
    let row = ((a.h - all.len() as f32 * tall - 40.0) / lines).clamp(26.0, 38.0);
    for d in all.into_iter().rev() {
        if a.h < row * 2.0 + tall {
            break;
        }
        let r = a.cut_bottom(tall).inset(0.0, 1.5);
        if same(&f.at, &d.path) {
            ui.here(r);
        }
        if f.over.as_deref().is_some_and(|o| same(o, &d.path)) {
            ui.p.fill(r, 12.0, c.accent.alpha(0.28));
        }
        ui.spot(r, &d.name, 12.0, go(FileAct::Go(d.path.clone()))).tip = (!d.device).then(|| free(d));
        let mut q = r.inset(10.0, if tall > 40.0 && !d.device { 7.0 } else { 3.0 });
        ui.picture(&IconRef::File(d.path.clone()), q.cut_left(20.0).center(20.0, 20.0));
        q.cut_left(11.0);
        if d.device {
            ui.text(&d.name, q, 13.0, 400, c.text);
            continue;
        }
        let mut top = if tall > 40.0 { q.cut_top(20.0) } else { rect(q.x, q.y, q.w, q.h - 6.0) };
        let (name, left) = beside(&d.name, d.free, top.w - 6.0, |s, size| ui.p.measure(s, size, 400));
        ui.right(&left, top.cut_right(ui.p.measure(&left, 11.5, 400) + 6.0), 11.5, 400, c.dim);
        ui.text(&name, top, 13.0, 400, c.text);
        let h = if tall > 40.0 { 4.0 } else { 3.0 };
        fill(ui, d, rect(q.x, q.bottom() - if tall > 40.0 { 7.0 } else { 3.0 }, q.w, h));
    }
    place(ui, a.cut_top(row).inset(0.0, 1.0), tr("Home"), HOME, IconRef::Glyph(g::HOME));
    ui.text(tr("Quick access"), a.cut_top(28.0).inset(11.0, 0.0), 11.5, 600, c.faint);
    for (name, path) in &f.pins {
        if a.h < row * 2.0 {
            break;
        }
        place(ui, a.cut_top(row).inset(0.0, 1.0), name, path, IconRef::File(path.clone()));
    }
    a.cut_top(4.0);
    place(ui, a.cut_top(row).inset(0.0, 1.0), tr("Recycle Bin"), BIN, IconRef::File(BIN.into()));
}

/// What a grid shows as a picture of its own.
pub fn pictured(path: &str) -> bool {
    let end = path.rsplit('.').next().unwrap_or("").to_lowercase();
    ["png", "jpg", "jpeg", "jfif", "gif", "bmp", "webp", "heic", "heif", "avif", "tif", "tiff", "mp4", "mov", "mkv", "avi", "webm", "wmv", "m4v", "pdf", "psd", "svg", "raw", "cr2", "nef", "dng"].contains(&end.as_str())
}
fn image(ui: &Ui, e: &Item, r: Rect, opacity: f32) {
    if !ui.p.sees(r) {
        return;
    }
    if pictured(&e.path) && !e.folder {
        if let Some(b) = ui.st.icon(&format!("preview:{}", e.path)) {
            let k = (r.w / b.w as f32).min(r.h / b.h as f32).min(1.0);
            let q = r.center((b.w as f32 * k).round().max(2.0), (b.h as f32 * k).round().max(2.0));
            return ui.p.image(&b, q, 7.0, opacity);
        }
    }
    let r = r.center(r.h.min(58.0), r.h.min(58.0));
    match ui.st.icon(&e.path) {
        Some(b) => ui.p.image_fit(&b, r, opacity),
        None => ui.p.icon(if e.folder { g::FOLDER } else { g::FILE }, r, r.h * 0.6, ui.c.faint),
    }
}

/// A name on two lines at most.
fn cut(sh: &Shared, name: &str, w: f32) -> String {
    let fits = |s: &str| sh.measure(s, 12.5, 400, Some(w)).1 < 12.5 * 1.33 * 2.6;
    if fits(name) {
        return name.into();
    }
    let all: Vec<char> = name.chars().collect();
    let (mut low, mut high) = (0, all.len());
    while low + 1 < high {
        let mid = (low + high) / 2;
        if fits(&(all[..mid].iter().collect::<String>() + "…")) { low = mid } else { high = mid }
    }
    all[..low].iter().collect::<String>().trim_end().to_string() + "…"
}

fn columns(ui: &mut Ui, a: Rect) {
    let (c, st) = (ui.c, ui.st);
    let f = &st.files;
    let mut q = a.inset(11.0, 0.0);
    let found = !f.query.is_empty();
    let (d, k, s) = widths(f, a.w);
    let size = q.cut_right(s);
    let kind = q.cut_right(k);
    let date = q.cut_right(d);
    q.cut_left(36.0);
    for (r, name, by) in [(q, tr("Name"), Sort::Name), (date, if f.in_bin() { tr("Deleted") } else if f.home() { "" } else { tr("Date modified") }, Sort::Date), (kind, if found { tr("Folder") } else { tr("Item type") }, Sort::Type), (size, tr("Size"), Sort::Size)] {
        if r.w < 10.0 || name.is_empty() {
            continue;
        }
        let fixed = found || f.at == HOME;
        let on = f.sort == by && !fixed;
        let w = ui.p.measure(name, 11.5, 600) + 1.0;
        let t = if by == Sort::Size { rect(r.right() - w, r.y, w, r.h) } else { rect(r.x, r.y, w, r.h) };
        ui.text(name, t, 11.5, if on { 600 } else { 400 }, if on { c.text } else { c.dim });
        if on {
            let x = if by == Sort::Size { t.x - 16.0 } else { t.right() + 4.0 };
            ui.p.icon(if f.down { g::DOWN } else { g::UP }, rect(x, r.y, 12.0, r.h), 8.0, c.dim);
        }
        if !fixed {
            ui.spot(rect(t.x - 8.0, r.y + 3.0, w + 16.0, r.h - 6.0), name, 9.0, go(FileAct::Sort(by)));
        }
    }
}
/// How wide date, type and size are; a narrow window leaves the type out first.
fn widths(f: &Files, w: f32) -> (f32, f32, f32) {
    if !f.query.is_empty() {
        return (if w > 640.0 { 152.0 } else { 0.0 }, if w > 340.0 { (w * 0.38).round() } else { 0.0 }, 78.0);
    }
    (if w > 420.0 { 160.0 } else { 0.0 }, if w > 620.0 { 160.0 } else { 0.0 }, 84.0)
}

pub fn body(ui: &mut Ui) {
    let (c, st) = (ui.c, ui.st);
    let f = &st.files;
    let w = ui.p.area().w - 8.0;
    let all = cells(f, w);
    for (r, g) in &all.heads {
        ui.text(&f.groups[*g].1, r.inset(10.0, 0.0), 12.5, 600, c.dim);
    }
    for (i, (e, r)) in f.entries.iter().zip(all.at).enumerate() {
        let on = f.chosen.contains(&i);
        if ui.p.sees(r) {
            let ghost = f.cut.iter().any(|p| *p == e.path) || e.hidden;
            if on {
                ui.p.fill(r, 12.0, c.accent.alpha(0.2));
            }
            if e.folder && f.over.as_ref() == Some(&e.path) {
                ui.p.fill(r, 12.0, c.accent.alpha(0.28));
            }
            if let Some(d) = f.drive(&e.path).filter(|_| f.home() && !f.list) {
                tile(ui, d, r);
            } else if f.rows() {
                row(ui, e, r, on, ghost, f.naming == Some(i));
            } else {
                cell(ui, e, r, on, ghost, f.naming == Some(i));
            }
        }
        if on && f.lead == Some(i) {
            ui.out.lead = Some(r);
        }
        let s = ui.spot(r, &e.name, 12.0, go(FileAct::Choose(i)));
        s.role = Role::Radio(on);
        if f.naming == Some(i) {
            s.glow = None;
        }
    }
}
/// A drive with how full it is, or a phone.
fn tile(ui: &mut Ui, d: &Drive, r: Rect) {
    let c = ui.c;
    let mut q = r.inset(12.0, 10.0);
    ui.picture(&IconRef::File(d.path.clone()), q.cut_left(44.0).center(44.0, 44.0));
    q.cut_left(14.0);
    if d.device || d.total == 0 {
        let mut q = q.center(q.w, 38.0);
        ui.text(&d.name, q.cut_top(20.0), 13.5, 600, c.text);
        return ui.text(&d.kind, q, 12.0, 400, c.dim);
    }
    let mut q = q.center(q.w, 54.0);
    ui.text(&d.name, q.cut_top(20.0), 13.5, 600, c.text);
    fill(ui, d, rect(q.x, q.y + 5.0, q.w, 6.0));
    q.cut_top(16.0);
    ui.text(&free(d), q, 12.0, 400, c.dim);
}
fn cell(ui: &mut Ui, e: &Item, r: Rect, on: bool, ghost: bool, naming: bool) {
    let c = ui.c;
    let mut q = r.inset(6.0, 9.0);
    image(ui, e, q.cut_top(62.0).inset(2.0, 0.0), if ghost { 0.45 } else { 1.0 });
    q.cut_top(7.0);
    if naming {
        let b = q.cut_top(28.0);
        ui.p.fill(b, 9.0, c.solid);
        ui.p.stroke(b, 9.0, 1.0, c.accent);
        return ui.edit(b.inset(7.0, 0.0), Field::FileName, "", 12.5);
    }
    let name = cut(ui.p.shared(), &e.name, q.w);
    let h = ui.p.height(&name, 12.5, 400, q.w);
    let style = TextStyle { size: 12.5, weight: if on { 600 } else { 400 }, align: Align::Center, color: if ghost { c.dim } else { c.text }, wrap: true };
    ui.p.text(&name, rect(q.x, q.y, q.w, h + 2.0), style);
    if h < 24.0 {
        let note = ui.st.files.size(e);
        ui.center(&note, rect(q.x, q.y + h + 1.0, q.w, 16.0), 11.0, 400, c.faint);
    }
}
/// As much of a path as fits, from its end.
fn end_of(sh: &Shared, path: &str, w: f32) -> String {
    let fits = |s: &str| sh.measure(s, 12.0, 400, None).0 <= w;
    if fits(path) {
        return path.into();
    }
    let mut from = path.match_indices('\\').map(|m| format!("…{}", &path[m.0..]));
    from.find(|s| fits(s)).unwrap_or_else(|| path.rsplit('\\').next().unwrap_or(path).into())
}
fn row(ui: &mut Ui, e: &Item, r: Rect, on: bool, ghost: bool, naming: bool) {
    let (c, st) = (ui.c, ui.st);
    let mut q = r.inset(11.0, 0.0);
    let at = q.cut_left(24.0).center(24.0, 24.0);
    match st.icon(&e.path) {
        Some(b) => ui.p.image_fit(&b, at, if ghost { 0.45 } else { 1.0 }),
        None => ui.p.icon(if e.folder { g::FOLDER } else { g::FILE }, at, 16.0, c.faint),
    }
    q.cut_left(12.0);
    let (d, k, s) = widths(&st.files, r.w);
    ui.right(&st.files.size(e), q.cut_right(s), 12.0, 400, c.dim);
    if k > 0.0 {
        let kind = if st.files.query.is_empty() { e.kind.clone() } else { styled_platform::folder::parent(&e.path).unwrap_or_default() };
        let t = q.cut_right(k);
        let t = rect(t.x, t.y, t.w - 14.0, t.h);
        let kind = if st.files.query.is_empty() { kind } else { end_of(ui.p.shared(), &kind, t.w) };
        ui.text(&kind, t, 12.0, 400, c.dim);
    }
    if d > 0.0 {
        let t = st.files.drive(&e.path).filter(|d| st.files.home() && !d.device).map_or_else(|| when(st, e.when), |d| tr("{} free").replace("{}", &bytes(d.free)));
        ui.text(&t, q.cut_right(d), 12.0, 400, c.dim);
    }
    if naming {
        let b = q.inset(-8.0, 4.0);
        ui.p.fill(b, 9.0, c.solid);
        ui.p.stroke(b, 9.0, 1.0, c.accent);
        return ui.edit(b.inset(8.0, 0.0), Field::FileName, "", 13.0);
    }
    q.cut_right(10.0);
    ui.text(&e.name, q, 13.0, if on { 600 } else { 400 }, if ghost { c.dim } else { c.text });
}

// What can be done with the chosen ones, in a small bar like those of the taskbar.

/// The button that takes the file, or opens the folder. Only where one is chosen.
fn take(f: &Files) -> Option<&'static str> {
    match f.picked()[..] {
        [e] if f.choosing && !f.asks() && !f.in_bin() => Some(if e.folder { tr("Open") } else { tr("Choose") }),
        ref v if f.many && !f.asks() && v.len() > 1 && v.iter().all(|e| !e.folder) => Some(tr("Choose")),
        _ => None,
    }
}
fn tools(f: &Files) -> Vec<(char, &'static str, FileAct)> {
    if f.asks() {
        // The way out is where the button was: clicking twice deletes nothing.
        return vec![(g::DELETE, tr("Delete for good"), FileAct::Sure), (g::CLOSE, tr("Cancel"), FileAct::NotSure)];
    }
    if f.choosing {
        return if f.picked().iter().any(|e| !e.folder) && f.chosen.len() == 1 { vec![(g::EYE, tr("Preview"), FileAct::Look)] } else { vec![] };
    }
    if f.in_bin() {
        return vec![(g::RESTART, tr("Restore"), FileAct::Restore), (g::DELETE, tr("Delete for good"), FileAct::Delete)];
    }
    if f.home() {
        return vec![(g::FOLDER, tr("Open"), FileAct::Open), (g::INFO, tr("Properties"), FileAct::Props)];
    }
    let one = f.chosen.len() == 1;
    let mut v = vec![];
    if one {
        v.push((g::EYE, tr("Preview"), FileAct::Look));
    }
    v.extend([(g::COPY, tr("Copy"), FileAct::Copy), (g::MOVE, tr("Move"), FileAct::Move)]);
    if one {
        v.push((g::EDIT, tr("Rename"), FileAct::Rename));
    }
    v.push((g::DELETE, tr("Delete"), FileAct::Delete));
    v.push((g::INFO, tr("Properties"), FileAct::Props));
    v
}
fn caption(f: &Files) -> String {
    if f.asks() {
        let what = match f.picked()[..] {
            [e] if e.name.chars().count() > 34 => e.name.chars().take(32).collect::<String>() + "…",
            [e] => e.name.clone(),
            ref v => plural(v.len() as u64, "item", "items", ["element", "elementy", "elementów"]),
        };
        return tr("Delete {} for good?").replace("{}", &what);
    }
    match f.picked()[..] {
        [] => tr(if f.many { "Choose files" } else { "Choose a file" }).into(),
        [e] => e.name.clone(),
        ref v => format!("{} ({})", tr("{} selected").replace("{}", &v.len().to_string()), bytes(v.iter().map(|e| e.size).sum())),
    }
}
pub fn bar_size(st: &State, sh: &Shared) -> (f32, f32) {
    let name = sh.measure(&caption(&st.files), 13.0, 600, None).0.min(if st.files.asks() || st.files.choosing { 420.0 } else { 220.0 }) + 4.0;
    let take = take(&st.files).map_or(0.0, |t| sh.measure(t, 13.0, 600, None).0 + 42.0);
    (name + 34.0 + take + tools(&st.files).len() as f32 * 38.0, BAR)
}
pub fn bar(ui: &mut Ui) {
    let (c, st) = (ui.c, ui.st);
    let mut q = ui.p.area().inset(7.0, 5.0);
    if let Some(t) = take(&st.files) {
        let r = q.cut_right(ui.p.measure(t, 13.0, 600) + 36.0).center(ui.p.measure(t, 13.0, 600) + 32.0, 32.0);
        ui.button(r, None, t, Kind::Primary, go(FileAct::Open));
        q.cut_right(6.0);
    }
    for (gl, label, act) in tools(&st.files).into_iter().rev() {
        let r = q.cut_right(38.0).center(34.0, 34.0);
        let bad = matches!(act, FileAct::Delete | FileAct::Sure);
        ui.p.icon(gl, r, 15.0, if bad { c.bad } else { c.dim });
        ui.spot(r, label, 17.0, go(act));
    }
    q.cut_left(12.0);
    q.cut_right(6.0);
    ui.text(&caption(&st.files), q, 13.0, 600, c.text);
}

/// A closer look, over the files.
pub fn look_size(st: &State, ctx: Ctx) -> (f32, f32) {
    let most = ((ctx.w - 80.0).min(760.0), (ctx.h - 70.0).min(640.0));
    let Some(l) = &st.files.look else { return most };
    if l.text.is_some() {
        return most;
    }
    if pictured(&l.item.path) {
        if let Some(b) = st.icon(&big(&l.item.path)) {
            let k = ((most.0 - 24.0) / b.w as f32).min((most.1 - 74.0) / b.h as f32).min(2.0);
            return ((b.w as f32 * k + 24.0).max(320.0), (b.h as f32 * k + 74.0).max(200.0));
        }
    }
    (360.0f32.min(most.0), 300.0f32.min(most.1))
}
fn big(path: &str) -> String {
    format!("{}{path}", crate::icons::BIG)
}
pub fn look(ui: &mut Ui) {
    let (c, st) = (ui.c, ui.st);
    let Some(l) = &st.files.look else { return };
    let mut a = ui.p.area().inset(12.0, 0.0);
    let mut head = a.cut_top(50.0);
    ui.icon_button(head.cut_right(34.0).center(32.0, 32.0), g::CLOSE, tr("Close"), go(FileAct::Look));
    ui.icon_button(head.cut_right(36.0).center(32.0, 32.0), g::WINDOW, tr("Open"), go(FileAct::Open));
    head.cut_left(6.0);
    head.cut_right(8.0);
    let mut two = head.inset(0.0, 7.0);
    ui.text(&l.item.name, two.cut_top(19.0), 13.0, 600, c.text);
    let note: Vec<String> = [l.item.kind.clone(), if l.item.folder { String::new() } else { bytes(l.item.size) }, when(st, l.item.when)].into_iter().filter(|s| !s.is_empty()).collect();
    ui.text(&note.join(" · "), two, 11.5, 400, c.dim);
    a.cut_bottom(12.0);
    if let Some(t) = &l.text {
        ui.p.fill(a, 14.0, c.well);
        let q = a.inset(14.0, 10.0);
        ui.p.clip(q);
        ui.p.text(t, rect(q.x, q.y, q.w, q.h + 200.0), TextStyle { size: 12.5, weight: 400, align: Align::Left, color: c.text, wrap: true });
        return ui.p.unclip();
    }
    if pictured(&l.item.path) {
        if let Some(b) = st.icon(&big(&l.item.path)) {
            let k = (a.w / b.w as f32).min(a.h / b.h as f32);
            return ui.p.image(&b, a.center(b.w as f32 * k, b.h as f32 * k), 14.0, 1.0);
        }
        ui.out.loaders.push((Busy::Ring, a.center(30.0, 30.0), c.accent));
        return;
    }
    ui.picture(&IconRef::File(l.item.path.clone()), a.center(96.0, 96.0));
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_drive_says_how_much_is_free() {
        // About as wide as the letters are.
        let m = |s: &str, size: f32| s.chars().count() as f32 * size * 0.5;
        const GB: u64 = 1 << 30;
        let side = |name: &str, free, w| beside(name, free, w, m);
        assert_eq!(side("Data (E:)", 58 * GB + GB / 2, 140.0), ("Data (E:)".into(), "58.5 GB".into()));
        assert_eq!(side("Windows 11 (D:)", 58 * GB + GB / 2, 132.0), ("Windows 11 (D:)".into(), "58 GB".into()));
        for name in ["Backup of all my pictures (F:)", "A disk without a letter at the end", "(G:)", ""] {
            for w in [60.0, 100.0, 132.0] {
                let (n, left) = side(name, 1700 * GB, w);
                assert!(!left.is_empty() && (m(&n, 13.0) + m(&left, 11.5) <= w || n.len() <= 4), "{n} {left}");
                assert!(!name.ends_with("(F:)") || n.ends_with("(F:)"), "{n}");
            }
        }
    }
}
