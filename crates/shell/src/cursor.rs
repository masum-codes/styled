//! Our own cursors in place of those of Windows: drawn in the style that is chosen, and drawn again when it changes.
use crate::app::App;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};
use std::sync::Mutex;
use std::time::Duration;
use styled_core::color::{Color, Finish, Palette};
use styled_core::cursors::{self, Look, Role};
use styled_platform::image::Pixels;
use styled_platform::{cursors as system, util};

fn folder() -> PathBuf {
    util::data_dir().join("cursors")
}
/// There while Windows has ours, for whoever has to clean up.
fn mark() -> PathBuf {
    folder().join("in-use")
}

/// The last wish. An older one that is still being drawn is given up.
static WISH: AtomicU32 = AtomicU32::new(0);
/// What Windows was given last.
static GIVEN: Mutex<String> = Mutex::new(String::new());
/// What the drawings in the folder are of.
static DRAWN: Mutex<String> = Mutex::new(String::new());

/// The usual arrow and the hand that holds something, as files.
static ARROW: Mutex<Option<[PathBuf; 2]>> = Mutex::new(None);
static HOLDS: AtomicBool = AtomicBool::new(false);

/// Something is dragged, or no longer: a closed hand in place of the arrow for that long.
pub fn hold(on: bool) {
    if HOLDS.swap(on, Relaxed) == on || GIVEN.lock().is_ok_and(|g| g.is_empty()) {
        return;
    }
    util::thread("hand", || {
        // One after the other, and each looks at how it is by then.
        let _one = DRAWN.lock().unwrap_or_else(|e| e.into_inner());
        if GIVEN.lock().is_ok_and(|g| !g.is_empty()) {
            put_arrow();
        }
    });
}
fn put_arrow() {
    if let Some([usual, hand]) = ARROW.lock().unwrap_or_else(|e| e.into_inner()).as_ref() {
        system::put(Role::Normal, if HOLDS.load(Relaxed) { hand } else { usual });
    }
}

fn put(look: Look, size: u32, moves: bool, arrow: bool, key: String) {
    let wish = WISH.fetch_add(1, Relaxed) + 1;
    util::thread("cursors", move || {
        // Whoever moves a slider wants the last one of many.
        std::thread::sleep(Duration::from_millis(120));
        let mut drawn = DRAWN.lock().unwrap_or_else(|e| e.into_inner());
        let late = || WISH.load(Relaxed) != wish;
        if late() {
            return;
        }
        let moves = |r: Role| moves && (arrow || r != Role::Normal);
        let file = |r: Role| folder().join(format!("{r:?}.{}", if moves(r) { "ani" } else { "cur" }).to_lowercase());
        if *drawn != key {
            drawn.clear();
            let _ = std::fs::create_dir_all(folder());
            for r in Role::ALL {
                let bytes = cursors::file(r, &look, size, moves(r));
                if late() || std::fs::write(file(r), bytes).is_err() {
                    return;
                }
            }
            *drawn = key;
        }
        let _ = std::fs::write(mark(), "");
        // All at once, so that no two kinds are seen side by side.
        *ARROW.lock().unwrap_or_else(|e| e.into_inner()) = Some([file(Role::Normal), file(Role::Grab)]);
        for r in Role::ALL.into_iter().filter(|r| !matches!(r, Role::Normal | Role::Grab)) {
            system::put(r, &file(r));
        }
        put_arrow();
        // Turned off in the meantime.
        if late() && GIVEN.lock().is_ok_and(|g| g.is_empty()) {
            system::give_back();
            let _ = std::fs::remove_file(mark());
        }
    });
}
/// Those of Windows again, if ours are there.
pub fn give_back() {
    if mark().exists() {
        system::give_back();
        let _ = std::fs::remove_file(mark());
    }
}

/// A small one to look at: its name, then what decides how it looks.
pub const SMALL: &str = "cursor:";
pub fn key(r: Role, l: &Look) -> String {
    let n = |f: Finish| Finish::ALL.iter().position(|x| *x == f).unwrap_or(0);
    format!("{SMALL}{}:{}:{}:{}:{}:{}:{}", r as usize, n(l.finish), l.dark as u8, l.tail as u8, l.border as u8, l.clear as u8, l.accent.hex())
}
pub fn small(rest: &str) -> Option<Pixels> {
    let v: Vec<&str> = rest.split(':').collect();
    let [role, finish, dark, tail, border, clear, accent] = v[..] else { return None };
    let look = Look { finish: *Finish::ALL.get(finish.parse::<usize>().ok()?)?, dark: dark == "1", tail: tail == "1", border: border == "1", clear: clear == "1", accent: Color::parse(accent)? };
    const SIDE: u32 = 96;
    Some(Pixels { w: SIDE, h: SIDE, bgra: cursors::draw(*Role::ALL.get(role.parse::<usize>().ok()?)?, &look, SIDE, None) })
}

impl crate::state::State {
    pub fn cursor_look(&self) -> Look {
        match self.cfg.cursor.finish {
            Some(f) => self.cursor_in(f),
            None => Look { accent: self.pal.accent, ..self.cursor_in(self.cfg.look.finish) },
        }
    }
    /// How they would look in another style.
    pub fn cursor_in(&self, finish: Finish) -> Look {
        let windows = self.look.accent.map(|c| styled_core::color::readable(styled_core::color::rgb(c)));
        let dark = self.pal.dark;
        let accent = Palette::new(dark, self.cfg.look.accent_in(finish, windows, self.accent), 0.5).accent;
        Look { finish, dark, accent, tail: self.cfg.cursor.tail, border: self.cfg.cursor.border, clear: self.cfg.cursor.clear }
    }
}
impl App {
    /// The cursors as they should be now. `again`: Windows has just read its own ones.
    pub fn cursors(&self, again: bool) {
        self.mate_hand();
        // Automatic checks leave those of the user alone unless they are about them.
        if self.run.hands_off && std::env::var("STYLED_TEST").is_ok_and(|v| v != "cursors") {
            return;
        }
        let c = &self.st.cfg.cursor;
        let mut given = GIVEN.lock().unwrap_or_else(|e| e.into_inner());
        if !c.on {
            given.clear();
            WISH.fetch_add(1, Relaxed);
            return give_back();
        }
        let look = self.st.cursor_look();
        let scale = util::monitors().first().map_or(1.0, |m| m.scale);
        // A file has no room for larger ones.
        let size = ((c.size * scale).round() as u32).clamp(16, 255);
        let key = format!("{look:?} {size} {} {}", c.moves, c.arrow_moves);
        if again || *given != key {
            given.clone_from(&key);
            put(look, size, c.moves, c.arrow_moves, key);
        }
    }
    /// At the end.
    pub fn cursors_leave(&self) {
        GIVEN.lock().unwrap_or_else(|e| e.into_inner()).clear();
        WISH.fetch_add(1, Relaxed);
        // Whoever is still at it gives up, and nothing is put there afterwards.
        let _still = DRAWN.lock();
        give_back();
    }
}