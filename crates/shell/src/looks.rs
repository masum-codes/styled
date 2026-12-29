//! The look as a code in the clipboard: giving ours away, taking that of somebody else, and having ours back.
use crate::app::App;
use crate::jobs::Msg;
use crate::state::Field;
use crate::views::topic;
use crate::wall::{before, tried, NONE};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use styled_core::config::{Animate, Glass, Theme};
use styled_core::edit::TextBox;
use styled_core::i18n::tr;
use styled_core::{scene, share, store};
use styled_platform::image::{self, Pixels};
use styled_platform::{clipboard, util, wallpaper};

/// A picture is made smaller until it takes no more than this. Styled and many chats look at no text that is much longer.
const PICTURE: usize = 135_000;

fn folder() -> PathBuf {
    util::data_dir().join("looks")
}
fn kept() -> PathBuf {
    folder().join("before.json")
}
pub fn has_before() -> bool {
    kept().is_file()
}

/// How it was before the look of somebody else.
#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct Before {
    look: String,
    /// The code of what was put on since. As long as that is still so, there is nothing of one's own to be kept.
    then: String,
    /// The wallpaper was changed too.
    wall: bool,
    ours: String,
    moves: bool,
    sound: Option<bool>,
    was: String,
    /// The picture Windows had.
    file: String,
}
impl Before {
    fn load() -> Option<Before> {
        serde_json::from_str(&store::read(&kept())?).ok()
    }
    fn save(&self) {
        let _ = std::fs::create_dir_all(folder());
        if let Ok(t) = serde_json::to_string(self) {
            let _ = store::write_atomic(&kept(), t.as_bytes());
        }
    }
}

/// As a small file, with as much of it left as there is room for.
pub fn packed(path: &str) -> Option<Vec<u8>> {
    let p = image::load(path, 1920).ok()?;
    let to = folder().join("sent.jpg");
    std::fs::create_dir_all(folder()).ok()?;
    let mut out = None;
    for (side, quality) in [(1920, 0.8), (1920, 0.6), (1600, 0.6), (1600, 0.45), (1280, 0.45), (1024, 0.4), (800, 0.3)] {
        let k = (side as f32 / p.w.max(p.h) as f32).min(1.0);
        let small = (k < 1.0).then(|| p.shrink((p.w as f32 * k) as u32, (p.h as f32 * k) as u32));
        image::save_jpeg(&to, small.as_ref().unwrap_or(&p), quality).ok()?;
        out = std::fs::read(&to).ok();
        if out.as_ref().is_some_and(|b| b.len() <= PICTURE) {
            break;
        }
    }
    let _ = std::fs::remove_file(&to);
    out
}
/// The picture of somebody else, painted anew: what is kept is a picture and nothing but that.
pub fn unpacked(b: &[u8]) -> Option<String> {
    let p: Pixels = image::decode(b, 3840).ok()?;
    std::fs::create_dir_all(folder()).ok()?;
    let name = b.iter().fold(0u64, |h, b| h.wrapping_mul(31).wrapping_add(*b as u64));
    let to = folder().join(format!("wallpaper-{name:016x}.png"));
    image::save_png(&to, &p).ok()?;
    Some(to.to_string_lossy().into_owned())
}

impl App {
    /// The code of our look into the clipboard, with the picture on the desktop or without it.
    pub fn look_copy(&mut self, picture: bool) {
        let mut c = self.st.cfg.clone();
        // Windows of the others may be light where ours is dark. They are to see what is seen here.
        c.look.theme = if self.st.pal.dark { Theme::Dark } else { Theme::Light };
        c.look.animate = if c.look.moves(self.st.look.animations) { Animate::Always } else { Animate::Never };
        // It comes from something that is only here.
        let ours = !picture && scene::find(&c.wall.picture).is_some();
        let here = c.look.accent == "windows" || c.look.accent.is_empty() && c.look.finish.own().is_none() && !ours;
        let accent = here.then_some(self.st.pal.accent);
        if !picture {
            return self.look_ready(Some(share::write(&c, accent, None)));
        }
        let link = self.link().clone();
        util::thread("look with a picture", move || {
            let file = util::monitors().into_iter().next().and_then(|m| match wallpaper::current(m.x + m.w / 2, m.y + m.h / 2) {
                wallpaper::Picture::File(f) => Some(f),
                _ => None,
            });
            link.send(Msg::Look(file.and_then(|f| packed(&f)).map(|b| share::write(&c, accent, Some(&b)))));
        });
    }
    pub fn look_ready(&mut self, code: Option<String>) {
        if let (Some(t), true) = (&code, cfg!(debug_assertions) && tried()) {
            let _ = std::fs::create_dir_all(folder()).and_then(|_| std::fs::write(folder().join("copied"), t));
        }
        match code {
            Some(t) if self.copy(&t) => {
                self.keep_own(t);
                self.say(tr("Your look is copied"), tr("Send it to somebody, or keep it for later"))
            }
            _ => self.say(tr("That did not work"), tr("The look could not be copied")),
        }
    }
    /// The look whose code is in the clipboard.
    pub fn look_paste(&mut self) {
        let text = match clipboard::read(self.link_host()) {
            // Automatic checks leave the clipboard alone.
            _ if cfg!(debug_assertions) && tried() => store::read(&folder().join("copied")).unwrap_or_default(),
            Some(clipboard::Clip::Text(t)) => t,
            _ => String::new(),
        };
        match share::read(&text) {
            Ok(s) => self.look_take(s),
            Err(share::Why::None) => self.say(tr("There is no look in the clipboard"), tr("Copy the whole code first. It begins with STYLED")),
            Err(share::Why::Broken) => self.say(tr("This code is not complete"), tr("Copy all of it, from STYLED to the dot at the end")),
            Err(share::Why::Newer) => self.say(tr("This look is from a newer Styled"), tr("Update Styled to use it")),
        }
    }
    fn look_take(&mut self, s: share::Shared) {
        let (now, w) = (share::write(&self.st.cfg, None, None), self.st.cfg.wall.clone());
        let mut b = Before::load().filter(|b| b.then == now).unwrap_or_else(|| {
            let mut file = util::monitors().first().and_then(before).unwrap_or_default();
            // That one is written over by the next.
            if file.ends_with("before.jpg") {
                let to = folder().join("mine.jpg");
                let _ = std::fs::create_dir_all(folder());
                if std::fs::copy(&file, &to).is_ok() {
                    file = to.to_string_lossy().into_owned();
                }
            }
            Before { look: now, ours: w.picture, moves: w.moves, sound: Some(w.sound), was: w.before, file, ..Default::default() }
        });
        b.wall |= s.wall.is_some() || s.picture.is_some();
        self.look_put(&s);
        if self.st.cfg.look.glass == Glass::Live && !self.st.look.transparency {
            // Windows blurs nothing here, and there would be no glass and no tint at all.
            self.set(|c| c.look.glass = Glass::Wallpaper);
        }
        if let Some((name, moves)) = s.wall {
            self.set(|c| (c.wall.picture, c.wall.moves, c.wall.sound) = (name, moves, s.sound.unwrap_or(c.wall.sound)));
        }
        b.then = share::write(&self.st.cfg, None, None);
        b.save();
        self.st.look_before = true;
        if let Some(p) = s.picture {
            let link = self.link().clone();
            util::thread("picture of a look", move || {
                if let Some(f) = unpacked(&p) {
                    link.send(Msg::LookPicture(f));
                }
            });
        }
        self.say(tr("The look is on"), tr("Yours can be put back in the settings, under Appearance"));
    }
    fn look_put(&mut self, s: &share::Shared) {
        self.set(|c| s.put(c));
        self.st.drafts.insert(Field::Font, TextBox::new(&self.st.cfg.look.font.clone()));
    }
    pub fn look_picture(&mut self, f: String) {
        self.own_picture(f);
        if let Some(mut b) = Before::load() {
            b.then = share::write(&self.st.cfg, None, None);
            b.save();
        }
    }
    /// A picture of Windows in place of whatever is there.
    fn own_picture(&mut self, f: String) {
        if tried() || f.is_empty() {
            return;
        }
        if self.st.cfg.wall.picture.is_empty() {
            util::thread("wallpaper of a look", move || {
                wallpaper::set(if f == NONE { "" } else { &f });
            });
        } else {
            self.set(|c| (c.wall.before, c.wall.picture) = (f, String::new()));
        }
    }
    /// As it was before the look of somebody else.
    pub fn look_back(&mut self) {
        let Some(b) = Before::load() else { return };
        let Ok(s) = share::read(&b.look) else { return };
        self.look_put(&s);
        if b.wall && b.ours.is_empty() {
            self.own_picture(b.file);
        } else if b.wall {
            self.set(|c| (c.wall.picture, c.wall.moves, c.wall.sound, c.wall.before) = (b.ours, b.moves, b.sound.unwrap_or(c.wall.sound), b.was));
        }
        let _ = std::fs::remove_file(kept());
        self.st.look_before = false;
        self.dirty |= topic::VIEW;
        self.say(tr("Your look is back"), "");
    }
}
