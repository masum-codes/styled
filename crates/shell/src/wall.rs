//! Our own wallpapers. The still picture is given to Windows like any other. What is seen is a window between that
//! picture and the icons of the desktop, in a small process of its own: whatever happens to it, the picture is left,
//! and the desktop never waits for the rest of Styled. A still one needs it too: programs for wallpapers draw over the
//! picture of Windows, and put back their own when it changes.
use crate::app::App;
use crate::jobs::{Link, Msg};
use std::os::windows::process::CommandExt;
use std::cell::RefCell;
use std::path::PathBuf;
use std::process::Command;
use std::rc::Rc;
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use styled_compose::{Bitmap, Gfx, Layer};
use styled_core::beat::Sound;
use styled_core::config::Wall;
use styled_core::scene::{self, Hears, Scene, LOOP};
use styled_platform::film::{self, Film, Gif, Kind};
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
use windows::UI::Composition::CompositionStretch;
use windows::UI::Composition::Desktop::DesktopWindowTarget;
use windows_numerics::{Vector2, Vector3};

pub const MOVING: &str = "--wall";
/// What is kept as the picture from before if that was a plain colour.
pub const NONE: &str = "-";
/// Behind the name of one that does not move.
const STILL: &str = "=";
/// Behind the name of one that is made for sound, but shall not hear it.
const DEAF: &str = "!";
/// Before the path of a file of the user, and before that of one that stands still. No path has it.
const FILE: &str = "file|";
const FILE_STILL: &str = "still|";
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

/// What was chosen: one of ours, or a file of the user.
#[derive(Clone)]
enum What {
    Scene(&'static Scene),
    Own(String),
}
impl PartialEq for What {
    fn eq(&self, o: &What) -> bool {
        match (self, o) {
            (What::Scene(a), What::Scene(b)) => a.name == b.name,
            (What::Own(a), What::Own(b)) => a == b,
            _ => false,
        }
    }
}
impl What {
    fn of(c: &Wall) -> Option<What> {
        c.own().map(|f| What::Own(f.into())).or_else(|| scene::find(&c.picture).map(What::Scene))
    }
    /// How the process that shows it is told.
    fn told(&self, c: &Wall) -> String {
        match self {
            What::Scene(s) => format!("{}{}", s.name, if !c.moves { STILL } else if s.sound() && !c.sound { DEAF } else { "" }),
            What::Own(f) => format!("{}{f}", if c.moves { FILE } else { FILE_STILL }),
        }
    }
    /// The name of the still picture without its size.
    fn name(&self) -> String {
        match self {
            What::Scene(s) => s.name.into(),
            What::Own(f) => {
                // Another picture may be there under the same name one day.
                let when = std::fs::metadata(f).and_then(|m| m.modified()).ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |d| d.as_secs());
                format!("{MINE}{:016x}", f.bytes().chain(when.to_le_bytes()).fold(0u64, |h, b| h.wrapping_mul(1_099_511_628_211).wrapping_add(b as u64 + 1)))
            }
        }
    }
    fn still(&self, w: u32, h: u32) -> Option<Pixels> {
        match self {
            What::Scene(s) => Some(Pixels { w, h, bgra: s.still(w, h) }),
            What::Own(f) => film::still(f, w, h).ok(),
        }
    }
}
const MINE: &str = "own-";

/// The file with the still picture, for a screen of that size.
fn file(s: &What, w: u32, h: u32) -> PathBuf {
    folder().join(format!("{}-{w}x{h}.png", s.name()))
}
/// It, painted. Anew each time, for a newer version may draw it differently.
fn painted(s: &What) -> Option<String> {
    let m = util::monitors().into_iter().next()?;
    let (w, h) = (m.w.max(1) as u32, m.h.max(1) as u32);
    let _ = std::fs::create_dir_all(folder());
    let file = file(s, w, h);
    let Some(p) = s.still(w, h) else {
        // The file is gone. What was painted of it is still there.
        return file.is_file().then(|| file.to_string_lossy().into_owned());
    };
    image::save_png(&file, &p).ok()?;
    Some(file.to_string_lossy().into_owned())
}
/// The picture that is seen, if it is one of ours. Windows may have been given back another one.
pub fn shown(c: &Wall) -> Option<String> {
    let (s, m) = (What::of(c)?, util::monitors().into_iter().next()?);
    let f = file(&s, m.w.max(1) as u32, m.h.max(1) as u32);
    f.is_file().then(|| f.to_string_lossy().into_owned())
}

/// A small one to choose from.
pub fn small(name: &str) -> Option<Pixels> {
    let (w, h) = (400, 225);
    scene::find(name).map(|s| Pixels { w, h, bgra: s.still(w, h) })
}

/// The same of a file of the user.
pub fn small_own(path: &str) -> Option<Pixels> {
    film::still(path, 400, 225).ok()
}
/// Let the user choose a file, and see whether Windows can show it.
pub fn choose(link: &Link, now: Option<String>) {
    let link = link.clone();
    util::thread("choose a wallpaper", move || {
        let Some(f) = crate::explorer::choose(now) else { return };
        link.send(Msg::WallChosen);
        let Some(f) = f else { return };
        // Not on that thread, which belongs to the window for choosing.
        util::thread("look at a wallpaper", move || {
            let good = film::still(&f, 64, 36).is_ok();
            link.send(Msg::WallOwn(good.then_some(f)));
        });
    });
}
/// Those painted of other files of the user are not needed any more.
fn tidy(but: &str) {
    for f in std::fs::read_dir(folder()).into_iter().flatten().flatten().map(|f| f.path()) {
        let mine = f.file_name().is_some_and(|n| n.to_string_lossy().starts_with(MINE));
        if mine && f != std::path::Path::new(but) {
            let _ = std::fs::remove_file(f);
        }
    }
}

/// The last wish. An older one that is still being painted is given up.
static WISH: AtomicU32 = AtomicU32::new(0);
static ONE: Mutex<()> = Mutex::new(());

/// Paint it and give it to Windows. `keep`: tell which picture was there.
fn put(link: &Link, s: What, keep: bool) {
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
        if let Some(f) = painted(&s).filter(|_| WISH.load(Relaxed) == wish) {
            wallpaper::set(&f);
            tidy(&f);
            link.send(Msg::WallThere);
        }
    });
}
/// The lock screen gets it too, or with `None` the one it had. `keep`: that one is still there and has to be kept.
fn lock(link: &Link, s: Option<What>, keep: bool) {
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
            Some(s) => painted(&s).is_some_and(|f| wallpaper::set_lock(&f).is_ok()),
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
    pub fn wall(&mut self, was: Option<&Wall>) {
        let now = self.st.cfg.wall.clone();
        if let Some(was) = was.filter(|w| (w.picture != now.picture || w.own() != now.own()) && !tried()) {
            match What::of(&now) {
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
            let on = |w: &Wall| What::of(w).filter(|_| w.lock);
            let (a, b) = (on(was), on(&self.st.cfg.wall));
            if a != b {
                lock(self.link(), b, a.is_none());
            }
        }
        let now = &self.st.cfg.wall;
        let wanted = What::of(now).map(|s| s.told(now));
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

/// For tests: a window to be in instead of the desktop.
fn practice() -> Option<HWND> {
    let h: isize = std::env::var("STYLED_WALL_IN").ok().filter(|_| cfg!(debug_assertions))?.parse().ok()?;
    Some(HWND(h as _))
}
fn place() -> Option<HWND> {
    practice().or_else(behind_icons)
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
    scene: Option<&'static Scene>,
}
/// What is shown on every screen.
enum Show {
    Scene(&'static Scene),
    /// Nothing moves.
    Still(What),
    Film(RefCell<Film>),
    Gif(RefCell<Gif>),
}
impl Show {
    fn of(told: &str) -> Option<Show> {
        if let Some(f) = told.strip_prefix(FILE_STILL) {
            return Some(Show::Still(What::Own(f.into())));
        }
        if let Some(f) = told.strip_prefix(FILE) {
            let moving = match film::kind(f)? {
                Kind::Film => Film::new(f).ok().map(|f| Show::Film(RefCell::new(f))),
                Kind::Gif => Gif::new(f).map(|g| Show::Gif(RefCell::new(g))),
                Kind::Picture => None,
            };
            return Some(moving.unwrap_or(Show::Still(What::Own(f.into()))));
        }
        let s = scene::find(told.trim_end_matches([STILL, DEAF].map(|s| s.as_bytes()[0] as char)))?;
        Some(if told.ends_with(STILL) { Show::Still(What::Scene(s)) } else { Show::Scene(s) })
    }
}
/// The picture a GIF is at.
fn draw_gif(l: &Layer, p: &Pixels) -> Result<()> {
    let (b, size) = (Bitmap::new(p.w, p.h, p.bgra.clone()), l.visual.Size()?);
    l.paint(p.w as f32, p.h as f32, 1.0, |t| t.image(&b, t.area(), 0.0, 1.0))?;
    l.visual.SetSize(size)
}
impl Drop for Moving {
    fn drop(&mut self) {
        crate::win::destroy(self.show);
    }
}
impl Moving {
    fn new(gfx: &Rc<Gfx>, on: HWND, m: &Monitor, show: &Show) -> Result<Moving> {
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
                match show {
                    Show::Still(what) => {
                        // Without the file, the picture that was painted of it is right behind.
                        if let Some(p) = what.still(size.0, size.1) {
                            add((p.w, p.h, p.bgra), (w, t))?;
                        }
                    }
                    Show::Scene(s) => {
                        add((size.0, size.1, s.bottom(size.0, size.1)), (w, t))?;
                        for p in s.parts {
                            add(p.picture(w, t), p.extent(w, t))?;
                        }
                    }
                    Show::Film(f) => {
                        let (v, b) = (k.CreateSpriteVisual()?, k.CreateSurfaceBrushWithSurface(&f.borrow().surface(k)?)?);
                        b.SetStretch(CompositionStretch::UniformToFill)?;
                        v.SetBrush(&b)?;
                        v.SetSize(Vector2 { X: w, Y: t })?;
                        root.Children()?.InsertAtTop(&v)?;
                    }
                    Show::Gif(g) => {
                        let (g, l) = (g.borrow(), gfx.layer()?);
                        let k = (w / g.now.w as f32).max(t / g.now.h as f32);
                        let (gw, gh) = (g.now.w as f32 * k, g.now.h as f32 * k);
                        l.paint(1.0, 1.0, 1.0, |_| {})?;
                        l.stretch()?;
                        l.visual.SetSize(Vector2 { X: gw, Y: gh })?;
                        l.visual.SetOffset(Vector3 { X: (w - gw) / 2.0, Y: (t - gh) / 2.0, Z: 0.0 })?;
                        draw_gif(&l, &g.now)?;
                        root.Children()?.InsertAtTop(&l.visual)?;
                        layers.push(l);
                    }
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
            let all = Moving { m: m.clone(), show: id(h), _target, layers, scene: if let Show::Scene(s) = show { Some(*s) } else { None } };
            all.go(0.0, &Sound::NONE)?;
            Ok(all)
        }
    }
    fn go(&self, t: f32, s: &Sound) -> Result<()> {
        let Some(scene) = self.scene else { return Ok(()) };
        for (p, l) in scene.parts.iter().zip(&self.layers[1..]) {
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
    let ear: Option<Arc<Ear>> = scene::find(name).filter(|s| s.sound()).map(|_| Ear::new());
    unsafe {
        let whose = OpenProcess(PROCESS_SYNCHRONIZE, false, pid)?;
        RoInitialize(RO_INIT_SINGLETHREADED)?;
        let _queue = CreateDispatcherQueueController(DispatcherQueueOptions { dwSize: size_of::<DispatcherQueueOptions>() as u32, threadType: DQTYPE_THREAD_CURRENT, apartmentType: DQTAT_COM_STA })?;
        let _ = SetPriorityClass(GetCurrentProcess(), BELOW_NORMAL_PRIORITY_CLASS);
        let hi = GetModuleHandleW(None)?;
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(proc), hInstance: hi.into(), lpszClassName: CLASS, ..Default::default() });
        let gfx = Gfx::new()?;
        let Some(show) = Show::of(name) else { return Ok(()) };
        let still = matches!(show, Show::Still(_));
        let pace = Pace::new().ok();
        let mut all: Vec<Moving> = vec![];
        let mut looked: Option<Instant> = None;
        let (mut hidden, mut t, mut last) = (vec![], 0.0f32, Instant::now());
        // For tests: what it did in each second.
        let notes = (cfg!(debug_assertions) && tried()).then(|| util::data_dir().join(format!("wall-{}.txt", scene::find(name).map_or("own", |s| s.name))));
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
                    if let Some(on) = place() {
                        all = screens.iter().filter_map(|m| Moving::new(&gfx, on, m, &show).ok()).collect();
                    }
                    gfx.trim();
                    last = Instant::now();
                }
                hidden = if practice().is_some() { vec![] } else { wins::filled() };
                if power::battery().is_some_and(|b| b.saver) {
                    hidden = all.iter().map(|a| a.m.id).collect();
                }
            }
            let seen: Vec<_> = all.iter().filter(|a| !hidden.contains(&a.m.id)).collect();
            let now = Instant::now();
            if let Show::Film(f) = &show {
                let mut f = f.borrow_mut();
                f.play(!seen.is_empty());
                let most = |g: fn(&Monitor) -> i32| all.iter().map(|a| g(&a.m)).max().unwrap_or(1) as f32;
                f.look(most(|m| m.w), most(|m| m.h));
            }
            if let (Show::Gif(g), false) = (&show, seen.is_empty()) {
                if g.borrow_mut().step() {
                    for l in seen.iter().flat_map(|a| &a.layers) {
                        let _ = draw_gif(l, &g.borrow().now);
                    }
                }
            }
            if !seen.is_empty() && matches!(show, Show::Scene(_)) {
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
                _ => {
                    let wait = match &show {
                        _ if still => 500,
                        _ if seen.is_empty() => 200,
                        // It moves by itself.
                        Show::Film(_) => 200,
                        Show::Gif(g) => g.borrow().wait().as_millis().clamp(1, 500) as u32,
                        _ => FRAME,
                    };
                    WaitForSingleObject(whose, wait) == WAIT_OBJECT_0
                }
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
