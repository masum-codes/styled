//! Our own wallpapers. The still picture is given to Windows like any other. What is seen is a window between that
//! picture and the icons of the desktop, in a small process of its own: whatever happens to it, the picture is left,
//! and the desktop never waits for the rest of Styled. A still one needs it too: programs for wallpapers draw over the
//! picture of Windows, and put back their own when it changes.
use crate::app::App;
use crate::jobs::{Link, Msg};
use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::process::Command;
use std::rc::Rc;
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use styled_compose::{Bitmap, Gfx, Layer};
use styled_core::beat::Sound;
use styled_core::scene::{self, Hears, Scene, LOOP};
use styled_platform::hear::{Ear, Pace};
use styled_platform::image::{self, Pixels};
use styled_platform::util::{self, id, Monitor};
use styled_platform::{power, wallpaper, wins};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::ScreenToClient;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::*;
use windows::Win32::System::WinRT::Composition::ICompositorDesktopInterop;
use windows::Win32::System::WinRT::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::UI::Composition::Desktop::DesktopWindowTarget;
use windows_numerics::{Vector2, Vector3};

pub const MOVING: &str = "--wall";
/// What is kept as the picture from before if that was a plain colour.
pub const NONE: &str = "-";
/// Behind the name of one that does not move.
const STILL: &str = "=";
/// Behind the name of one that is made for sound, but shall not hear it.
const DEAF: &str = "!";
/// Wallpaper Engine puts its own back by itself. Nobody has chosen another one then.
const OTHERS: &str = "WallpaperEngineOverride";
/// Slow enough for the processor to rest, and nothing here moves faster than a pixel at a time.
const FRAME: u32 = 33;
/// But a beat has to be there at once.
const QUICK: u32 = 15;

fn folder() -> PathBuf {
    util::data_dir().join("wallpapers")
}
fn ours(path: &str) -> bool {
    path.to_lowercase().starts_with(&folder().to_string_lossy().to_lowercase())
}
/// Beside the Styled that is in use, to see whether it moves. The picture of the desktop stays what it is.
pub fn tried() -> bool {
    std::env::var_os("STYLED_TEST").is_some()
}

/// The file with the still picture, for a screen of that size.
fn file(s: &Scene, w: u32, h: u32) -> PathBuf {
    folder().join(format!("{}-{w}x{h}.png", s.name))
}
/// It, painted. Anew each time, for a newer version may draw it differently.
fn painted(s: &Scene) -> Option<String> {
    let m = util::monitors().into_iter().next()?;
    let (w, h) = (m.w.max(1) as u32, m.h.max(1) as u32);
    let _ = std::fs::create_dir_all(folder());
    let file = file(s, w, h);
    image::save_png(&file, &Pixels { w, h, bgra: s.still(w, h) }).ok()?;
    Some(file.to_string_lossy().into_owned())
}
/// The picture that is seen, if it is one of ours. Windows may have been given back another one.
pub fn shown(c: &styled_core::config::Wall) -> Option<String> {
    let (s, m) = (scene::find(&c.picture)?, util::monitors().into_iter().next()?);
    let f = file(s, m.w.max(1) as u32, m.h.max(1) as u32);
    f.is_file().then(|| f.to_string_lossy().into_owned())
}

/// A small one to choose from.
pub fn small(name: &str) -> Option<Pixels> {
    let (w, h) = (400, 225);
    scene::find(name).map(|s| Pixels { w, h, bgra: s.still(w, h) })
}

/// The last wish. An older one that is still being painted is given up.
static WISH: AtomicU32 = AtomicU32::new(0);
static ONE: Mutex<()> = Mutex::new(());

/// Paint it and give it to Windows. `keep`: tell which picture was there.
fn put(link: &Link, s: &'static Scene, keep: bool) {
    let (link, wish) = (link.clone(), WISH.fetch_add(1, Relaxed) + 1);
    util::thread("wallpaper of ours", move || {
        let _one = ONE.lock();
        if WISH.load(Relaxed) != wish {
            return;
        }
        let Some(m) = util::monitors().into_iter().next() else { return };
        let _ = std::fs::create_dir_all(folder());
        if keep {
            if let Some(b) = before(&m) {
                link.send(Msg::WallBefore(b));
            }
        }
        if let Some(f) = painted(s).filter(|_| WISH.load(Relaxed) == wish) {
            wallpaper::set(&f);
            link.send(Msg::WallThere);
        }
    });
}
/// The lock screen gets it too, or with `None` the one it had. `keep`: that one is still there and has to be kept.
fn lock(link: &Link, s: Option<&'static Scene>, keep: bool) {
    static LAST: AtomicU32 = AtomicU32::new(0);
    let (link, wish) = (link.clone(), LAST.fetch_add(1, Relaxed) + 1);
    util::thread("lock screen", move || {
        let _one = ONE.lock();
        // Windows goes by the ending of the name.
        let had = ["png", "jpg"].map(|e| folder().join(format!("lock-before.{e}")));
        if keep {
            let _ = std::fs::create_dir_all(folder());
            had.iter().for_each(|f| drop(std::fs::remove_file(f)));
            if let Ok(b) = wallpaper::lock() {
                let _ = std::fs::write(&had[!b.starts_with(b"\x89PNG") as usize], b);
            }
        }
        if LAST.load(Relaxed) != wish {
            return;
        }
        let done = match s {
            Some(s) => painted(s).is_some_and(|f| wallpaper::set_lock(&f).is_ok()),
            None => had.iter().find(|f| f.is_file()).is_some_and(|f| wallpaper::set_lock(&f.to_string_lossy()).is_ok()),
        };
        if !done {
            link.send(Msg::LockStays);
        }
    });
}
/// The picture that is there now, as a file that stays; `None` if it is one of ours.
pub fn before(m: &Monitor) -> Option<String> {
    match wallpaper::current(m.x + m.w / 2, m.y + m.h / 2) {
        wallpaper::Picture::Colour(..) => Some(NONE.into()),
        wallpaper::Picture::File(f) if ours(&f) => None,
        // Windows writes the next one into the same file.
        wallpaper::Picture::File(f) if f.ends_with("TranscodedWallpaper") => {
            let to = folder().join("before.jpg");
            std::fs::copy(&f, &to).ok()?;
            Some(to.to_string_lossy().into_owned())
        }
        wallpaper::Picture::File(f) => Some(f),
    }
}

impl App {
    /// The settings of the wallpaper were changed, or it is the start: `was` is what they were.
    pub fn wall(&mut self, was: Option<&styled_core::config::Wall>) {
        let now = self.st.cfg.wall.clone();
        if let Some(was) = was.filter(|w| w.picture != now.picture && !tried()) {
            match scene::find(&now.picture) {
                Some(s) => put(self.link(), s, was.picture.is_empty() && was.before == now.before),
                None if !now.before.is_empty() => {
                    WISH.fetch_add(1, Relaxed);
                    util::thread("wallpaper from before", move || {
                        let _one = ONE.lock();
                        wallpaper::set(if now.before == NONE { "" } else { &now.before });
                    });
                }
                // Another one was chosen elsewhere.
                None => {
                    WISH.fetch_add(1, Relaxed);
                }
            }
        }
        if let Some(was) = was.filter(|_| !tried()) {
            let on = |w: &styled_core::config::Wall| scene::find(&w.picture).filter(|_| w.lock);
            let (a, b) = (on(was), on(&self.st.cfg.wall));
            if a.map(|s| s.name) != b.map(|s| s.name) {
                lock(self.link(), b, a.is_none());
            }
        }
        let now = &self.st.cfg.wall;
        let wanted = scene::find(&now.picture).map(|s| format!("{}{}", s.name, if !now.moves { STILL } else if s.sound() && !now.sound { DEAF } else { "" }));
        if self.moving.as_ref().map(|m| &m.0) == wanted.as_ref() {
            return;
        }
        // The next one comes up over it, so that nothing else is seen in between.
        if let Some((_, mut c)) = self.moving.take() {
            if wanted.is_none() {
                let _ = c.kill();
            }
            util::thread("wallpaper that was", move || {
                std::thread::sleep(Duration::from_millis(2500));
                let _ = c.kill();
                let _ = c.wait();
            });
        }
        if let (Some(name), Ok(exe)) = (wanted, std::env::current_exe()) {
            let made = Command::new(exe).args([MOVING, &std::process::id().to_string(), &name]).creation_flags(DETACHED_PROCESS.0).spawn();
            self.moving = made.ok().map(|c| (name, c));
        }
    }
    pub fn wall_rests(&mut self) {
        if let Some((_, mut c)) = self.moving.take() {
            let _ = c.kill();
            let _ = c.wait();
        }
    }
    /// The picture of the desktop is another one now. If that was not us, ours is over.
    pub fn wall_changed(&self) {
        if self.st.cfg.wall.picture.is_empty() || tried() {
            return;
        }
        let (link, wish) = (self.link().clone(), WISH.load(Relaxed));
        util::thread("whose wallpaper", move || {
            let _one = ONE.lock();
            let theirs = util::monitors().first().is_some_and(|m| matches!(wallpaper::current(m.x + m.w / 2, m.y + m.h / 2), wallpaper::Picture::File(f) if !ours(&f) && !f.ends_with("TranscodedWallpaper") && !f.contains(OTHERS)));
            if theirs && WISH.load(Relaxed) == wish {
                link.send(Msg::WallGone);
            }
        });
    }
}

/// The window that holds the icons of the desktop, and the one between them and the picture.
fn behind_icons() -> Option<HWND> {
    unsafe {
        let look = || -> Option<HWND> {
            let desk = FindWindowW(w!("Progman"), None).ok()?;
            // Since Windows 11 24H2 it is inside that one.
            if let Ok(w) = FindWindowExW(Some(desk), None, w!("WorkerW"), None) {
                return Some(w);
            }
            let mut at = None;
            while let Ok(h) = FindWindowExW(None, at, w!("WorkerW"), None) {
                if FindWindowExW(Some(h), None, w!("SHELLDLL_DefView"), None).is_ok() {
                    return FindWindowExW(None, Some(h), w!("WorkerW"), None).ok();
                }
                at = Some(h);
            }
            None
        };
        look().or_else(|| {
            // Windows makes it when it fades from one picture to the next, and for whoever asks with this message.
            let desk = FindWindowW(w!("Progman"), None).ok()?;
            SendMessageTimeoutW(desk, 0x052C, WPARAM(0xD), LPARAM(1), SMTO_ABORTIFHUNG, 1000, None);
            look()
        })
    }
}

const CLASS: PCWSTR = w!("StyledWall");
unsafe extern "system" fn proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe { DefWindowProcW(h, m, w, l) }
}

/// One screen of it.
struct Moving {
    m: Monitor,
    show: isize,
    _target: DesktopWindowTarget,
    layers: Vec<Layer>,
    scene: &'static Scene,
}
impl Drop for Moving {
    fn drop(&mut self) {
        crate::win::destroy(self.show);
    }
}
impl Moving {
    fn new(gfx: &Rc<Gfx>, on: HWND, m: &Monitor, s: &'static Scene, still: bool) -> Result<Moving> {
        unsafe {
            let mut at = POINT { x: m.x, y: m.y };
            let _ = ScreenToClient(on, &mut at);
            let hi = GetModuleHandleW(None)?;
            let make = |ex| CreateWindowExW(ex, CLASS, w!(""), WS_CHILD | WS_DISABLED, at.x, at.y, m.w, m.h, Some(on), None, Some(hi.into()), None);
            let plain = WS_EX_NOREDIRECTIONBITMAP | WS_EX_NOACTIVATE | WS_EX_TRANSPARENT;
            let h = match make(plain | WS_EX_LAYERED) {
                Ok(h) => {
                    let _ = SetLayeredWindowAttributes(h, COLORREF(0), 255, LWA_ALPHA);
                    h
                }
                Err(_) => make(plain)?,
            };
            let build = || -> Result<(DesktopWindowTarget, Vec<Layer>)> {
                let k = &gfx.compositor;
                let target = k.cast::<ICompositorDesktopInterop>()?.CreateDesktopWindowTarget(h, false)?;
                let root = k.CreateContainerVisual()?;
                let (w, t) = (m.w as f32, m.h as f32);
                let mut layers = vec![];
                let mut add = |(pw, ph, px): (u32, u32, Vec<u8>), size: (f32, f32)| -> Result<()> {
                    let (l, b) = (gfx.layer()?, Bitmap::new(pw, ph, px));
                    l.paint(pw as f32, ph as f32, 1.0, |p| p.image(&b, p.area(), 0.0, 1.0))?;
                    l.stretch()?;
                    l.visual.SetSize(Vector2 { X: size.0, Y: size.1 })?;
                    l.visual.SetCenterPoint(Vector3 { X: size.0 / 2.0, Y: size.1 / 2.0, Z: 0.0 })?;
                    root.Children()?.InsertAtTop(&l.visual)?;
                    layers.push(l);
                    Ok(())
                };
                let size = (m.w as u32, m.h as u32);
                add((size.0, size.1, if still { s.still(size.0, size.1) } else { s.bottom(size.0, size.1) }), (w, t))?;
                for p in s.parts.iter().filter(|_| !still) {
                    add(p.picture(w, t), p.extent(w, t))?;
                }
                // It comes up over the picture that is there.
                let up = k.CreateScalarKeyFrameAnimation()?;
                up.InsertKeyFrame(0.0, 0.0)?;
                up.InsertKeyFrame(1.0, 1.0)?;
                up.SetDuration(Duration::from_millis(700).into())?;
                root.StartAnimation(h!("Opacity"), &up)?;
                target.SetRoot(&root)?;
                Ok((target, layers))
            };
            let (_target, layers) = build().inspect_err(|_: &Error| crate::win::destroy(id(h)))?;
            let _ = SetWindowPos(h, Some(HWND_TOP), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW);
            let all = Moving { m: m.clone(), show: id(h), _target, layers, scene: s };
            all.go(0.0, &Sound::NONE)?;
            Ok(all)
        }
    }
    fn go(&self, t: f32, s: &Sound) -> Result<()> {
        for (p, l) in self.scene.parts.iter().zip(&self.layers[1..]) {
            let at = p.heard(self.m.w as f32, self.m.h as f32, t, s);
            l.visual.SetOffset(Vector3 { X: at.x, Y: at.y, Z: 0.0 })?;
            l.visual.SetOpacity(at.much)?;
            if p.hears != Hears::Nothing {
                l.visual.SetScale(Vector3 { X: at.scale.0, Y: at.scale.1, Z: 1.0 })?;
                l.visual.SetRotationAngle(at.angle)?;
            }
        }
        Ok(())
    }
}

/// The process that moves it, until the one that started it ends.
pub fn run(pid: u32, name: &str) -> Result<()> {
    let still = name.ends_with(STILL);
    let Some(s) = scene::find(name.trim_end_matches([STILL, DEAF].map(|s| s.as_bytes()[0] as char))) else { return Ok(()) };
    let ear: Option<Arc<Ear>> = (s.sound() && !still && !name.ends_with(DEAF)).then(Ear::new);
    unsafe {
        let whose = OpenProcess(PROCESS_SYNCHRONIZE, false, pid)?;
        RoInitialize(RO_INIT_SINGLETHREADED)?;
        let _queue = CreateDispatcherQueueController(DispatcherQueueOptions { dwSize: size_of::<DispatcherQueueOptions>() as u32, threadType: DQTYPE_THREAD_CURRENT, apartmentType: DQTAT_COM_STA })?;
        let _ = SetPriorityClass(GetCurrentProcess(), BELOW_NORMAL_PRIORITY_CLASS);
        let hi = GetModuleHandleW(None)?;
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(proc), hInstance: hi.into(), lpszClassName: CLASS, ..Default::default() });
        let gfx = Gfx::new()?;
        let pace = Pace::new().ok();
        let mut all: Vec<Moving> = vec![];
        let mut looked: Option<Instant> = None;
        let (mut hidden, mut t, mut last) = (vec![], 0.0f32, Instant::now());
        // For tests: what it did in each second.
        let notes = (cfg!(debug_assertions) && tried()).then(|| util::data_dir().join(format!("wall-{}.txt", s.name)));
        let (mut drawn, mut beats, mut most, mut noted, mut was_age) = (0, 0, 0.0f32, Instant::now(), f32::MAX);
        loop {
            // The desktop may have been started again, and screens come and go.
            if looked.is_none_or(|l| l.elapsed() > Duration::from_millis(500)) {
                looked = Some(Instant::now());
                let screens = util::monitors();
                let fits = all.len() == screens.len() && all.iter().zip(&screens).all(|(a, m)| a.m == *m && wins::exists(a.show));
                if !fits {
                    all.clear();
                    t = 0.0;
                    if let Some(on) = behind_icons() {
                        all = screens.iter().filter_map(|m| Moving::new(&gfx, on, m, s, still).ok()).collect();
                    }
                    gfx.trim();
                    last = Instant::now();
                }
                hidden = wins::filled();
                if power::battery().is_some_and(|b| b.saver) {
                    hidden = all.iter().map(|a| a.m.id).collect();
                }
            }
            let seen: Vec<_> = all.iter().filter(|a| !hidden.contains(&a.m.id)).collect();
            let now = Instant::now();
            if !seen.is_empty() && !still {
                t = (t + (now - last).as_secs_f32().min(0.25) / LOOP).fract();
                let sound = ear.as_ref().map_or(Sound::NONE, |e| e.now());
                for a in &seen {
                    let _ = a.go(t, &sound);
                }
                if let Some(f) = &notes {
                    (drawn, beats, most) = (drawn + 1, beats + (sound.ages.iter().any(|a| *a < was_age && *a < 0.1)) as u32, most.max(sound.bands.iter().copied().fold(0.0, f32::max)));
                    if noted.elapsed() > Duration::from_secs(1) {
                        let old = std::fs::read_to_string(f).unwrap_or_default();
                        let _ = std::fs::write(f, format!("{old}drawn {drawn} hits {beats} most {most:.2} busy {}\n", ear.as_ref().is_some_and(|e| e.busy())));
                        (drawn, beats, most, noted) = (0, 0, 0.0, Instant::now());
                    }
                    was_age = sound.ages.iter().copied().fold(f32::MAX, f32::min);
                }
            }
            last = now;
            if let Some(e) = &ear {
                e.want(!seen.is_empty());
            }
            let quick = !seen.is_empty() && ear.as_ref().is_some_and(|e| e.busy());
            // A window inside the desktop shares its queue with Explorer. Waiting for messages too would end at once,
            // each time, because of those that are Explorer's.
            let ended = match &pace {
                Some(p) if quick => p.wait(QUICK, whose),
                _ => WaitForSingleObject(whose, if still { 500 } else if seen.is_empty() { 200 } else { FRAME }) == WAIT_OBJECT_0,
            };
            if ended {
                return Ok(());
            }
            let mut m = MSG::default();
            while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() {
                let _ = TranslateMessage(&m);
                DispatchMessageW(&m);
            }
        }
    }
}
