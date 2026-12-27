//! The properties of files, in a window of their own.
use crate::state::*;
use crate::ui::*;
use styled_compose::painter::{Align, TextStyle};
use styled_compose::parts::Busy;
use styled_core::i18n::{plural, tr};
use styled_core::{date, rect, Rect};
use styled_platform::compat::{Level, Right};
use styled_platform::folder::Props;

pub const SIZE: (f32, f32) = (500.0, 640.0);
pub const HEAD: f32 = 84.0;
const FOOT: f32 = 62.0;
const LABEL: f32 = 128.0;
/// What Windows calls its pages.
pub const COMPAT: &str = "Compatibility";
const SECURITY: &str = "Security";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tab {
    #[default]
    General,
    Link,
    Compat,
    Security,
    Details,
}
/// What the window with the properties shows.
#[derive(Clone, Default)]
pub struct Sheet {
    pub old: Props,
    pub new: Props,
    pub tab: Tab,
    /// Bytes, files and folders in it, counted so far.
    pub weight: (u64, u64, u64),
    pub weighed: bool,
    pub ready: bool,
    pub wrong: Option<String>,
    /// Who signed it and whether that holds, once that is known.
    pub signed: Option<Option<(String, bool)>>,
}
impl Sheet {
    pub fn changed(&self) -> bool {
        self.old != self.new
    }
    /// What is written in its fields.
    pub fn fields(&self) -> Vec<(Field, String)> {
        let mut v = vec![(Field::PropName, self.new.name.clone())];
        if let Some(l) = &self.new.link {
            v.extend([(Field::PropTarget, l.target.clone()), (Field::PropArgs, l.args.clone()), (Field::PropIn, l.start_in.clone()), (Field::PropNote, l.note.clone()), (Field::PropKey, l.keys.clone())]);
        }
        v.extend(self.new.url.clone().map(|u| (Field::PropUrl, u)));
        v
    }
    pub fn write(&mut self, f: Field, s: &str) {
        let l = self.new.link.as_mut();
        match (f, l) {
            (Field::PropName, _) => self.new.name = s.into(),
            (Field::PropUrl, _) => self.new.url = Some(s.into()),
            (Field::PropTarget, Some(l)) => l.target = s.into(),
            (Field::PropArgs, Some(l)) => l.args = s.into(),
            (Field::PropIn, Some(l)) => l.start_in = s.into(),
            (Field::PropNote, Some(l)) => l.note = s.into(),
            _ => {}
        }
    }
    /// Change how the program is to run.
    pub fn compat(&mut self, what: Comp) {
        let Some((_, c)) = &mut self.new.compat else { return };
        match what {
            Comp::Admin => c.admin ^= true,
            Comp::Restart => c.restart ^= true,
            Comp::Full => c.plain_full ^= true,
            Comp::Small => c.small ^= true,
            Comp::Mode(m) => c.mode = m.into(),
            Comp::Colours(n) => c.colours = n,
            Comp::Scale(n) => c.scale = n,
        }
    }
}
/// The file, if it is one that can carry a signature.
pub fn may_be_signed(paths: &[String]) -> Option<&str> {
    let [p] = paths else { return None };
    let end = p.rsplit('.').next().unwrap_or("").to_lowercase();
    ["exe", "dll", "msi", "sys", "scr", "cab", "ocx"].contains(&end.as_str()).then_some(p)
}
/// The keys for a shortcut as Windows keeps them; 0 for none. `None` for keys that cannot be used.
pub fn pressed(key: u16, ctrl: bool, shift: bool, alt: bool) -> Option<u16> {
    let held = shift as u16 | (ctrl as u16) << 1 | (alt as u16) << 2;
    match key {
        // Backspace, Space and Delete.
        0x08 | 0x20 | 0x2E => Some(0),
        // F1 to F24 may stand alone.
        0x70..=0x87 => Some(held << 8 | key),
        // Letters and digits would be missed while writing, so Windows wants two others with them.
        0x30..=0x39 | 0x41..=0x5A => Some(if held.count_ones() < 2 { 6 } else { held } << 8 | key),
        _ => None,
    }
}

fn go(act: FileAct) -> Act {
    Act::Files(act)
}
fn tabs(s: &Sheet) -> Vec<(Tab, &'static str)> {
    let mut v = vec![(Tab::General, tr("General"))];
    if s.old.link.is_some() {
        v.push((Tab::Link, tr("Shortcut")));
    }
    if s.old.url.is_some() {
        v.push((Tab::Link, tr("Web link")));
    }
    if s.old.compat.is_some() {
        v.push((Tab::Compat, tr("Compatibility")));
    }
    if !s.old.rights.is_empty() || !s.old.owner.is_empty() {
        v.push((Tab::Security, tr("Security")));
    }
    if !s.old.details.is_empty() {
        v.push((Tab::Details, tr("Details")));
    }
    v
}
pub fn title(s: &Sheet) -> String {
    match (&s.old.drive, s.old.paths.len()) {
        (Some(d), _) => d.name.clone(),
        (_, 0) => tr("Properties").into(),
        (_, 1) => s.old.name.clone(),
        (_, n) => plural(n as u64, "item", "items", ["element", "elementy", "elementów"]),
    }
}

pub fn draw(ui: &mut Ui) {
    let (c, st) = (ui.c, ui.st);
    let s = &st.sheet;
    let mut a = ui.p.area().inset(20.0, 0.0);
    let mut head = a.cut_top(HEAD).inset(0.0, 16.0);
    ui.icon_button(rect(a.right() - 26.0, 12.0, 32.0, 32.0), g::CLOSE, tr("Close"), Act::Close);
    head.cut_right(34.0);
    if let Some(p) = s.old.paths.first() {
        ui.picture(&IconRef::File(p.clone()), head.cut_left(44.0).center(44.0, 44.0));
    }
    head.cut_left(14.0);
    let mut two = head.inset(0.0, 3.0);
    ui.text(&title(s), two.cut_top(24.0), 16.0, 600, c.text);
    ui.text(if s.old.kind.is_empty() { tr("Properties") } else { &s.old.kind }, two, 12.5, 400, c.dim);
    if !s.ready {
        ui.out.loaders.push((Busy::Ring, a.center(30.0, 30.0), c.accent));
        return;
    }
    foot(ui, a.cut_bottom(FOOT));
    let t = tabs(s);
    if t.len() > 1 {
        let items: Vec<(String, bool, Act)> = t.iter().map(|(t, name)| (name.to_string(), *t == s.tab, go(FileAct::Tab(*t)))).collect();
        ui.segments(a.cut_top(34.0), &items);
        a.cut_top(12.0);
    }
    if let Some(w) = &s.wrong {
        let r = a.cut_bottom(34.0);
        ui.p.fill(r, 12.0, c.bad.alpha(0.16));
        ui.text(w, r.inset(12.0, 0.0), 12.0, 400, c.text);
        a.cut_bottom(8.0);
    }
    let total = rows(st).iter().map(|r| r.height(ui, a.w - SIDE)).sum::<f32>() + 10.0;
    ui.out.body = Some((rect(a.x - SIDE / 2.0, a.y, a.w + SIDE, a.h), total));
}
/// Room beside the lines, for their light and for the scroll bar.
const SIDE: f32 = 16.0;

fn foot(ui: &mut Ui, a: Rect) {
    let (c, st) = (ui.c, ui.st);
    ui.p.fill(rect(a.x, a.y, a.w, 1.0), 0.0, c.line);
    let mut q = a.inset(0.0, 14.0);
    let changed = st.sheet.changed();
    for (label, kind, act, live) in [(tr("Apply"), Kind::Normal, FileAct::Apply, changed), (tr("Cancel"), Kind::Normal, FileAct::Cancel, true), (tr("OK"), Kind::Primary, FileAct::Ok, true)] {
        let r = q.cut_right(84.0);
        q.cut_right(8.0);
        if live {
            ui.button(r, None, label, kind, go(act));
        } else {
            ui.p.fill(r, 14.0, c.well);
            ui.center(label, r, 13.0, 600, c.faint);
        }
    }
    // Sharing, older versions and what other programs add: rarely needed, and Windows has them all.
    if st.sheet.old.paths.len() == 1 {
        ui.button(q, None, tr("More in Windows"), Kind::Quiet, go(FileAct::More));
    }
}

/// One line of a page.
enum Row {
    Head(String),
    /// A name, what it is, and how wide the names are.
    Line(String, String, f32),
    Rule,
    Entry(&'static str, Field, &'static str),
    Tick(&'static str, bool, FileAct),
    Pick(&'static str, Vec<(String, bool, Act)>),
    Program(String),
    Buttons(Vec<(char, &'static str, FileAct)>),
    Note(String),
    /// How full a drive is.
    Bar(f32),
}
impl Row {
    fn height(&self, ui: &Ui, w: f32) -> f32 {
        match self {
            Row::Head(_) => 36.0,
            Row::Line(..) => 26.0,
            Row::Rule => 17.0,
            Row::Entry(..) => 40.0,
            Row::Tick(..) => 38.0,
            Row::Pick(..) => 66.0,
            Row::Program(_) => 34.0,
            Row::Buttons(_) => 46.0,
            Row::Note(t) => ui.p.height(t, 12.5, 400, w - 28.0) + 28.0,
            Row::Bar(_) => 24.0,
        }
    }
    fn draw(&self, ui: &mut Ui, r: Rect) {
        let c = ui.c;
        match self {
            Row::Head(t) => ui.text(t, rect(r.x, r.y + 8.0, r.w, r.h - 8.0), 12.5, 600, c.text),
            Row::Line(name, value, wide) => {
                let mut q = r;
                ui.text(name, q.cut_left(*wide), 12.5, 400, c.dim);
                ui.text(value, q, 12.5, 400, c.text);
            }
            Row::Rule => ui.p.fill(rect(r.x, r.cy(), r.w, 1.0), 0.0, c.line),
            Row::Entry(name, f, empty) => {
                let mut q = r.inset(0.0, 3.0);
                ui.text(name, q.cut_left(LABEL), 12.5, 400, c.dim);
                ui.field(q, *f, empty, None, 13.0);
            }
            Row::Tick(name, on, act) => {
                ui.toggle(r.inset(-8.0, 1.0), 8.0, 12.0, *on, name, go(act.clone()));
                ui.text(name, r, 13.0, 400, c.text);
            }
            Row::Pick(name, items) => {
                let mut q = r;
                ui.text(name, q.cut_top(26.0), 13.0, 400, c.text);
                ui.segments(q.cut_top(34.0), items);
            }
            Row::Program(name) => {
                let mut q = r;
                ui.text(tr("Opens with"), q.cut_left(LABEL), 12.5, 400, c.dim);
                ui.button(q.cut_right(84.0).inset(0.0, 3.0), None, tr("Change"), Kind::Normal, go(FileAct::Program));
                ui.text(name, q, 12.5, 400, c.text);
            }
            Row::Buttons(v) => {
                let q = rect(r.x, r.y + 10.0, if v.len() == 1 { 220.0 } else { r.w }, 34.0);
                for ((gl, label, act), r) in v.iter().zip(q.columns(v.len(), 8.0)) {
                    ui.button(r, Some(*gl), label, Kind::Normal, go(act.clone()));
                }
            }
            Row::Note(t) => {
                let b = rect(r.x, r.y + 2.0, r.w, r.h - 8.0);
                ui.p.fill(b, 12.0, c.well);
                ui.p.text(t, b.inset(14.0, 9.0), TextStyle { size: 12.5, weight: 400, align: Align::Left, color: c.dim, wrap: true });
            }
            Row::Bar(used) => {
                let b = rect(r.x, r.cy() - 4.0, r.w, 8.0);
                ui.p.fill(b, 4.0, c.track);
                ui.p.fill(rect(b.x, b.y, (b.w * used).max(8.0), b.h), 4.0, if *used > 0.92 { c.bad } else { c.accent });
            }
        }
    }
}
fn full(st: &State, utc: i64) -> String {
    if utc <= 0 {
        return String::new();
    }
    let t = styled_platform::util::to_local(utc);
    let d = date::Date::of(t);
    format!("{} {}, {}", styled_core::i18n::long_date(d), d.y, date::clock(date::minutes(t), st.h24()))
}
/// `1.2 MB (1 234 567 bytes)`
fn exact(n: u64) -> String {
    let s = n.to_string();
    let v: Vec<String> = s.as_bytes().rchunks(3).rev().map(|c| String::from_utf8_lossy(c).into_owned()).collect();
    format!("{} ({} {})", bytes(n), v.join(" "), tr("bytes"))
}

/// Everything on the page that is open.
fn rows(st: &State) -> Vec<Row> {
    let s = &st.sheet;
    let mut v = vec![];
    match s.tab {
        Tab::General => match &s.old.drive {
            Some(_) => drive(s, &mut v),
            None => general(st, &mut v),
        },
        Tab::Link => link(s, &mut v),
        Tab::Compat => compat(s, &mut v),
        Tab::Security => security(s, &mut v),
        Tab::Details => v.extend(s.old.details.iter().map(|(name, value)| if value.is_empty() { Row::Head(name.clone()) } else { Row::Line(name.clone(), value.clone(), 160.0) })),
    }
    v
}
/// A line, if there is something to say.
fn say(v: &mut Vec<Row>, name: &str, value: String) {
    if !value.is_empty() {
        v.push(Row::Line(name.into(), value, LABEL));
    }
}
fn general(st: &State, v: &mut Vec<Row>) {
    let s = &st.sheet;
    let p = &s.old;
    if p.paths.len() == 1 && !p.name.is_empty() {
        v.push(Row::Entry(tr("Name"), Field::PropName, ""));
        say(v, tr("Description"), p.about.clone());
        v.push(Row::Rule);
    }
    say(v, tr("Location"), p.place.clone());
    let many = s.weight.2 > 0 || s.weight.1 > 1 || p.folder;
    say(v, tr("Size"), if many || p.paths.len() > 1 { exact(s.weight.0) + if s.weighed { "" } else { " …" } } else { exact(p.size) });
    if many {
        let files = plural(s.weight.1, "file", "files", ["plik", "pliki", "plików"]);
        let folders = plural(s.weight.2, "folder", "folders", ["folder", "foldery", "folderów"]);
        say(v, tr("Contains"), format!("{files}, {folders}"));
    } else {
        say(v, tr("Size on disk"), exact(p.on_disk));
    }
    if p.paths.len() == 1 {
        if !p.opens_with.is_empty() {
            v.push(Row::Program(p.opens_with.clone()));
        }
        v.push(Row::Rule);
        say(v, tr("Created"), full(st, p.made));
        say(v, tr("Changed"), full(st, p.changed));
        say(v, tr("Last opened"), full(st, p.opened));
    }
    v.push(Row::Rule);
    // On its own page as well, but this is what most come for.
    if let Some((_, c)) = &s.new.compat {
        v.push(Row::Tick(tr("Always run as administrator"), c.admin, FileAct::Comp(Comp::Admin)));
    }
    if !p.folder {
        v.push(Row::Tick(tr("Read-only"), s.new.read_only, FileAct::ReadOnly));
    }
    v.push(Row::Tick(tr("Hidden"), s.new.hidden, FileAct::Hidden));
    if p.blocked {
        v.push(Row::Tick(tr("Came from the internet: allow it"), !s.new.blocked, FileAct::Unblock));
    }
    v.push(Row::Head(tr("More attributes").into()));
    v.push(Row::Tick(tr("Ready for archiving"), s.new.archive, FileAct::Archive));
    v.push(Row::Tick(tr("Search finds what is in it"), s.new.indexed, FileAct::Index));
    if let Some(on) = s.new.packed {
        v.push(Row::Tick(tr("Compress to save space"), on, FileAct::Pack));
    }
}
fn drive(s: &Sheet, v: &mut Vec<Row>) {
    let Some(d) = &s.old.drive else { return };
    v.extend([Row::Entry(tr("Label"), Field::PropName, ""), Row::Rule]);
    say(v, tr("Type"), d.kind.clone());
    say(v, tr("File system"), d.format.clone());
    v.push(Row::Rule);
    say(v, tr("Used"), exact(d.total.saturating_sub(d.free)));
    say(v, tr("Free"), exact(d.free));
    say(v, tr("Capacity"), exact(d.total));
    v.push(Row::Bar(1.0 - d.free as f32 / d.total.max(1) as f32));
}
fn link(s: &Sheet, v: &mut Vec<Row>) {
    if s.new.url.is_some() {
        v.push(Row::Entry(tr("Address"), Field::PropUrl, ""));
    }
    if let Some(l) = &s.new.link {
        if l.fixed {
            say(v, tr("Target"), tr("An app of Windows").into());
        } else {
            v.push(Row::Entry(tr("Target"), Field::PropTarget, ""));
        }
        v.extend([Row::Entry(tr("Options"), Field::PropArgs, ""), Row::Entry(tr("Start in"), Field::PropIn, ""), Row::Entry(tr("Shortcut key"), Field::PropKey, tr("Click and press the keys")), Row::Entry(tr("Comment"), Field::PropNote, "")]);
        let items = [(1, tr("Normal")), (7, tr("Minimised")), (3, tr("Maximised"))].iter().map(|(n, t)| (t.to_string(), l.window == *n, go(FileAct::Window(*n)))).collect();
        v.push(Row::Pick(tr("Window"), items));
        if !l.fixed {
            v.push(Row::Tick(tr("Run as administrator"), l.admin, FileAct::Admin));
        }
    }
    let mut b = vec![(g::PICTURE, tr("Change icon"), FileAct::Icon)];
    if s.new.link.as_ref().is_some_and(|l| !l.target.is_empty()) {
        b.push((g::FOLDER, tr("Show the file"), FileAct::Find));
    }
    v.push(Row::Buttons(b));
}
fn compat(s: &Sheet, v: &mut Vec<Row>) {
    let Some((path, c)) = &s.new.compat else { return };
    if s.old.link.is_some() {
        v.push(Row::Note(tr("These settings are those of {}").replace("{}", path)));
    }
    if s.old.compat_for_all {
        v.push(Row::Note(tr("Some of this is set for everybody on this PC. Only Windows can change that.").into()));
    }
    let pick = |name: String, on: bool, c: Comp| (name, on, go(FileAct::Comp(c)));
    v.push(Row::Tick(tr("Always run as administrator"), c.admin, FileAct::Comp(Comp::Admin)));
    let modes = [("", tr("Off")), ("WIN8RTM", "8"), ("WIN7RTM", "7"), ("VISTASP2", "Vista"), ("WINXPSP3", "XP")];
    v.push(Row::Pick(tr("Run as if it were"), modes.iter().map(|(m, t)| pick(t.to_string(), c.mode == *m, Comp::Mode(m))).collect()));
    v.push(Row::Tick(tr("Without full-screen optimisations"), c.plain_full, FileAct::Comp(Comp::Full)));
    v.push(Row::Tick(tr("Run in 640 × 480"), c.small, FileAct::Comp(Comp::Small)));
    v.push(Row::Tick(tr("Start it again after a restart"), c.restart, FileAct::Comp(Comp::Restart)));
    v.push(Row::Pick(tr("Fewer colours"), [(0, tr("All")), (16, "16-bit"), (8, "8-bit")].iter().map(|(n, t)| pick(t.to_string(), c.colours == *n, Comp::Colours(*n))).collect()));
    let who = [(0, tr("As usual")), (1, tr("The app")), (2, "Windows"), (3, tr("Sharper"))];
    v.push(Row::Pick(tr("Who enlarges it on sharp screens"), who.iter().map(|(n, t)| pick(t.to_string(), c.scale == *n, Comp::Scale(*n))).collect()));
    v.push(Row::Buttons(vec![(g::WINDOW, tr("For everybody on this PC"), FileAct::Page(COMPAT))]));
}
fn level(r: &Right) -> String {
    let t = match r.level() {
        Level::Full => tr("Full control"),
        Level::Change => tr("Modify"),
        Level::ReadWrite => tr("Read and write"),
        Level::Run => tr("Read and run"),
        Level::Read => tr("Read"),
        Level::Write => tr("Write"),
        Level::Special => tr("Special"),
    };
    if r.denied { format!("{}: {t}", tr("Denied")) } else { t.into() }
}
fn security(s: &Sheet, v: &mut Vec<Row>) {
    say(v, tr("Owner"), s.old.owner.clone());
    v.push(Row::Head(tr("Who may do what").into()));
    v.extend(s.old.rights.iter().map(|r| Row::Line(r.who.clone(), level(r), 250.0)));
    v.push(Row::Buttons(vec![(g::WINDOW, tr("Change rights"), FileAct::Page(SECURITY))]));
    if may_be_signed(&s.old.paths).is_some() {
        v.push(Row::Head(tr("Digital signature").into()));
        match &s.signed {
            None => v.push(Row::Note(tr("Checking…").into())),
            Some(None) => v.push(Row::Note(tr("Not signed in the file itself").into())),
            Some(Some((who, good))) => {
                say(v, tr("Signed by"), who.clone());
                v.push(Row::Note(if *good { tr("Valid") } else { tr("Not valid: the file was changed or the signer is not known") }.into()));
            }
        }
    }
}

pub fn body(ui: &mut Ui) {
    let mut a = ui.p.area();
    a = rect(a.x + SIDE / 2.0, a.y, a.w - SIDE * 1.5, a.h);
    for r in rows(ui.st) {
        let h = r.height(ui, a.w);
        let q = a.cut_top(h);
        r.draw(ui, q);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_for_shortcuts_are_those_of_windows() {
        // A letter alone gets Ctrl + Alt.
        assert_eq!(pressed(0x42, false, false, false), Some(0x0642));
        assert_eq!(pressed(0x42, true, true, false), Some(0x0342));
        assert_eq!(pressed(0x74, false, false, false), Some(0x0074));
        assert_eq!((pressed(0x08, false, false, false), pressed(0x11, true, false, false)), (Some(0), None));
        assert_eq!(styled_platform::folder::keys_of(0x0342), "Ctrl + Shift + B");
    }
    #[test]
    fn only_programs_are_signed() {
        assert!(may_be_signed(&[r"C:\a.EXE".into()]).is_some());
        assert!(may_be_signed(&[r"C:\a.txt".into()]).is_none() && may_be_signed(&["a.exe".into(), "b.exe".into()]).is_none());
    }
    #[test]
    fn a_program_is_told_how_to_run() {
        let mut s = Sheet::default();
        s.compat(Comp::Admin);
        assert!(!s.changed());
        s.old.compat = Some(("a.exe".into(), Default::default()));
        s.new = s.old.clone();
        s.compat(Comp::Admin);
        s.compat(Comp::Mode("WIN7RTM"));
        assert!(s.changed() && s.new.compat.as_ref().is_some_and(|c| c.1.admin && c.1.mode == "WIN7RTM"));
        s.compat(Comp::Admin);
        s.compat(Comp::Mode(""));
        assert!(!s.changed());
    }
}
