//! The file explorer: windows like those of other programs, each in a process of its own, painted like the bar.
//! The window with the properties of files is one of them too.
use crate::jobs::{self, Link, Loader, Msg};
use crate::layout;
use crate::state::*;
use crate::surface::{Cx, Place, Surface};
use crate::ui::{g, Ctx, Role};
use crate::views::files::{self as view, Look, HOME};
use crate::views::{self, props, topic};
use serde::{Deserialize, Serialize};
use styled_compose::painter::Bitmap;
use styled_compose::parts::{Frame, Lens};
use styled_compose::{Backdrop, Gfx, GlassStyle, Layer};
use styled_core::color::{Color, Palette};
use styled_core::config::{Config, MotionSpeed, MotionStyle, Theme};
use styled_core::edit::{Move, TextBox};
use styled_core::i18n::tr;
use styled_core::{rect, store, Rect};
use styled_motion::{Motion, Speed, Style};
use styled_platform::context::{self, Answer, Click, Entry};
use styled_platform::folder::{self, same, Item, Job, Props, Sort, Watch, BIN};
use styled_platform::util::{self, hwnd, id, Monitor};
use styled_platform::drives::{self, Drive};
use styled_platform::asked;
use styled_platform::caught::{self, Shown};
use styled_platform::going::{self, Answer as Verdict, Going, Wish};
use styled_platform::{clipboard, compat};
use std::cell::{Cell, RefCell};
use std::collections::{BTreeSet, HashMap, HashSet};
use std::rc::Rc;
use std::sync::atomic::{AtomicU32, Ordering::SeqCst};
use std::sync::mpsc::Receiver;
use std::sync::Arc;
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Ole::*;
use windows::Win32::System::SystemServices::{MK_CONTROL, MK_RBUTTON, MODIFIERKEYS_FLAGS};
use windows::Win32::System::WinRT::Composition::ICompositorDesktopInterop;
use windows::Win32::System::WinRT::*;
use windows::Win32::UI::HiDpi::{GetDpiForWindow, GetSystemMetricsForDpi};
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::Shell::PropertiesSystem::{IPropertyStore, SHGetPropertyStoreForWindow};
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::UI::Composition::Desktop::DesktopWindowTarget;
use windows::UI::Composition::{ContainerVisual, Visual};

pub const FILES: &str = "--files";
pub const PROPS: &str = "--properties";
pub const PIN: &str = "--pin";
/// Only to choose a picture or a video, which it writes to its output.
pub const CHOOSE: &str = "--choose";
/// Several files at once.
const MANY: &str = "many";
pub const GOING: &str = "--going";
const CLASS: PCWSTR = w!("StyledFiles");
/// Of files on their way: not closed with the others. As long as the other name, see `early`.
const WAY: PCWSTR = w!("StyledGoing");
/// Windows' own way of saying that something is to be chosen in its folder.
const SELECT: &str = "/select,";
/// Whether the window of files on their way shows the speed.
const UNFOLDED: &str = "going.json";
const POP: PCWSTR = w!("StyledFilesMenu");
/// Something that must not be done while this window is looking at itself.
const LATER: u32 = WM_APP + 3;

/// What threads tell the window.
pub enum Said {
    Listed(u32, std::result::Result<Vec<Item>, String>, Vec<(usize, String)>, Vec<(String, String)>),
    Found(u32, Vec<Item>, bool),
    /// The folder a search is in.
    Looking(u32, String),
    Pins(Vec<(String, String)>),
    Drives(Vec<Drive>),
    Devices(Vec<Drive>),
    Changed,
    /// Something was done; what went wrong, and what to choose now.
    Done(Option<String>, Vec<String>),
    Text(String, String),
    Props(Box<Option<Props>>),
    Weight((u64, u64, u64), bool),
    Signed(Option<(String, bool)>),
    Written(std::result::Result<Vec<String>, String>, bool),
    /// How much is in a folder; nothing when all are known.
    Heavy(u32, Option<(String, Option<u64>)>),
    /// Files on their way; nothing when no more will be told.
    Going(Option<Going>),
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
struct Kept {
    list: bool,
    sort: Sort,
    down: bool,
    at: Option<(i32, i32, i32, i32)>,
    maxed: bool,
    /// Whether hidden files are shown; as in Windows until one says so.
    secret: Option<bool>,
}
impl Default for Kept {
    fn default() -> Self {
        Kept { list: false, sort: Sort::Name, down: false, at: None, maxed: false, secret: None }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum On {
    Page,
    Bar,
    Look,
}
#[derive(Clone, Copy, Debug, PartialEq)]
enum Tick {
    Search,
    Busy,
    Config,
    Note,
    Part,
    Menu,
    Refresh,
    Drives,
    /// Phones take a while to say who they are.
    Devices,
    /// The bar moves on.
    Flow,
    /// The window grows or shrinks.
    Grow,
    End,
}
enum Later {
    Drag(Vec<String>),
    Close,
}
/// The left button is down.
enum Down {
    Spot(On, Place),
    /// On a file: it may be dragged, or chosen alone when it is let go.
    File(usize, (f32, f32), bool),
    Band((f32, f32), BTreeSet<usize>),
    Bar(f32),
    Text(Field),
}
/// Something new is about to appear in the folder.
struct Expect {
    before: HashSet<String>,
    until: Instant,
    name: bool,
}
struct Pop {
    main: Surface,
    sub: Option<Surface>,
    m: Monitor,
    ctx: Ctx,
    scale: f32,
    hover: Option<(bool, Place)>,
    focus: Option<(bool, Place)>,
}

struct Win {
    h: isize,
    pop: isize,
    files: bool,
    /// It shows files on their way.
    going: bool,
    gfx: Rc<Gfx>,
    generation: u64,
    st: State,
    motion: Motion,
    link: Link,
    rx: Receiver<Msg>,
    loader: Loader,
    scale: f32,
    px: (i32, i32),
    _targets: (DesktopWindowTarget, DesktopWindowTarget),
    root: ContainerVisual,
    pop_root: ContainerVisual,
    style: Rc<GlassStyle>,
    wall: Option<Layer>,
    walls: HashMap<isize, Rc<Bitmap>>,
    lens: Lens,
    page: Option<Surface>,
    bar: Option<Surface>,
    look: Option<Surface>,
    note: Option<(String, Surface)>,
    old: Vec<(Surface, bool, Instant)>,
    menu: Option<Pop>,
    /// What the menu is about: the files, or the place it was asked for.
    about: Vec<String>,
    place: Option<String>,
    /// The menu is the one for the view.
    looks: bool,
    dirty: u32,
    hover: Option<(On, Place)>,
    down: Option<Down>,
    band: Option<Frame>,
    /// Where the right button went down among the files. It draws the frame too, and from anywhere.
    pull: Option<(f32, f32)>,
    timers: Vec<(Tick, Instant)>,
    history: Vec<(String, f32)>,
    step: usize,
    /// Where to go once it is known what is there: whether it is a step in the history, and which way it slides.
    heading: Option<(String, Option<usize>, f32)>,
    select: Vec<String>,
    expect: Option<Expect>,
    watch: Watch,
    serial: Arc<AtomicU32>,
    /// Which count of the folders is wanted, and what is counted in it.
    counts: Arc<AtomicU32>,
    counted: HashMap<String, i64>,
    typed: (String, Instant),
    click: Option<(usize, Instant)>,
    kept: Kept,
    config: Option<std::time::SystemTime>,
    later: Vec<Later>,
    high: u16,
    closes: bool,
    /// The file that was chosen, where it is open for that.
    given: Vec<String>,
}

thread_local! {
    static ME: RefCell<Option<Box<Win>>> = const { RefCell::new(None) };
    static BEAM: Cell<bool> = const { Cell::new(false) };
    static WATCHED: Cell<isize> = const { Cell::new(0) };
}
/// Do something with the window, then paint what is different. `None` while it is busy with itself.
fn with<R>(f: impl FnOnce(&mut Win) -> R) -> Option<R> {
    ME.with(|m| {
        let mut m = m.try_borrow_mut().ok()?;
        let w = m.as_mut()?;
        let r = f(w);
        w.settle();
        Some(r)
    })
}
fn look_at<R>(f: impl FnOnce(&Win) -> R) -> Option<R> {
    ME.with(|m| m.try_borrow().ok()?.as_ref().map(|w| f(w)))
}

fn exe() -> std::path::PathBuf {
    std::env::current_exe().unwrap_or_default()
}
fn start(option: &str, args: &[String]) -> bool {
    util::earn_foreground();
    std::process::Command::new(exe()).arg(option).args(args).spawn().is_ok_and(|c| unsafe { AllowSetForegroundWindow(c.id()) }.is_ok() || c.id() > 0)
}
/// Open a folder, or the folder of a file with that file chosen. Without a path it begins at home.
pub fn open(path: Option<&str>) -> bool {
    start(FILES, &path.map(|p| vec![p.to_string()]).unwrap_or_default())
}
/// Let the user choose a picture or a video. Waits for it. `now`: the one chosen before, which is where it begins.
/// Nothing where a window for it is open already: that one comes to the front.
pub fn choose(now: Option<String>) -> Option<Option<String>> {
    use std::io::BufRead;
    /// The window for it that is open.
    static AT: AtomicU32 = AtomicU32::new(0);
    if !ours() {
        return Some(crate::pick::wall());
    }
    use styled_platform::film::{FILMS, PICTURES};
    let kinds: Vec<_> = PICTURES.iter().chain(&["gif"]).chain(&FILMS).copied().collect();
    let open = AT.load(SeqCst);
    if open != 0 {
        to_front(open);
        return None;
    }
    let first = match now.filter(|p| std::path::Path::new(p).is_file()) {
        Some(p) => format!("{SELECT}{p}"),
        None => folder::known_folder(&FOLDERID_Pictures).unwrap_or_default(),
    };
    util::earn_foreground();
    let Ok(mut c) = std::process::Command::new(exe()).arg(CHOOSE).arg(first).arg(kinds.join(";")).stdout(std::process::Stdio::piped()).spawn() else { return Some(None) };
    AT.store(c.id(), SeqCst);
    let _ = unsafe { AllowSetForegroundWindow(c.id()) };
    let mut s = String::new();
    if let Some(o) = c.stdout.take() {
        let _ = std::io::BufReader::new(o).read_line(&mut s);
    }
    AT.store(0, SeqCst);
    Some(Some(s.trim_end().to_string()).filter(|s| !s.is_empty()))
}
/// A picture, first where the last one was. Waits for it.
pub fn choose_picture(last: Option<String>) -> Option<String> {
    use styled_platform::film::PICTURES;
    let first = match last.filter(|p| std::path::Path::new(p).is_file()) {
        Some(p) => format!("{SELECT}{p}"),
        None => folder::known_folder(&FOLDERID_Pictures).unwrap_or_default(),
    };
    choose_at(&first, &PICTURES.join(";"))
}
/// Let the user choose one file of these kinds. Waits for it.
pub fn choose_one(kinds: &str) -> Option<String> {
    choose_at(&folder::known_folder(&FOLDERID_Downloads).unwrap_or_default(), kinds)
}
fn choose_at(first: &str, kinds: &str) -> Option<String> {
    util::earn_foreground();
    let o = std::process::Command::new(exe()).args([CHOOSE, first, kinds]).stdout(std::process::Stdio::piped()).spawn().ok()?;
    let _ = unsafe { AllowSetForegroundWindow(o.id()) };
    let o = o.wait_with_output().ok()?;
    String::from_utf8_lossy(&o.stdout).lines().next().map(str::to_string).filter(|s| !s.is_empty())
}
/// Another program lets the user choose a file in a window of Windows: ask in ours, and tell that one.
pub fn asked(h: isize) {
    folder::apart("asked", move || {
        if let Some(a) = ours().then(|| asked::look(h)).flatten() {
            let pictures = !a.kinds.is_empty() && a.kinds.iter().any(|k| k == "jpg" || k == "png");
            let first = a.at.clone().or_else(|| folder::known_folder(if pictures { &FOLDERID_Pictures } else { &FOLDERID_Downloads })).unwrap_or_default();
            util::earn_foreground();
            // It gives the answer itself, so that nobody waits for ever should we end in the meantime.
            let c = std::process::Command::new(exe()).args([CHOOSE, &first, &a.kinds.join(";"), if a.many { MANY } else { "" }, &h.to_string()]).spawn();
            if let Ok(mut c) = c {
                let _ = unsafe { AllowSetForegroundWindow(c.id()) };
                while matches!(c.try_wait(), Ok(None)) {
                    std::thread::sleep(Duration::from_millis(120));
                    unsafe {
                        if !IsWindow(Some(hwnd(h))).as_bool() {
                            // The program is gone, and with it the question.
                            let _ = c.kill();
                        } else if GetForegroundWindow() == hwnd(h) {
                            // A click on the program brings what it waits for to the front, and that cannot be seen.
                            to_front(c.id());
                        }
                    }
                }
            }
        }
        caught::asked(h);
    });
}
fn to_front(pid: u32) {
    unsafe {
        let mut h = HWND::default();
        while let Ok(n) = FindWindowExW(None, Some(h).filter(|h| !h.is_invalid()), CLASS, None) {
            let mut p = 0;
            GetWindowThreadProcessId(n, Some(&mut p));
            if p == pid {
                if IsIconic(n).as_bool() {
                    let _ = ShowWindow(n, SW_RESTORE);
                }
                let _ = SetForegroundWindow(n);
            }
            h = n;
        }
    }
}
/// What is known about how much is in them.
fn weighted(v: &mut [Item], sizes: &HashMap<String, (Option<u64>, i64)>) {
    for e in v.iter_mut().filter(|e| e.folder) {
        e.size = sizes.get(&e.path).and_then(|s| s.0).unwrap_or(0);
    }
}
/// Show something chosen in the folder it is in.
pub fn show(path: &str) -> bool {
    open(Some(&format!("{SELECT}{path}")))
}
pub fn ours() -> bool {
    Config::load(&crate::app::file("config.toml")).general.files
}
/// The same, unless Windows' own explorer is wanted.
pub fn reveal(path: &str) -> bool {
    ours() && show(path)
}
/// Another program has opened a window of Windows' explorer: show the same in ours.
pub fn instead(h: isize) {
    folder::apart("instead", move || {
        let done = match caught::look(h).filter(|_| ours()) {
            Some(Shown::Home) => open(None),
            Some(Shown::Folder(p)) => open(Some(&p)),
            Some(Shown::Chosen(p)) => show(&p),
            None => false,
        };
        if done {
            caught::close(h);
        } else {
            caught::leave(h);
        }
    });
}
/// The window that shows files on their way.
pub fn show_going() -> std::process::Command {
    util::earn_foreground();
    let mut c = std::process::Command::new(exe());
    c.arg(GOING);
    c
}
/// Our window with the properties, unless Windows' own is wanted.
pub fn show_props(paths: &[String]) -> bool {
    ours() && start(PROPS, paths)
}
/// Close all of these windows, wherever they run.
pub fn close_all() {
    unsafe {
        let mut h = HWND::default();
        while let Ok(n) = FindWindowExW(None, Some(h).filter(|h| !h.is_invalid()), CLASS, None) {
            let _ = PostMessageW(Some(n), WM_CLOSE, WPARAM(0), LPARAM(0));
            h = n;
        }
    }
}

pub fn run(paths: Vec<String>, kind: &str) -> Result<()> {
    let files = kind == FILES || kind == CHOOSE;
    unsafe {
        RoInitialize(RO_INIT_SINGLETHREADED)?;
        let _queue = CreateDispatcherQueueController(DispatcherQueueOptions { dwSize: size_of::<DispatcherQueueOptions>() as u32, threadType: DQTYPE_THREAD_CURRENT, apartmentType: DQTAT_COM_STA })?;
        OleInitialize(None)?;
        let hi = GetModuleHandleW(None)?;
        for (name, icon) in [(CLASS, true), (WAY, true), (POP, false)] {
            let mut big = HICON::default();
            if icon {
                let _ = ExtractIconExW(w!("explorer.exe"), 0, Some(&mut big), None, 1);
            }
            let wc = WNDCLASSW { lpfnWndProc: Some(proc), hInstance: hi.into(), lpszClassName: name, hIcon: big, hCursor: LoadCursorW(None, IDC_ARROW)?, ..Default::default() };
            RegisterClassW(&wc);
        }
        // For choosing: where to begin, the kinds, whether several, and the window that wants to know.
        let more: Vec<String> = if kind == CHOOSE { paths.iter().skip(1).cloned().collect() } else { vec![] };
        let asks: Option<isize> = more.get(2).and_then(|h| h.parse().ok());
        let mut win = Win::new(paths, files, kind == GOING)?;
        if kind == CHOOSE {
            let of = |i: usize| more.get(i).map_or("", |s| s.as_str());
            (win.st.files.choosing, win.st.files.many) = (true, of(1) == MANY);
            win.st.files.kinds = of(0).split(';').filter(|k| !k.is_empty()).map(str::to_string).collect();
        }
        let h = win.h;
        let maxed = win.kept.maxed && files;
        ME.with(|m| *m.borrow_mut() = Some(Box::new(win)));
        with(|w| w.begin());
        let t: IDropTarget = Target { win: h, inner: RefCell::new(None), data: RefCell::new(None), helper: CoCreateInstance(&CLSID_DragDropHelper, None, CLSCTX_INPROC_SERVER).ok() }.into();
        if files {
            let _ = RegisterDragDrop(hwnd(h), &t);
        }
        let _ = ShowWindow(hwnd(h), if maxed { SW_SHOWMAXIMIZED } else { SW_SHOWNORMAL });
        let _ = SetForegroundWindow(hwnd(h));
        let mut m = MSG::default();
        while GetMessageW(&mut m, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&m);
            DispatchMessageW(&m);
        }
        let win = ME.with(|m| m.borrow_mut().take());
        if kind == CHOOSE {
            let given = win.map(|w| w.given).unwrap_or_default();
            if let Some(h) = asks {
                let _ = AllowSetForegroundWindow(ASFW_ANY);
                if !asked::answer(h, &given) && IsWindow(Some(hwnd(h))).as_bool() {
                    caught::leave(h);
                }
            } else {
                // Always a line, also when nothing was chosen: somebody waits for it.
                use std::io::Write;
                let mut out = std::io::stdout();
                let _ = writeln!(out, "{}", given.first().map_or("", |s| s.as_str()));
                let _ = out.flush();
            }
        }
        context::stop();
        // Files may still be on their way, and Windows' own windows may be open.
        while folder::busy() || folder::has_windows(&[]) {
            MsgWaitForMultipleObjects(None, false, 300, QS_ALLINPUT);
            while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() {
                let _ = TranslateMessage(&m);
                DispatchMessageW(&m);
            }
        }
        std::process::exit(0)
    }
}

fn frame_of(h: HWND) -> i32 {
    unsafe {
        let d = GetDpiForWindow(h);
        GetSystemMetricsForDpi(SM_CYSIZEFRAME, d) + GetSystemMetricsForDpi(SM_CXPADDEDBORDER, d)
    }
}
fn point(l: LPARAM) -> (i32, i32) {
    ((l.0 & 0xffff) as i16 as i32, (l.0 >> 16 & 0xffff) as i16 as i32)
}
fn into_client(h: HWND, (x, y): (i32, i32)) -> (i32, i32) {
    let mut p = POINT { x, y };
    unsafe {
        let _ = ScreenToClient(h, &mut p);
    }
    (p.x, p.y)
}

unsafe extern "system" fn proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe {
        let Some((main, files)) = look_at(|x| (x.h == id(h), x.files)) else {
            // Being made, or busy with itself.
            return early(h, m, w, l);
        };
        let zero = LRESULT(0);
        let (x, y) = point(l);
        match m {
            WM_NCHITTEST if main => {
                let d = DefWindowProcW(h, m, w, l);
                if d.0 as u32 != HTCLIENT {
                    return if files || d.0 as u32 == HTNOWHERE { d } else { LRESULT(HTBORDER as isize) };
                }
                let (x, y) = into_client(h, (x, y));
                let mut r = RECT::default();
                let _ = GetClientRect(h, &mut r);
                let edge = frame_of(h) * 3 / 4;
                if files && y < edge && !IsZoomed(h).as_bool() {
                    return LRESULT(if x < edge * 2 { HTTOPLEFT } else if x > r.right - edge * 2 { HTTOPRIGHT } else { HTTOP } as isize);
                }
                return LRESULT(look_at(|w| w.zone(x, y)).unwrap_or(HTCLIENT) as isize);
            }
            WM_NCMOUSEMOVE | WM_NCLBUTTONDOWN | WM_NCLBUTTONUP | WM_NCLBUTTONDBLCLK if main && w.0 as u32 == HTMAXBUTTON => {
                let (x, y) = into_client(h, (x, y));
                if m == WM_NCMOUSEMOVE {
                    let mut t = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE | TME_NONCLIENT, hwndTrack: h, dwHoverTime: 0 };
                    let _ = TrackMouseEvent(&mut t);
                    with(|w| w.moved(x, y));
                } else if m == WM_NCLBUTTONUP {
                    with(|w| w.release(x, y));
                } else {
                    with(|w| w.press(x, y));
                }
                return zero;
            }
            // WM_NCMOUSELEAVE
            0x02A2 if main => {
                with(|w| w.left());
            }
            WM_MOUSEMOVE => {
                if WATCHED.replace(id(h)) != id(h) {
                    let mut t = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: h, dwHoverTime: 0 };
                    let _ = TrackMouseEvent(&mut t);
                }
                with(|w| if main { w.moved(x, y) } else { w.menu_moved(x, y) });
                return zero;
            }
            // WM_MOUSELEAVE
            0x02A3 => {
                WATCHED.set(0);
                if main {
                    with(|w| w.left());
                }
                return zero;
            }
            WM_LBUTTONDOWN if main => {
                SetCapture(h);
                with(|w| w.press(x, y));
                return zero;
            }
            WM_LBUTTONUP if main => {
                with(|w| w.release(x, y));
                let _ = ReleaseCapture();
                return zero;
            }
            WM_CAPTURECHANGED if main => {
                with(|w| w.lost());
                return zero;
            }
            WM_RBUTTONDOWN if main => {
                if with(|w| w.right_down(x, y)) == Some(true) {
                    SetCapture(h);
                }
                return zero;
            }
            WM_RBUTTONUP if main => {
                with(|w| w.right_up(x, y));
                let _ = ReleaseCapture();
                return zero;
            }
            WM_LBUTTONDOWN | WM_RBUTTONDOWN | WM_MBUTTONDOWN if !main => {
                with(|w| w.menu_press(x, y));
                return zero;
            }
            WM_LBUTTONUP if !main => {
                with(|w| w.menu_release(x, y));
                return zero;
            }
            WM_MBUTTONUP if main => {
                with(|w| w.middle(x, y));
                return zero;
            }
            WM_XBUTTONUP if main => {
                let by = if w.0 >> 16 == 1 { -1 } else { 1 };
                with(|x| x.act(FileAct::Step(by)));
                return LRESULT(1);
            }
            WM_MOUSEWHEEL if main => {
                let by = -((w.0 >> 16) as i16 as f32) / 120.0 * 110.0;
                with(|w| w.wheel(by));
                return zero;
            }
            WM_SETCURSOR if (l.0 & 0xffff) as u32 == HTCLIENT => {
                if let Ok(c) = LoadCursorW(None, if main && BEAM.get() { IDC_IBEAM } else { IDC_ARROW }) {
                    SetCursor(Some(c));
                }
                return LRESULT(1);
            }
            WM_MOUSEACTIVATE if !main => return LRESULT(MA_NOACTIVATE as isize),
            WM_KEYDOWN | WM_SYSKEYDOWN if main => {
                let k = w.0 as u16;
                if with(|w| w.key(VIRTUAL_KEY(k))) == Some(true) {
                    return zero;
                }
            }
            WM_CHAR if main => {
                with(|x| x.char(w.0 as u16));
                return zero;
            }
            // Alt with a letter would only ring.
            WM_SYSCHAR if main && w.0 != 0x20 => return zero,
            WM_ACTIVATE if main => {
                let on = w.0 & 0xffff != WA_INACTIVE as usize;
                with(|w| w.active(on));
                return DefWindowProcW(h, m, w, l);
            }
            WM_GETMINMAXINFO if main => {
                if let Some(s) = look_at(|w| w.scale) {
                    let i = &mut *(l.0 as *mut MINMAXINFO);
                    let f = frame_of(h);
                    if files {
                        i.ptMinTrackSize = POINT { x: (560.0 * s) as i32 + 2 * f, y: (380.0 * s) as i32 + f };
                    }
                }
                return zero;
            }
            WM_SIZE if main => {
                with(|w| w.sized());
                return zero;
            }
            WM_DPICHANGED if main => {
                let (r, dpi) = (&*(l.0 as *const RECT), (w.0 & 0xffff) as f32 / 96.0);
                let _ = SetWindowPos(h, None, r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_NOZORDER | SWP_NOACTIVATE);
                with(|w| w.rescale(dpi));
                return zero;
            }
            WM_DEVICECHANGE if main => {
                with(|w| w.plugged());
            }
            WM_SETTINGCHANGE | WM_DWMCOLORIZATIONCOLORCHANGED if main => {
                with(|w| w.relook());
            }
            _ if main && m == crate::win::look_message() && m != 0 => {
                with(|w| w.reread());
                return zero;
            }
            WM_TIMER => {
                with(|w| w.time());
                return zero;
            }
            crate::win::WAKE => {
                with(|w| w.hear());
                return zero;
            }
            LATER => {
                let v = ME.with(|m| m.try_borrow_mut().ok().and_then(|mut m| m.as_mut().map(|w| std::mem::take(&mut w.later)))).unwrap_or_default();
                for a in v {
                    match a {
                        Later::Drag(p) => {
                            let _ = folder::drag(id(h), &p);
                            with(|w| w.lost());
                        }
                        Later::Close => {
                            let _ = DestroyWindow(h);
                        }
                    }
                }
                return zero;
            }
            WM_CLOSE if main => {
                with(|w| {
                    w.stop();
                    w.keep()
                });
                let _ = DestroyWindow(h);
                return zero;
            }
            WM_DESTROY if main => {
                let _ = RevokeDragDrop(h);
                PostQuitMessage(0);
                return zero;
            }
            _ => {}
        }
        early(h, m, w, l)
    }
}
/// What must be right even while the window is not there yet.
unsafe fn early(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe {
        let mut name = [0u16; 32];
        let main = GetClassNameW(h, &mut name) == 11;
        match m {
            WM_NCCALCSIZE if w.0 != 0 && main => {
                let p = &mut *(l.0 as *mut NCCALCSIZE_PARAMS);
                let top = p.rgrc[0].top;
                DefWindowProcW(h, m, w, l);
                // The sides stay with Windows, for its shadow and for resizing; there is no title bar.
                p.rgrc[0].top = top + if IsZoomed(h).as_bool() { frame_of(h) } else { 0 };
                LRESULT(0)
            }
            WM_ERASEBKGND => LRESULT(1),
            // Without this it would paint a title bar now and then.
            WM_NCACTIVATE if main => DefWindowProcW(h, m, w, LPARAM(-1)),
            _ => DefWindowProcW(h, m, w, l),
        }
    }
}

fn message(e: &Error) -> Option<String> {
    // Whoever cancels knows that nothing was done.
    const CANCELLED: [u32; 3] = [0x8007_04C7, 0x8027_0000, 0x8000_4004];
    (!CANCELLED.contains(&(e.code().0 as u32))).then(|| e.message()).filter(|m| !m.is_empty())
}

impl Win {
    fn new(paths: Vec<String>, files: bool, going: bool) -> Result<Win> {
        unsafe {
            let hi = GetModuleHandleW(None)?;
            let cfg = Config::load(&crate::app::file("config.toml"));
            crate::speak(&cfg);
            let kept: Kept = store::load(&crate::app::file("files.json"));
            let (cx, cy) = util::cursor();
            let all = util::monitors();
            let here = util::monitor_at(cx, cy);
            let m = all.iter().find(|m| m.id == here).or(all.first()).cloned().ok_or_else(|| Error::from(E_FAIL))?;
            let mut info = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
            let _ = GetMonitorInfoW(HMONITOR(m.id as _), &mut info);
            let k = m.scale * cfg.general.size.factor();
            let work = info.rcWork;
            let class = if going { WAY } else { CLASS };
            let want = if files { (1020.0, 660.0) } else if going { views::going::size(&views::going::Show::new(store::load(&crate::app::file(UNFOLDED)))) } else { props::SIZE };
            let edge = (8.0 * m.scale) as i32;
            let (mut w, mut hh) = (((want.0 * k) as i32 + 2 * edge).min(work.right - work.left), ((want.1 * k) as i32 + edge).min(work.bottom - work.top));
            let (mut x, mut y) = (work.left + (work.right - work.left - w) / 2, work.top + (work.bottom - work.top - hh) / 2);
            if let Some((a, b, c, d)) = kept.at.filter(|_| files) {
                // Where the last one was, if that is on a screen still.
                if all.iter().any(|m| a + c / 2 > m.x && a + c / 2 < m.x + m.w && b + 20 > m.y && b + 20 < m.y + m.h) {
                    (x, y, w, hh) = (a, b, c, d);
                }
            }
            // Beside another one, not exactly over it.
            while let Ok(o) = FindWindowExW(None, None, class, None) {
                let mut n = 0;
                let mut next = o;
                loop {
                    let mut r = RECT::default();
                    let _ = GetWindowRect(next, &mut r);
                    if (r.left - x).abs() < 12 && (r.top - y).abs() < 12 {
                        (x, y, n) = (x + (28.0 * k) as i32, y + (28.0 * k) as i32, n + 1);
                    }
                    match FindWindowExW(None, Some(next), class, None) {
                        Ok(o) => next = o,
                        Err(_) => break,
                    }
                }
                if n == 0 || x + w / 2 > work.right || y + hh / 2 > work.bottom {
                    break;
                }
            }
            let style = WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_THICKFRAME | WS_MINIMIZEBOX | if files { WS_MAXIMIZEBOX } else { WINDOW_STYLE(0) };
            let h = CreateWindowExW(WS_EX_NOREDIRECTIONBITMAP, class, &HSTRING::from(tr("Files")), style, x, y, w, hh, None, None, Some(hi.into()), None)?;
            let pop = CreateWindowExW(WS_EX_NOREDIRECTIONBITMAP | WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE, POP, w!(""), WS_POPUP, 0, 0, 1, 1, Some(h), None, Some(hi.into()), None)?;
            // Only now the title bar goes: the first size is given without a question.
            let _ = SetWindowPos(h, None, 0, 0, 0, 0, SWP_FRAMECHANGED | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE);
            let on = BOOL(1);
            for h in [h, pop] {
                let _ = DwmSetWindowAttribute(h, DWMWA_USE_HOSTBACKDROPBRUSH, &on as *const _ as _, 4);
            }
            let none = 0xFFFF_FFFEu32;
            let _ = DwmSetWindowAttribute(h, DWMWA_BORDER_COLOR, &none as *const _ as _, 4);
            // The bar knows by this which icon it belongs to.
            if let Ok(s) = SHGetPropertyStoreForWindow::<IPropertyStore>(h) {
                let v = windows::Win32::System::Com::StructuredStorage::PROPVARIANT::from(styled_core::tasks::EXPLORER);
                let _ = s.SetValue(&windows::Win32::Storage::EnhancedStorage::PKEY_AppUserModel_ID, &v);
            }
            let gfx = Gfx::new()?;
            gfx.shared.set_family(&cfg.look.font);
            let c = &gfx.compositor;
            let target = |h: HWND| -> Result<(DesktopWindowTarget, ContainerVisual)> {
                let t = c.cast::<ICompositorDesktopInterop>()?.CreateDesktopWindowTarget(h, false)?;
                let r = c.CreateContainerVisual()?;
                t.SetRoot(&r)?;
                Ok((t, r))
            };
            let ((a, root), (b, pop_root)) = (target(h)?, target(pop)?);
            let st = State::new(cfg, util::system_look());
            let (link, rx) = Link::new(id(h));
            let scale = GetDpiForWindow(h) as f32 / 96.0 * st.cfg.general.size.factor();
            let style = GlassStyle::new(&gfx, Backdrop::Solid, scale, st.pal.shadow.alpha(0.0), st.cfg.look.round())?;
            let mut win = Win {
                h: id(h),
                pop: id(pop),
                files,
                going,
                generation: gfx.generation(),
                motion: Motion { style: Style::Calm, speed: Speed::Normal, reduced: false },
                loader: Loader::new(&link),
                link,
                rx,
                scale,
                px: (0, 0),
                _targets: (a, b),
                root,
                pop_root,
                style: Rc::new(style),
                wall: None,
                walls: HashMap::new(),
                lens: Lens::new(&gfx)?,
                gfx,
                st,
                page: None,
                bar: None,
                look: None,
                note: None,
                old: vec![],
                menu: None,
                about: paths,
                looks: false,
                place: None,
                dirty: topic::ALL,
                hover: None,
                down: None,
                band: None,
            pull: None,
                timers: vec![],
                history: vec![],
                step: 0,
                heading: None,
                select: vec![],
                expect: None,
                watch: Watch::default(),
                serial: Default::default(),
                counts: Default::default(),
                counted: HashMap::new(),
                typed: (String::new(), Instant::now()),
                click: None,
                kept,
                config: None,
                later: vec![],
                high: 0,
                closes: false,
                given: vec![],
            };
            let f = &mut win.st.files;
            (f.list, f.sort, f.down) = (win.kept.list, win.kept.sort, win.kept.down);
            folder::SECRET.store(win.kept.secret.map_or(0, |s| 1 + s as u32), SeqCst);
            f.secret = folder::sees().0;
            Ok(win)
        }
    }

    fn begin(&mut self) {
        self.config = modified();
        crate::icons::SIZE.store(if self.scale > 1.55 { 96 } else { 64 }, SeqCst);
        self.colours();
        self.sized();
        self.wallpaper();
        self.later(Tick::Config, 2000);
        if self.going {
            self.st.going.open = store::load(&crate::app::file(UNFOLDED));
            let link = self.link.clone();
            return going::hear(move |g| link.send(Msg::Explorer(Said::Going(g))));
        }
        if !self.files {
            return self.read_props();
        }
        context::ready(&self.link.post(Msg::DeskMenu));
        self.read_pins();
        self.read_drives();
        self.read_devices();
        let first = std::mem::take(&mut self.about).into_iter().next().unwrap_or_default();
        let chosen = first.starts_with(SELECT);
        let first = first.trim_start_matches(SELECT).trim_matches('"').to_string();
        let to = if first == BIN || first == HOME { first } else { folder::typed(&first).unwrap_or(HOME.into()) };
        if to != HOME && (chosen || std::path::Path::new(&to).is_file()) {
            self.select = vec![to.clone()];
            return self.go(folder::parent(&to).unwrap_or(HOME.into()), 0.0);
        }
        self.go(to, 0.0);
    }

    // How it looks.

    fn colours(&mut self) {
        let sys = self.st.look;
        let cfg = &self.st.cfg;
        crate::tongue::speak(cfg, sys.polish);
        let dark = match cfg.look.theme {
            Theme::Dark => true,
            Theme::Light => false,
            Theme::Auto => sys.dark,
        };
        let windows = sys.accent.map(|c| styled_core::color::readable(styled_core::color::rgb(c)));
        let accent = cfg.look.accent_in(cfg.look.finish, windows, self.st.accent);
        self.motion = Motion {
            style: if cfg.look.style == MotionStyle::Calm { Style::Calm } else { Style::Springy },
            speed: match cfg.look.speed {
                MotionSpeed::Relaxed => Speed::Relaxed,
                MotionSpeed::Normal => Speed::Normal,
                MotionSpeed::Snappy => Speed::Snappy,
            },
            reduced: !cfg.look.moves(sys.animations),
        };
        let pal = Palette::new(dark, accent, cfg.look.tint).finish(cfg.look.finish);
        self.st.pal = self.st.ground.map_or(pal, |g| pal.over(g));
        self.gfx.air.set(self.st.ground.map_or(Color::BLACK, Palette::black_over));
        let corner = if cfg.look.round() < 0.1 { DWMWCP_DONOTROUND } else { DWMWCP_ROUND };
        unsafe {
            let _ = DwmSetWindowAttribute(hwnd(self.h), DWMWA_WINDOW_CORNER_PREFERENCE, &corner as *const _ as _, 4);
            let _ = DwmSetWindowAttribute(hwnd(self.h), DWMWA_USE_IMMERSIVE_DARK_MODE, &BOOL::from(dark) as *const _ as _, 4);
        }
        if let Err(e) = self.glass() {
            eprintln!("glass: {e}");
        }
    }
    fn uses_wall(&self) -> bool {
        self.st.cfg.look.glass.of_wall(self.blurs())
    }
    fn blurs(&self) -> bool {
        self.st.look.transparency && util::win11()
    }
    fn monitor(&self) -> Option<Monitor> {
        let m = unsafe { MonitorFromWindow(hwnd(self.h), MONITOR_DEFAULTTONEAREST) }.0 as isize;
        util::monitors().into_iter().find(|x| x.id == m)
    }
    fn wallpaper(&self) {
        let all = util::monitors();
        let main = all.iter().find(|m| m.primary).map_or((0, 0), |m| (m.x, m.y));
        jobs::wallpaper(&self.link, main, if self.uses_wall() { all.iter().map(|s| (s.id, s.x, s.y, s.w, s.h)).collect() } else { vec![] }, crate::wall::shown(&self.st.cfg.wall));
    }
    fn glass(&mut self) -> Result<()> {
        let wall = self.monitor().and_then(|m| self.walls.get(&m.id)).filter(|_| self.uses_wall()).cloned();
        let solid = self.st.cfg.look.glass.solid(self.blurs(), wall.is_some());
        let backdrop = match wall {
            _ if solid => Backdrop::Solid,
            Some(b) => {
                let l = self.gfx.layer()?;
                l.paint(b.w as f32, b.h as f32, 1.0, |p| p.image(&b, p.area(), 0.0, 1.0))?;
                l.stretch()?;
                let brush = l.brush().cast()?;
                self.wall = Some(l);
                Backdrop::Wallpaper(brush)
            }
            None => Backdrop::Live,
        };
        self.style = Rc::new(GlassStyle::new(&self.gfx, backdrop, self.scale, self.st.pal.shadow, self.st.cfg.look.round())?);
        self.redo();
        Ok(())
    }
    fn redo(&mut self) {
        let style = self.style.clone();
        self.each(|cx, s| {
            let _ = s.redo(cx, &style);
        });
        self.dirty = topic::ALL;
    }
    /// All the glass of the window itself.
    fn each(&mut self, mut f: impl FnMut(&Cx, &mut Surface)) {
        let cx = Cx { gfx: &self.gfx, st: &self.st, motion: self.motion, ctx: ctx(self.px, self.scale), scale: self.scale, lens: &self.lens };
        for s in [&mut self.page, &mut self.bar, &mut self.look].into_iter().flatten().chain(self.note.as_mut().map(|n| &mut n.1)) {
            f(&cx, s);
        }
    }
    /// The settings, if they were written since.
    fn reread(&mut self) {
        let m = modified();
        if m == self.config {
            return;
        }
        self.config = m;
        self.st.cfg = Config::load(&crate::app::file("config.toml"));
        self.gfx.shared.set_family(&self.st.cfg.look.font);
        self.scale = unsafe { GetDpiForWindow(hwnd(self.h)) } as f32 / 96.0 * self.st.cfg.general.size.factor();
        self.colours();
        self.wallpaper();
    }
    fn relook(&mut self) {
        self.st.look = util::system_look();
        self.colours();
        self.wallpaper();
    }
    fn rescale(&mut self, dpi: f32) {
        self.scale = dpi * self.st.cfg.general.size.factor();
        crate::icons::SIZE.store(if self.scale > 1.55 { 96 } else { 64 }, SeqCst);
        self.shut_menu();
        self.px = (0, 0);
        let _ = self.glass();
        self.sized();
    }
    fn sized(&mut self) {
        let mut r = RECT::default();
        unsafe {
            let _ = GetClientRect(hwnd(self.h), &mut r);
            if IsIconic(hwnd(self.h)).as_bool() || r.right < 40 {
                return;
            }
            self.st.files.maxed = IsZoomed(hwnd(self.h)).as_bool();
        }
        if self.px == (r.right, r.bottom) {
            return;
        }
        self.px = (r.right, r.bottom);
        let (w, h) = (self.px.0 as f32, self.px.1 as f32);
        self.each(|_, s| {
            let _ = s.glass.resize_overlay(w, h);
        });
        self.dirty |= topic::VIEW;
    }

    // Painting.

    fn settle(&mut self) {
        if self.gfx.generation() != self.generation || self.gfx.recover() {
            self.generation = self.gfx.generation();
            let _ = self.glass();
        }
        self.sized();
        if let Err(e) = self.paint() {
            eprintln!("explorer: {e}");
        }
        let wanted: Vec<String> = self.st.wanted.borrow_mut().drain().collect();
        if !wanted.is_empty() && self.st.icons.borrow().len() > 900 {
            self.st.icons.borrow_mut().clear();
            self.dirty |= topic::ICONS;
        }
        for k in wanted {
            if self.st.icons.borrow_mut().insert(k.clone(), None).is_none() {
                self.loader.load(k);
            }
        }
        let now = Instant::now();
        let mut next: Vec<Instant> = self.timers.iter().map(|t| t.1).collect();
        for s in [&mut self.page, &mut self.bar, &mut self.look].into_iter().flatten().chain(self.note.as_mut().map(|n| &mut n.1)) {
            next.extend(s.tick(now));
        }
        if let Some(p) = &mut self.menu {
            next.extend(p.main.tick(now));
            next.extend(p.sub.as_mut().and_then(|s| s.tick(now)));
        }
        let (root, pop_root) = (&self.root, &self.pop_root);
        self.old.retain_mut(|(s, pop, until)| {
            if now >= *until {
                let _ = (if *pop { pop_root } else { root }).Children().and_then(|c| c.Remove(&s.glass.root));
                return false;
            }
            next.push(*until);
            next.extend(s.tick(now));
            true
        });
        if self.menu.is_none() && !self.old.iter().any(|o| o.1) {
            unsafe {
                if IsWindowVisible(hwnd(self.pop)).as_bool() {
                    let _ = ShowWindow(hwnd(self.pop), SW_HIDE);
                }
            }
        }
        unsafe {
            match next.into_iter().min() {
                Some(t) => {
                    SetTimer(Some(hwnd(self.h)), 1, t.saturating_duration_since(now).as_millis().clamp(4, 60_000) as u32 + 1, None);
                }
                None => {
                    let _ = KillTimer(Some(hwnd(self.h)), 1);
                }
            }
            if !self.later.is_empty() {
                let _ = PostMessageW(Some(hwnd(self.h)), LATER, WPARAM(0), LPARAM(0));
            }
        }
    }
    fn page_rect(&self) -> Rect {
        rect(0.0, 0.0, self.px.0 as f32 / self.scale, self.px.1 as f32 / self.scale)
    }
    fn paint(&mut self) -> Result<()> {
        if self.dirty == 0 || self.px.0 == 0 {
            return Ok(());
        }
        // Another choice takes the question back.
        if !self.st.files.asks() {
            self.st.files.sure = None;
        }
        let dirty = std::mem::take(&mut self.dirty);
        let what = if self.files { What::Files } else if self.going { What::Going } else { What::Props };
        let (r, over) = (self.page_rect(), (self.px.0 as f32, self.px.1 as f32));
        let time = self.motion.popover();
        self.st.now = util::local_now();
        let cx = Cx { gfx: &self.gfx, st: &self.st, motion: self.motion, ctx: ctx(self.px, self.scale), scale: self.scale, lens: &self.lens };
        let f = &self.st.files;
        match &mut self.page {
            Some(p) => p.update(&cx, &what, r, dirty, None)?,
            None => {
                let s = Surface::new(&cx, &self.style, over, &what, r, (0.5, 0.5))?;
                self.root.Children()?.InsertAtBottom(&s.glass.root)?;
                s.glass.show()?;
                self.page = Some(s);
            }
        }
        // The small bar and the closer look are glass of their own above it.
        let sh = &self.gfx.shared;
        let bar = (self.files && (!f.chosen.is_empty() || f.choosing) && f.naming.is_none() && f.look.is_none() && self.band.is_none()).then(|| {
            let (w, h) = views::size(&self.st, sh, cx.ctx, &What::FileBar);
            let nav = view::NAV;
            let w = w.min(r.w - nav - 20.0);
            rect((nav + (r.w - nav - w) / 2.0).round(), r.h - h - 14.0, w, h)
        });
        let look = f.look.is_some().then(|| {
            let (w, h) = views::size(&self.st, sh, cx.ctx, &What::FileLook);
            rect(((r.w - w) / 2.0).round(), ((r.h - h) / 2.0).round(), w, h)
        });
        let until = Instant::now() + time + Duration::from_millis(60);
        for (slot, want, what) in [(&mut self.bar, bar, What::FileBar), (&mut self.look, look, What::FileLook)] {
            match (slot.as_mut(), want) {
                (Some(s), Some(q)) => s.update(&cx, &what, q, dirty, self.motion.panel())?,
                (None, Some(q)) => {
                    let s = Surface::new(&cx, &self.style, over, &what, q, (0.5, if what == What::FileBar { 1.0 } else { 0.5 }))?;
                    self.root.Children()?.InsertAtTop(&s.glass.root)?;
                    s.glass.show()?;
                    let from = if what == What::FileBar { (q.cx(), q.bottom()) } else { (q.cx(), q.cy()) };
                    s.glass.pop_in((from.0 * self.scale, from.1 * self.scale), time)?;
                    *slot = Some(s);
                }
                (Some(_), None) => {
                    let s = slot.take().unwrap();
                    s.glass.pop_out(time)?;
                    self.old.push((s, false, until));
                }
                (None, None) => {}
            }
        }
        if let Some(p) = &mut self.menu {
            let cx = Cx { ctx: p.ctx, scale: p.scale, ..cx };
            let what = p.main.what.clone();
            let q = p.main.rect;
            p.main.update(&cx, &what, q, dirty, None)?;
            if let Some(s) = &mut p.sub {
                let (what, q) = (s.what.clone(), s.rect);
                s.update(&cx, &what, q, dirty, None)?;
            }
        }
        // Input methods want to know where it is written.
        if let Some(c) = self.page.as_ref().and_then(|p| p.page.caret()).filter(|_| self.st.field.is_some()) {
            crate::win::caret(self.h, (c.x * self.scale) as i32, (c.y * self.scale) as i32, (c.h * self.scale) as i32);
        }
        Ok(())
    }
    fn say(&mut self, t: &str) {
        self.unsay();
        let cx = Cx { gfx: &self.gfx, st: &self.st, motion: self.motion, ctx: ctx(self.px, self.scale), scale: self.scale, lens: &self.lens };
        let what = What::Tip(t.trim().lines().next().unwrap_or("").into());
        let (w, h) = views::size(&self.st, &self.gfx.shared, cx.ctx, &what);
        let r = self.page_rect();
        let q = rect(((r.w - w) / 2.0).round(), r.h - h - 70.0, w, h);
        if let Ok(s) = Surface::new(&cx, &self.style, (self.px.0 as f32, self.px.1 as f32), &what, q, (0.5, 1.0)) {
            let _ = self.root.Children().and_then(|c| c.InsertAtTop(&s.glass.root));
            let _ = s.glass.show();
            let _ = s.glass.pop_in((q.cx() * self.scale, q.bottom() * self.scale), self.motion.popover());
            self.note = Some((t.into(), s));
            self.later(Tick::Note, 4000);
        }
    }
    fn unsay(&mut self) {
        if let Some((_, s)) = self.note.take() {
            let time = self.motion.popover();
            let _ = s.glass.pop_out(time);
            self.old.push((s, false, Instant::now() + time + Duration::from_millis(60)));
        }
    }

    // Time.

    fn later(&mut self, t: Tick, ms: u64) {
        self.timers.retain(|x| x.0 != t);
        self.timers.push((t, Instant::now() + Duration::from_millis(ms)));
    }
    fn cancel(&mut self, t: Tick) {
        self.timers.retain(|x| x.0 != t);
    }
    fn time(&mut self) {
        let now = Instant::now();
        let due: Vec<Tick> = self.timers.iter().filter(|t| t.1 <= now).map(|t| t.0).collect();
        self.timers.retain(|t| t.1 > now);
        for t in due {
            match t {
                Tick::Search => self.search(),
                Tick::Busy => {
                    self.st.files.busy = true;
                    self.dirty |= topic::VIEW;
                }
                Tick::Note => self.unsay(),
                Tick::Part => self.rest(),
                Tick::Menu => self.open_menu(vec![]),
                Tick::Refresh => self.refresh(),
                Tick::Flow => self.flow(),
                Tick::Grow => self.grow(),
                Tick::End => self.later.push(Later::Close),
                Tick::Drives | Tick::Devices => {
                    self.read_drives();
                    self.read_devices();
                }
                Tick::Config => {
                    self.reread();
                    // Disks fill up.
                    if self.files {
                        self.read_drives();
                    }
                    self.later(Tick::Config, 3000);
                }
            }
        }
    }

    // What there is.

    fn read_drives(&self) {
        let link = self.link.clone();
        util::thread("drives", move || link.send(Msg::Explorer(Said::Drives(drives::drives()))));
    }
    /// Asking the shell takes longer, so it is asked only when something was plugged in or out.
    fn read_devices(&self) {
        let link = self.link.clone();
        folder::apart("devices", move || link.send(Msg::Explorer(Said::Devices(drives::devices()))));
    }
    /// Something was plugged in or taken out.
    fn plugged(&mut self) {
        if self.files {
            self.later(Tick::Drives, 300);
            self.later(Tick::Devices, 2500);
        }
    }
    /// The drives are different now.
    fn moved_in(&mut self, was: Vec<Drive>, now: Vec<Drive>) {
        let place = |d: &Drive| (d.path.clone(), d.name.clone());
        self.dirty |= topic::VIEW;
        if self.heading.is_some() {
            return;
        }
        let at = &self.st.files.at;
        let gone = was.iter().any(|d| !now.iter().any(|n| n.path == d.path) && at.starts_with(&d.path));
        if gone || self.st.files.home() && was.iter().map(place).ne(now.iter().map(place)) {
            self.read();
        }
    }
    fn read_pins(&self) {
        let link = self.link.clone();
        util::thread("pins", move || link.send(Msg::Explorer(Said::Pins(folder::pins()))));
    }
    /// Go somewhere. What is on show stays until it is known what is there.
    fn go(&mut self, to: String, slide: f32) {
        self.heading = Some((to, None, slide));
        self.read();
    }
    fn read(&mut self) {
        let Some(at) = self.heading.as_ref().map(|h| h.0.clone()).or((!self.st.files.at.is_empty()).then(|| self.st.files.at.clone())) else { return };
        let turn = self.serial.fetch_add(1, SeqCst) + 1;
        let (link, sort, down, devices) = (self.link.clone(), self.st.files.sort, self.st.files.down, self.st.files.devices.clone());
        let sizes = if sort == Sort::Size { self.st.files.sizes.clone() } else { HashMap::new() };
        self.later(Tick::Busy, 260);
        folder::apart("folder", move || {
            let (items, groups, trail) = if at == HOME {
                let v = drives::drives();
                link.send(Msg::Explorer(Said::Drives(v.clone())));
                let mut groups = vec![(0, tr("Drives").to_string())];
                if !devices.is_empty() {
                    groups.push((v.len(), tr("Phones and cameras").to_string()));
                }
                let one = |d: Drive| Item { name: d.name, path: d.path, folder: true, kind: d.kind, size: d.total, ..Default::default() };
                (Ok(v.into_iter().chain(devices).map(one).collect()), groups, vec![(tr("Home").to_string(), HOME.to_string())])
            } else {
                let v = folder::list(&at).map(|mut v| {
                    weighted(&mut v, &sizes);
                    folder::arrange(&mut v, sort, down);
                    v
                });
                (v, vec![], folder::trail(&at))
            };
            link.send(Msg::Explorer(Said::Listed(turn, items, groups, trail)));
        });
    }
    /// Find out how much is in the folders on show. `anew`: also where it was known, since something deep inside may be different.
    fn count(&mut self, anew: bool) {
        let f = &mut self.st.files;
        let fits = f.rows() && !f.home() && !f.in_bin() && !drives::is_shell(&f.at) && !f.at.starts_with(r"\\");
        let new = |e: &&Item| anew || f.sizes.get(&e.path).is_none_or(|s| s.1 != e.when);
        let todo: Vec<(String, i64)> = f.entries.iter().filter(|e| fits && e.folder && !e.path.starts_with("::")).filter(new).map(|e| (e.path.clone(), e.when)).collect();
        // It is at it already.
        if f.counts && !anew && !todo.is_empty() && todo.iter().all(|t| self.counted.get(&t.0) == Some(&t.1)) {
            return;
        }
        let turn = self.counts.fetch_add(1, SeqCst) + 1;
        f.counts = !todo.is_empty();
        self.dirty |= topic::VIEW;
        let paths: Vec<String> = todo.iter().map(|t| t.0.clone()).collect();
        self.counted = todo.into_iter().collect();
        if !paths.is_empty() {
            let (link, counts) = (self.link.clone(), self.counts.clone());
            util::thread("count", move || folder::weigh_each(&paths, || counts.load(SeqCst) == turn, |n| link.send(Msg::Explorer(Said::Heavy(turn, n)))));
        }
    }
    fn refresh(&mut self) {
        self.cancel(Tick::Refresh);
        // Looking through everything once more for every small change would never end.
        if self.st.files.query.is_empty() {
            self.read();
        }
    }
    /// Look again, because one wants to.
    fn again(&mut self) {
        if self.st.files.query.is_empty() {
            self.read();
        } else {
            self.search();
        }
    }
    fn scrolled(&self) -> f32 {
        self.page.as_ref().map_or(0.0, |p| p.page.scrolled())
    }
    fn paths(&self) -> Vec<String> {
        self.st.files.picked().iter().map(|e| e.path.clone()).collect()
    }
    /// Another list is here. What was chosen stays chosen, where it is still there.
    fn show(&mut self, mut items: Vec<Item>) {
        if self.st.files.choosing {
            items.retain(|e| e.folder || self.st.files.fits(&e.path));
        }
        let mut want: Vec<String> = std::mem::take(&mut self.select);
        let mut name = false;
        if let Some(e) = &self.expect {
            let new: Vec<String> = items.iter().filter(|i| !e.before.contains(&i.path)).map(|i| i.path.clone()).collect();
            if !new.is_empty() && e.until > Instant::now() {
                name = e.name && new.len() == 1;
                want = new;
                self.expect = None;
            } else if e.until <= Instant::now() {
                self.expect = None;
            }
        }
        let f = &mut self.st.files;
        let lead = f.lead.and_then(|i| f.entries.get(i)).map(|e| e.path.clone());
        let had: Vec<String> = f.picked().iter().map(|e| e.path.clone()).collect();
        let naming = f.naming.and_then(|i| f.entries.get(i)).map(|e| e.path.clone());
        let fresh = !want.is_empty();
        let want: HashSet<String> = if fresh { want } else { had }.into_iter().map(|p| p.to_lowercase()).collect();
        f.entries = items;
        let place = |p: &str| f.entries.iter().position(|e| same(&e.path, p));
        f.chosen = f.entries.iter().enumerate().filter(|(_, e)| want.contains(&e.path.to_lowercase())).map(|(i, _)| i).collect();
        f.naming = naming.and_then(|p| place(&p));
        f.lead = if fresh { f.chosen.first().copied() } else { lead.and_then(|p| place(&p)) };
        if f.naming.is_none() && self.st.field == Some(Field::FileName) {
            self.st.field = None;
        }
        self.dirty |= topic::VIEW;
        if fresh {
            self.reveal();
        }
        if name {
            self.rename();
        }
    }
    fn reveal(&mut self) {
        // Painted first: only then it is known where things are.
        let _ = self.paint();
        let page = &mut self.page;
        let cx = Cx { gfx: &self.gfx, st: &self.st, motion: self.motion, ctx: ctx(self.px, self.scale), scale: self.scale, lens: &self.lens };
        if let Some(p) = page {
            let _ = p.page.reveal(&cx, &What::Files);
        }
    }
    fn listed(&mut self, r: std::result::Result<Vec<Item>, String>, groups: Vec<(usize, String)>, trail: Vec<(String, String)>) {
        self.cancel(Tick::Busy);
        if self.st.files.in_bin() {
            self.loader.load(BIN.into());
        }
        let Some((at, step, slide)) = self.heading.take() else {
            // The same place, as it is now.
            self.st.files.busy = false;
            match r {
                Ok(v) => {
                    self.st.files.groups = groups;
                    self.show(v);
                    self.count(false);
                }
                // The folder is gone.
                Err(_) => {
                    let mut to = self.st.files.at.clone();
                    while let Some(p) = folder::parent(&to) {
                        to = p;
                        if std::path::Path::new(&to).is_dir() {
                            return self.go(to, -1.0);
                        }
                    }
                    self.go(HOME.into(), -1.0);
                }
            }
            return;
        };
        self.unname();
        let was = self.scrolled();
        if let Some(h) = self.history.get_mut(self.step) {
            h.1 = was;
        }
        let mut back = 0.0;
        match step {
            Some(n) => {
                self.step = n;
                back = self.history.get(n).map_or(0.0, |h| h.1);
            }
            None if self.history.get(self.step).is_none_or(|h| !same(&h.0, &at)) => {
                self.history.truncate(self.step + 1);
                self.history.push((at.clone(), 0.0));
                self.step = self.history.len() - 1;
            }
            None => {}
        }
        let f = &mut self.st.files;
        f.busy = false;
        f.at = at.clone();
        f.trail = trail;
        f.groups = groups;
        f.chosen.clear();
        (f.lead, f.look, f.query, f.can_back) = (None, None, String::new(), self.step > 0);
        f.turn += 1;
        let v = match r {
            Ok(v) => {
                f.wrong = None;
                v
            }
            Err(e) => {
                f.wrong = Some(e);
                vec![]
            }
        };
        self.st.drafts.insert(Field::Files, TextBox::default());
        if self.st.field.is_some() {
            self.st.field = None;
        }
        self.hover = None;
        let title = self.st.files.trail.last().map_or(tr("Files").to_string(), |t| t.0.clone());
        unsafe {
            let _ = SetWindowTextW(hwnd(self.h), &HSTRING::from(title));
        }
        self.show(v);
        self.count(true);
        self.slide(slide);
        if back > 0.0 {
            self.scroll(back, true);
        }
        self.watch.on(&at, self.link.post(|_| Msg::Explorer(Said::Changed)));
    }
    /// The new list comes in from the side it lies on.
    fn slide(&mut self, way: f32) {
        let _ = self.paint();
        let cx = Cx { gfx: &self.gfx, st: &self.st, motion: self.motion, ctx: ctx(self.px, self.scale), scale: self.scale, lens: &self.lens };
        if let Some(p) = &self.page {
            let _ = p.page.slide(&cx, 46.0 * way);
        }
    }
    fn scroll(&mut self, by: f32, at_once: bool) {
        let motion = if at_once { Motion { reduced: true, ..self.motion } } else { self.motion };
        let cx = Cx { gfx: &self.gfx, st: &self.st, motion, ctx: ctx(self.px, self.scale), scale: self.scale, lens: &self.lens };
        if let Some(p) = &mut self.page {
            let what = p.what.clone();
            let _ = p.page.scroll(&cx, &what, by);
        }
    }
    fn search(&mut self) {
        self.cancel(Tick::Search);
        let q = self.st.draft(Field::Files).trim().to_string();
        if q.is_empty() {
            if !self.st.files.query.is_empty() {
                self.st.files.query.clear();
                self.st.files.turn += 1;
                self.st.files.entries.clear();
                self.st.files.chosen.clear();
                self.read();
            }
            return;
        }
        let at = self.st.files.at.clone();
        let own = std::env::var("USERPROFILE").unwrap_or_default();
        // One's own folders come first: most of the time it is there.
        let roots: Vec<String> = if at == HOME {
            [own].into_iter().chain(self.st.files.drives.iter().map(|d| d.path.clone())).collect()
        } else if own.to_lowercase().starts_with(&format!("{}\\", at.trim_end_matches('\\').to_lowercase())) {
            vec![own, at.clone()]
        } else {
            vec![at.clone()]
        };
        let turn = self.serial.fetch_add(1, SeqCst) + 1;
        let (link, serial) = (self.link.clone(), self.serial.clone());
        // What is here already and fits is there with the letter that was typed; the rest follows.
        let mut v = std::mem::take(&mut self.st.files.entries);
        if self.st.files.home() {
            v.clear();
        }
        let fits = folder::fits(&q);
        v.retain(|e| fits(&e.name));
        self.st.files.entries = v.clone();
        let f = &mut self.st.files;
        if f.query.is_empty() {
            f.turn += 1;
        }
        (f.query, f.busy, f.wrong) = (q.clone(), true, None);
        f.looking = if at == BIN { tr("Recycle Bin").into() } else { roots[0].clone() };
        f.groups.clear();
        f.chosen.clear();
        f.lead = None;
        self.cancel(Tick::Busy);
        let up = self.scrolled();
        self.show(v);
        if up > 0.0 {
            self.scroll(-up, true);
        }
        util::thread("search", move || {
            let tell = |h| {
                link.send(Msg::Explorer(match h {
                    folder::Hunt::Found(v, end) => Said::Found(turn, v, end),
                    folder::Hunt::In(p) => Said::Looking(turn, p),
                }))
            };
            folder::search(&roots, &q, &|| serial.load(SeqCst) == turn, &tell)
        });
    }

    /// What the threads have to say.
    fn hear(&mut self) {
        self.link.awake();
        while let Ok(m) = self.rx.try_recv() {
            match m {
                Msg::Icon(k, p) => {
                    self.st.icons.borrow_mut().insert(k, p.map(|p| Bitmap::new(p.w, p.h, p.bgra)));
                    self.dirty |= topic::ICONS;
                }
                Msg::Wallpaper(small, accent, blurred) => {
                    let ground = jobs::mean(&small);
                    let other = jobs::other_ground(self.st.ground, ground);
                    if other {
                        self.st.ground = Some(ground);
                    }
                    self.walls = blurred.into_iter().map(|(id, p)| (id, Bitmap::new(p.w, p.h, p.bgra))).collect();
                    let accent = accent.unwrap_or(styled_core::color::rgb(0x7aa2f7));
                    if accent != self.st.accent || !self.walls.is_empty() || other {
                        self.st.accent = accent;
                        self.colours();
                    }
                }
                Msg::DeskMenu(a) => self.answer(a),
                Msg::Explorer(s) => self.said(s),
                _ => {}
            }
        }
    }
    fn said(&mut self, s: Said) {
        let now = self.serial.load(SeqCst);
        match s {
            Said::Listed(turn, r, g, t) if turn == now => self.listed(r, g, t),
            Said::Found(turn, v, end) if turn == now => {
                self.cancel(Tick::Busy);
                self.st.files.busy = !end;
                (self.st.files.groups, self.st.files.wrong) = (vec![], None);
                self.dirty |= topic::VIEW;
                // Never fewer than there were, as long as it is not over.
                if end || v.len() >= self.st.files.entries.len() {
                    self.show(v);
                }
                if end {
                    self.count(false);
                }
            }
            Said::Looking(turn, p) if turn == now => {
                self.st.files.looking = p;
                self.dirty |= topic::VIEW;
            }
            Said::Listed(..) | Said::Found(..) | Said::Looking(..) => {}
            Said::Pins(p) => {
                self.st.files.pins = p;
                self.dirty |= topic::VIEW;
            }
            Said::Drives(d) => {
                let same = |a: &Drive, b: &Drive| (&a.path, &a.name, a.free >> 26, a.total) == (&b.path, &b.name, b.free >> 26, b.total);
                if d.len() != self.st.files.drives.len() || !d.iter().zip(&self.st.files.drives).all(|(a, b)| same(a, b)) {
                    let was = std::mem::replace(&mut self.st.files.drives, d.clone());
                    self.moved_in(was, d);
                }
            }
            Said::Devices(d) => {
                if d != self.st.files.devices {
                    let was = std::mem::replace(&mut self.st.files.devices, d.clone());
                    // Its picture may not have been there the last time.
                    d.iter().filter(|d| !was.contains(d)).for_each(|d| self.loader.load(d.path.clone()));
                    self.moved_in(was, d);
                }
            }
            Said::Changed if self.heading.is_none() => self.later(Tick::Refresh, 60),
            Said::Changed => {}
            Said::Done(wrong, select) => {
                // It looks full or empty.
                self.loader.load(BIN.into());
                if !select.is_empty() {
                    self.select = select;
                }
                if let Some(w) = wrong {
                    self.say(&w);
                }
                if self.st.files.query.is_empty() {
                    return self.refresh();
                }
                // Of what was found, what is still there. Only a new name has to be looked for.
                let mut v = self.st.files.entries.clone();
                v.retain(|e| e.path.starts_with("::") || std::path::Path::new(&e.path).symlink_metadata().is_ok());
                let known = self.select.iter().all(|s| v.iter().any(|e| same(&e.path, s)));
                self.show(v);
                if !known {
                    self.search();
                }
            }
            Said::Text(path, t) => {
                if let Some(l) = self.st.files.look.as_mut().filter(|l| l.item.path == path) {
                    l.text = Some(t);
                    self.dirty |= topic::VIEW;
                }
            }
            Said::Props(p) => {
                let s = &mut self.st.sheet;
                match *p {
                    Some(p) => {
                        (s.old, s.new, s.ready) = (p.clone(), p, true);
                        for (f, t) in s.fields() {
                            self.st.drafts.insert(f, TextBox::new(&t));
                        }
                        let title = format!("{} – {}", props::title(&self.st.sheet), tr("Properties"));
                        unsafe {
                            let _ = SetWindowTextW(hwnd(self.h), &HSTRING::from(title));
                        }
                    }
                    None => self.later.push(Later::Close),
                }
                self.dirty |= topic::VIEW | topic::EDIT;
            }
            Said::Weight(n, end) => {
                (self.st.sheet.weight, self.st.sheet.weighed) = (n, end);
                self.dirty |= topic::VIEW;
            }
            Said::Signed(s) => {
                self.st.sheet.signed = Some(s);
                self.dirty |= topic::VIEW;
            }
            Said::Heavy(turn, n) if turn == self.counts.load(SeqCst) => {
                match n {
                    Some((p, n)) => {
                        let when = self.counted.get(&p).copied().unwrap_or_default();
                        self.st.files.sizes.insert(p, (n, when));
                    }
                    None => {
                        self.st.files.counts = false;
                        self.counted.clear();
                        // Only now it is known which is the largest.
                        if self.st.files.sort == Sort::Size && self.st.files.query.is_empty() && self.st.files.naming.is_none() {
                            let mut v = self.st.files.entries.clone();
                            let f = &self.st.files;
                            weighted(&mut v, &f.sizes);
                            folder::arrange(&mut v, f.sort, f.down);
                            self.show(v);
                        }
                    }
                }
                self.dirty |= topic::VIEW;
            }
            Said::Heavy(..) => {}
            Said::Going(g) => self.told(g),
            Said::Written(Ok(paths), close) => {
                if close {
                    self.later.push(Later::Close);
                    return;
                }
                self.about = paths;
                self.st.sheet.wrong = None;
                self.read_props();
            }
            Said::Written(Err(e), _) => {
                self.st.sheet.wrong = Some(e);
                self.dirty |= topic::VIEW;
            }
        }
    }

    // Files on their way.

    fn told(&mut self, g: Option<Going>) {
        let Some(g) = g else {
            // Whoever told it is gone, or has said that it is over.
            if self.st.going.now.end.is_none() {
                self.later.push(Later::Close);
            }
            return;
        };
        let end = g.end;
        self.st.going.take(g, Instant::now());
        self.grow();
        match end {
            Some(true) => self.later(Tick::End, 1100),
            Some(false) => self.later.push(Later::Close),
            None => {}
        }
        self.flow();
    }
    fn flow(&mut self) {
        let s = &mut self.st.going;
        let whole = (s.shown * 100.0) as u32;
        let more = s.flow(self.motion.reduced);
        if more {
            self.later(Tick::Flow, 16);
        }
        let now = (self.st.going.shown * 100.0) as u32;
        if whole != now || now == 0 {
            let t = format!("{now}% – {}", views::going::title(&self.st.going));
            unsafe {
                let _ = SetWindowTextW(hwnd(self.h), &HSTRING::from(t));
            }
        }
        self.dirty |= topic::VIEW;
    }
    /// One step towards the height it should have. It goes on below, so that nothing moves away under the pointer.
    fn grow(&mut self) {
        let k = self.scale;
        let want = (views::going::size(&self.st.going).1 * k).round() as i32;
        let by = want - self.px.1;
        if !self.going || by == 0 || self.px.1 == 0 {
            return;
        }
        let step = if self.motion.reduced || by.abs() < 3 { by } else { (by as f32 * 0.3).round() as i32 };
        let step = if step == 0 { by.signum() } else { step };
        unsafe {
            let h = hwnd(self.h);
            let mut r = RECT::default();
            let mut i = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
            let _ = GetWindowRect(h, &mut r);
            let _ = GetMonitorInfoW(MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST), &mut i);
            let tall = r.bottom - r.top + step;
            let top = r.top.min(i.rcWork.bottom - tall).max(i.rcWork.top.min(r.top));
            let _ = SetWindowPos(h, None, r.left, top, r.right - r.left, tall, SWP_NOZORDER | SWP_NOACTIVATE);
        }
        self.sized();
        if step != by {
            self.later(Tick::Grow, 12);
        }
    }
    /// End it, if it is not over yet.
    fn stop(&mut self) {
        let s = &mut self.st.going;
        if self.going && !s.stops && s.now.end.is_none() {
            s.stops = true;
            going::wish(Wish::Answer(Verdict::Stop));
            self.dirty |= topic::VIEW;
        }
    }

    // Doing something to files.

    /// `name`: there will be something new, and its name is to be written.
    fn await_new(&mut self, name: bool) {
        let before = self.st.files.entries.iter().map(|e| e.path.clone()).collect();
        self.expect = Some(Expect { before, until: Instant::now() + Duration::from_secs(if name { 6 } else { 600 }), name });
    }
    fn work(&mut self, job: Job, select: Vec<String>) {
        let (link, owner) = (self.link.clone(), self.h);
        folder::apart("files", move || {
            let wrong = folder::work(job, owner).err().and_then(|e| message(&e));
            link.send(Msg::Explorer(Said::Done(wrong, select)));
        });
    }
    fn open(&mut self, new_window: bool) {
        if self.st.files.in_bin() {
            return;
        }
        if self.st.files.choosing {
            let mut v: Vec<String> = self.st.files.picked().into_iter().filter(|e| !e.folder).map(|e| e.path.clone()).collect();
            v.truncate(if self.st.files.many { usize::MAX } else { 1 });
            if !v.is_empty() {
                return self.give(v);
            }
        }
        let v: Vec<Item> = self.st.files.picked().into_iter().take(15).cloned().collect();
        if let [e] = &v[..] {
            let to = if e.folder { Some(e.path.clone()) } else { folder::leads_to(&e.path) };
            if let Some(to) = to {
                if new_window {
                    open(Some(&to));
                } else {
                    self.go(to, 1.0);
                }
                return;
            }
        }
        for e in v {
            if e.folder {
                open(Some(&e.path));
            } else {
                folder::apart("open", move || {
                    if drives::is_shell(&e.path) {
                        folder::open_there(&e.path);
                    } else {
                        util::open(&e.path);
                    }
                });
            }
        }
    }
    /// These are the files. The window has done what it is for.
    fn give(&mut self, paths: Vec<String>) {
        if !paths.iter().all(|p| self.st.files.fits(p)) {
            return self.say(tr("It has to be a file of another kind"));
        }
        self.given = paths;
        self.later.push(Later::Close);
    }
    fn rename(&mut self) {
        let f = &mut self.st.files;
        let Some(i) = f.lead.filter(|i| f.chosen.contains(i)).or(f.chosen.first().copied()) else { return };
        if f.in_bin() || f.home() {
            return;
        }
        f.chosen = BTreeSet::from([i]);
        (f.lead, f.naming, f.look) = (Some(i), Some(i), None);
        let e = &f.entries[i];
        let mut t = TextBox::new(&e.name);
        // The ending stays unless one means it.
        let stem = if e.folder { t.len() } else { e.name.rfind('.').filter(|n| *n > 0).map_or(t.len(), |n| e.name[..n].chars().count()) };
        (t.anchor, t.caret) = (0, stem);
        self.st.drafts.insert(Field::FileName, t);
        self.st.field = Some(Field::FileName);
        self.dirty |= topic::VIEW;
        self.reveal();
    }
    /// Leave the name as it is.
    fn unname(&mut self) {
        if self.st.files.naming.take().is_some() {
            self.st.field = None;
            self.dirty |= topic::VIEW;
        }
    }
    /// The name is written: use it.
    fn named(&mut self) {
        let Some(i) = self.st.files.naming else { return };
        let new = self.st.draft(Field::FileName).trim().trim_end_matches('.').to_string();
        self.unname();
        let Some(e) = self.st.files.entries.get_mut(i) else { return };
        if new.is_empty() || new == e.name {
            return;
        }
        let real = e.path.rsplit('\\').next().unwrap_or("").to_string();
        // An ending that is not shown stays as well.
        let end = real.strip_prefix(e.name.as_str()).unwrap_or("").to_string();
        let to = format!("{new}{end}");
        let old = std::mem::replace(&mut e.name, new);
        let path = e.path.clone();
        let next = folder::parent(&path).map(|p| format!("{}\\{to}", p.trim_end_matches('\\'))).unwrap_or_default();
        if std::path::Path::new(&next).exists() && !same(&next, &path) {
            self.st.files.entries[i].name = old;
            return self.say(tr("This name is taken"));
        }
        self.work(Job::Rename(path, to), vec![next]);
    }
    fn clip(&mut self, cut: bool) {
        let p = self.paths();
        if p.is_empty() || self.st.files.in_bin() || self.st.files.home() {
            return;
        }
        match folder::clip(&p, cut) {
            Ok(()) => {
                if !cut {
                    self.say(tr("Copied"));
                }
                self.st.files.cut = if cut { p } else { vec![] };
                self.dirty |= topic::VIEW;
            }
            Err(e) => self.say(&e.message()),
        }
    }
    /// The folder new things go into.
    fn inside(&self) -> Option<String> {
        let at = &self.st.files.at;
        (at != HOME && at != BIN && self.st.files.wrong.is_none()).then(|| at.clone())
    }
    fn paste(&mut self) {
        let Some(to) = self.inside().filter(|_| folder::can_paste()) else { return };
        self.st.files.cut.clear();
        self.await_new(false);
        self.work(Job::Paste(to), vec![]);
    }
    fn delete(&mut self, forever: bool) {
        let p = self.paths();
        if p.is_empty() || self.st.files.home() {
            return;
        }
        self.st.files.look = None;
        let forever = forever || self.st.files.in_bin() || p.iter().any(|p| drives::has_no_bin(p));
        // There is no way back from this, so it is asked first.
        if forever && !self.st.files.asks() {
            self.st.files.sure = Some(self.st.files.chosen.clone());
            self.dirty |= topic::VIEW;
            return;
        }
        self.st.files.sure = None;
        // The one after it is next.
        let last = self.st.files.chosen.last().copied().unwrap_or(0);
        let next = self.st.files.entries.get(last + 1).or(self.st.files.chosen.first().and_then(|i| self.st.files.entries.get(i.wrapping_sub(1)))).map(|e| e.path.clone());
        self.work(Job::Delete(p, forever), next.into_iter().collect());
    }
    /// Pinning loads what other programs add to menus, so a process of its own does it.
    fn pin(&mut self, path: &str, on: bool) {
        let (path, link) = (path.to_string(), self.link.clone());
        folder::apart("pin", move || {
            use std::os::windows::process::CommandExt;
            let _ = std::process::Command::new(exe()).args([PIN, if on { "on" } else { "off" }, &path]).creation_flags(0x0800_0000).status();
            link.send(Msg::Explorer(Said::Pins(folder::pins())));
        });
    }
    fn look(&mut self) {
        let f = &mut self.st.files;
        if f.home() {
            return;
        }
        let Some(e) = f.lead.or(f.chosen.first().copied()).and_then(|i| f.entries.get(i)).cloned() else { return };
        let path = e.path.clone();
        let plain = !e.folder && !view::pictured(&path);
        f.look = Some(Look { item: e, text: None });
        self.dirty |= topic::VIEW;
        if plain {
            let link = self.link.clone();
            util::thread("text", move || {
                use std::io::Read;
                let mut b = vec![];
                let ok = std::fs::File::open(&path).and_then(|f| f.take(24_000).read_to_end(&mut b)).is_ok();
                if let Some(t) = plain_text(&b).filter(|_| ok) {
                    link.send(Msg::Explorer(Said::Text(path, t)));
                }
            });
        }
    }

    fn act(&mut self, a: FileAct) {
        match a {
            FileAct::Go(p) => {
                let up = self.st.files.trail.iter().any(|t| same(&t.1, &p));
                self.go(p, if up { -1.0 } else { 1.0 })
            }
            FileAct::Back => self.act(FileAct::Step(-1)),
            FileAct::Step(by) => {
                if let Some(n) = self.step.checked_add_signed(by).filter(|n| *n < self.history.len()) {
                    self.heading = Some((self.history[n].0.clone(), Some(n), by as f32));
                    self.read();
                }
            }
            FileAct::Up => {
                let at = self.st.files.at.clone();
                if at != HOME {
                    // One comes out of the folder, so it is chosen there.
                    self.select = vec![at.clone()];
                    self.go(folder::parent(&at).unwrap_or(HOME.into()), -1.0);
                }
            }
            FileAct::Minimize => self.command(SC_MINIMIZE),
            FileAct::Maximize => self.command(if self.st.files.maxed { SC_RESTORE } else { SC_MAXIMIZE }),
            FileAct::List(on) => {
                self.st.files.list = on;
                self.count(false);
                self.st.files.turn += 1;
                self.dirty |= topic::VIEW;
                self.slide(0.0);
                self.reveal();
            }
            FileAct::Looks => {
                let r = view::view_button(&self.st.files, self.page_rect());
                self.shut_menu();
                self.new_menu((r.x * self.scale) as i32, (r.bottom() * self.scale) as i32);
                (self.about, self.place, self.looks) = (vec![], None, true);
                self.open_menu(vec![]);
            }
            FileAct::Secret => {
                let on = !self.st.files.secret;
                (self.st.files.secret, self.kept.secret) = (on, Some(on));
                folder::SECRET.store(1 + on as u32, SeqCst);
                self.say(if on { tr("Hidden files are shown") } else { tr("Hidden files are not shown") });
                if self.st.files.query.is_empty() {
                    self.read();
                }
            }
            FileAct::Sort(by) => {
                let f = &mut self.st.files;
                // The same one again turns it round.
                f.down = if f.sort == by { !f.down } else { matches!(by, Sort::Date | Sort::Size) };
                f.sort = by;
                self.sorted();
            }
            FileAct::NewFolder => {
                if let Some(to) = self.inside() {
                    self.await_new(true);
                    self.work(Job::New(to, tr("New folder").into()), vec![]);
                }
            }
            FileAct::Choose(i) => {
                self.st.files.chosen = BTreeSet::from([i]);
                self.st.files.lead = Some(i);
                self.dirty |= topic::VIEW;
            }
            FileAct::Path => {
                let at = Some(self.st.files.at.clone()).filter(|a| a != HOME && !a.starts_with("::")).unwrap_or_default();
                let mut t = TextBox::new(&at);
                t.select_all();
                self.st.drafts.insert(Field::FilePath, t);
                self.field(Some(Field::FilePath));
            }
            FileAct::Clear => {
                self.st.drafts.insert(Field::Files, TextBox::default());
                self.field(None);
                self.search();
            }
            FileAct::Open => self.open(false),
            FileAct::Look => {
                if self.st.files.look.take().is_none() {
                    self.look();
                }
                self.dirty |= topic::VIEW;
            }
            FileAct::Copy => self.clip(false),
            FileAct::Move => {
                let (p, link, owner) = (self.paths(), self.link.clone(), self.h);
                folder::apart("move", move || {
                    if let Some(to) = folder::choose_folder(owner, tr("Move to")) {
                        let wrong = folder::work(Job::Move(p, to), owner).err().and_then(|e| message(&e));
                        link.send(Msg::Explorer(Said::Done(wrong, vec![])));
                    }
                });
            }
            FileAct::Rename => self.rename(),
            FileAct::Delete => self.delete(false),
            FileAct::Sure => self.delete(true),
            FileAct::NotSure => {
                self.st.files.sure = None;
                self.dirty |= topic::VIEW;
            }
            FileAct::Restore => {
                let p = self.paths();
                self.work(Job::Restore(p), vec![]);
            }
            FileAct::Empty => self.work(Job::EmptyBin, vec![]),
            FileAct::Props => {
                let p = self.paths();
                if !p.is_empty() {
                    self.about_these(p);
                }
            }
            FileAct::Pause => {
                let on = !self.st.going.paused;
                self.st.going.pause(on);
                going::wish(if on { Wish::Pause } else { Wish::Go });
                self.dirty |= topic::VIEW;
            }
            FileAct::Say(Verdict::Stop) => self.stop(),
            FileAct::Say(a) => {
                if self.st.going.now.ask.take().is_some() {
                    self.st.going.now.counting = true;
                    going::wish(Wish::Answer(a));
                    self.grow();
                    self.dirty |= topic::VIEW;
                }
            }
            FileAct::Unfold => {
                self.st.going.open ^= true;
                let _ = store::save(&crate::app::file(UNFOLDED), &self.st.going.open);
                self.grow();
                self.dirty |= topic::VIEW;
            }
            a => self.sheet(a),
        }
    }
    /// The window with the properties. Of what has no path only Windows knows them.
    fn about_these(&self, p: Vec<String>) {
        if drives::is_shell(&p[0]) {
            let p = p[0].clone();
            folder::apart("props", move || {
                folder::windows_props(&p, "");
            });
        } else {
            start(PROPS, &p);
        }
    }
    fn sorted(&mut self) {
        if self.st.files.at == HOME || !self.st.files.query.is_empty() {
            return;
        }
        let (mut v, by, down) = (std::mem::take(&mut self.st.files.entries), self.st.files.sort, self.st.files.down);
        // Chosen by their paths, since places change.
        let chosen: Vec<String> = self.st.files.chosen.iter().filter_map(|i| v.get(*i)).map(|e| e.path.clone()).collect();
        if by == Sort::Size {
            weighted(&mut v, &self.st.files.sizes);
        }
        folder::arrange(&mut v, by, down);
        self.st.files.turn += 1;
        self.select = chosen;
        self.show(v);
    }
    fn command(&self, c: u32) {
        unsafe {
            let _ = PostMessageW(Some(hwnd(self.h)), WM_SYSCOMMAND, WPARAM(c as usize), LPARAM(0));
        }
    }
    fn keep(&mut self) {
        if !self.files || self.closes {
            return;
        }
        self.closes = true;
        let f = &self.st.files;
        let mut p = WINDOWPLACEMENT { length: size_of::<WINDOWPLACEMENT>() as u32, ..Default::default() };
        let mut at = self.kept.at;
        unsafe {
            if GetWindowPlacement(hwnd(self.h), &mut p).is_ok() {
                let r = p.rcNormalPosition;
                // It counts from the corner of the free part of the screen.
                let mut i = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
                let _ = GetMonitorInfoW(MonitorFromWindow(hwnd(self.h), MONITOR_DEFAULTTONEAREST), &mut i);
                let (dx, dy) = (i.rcWork.left - i.rcMonitor.left, i.rcWork.top - i.rcMonitor.top);
                at = Some((r.left + dx, r.top + dy, r.right - r.left, r.bottom - r.top));
            }
        }
        let k = Kept { list: f.list, sort: f.sort, down: f.down, at, maxed: f.maxed, secret: self.kept.secret };
        let _ = store::save(&crate::app::file("files.json"), &k);
    }

    // Properties.

    fn read_props(&mut self) {
        let (paths, link, serial) = (self.about.clone(), self.link.clone(), self.serial.clone());
        let turn = self.serial.fetch_add(1, SeqCst) + 1;
        self.st.sheet.old.paths = paths.clone();
        folder::apart("props", move || {
            let p = folder::props(&paths);
            let drive = p.as_ref().is_some_and(|p| p.drive.is_some());
            link.send(Msg::Explorer(Said::Props(Box::new(p))));
            // Large programs take a moment.
            if let Some(p) = props::may_be_signed(&paths) {
                link.send(Msg::Explorer(Said::Signed(compat::signed(p))));
            }
            // Windows knows how full a whole drive is.
            if drive {
                return;
            }
            folder::weigh(&paths, &|| serial.load(SeqCst) == turn, &|n, end| link.send(Msg::Explorer(Said::Weight(n, end))));
        });
    }
    fn sheet(&mut self, a: FileAct) {
        let s = &mut self.st.sheet;
        let path = s.old.paths.first().cloned().unwrap_or_default();
        let (link, owner) = (self.link.clone(), self.h);
        match a {
            FileAct::Tab(t) => {
                s.tab = t;
                self.st.field = None;
            }
            FileAct::ReadOnly => s.new.read_only ^= true,
            FileAct::Hidden => s.new.hidden ^= true,
            FileAct::Archive => s.new.archive ^= true,
            FileAct::Index => s.new.indexed ^= true,
            FileAct::Pack => s.new.packed = s.new.packed.map(|p| !p),
            FileAct::Admin => {
                if let Some(l) = &mut s.new.link {
                    l.admin ^= true;
                }
            }
            FileAct::Comp(c) => s.compat(c),
            FileAct::Page(page) => {
                let of = s.new.compat.as_ref().filter(|_| page == props::COMPAT).map_or(path, |c| c.0.clone());
                folder::windows_props(&of, page);
            }
            FileAct::Unblock => s.new.blocked ^= true,
            FileAct::Window(n) => {
                if let Some(l) = &mut s.new.link {
                    l.window = n;
                }
            }
            FileAct::Cancel => self.later.push(Later::Close),
            FileAct::Ok if !s.changed() => self.later.push(Later::Close),
            FileAct::Ok | FileAct::Apply => {
                let (old, new, close) = (s.old.clone(), s.new.clone(), a == FileAct::Ok);
                folder::apart("props", move || {
                    let r = folder::change(&old, &new, owner);
                    link.send(Msg::Explorer(Said::Written(r.map_err(|e| e.message()), close)));
                });
            }
            FileAct::Program => folder::apart("program", move || {
                folder::choose_program(&path, owner);
                link.send(Msg::Explorer(Said::Written(Ok(vec![path]), false)));
            }),
            FileAct::Icon => folder::apart("icon", move || {
                let r = folder::change_icon(&path, owner);
                if !matches!(r, Ok(false)) {
                    link.send(Msg::Explorer(Said::Written(r.map(|_| vec![path]).map_err(|e| e.message()), false)));
                }
            }),
            FileAct::Find => {
                if let Some(t) = s.new.link.as_ref().and_then(|l| folder::typed(&l.target)) {
                    open(Some(&t));
                }
            }
            FileAct::More => {
                folder::windows_props(&path, "");
            }
            _ => {}
        }
        self.dirty |= topic::VIEW | topic::EDIT;
    }

    // The pointer.

    fn spot_at(&self, x: f32, y: f32) -> Option<(On, Option<Place>)> {
        if let Some(l) = &self.look {
            return l.local(x, y).map(|(x, y)| (On::Look, l.page.hit(x, y)));
        }
        if let Some((b, p)) = self.bar.as_ref().and_then(|b| b.local(x, y).map(|p| (b, p))) {
            return Some((On::Bar, b.page.hit(p.0, p.1)));
        }
        let p = self.page.as_ref()?;
        Some((On::Page, p.page.hit(x, y)))
    }
    fn surface(&self, on: On) -> Option<&Surface> {
        match on {
            On::Page => self.page.as_ref(),
            On::Bar => self.bar.as_ref(),
            On::Look => self.look.as_ref(),
        }
    }
    fn on(&mut self, on: On, f: impl FnOnce(&Cx, &mut Surface)) {
        let cx = Cx { gfx: &self.gfx, st: &self.st, motion: self.motion, ctx: ctx(self.px, self.scale), scale: self.scale, lens: &self.lens };
        let s = match on {
            On::Page => &mut self.page,
            On::Bar => &mut self.bar,
            On::Look => &mut self.look,
        };
        if let Some(s) = s {
            f(&cx, s);
        }
    }
    fn act_at(&self, on: On, p: Place) -> Option<(Act, Role)> {
        self.surface(on)?.page.spot(p).map(|s| (s.act.clone(), s.role))
    }
    fn units(&self, x: i32, y: i32) -> (f32, f32) {
        (x as f32 / self.scale, y as f32 / self.scale)
    }
    /// What this part of the window is to Windows.
    fn zone(&self, x: i32, y: i32) -> u32 {
        let (x, y) = self.units(x, y);
        let head = if self.files { view::HEAD } else if self.going { f32::MAX } else { props::HEAD };
        match self.spot_at(x, y) {
            _ if y > head => HTCLIENT,
            Some((On::Page, None)) => HTCAPTION,
            Some((On::Page, Some(p))) if matches!(self.act_at(On::Page, p), Some((Act::Files(FileAct::Maximize), _))) => HTMAXBUTTON,
            _ => HTCLIENT,
        }
    }
    fn moved(&mut self, x: i32, y: i32) {
        let (x, y) = self.units(x, y);
        if let Some(from) = self.pull.filter(|f| self.down.is_none() && (x - f.0).hypot(y + self.scrolled() - f.1) > 5.0) {
            let before = if crate::win::held(VK_CONTROL) { self.st.files.chosen.clone() } else { BTreeSet::new() };
            self.down = Some(Down::Band(from, before));
        }
        match &self.down {
            Some(Down::File(i, from, _)) if (x - from.0).hypot(y - from.1) > 5.0 => {
                let i = *i;
                self.down = None;
                if !self.st.files.chosen.contains(&i) {
                    self.act(FileAct::Choose(i));
                }
                if !self.st.files.in_bin() && !self.st.files.home() {
                    let p = self.paths();
                    self.later.push(Later::Drag(p));
                }
                return;
            }
            Some(Down::File(..)) => return,
            Some(Down::Band(..)) => return self.stretch(x, y),
            Some(Down::Bar(at)) => {
                let at = *at;
                return self.on(On::Page, |cx, s| {
                    let what = s.what.clone();
                    let _ = s.page.scroll_bar_to(cx, &what, y - at);
                });
            }
            Some(Down::Text(f)) => return self.caret(*f, x, true),
            _ => {}
        }
        let at = self.spot_at(x, y).and_then(|(on, p)| p.map(|p| (on, p)));
        if at == self.hover {
            return;
        }
        let was = std::mem::replace(&mut self.hover, at);
        if let Some((on, _)) = was.filter(|w| at.is_none_or(|a| a.0 != w.0)) {
            self.on(on, |cx, s| {
                let _ = s.page.hover(cx, None);
            });
        }
        if let Some((on, p)) = at {
            self.on(on, |cx, s| {
                let _ = s.page.hover(cx, Some(p));
            });
        }
        BEAM.set(at.and_then(|(on, p)| self.act_at(on, p)).is_some_and(|a| a.1 == Role::Field));
    }
    fn left(&mut self) {
        if let Some((on, _)) = self.hover.take() {
            self.on(on, |cx, s| {
                let _ = s.page.hover(cx, None);
            });
        }
    }
    fn wheel(&mut self, by: f32) {
        if self.st.files.look.is_none() {
            self.scroll(by, false);
            // Something else lies under the pointer now.
            self.hover = None;
        }
    }
    fn caret(&mut self, f: Field, x: f32, select: bool) {
        let Some((left, size)) = self.page.as_ref().and_then(|p| p.page.edit(f)).map(|(r, s)| (r.x, s)) else { return };
        let sh = &self.gfx.shared;
        if let Some(t) = self.st.drafts.get_mut(&f) {
            t.place(sh.char_at(&t.text, size, 400, x - left), select);
            self.dirty |= topic::EDIT;
        }
    }
    fn field(&mut self, f: Option<Field>) {
        if self.st.field != f {
            self.st.field = f;
            if let Some(f) = f {
                self.st.drafts.entry(f).or_default();
            }
            self.dirty |= topic::EDIT;
        }
    }
    fn press(&mut self, x: i32, y: i32) {
        let (x, y) = self.units(x, y);
        self.shut_menu();
        let hit = self.spot_at(x, y);
        let act = hit.and_then(|(on, p)| p.and_then(|p| self.act_at(on, p)));
        // A name that is being written ends as soon as one clicks elsewhere.
        if let Some(i) = self.st.files.naming {
            if matches!(&act, Some((Act::Files(FileAct::Choose(n)), _)) if *n == i) {
                self.caret(Field::FileName, x, false);
                self.down = Some(Down::Text(Field::FileName));
                return;
            }
            self.named();
        }
        if self.look.is_some() && hit.is_none() {
            self.st.files.look = None;
            self.dirty |= topic::VIEW;
            return;
        }
        if let Some(at) = self.page.as_ref().filter(|_| self.look.is_none()).and_then(|p| p.page.bar(x, y)) {
            self.down = Some(Down::Bar(at));
            return self.moved((x * self.scale) as i32, (y * self.scale) as i32);
        }
        match (hit, act) {
            (Some((On::Page, _)), Some((Act::Files(FileAct::Choose(i)), _))) => {
                self.field(None);
                let new = !self.st.files.chosen.contains(&i) && ![VK_CONTROL, VK_SHIFT].into_iter().any(crate::win::held);
                self.choose(i, (x, y));
                // Beside its name and picture there is room to draw the frame.
                if new && matches!(self.down, Some(Down::File(..))) && self.beside(i, x, y) {
                    self.down = Some(Down::Band((x, y + self.scrolled()), BTreeSet::new()));
                }
            }
            (_, Some((Act::Field(f), _))) => {
                self.field(Some(f));
                let _ = self.paint();
                self.caret(f, x, false);
                self.down = Some(Down::Text(f));
            }
            (Some((on, Some(p))), Some(_)) => {
                if !matches!(self.st.field, Some(f) if !matches!(f, Field::Files | Field::FilePath)) {
                    self.field(None);
                }
                self.down = Some(Down::Spot(on, p));
                self.on(on, |cx, s| {
                    let at = s.local(x, y);
                    let _ = s.page.press(cx, p, at);
                });
            }
            (Some((On::Page, None)), _) if self.files => {
                self.field(None);
                let ctrl = crate::win::held(VK_CONTROL);
                if !ctrl && !self.st.files.chosen.is_empty() {
                    self.st.files.chosen.clear();
                    self.dirty |= topic::VIEW;
                }
                if view::area(&self.st.files, self.page_rect()).contains(x, y) && !self.st.files.entries.is_empty() {
                    self.down = Some(Down::Band((x, y + self.scrolled()), self.st.files.chosen.clone()));
                }
            }
            _ => self.field(None),
        }
    }
    fn choose(&mut self, i: usize, at: (f32, f32)) {
        let (ctrl, shift) = (crate::win::held(VK_CONTROL), crate::win::held(VK_SHIFT));
        let twice = self.click.take().is_some_and(|(n, t)| n == i && t.elapsed().as_millis() < unsafe { GetDoubleClickTime() } as u128);
        if twice && !ctrl && !shift {
            self.act(FileAct::Choose(i));
            return self.open(false);
        }
        self.click = Some((i, Instant::now()));
        let f = &mut self.st.files;
        let mut alone = false;
        if shift {
            let from = f.lead.unwrap_or(i);
            if !ctrl {
                f.chosen.clear();
            }
            f.chosen.extend(from.min(i)..=from.max(i));
        } else if ctrl {
            if !f.chosen.remove(&i) {
                f.chosen.insert(i);
            }
            f.lead = Some(i);
        } else if f.chosen.contains(&i) && f.chosen.len() > 1 {
            // Perhaps all of them are about to be dragged.
            alone = true;
        } else {
            f.chosen = BTreeSet::from([i]);
            f.lead = Some(i);
        }
        self.dirty |= topic::VIEW;
        self.down = Some(Down::File(i, at, alone));
    }
    fn beside(&self, i: usize, x: f32, y: f32) -> bool {
        let area = view::area(&self.st.files, self.page_rect());
        view::cells(&self.st.files, area.w).at.get(i).is_some_and(|c| view::bare(&self.st.files, *c, x - area.x, y - area.y + self.scrolled()))
    }
    /// The frame that is drawn around files with the pointer.
    fn stretch(&mut self, x: f32, y: f32) {
        let area = view::area(&self.st.files, self.page_rect());
        if y > area.bottom() - 6.0 || y < area.y + 6.0 {
            self.scroll(if y < area.y + 6.0 { -36.0 } else { 36.0 }, false);
        }
        let scroll = self.scrolled();
        let Some(Down::Band(from, before)) = &self.down else { return };
        let (fx, fy) = (from.0, from.1 - scroll);
        let (x, y) = (x.clamp(area.x, area.right()), y.clamp(area.y, area.bottom()));
        let r = rect(fx.min(x), fy.min(y), (fx - x).abs().max(1.0), (fy - y).abs().max(1.0));
        if r.w < 4.0 && r.h < 4.0 && self.band.is_none() {
            return;
        }
        let hits = |c: &Rect| {
            let c = c.offset(area.x, area.y - scroll);
            c.x < r.right() && r.x < c.right() && c.y < r.bottom() && r.y < c.bottom()
        };
        let all = view::cells(&self.st.files, area.w);
        let mut now = before.clone();
        now.extend(all.at.iter().enumerate().filter(|(_, c)| hits(c)).map(|(i, _)| i));
        if self.band.is_none() {
            if let Ok(f) = Frame::new(&self.gfx, (self.px.0 as f32, self.px.1 as f32), 0.0, self.st.pal.accent.alpha(0.22)) {
                let _ = self.root.Children().and_then(|c| c.InsertAtTop(&f.visual));
                self.band = Some(f);
            }
            self.dirty |= topic::VIEW;
        }
        if let Some(f) = &self.band {
            // Never higher than what can be seen.
            let top = r.y.max(area.y);
            let q = rect(r.x, top, r.w, (r.bottom() - top).max(1.0));
            let _ = f.go(crate::surface::px(q, self.scale), 6.0 * self.scale, None, Duration::ZERO);
        }
        if now != self.st.files.chosen {
            self.st.files.lead = now.last().copied();
            self.st.files.chosen = now;
            self.dirty |= topic::VIEW;
        }
    }
    fn unband(&mut self) {
        if let Some(f) = self.band.take() {
            let _ = f.visual.cast::<Visual>().and_then(|v| self.root.Children()?.Remove(&v));
            self.dirty |= topic::VIEW;
        }
    }
    fn release(&mut self, x: i32, y: i32) {
        let (x, y) = self.units(x, y);
        self.unband();
        match self.down.take() {
            Some(Down::Spot(on, p)) => {
                let here = self.spot_at(x, y) == Some((on, Some(p)));
                self.on(on, |cx, s| {
                    let _ = s.page.press(cx, p, None);
                });
                if let Some((a, _)) = self.act_at(on, p).filter(|_| here) {
                    match a {
                        Act::Files(a) => self.act(a),
                        Act::Close => self.later.push(Later::Close),
                        _ => {}
                    }
                }
            }
            Some(Down::File(i, _, true)) => self.act(FileAct::Choose(i)),
            _ => {}
        }
    }
    fn lost(&mut self) {
        self.unband();
        self.pull = None;
        if let Some(Down::Spot(on, p)) = self.down.take() {
            self.on(on, |cx, s| {
                let _ = s.page.press(cx, p, None);
            });
        }
    }
    fn middle(&mut self, x: i32, y: i32) {
        let (x, y) = self.units(x, y);
        let act = self.spot_at(x, y).and_then(|(on, p)| self.act_at(on, p?));
        match act {
            Some((Act::Files(FileAct::Choose(i)), _)) if self.st.files.entries[i].folder => {
                open(Some(&self.st.files.entries[i].path));
            }
            Some((Act::Files(FileAct::Go(p)), _)) => {
                open(Some(&p));
            }
            _ => {}
        }
    }
    /// The folder something would be dropped into there.
    fn drop_at(&mut self, at: Option<(i32, i32)>) -> Option<String> {
        let to = at.and_then(|(x, y)| {
            let (x, y) = self.units(x, y);
            match self.spot_at(x, y).and_then(|(on, p)| self.act_at(on, p?)) {
                Some((Act::Files(FileAct::Choose(i)), _)) if self.st.files.entries.get(i).is_some_and(|e| e.folder) && !self.st.files.in_bin() => Some(self.st.files.entries[i].path.clone()),
                Some((Act::Files(FileAct::Go(p)), _)) => Some(p).filter(|p| p != HOME),
                _ if x > view::NAV => Some(self.st.files.at.clone()).filter(|p| p != HOME),
                _ => None,
            }
        });
        // The folder one is in needs no light of its own.
        let over = to.clone().filter(|t| !same(t, &self.st.files.at));
        if over != self.st.files.over {
            self.st.files.over = over;
            self.dirty |= topic::VIEW;
        }
        to
    }

    // The keyboard.

    fn active(&mut self, on: bool) {
        if !on {
            self.shut_menu();
            self.lost();
        } else if self.files && !self.history.is_empty() && self.st.files.naming.is_none() {
            self.later(Tick::Refresh, 80);
        }
    }
    fn char(&mut self, u: u16) {
        if (0xD800..0xDC00).contains(&u) {
            self.high = u;
            return;
        }
        let pair = [std::mem::take(&mut self.high), u];
        let s = if (0xDC00..0xE000).contains(&u) { &pair[..] } else { &pair[1..] };
        let Some(Ok(c)) = char::decode_utf16(s.iter().copied()).next() else { return };
        if c.is_control() || self.menu.is_some() || crate::win::held(VK_CONTROL) && !crate::win::held(VK_MENU) {
            return;
        }
        if let Some(f) = self.st.field {
            if f == Field::PropKey {
                return;
            }
            // Windows allows none of these in a name.
            if matches!(f, Field::FileName | Field::PropName) && "\\/:*?\"<>|".contains(c) {
                return;
            }
            self.st.drafts.entry(f).or_default().insert(c.encode_utf8(&mut [0; 4]));
            return self.edited(f);
        }
        if !self.files || self.st.files.look.is_some() {
            return;
        }
        // Without a field the letters lead to the file that begins with them.
        if self.typed.1.elapsed().as_millis() > 900 {
            self.typed.0.clear();
        }
        if c == ' ' && self.typed.0.is_empty() {
            return;
        }
        self.typed.0.extend(c.to_lowercase());
        self.typed.1 = Instant::now();
        let f = &self.st.files;
        let again = self.typed.0.chars().all(|x| Some(x) == self.typed.0.chars().next()) && self.typed.0.chars().count() > 1;
        let want = if again { self.typed.0.chars().take(1).collect() } else { self.typed.0.clone() };
        let from = f.lead.map_or(0, |i| if again || want.chars().count() == 1 { i + 1 } else { i });
        let n = f.entries.len();
        if let Some(i) = (0..n).map(|k| (from + k) % n).find(|i| f.entries[*i].name.to_lowercase().starts_with(&want)) {
            self.act(FileAct::Choose(i));
            self.reveal();
        }
    }
    fn edited(&mut self, f: Field) {
        self.dirty |= topic::EDIT;
        match f {
            Field::Files => self.later(Tick::Search, 45),
            Field::FileName | Field::FilePath | Field::PropKey => {}
            f => {
                let t = self.st.draft(f).to_string();
                self.st.sheet.write(f, &t);
                self.dirty |= topic::VIEW;
            }
        }
    }
    /// Typing into a field; `false` for keys that mean something else.
    fn edit_key(&mut self, f: Field, k: VIRTUAL_KEY, ctrl: bool, shift: bool) -> bool {
        let t = self.st.drafts.entry(f).or_default();
        let before = t.text.clone();
        match k {
            VK_LEFT => t.go(if ctrl { Move::WordLeft } else { Move::Left }, shift),
            VK_RIGHT => t.go(if ctrl { Move::WordRight } else { Move::Right }, shift),
            VK_HOME => t.go(Move::Start, shift),
            VK_END => t.go(Move::End, shift),
            VK_BACK => t.delete(if ctrl { Move::WordLeft } else { Move::Left }),
            VK_DELETE => t.delete(if ctrl { Move::WordRight } else { Move::Right }),
            VK_A if ctrl => t.select_all(),
            VK_C | VK_X if ctrl => {
                let s = t.selected();
                if !s.is_empty() {
                    clipboard::write(self.h, &clipboard::Clip::Text(s));
                    if k == VK_X {
                        t.insert("");
                    }
                }
            }
            VK_V if ctrl => {
                if let Some(clipboard::Clip::Text(s)) = clipboard::read(self.h) {
                    let name = matches!(f, Field::FileName | Field::PropName);
                    t.insert(&s.chars().filter(|c| !name || !"\\/:*?\"<>|".contains(*c)).collect::<String>());
                }
            }
            _ => return false,
        }
        let changed = self.st.drafts[&f].text != before;
        self.dirty |= topic::EDIT;
        if changed {
            self.edited(f);
        }
        true
    }
    /// Returns whether the key was for us.
    fn key(&mut self, k: VIRTUAL_KEY) -> bool {
        let held = crate::win::held;
        let (ctrl, shift, alt) = (held(VK_CONTROL), held(VK_SHIFT), held(VK_MENU));
        if self.menu.is_some() {
            return self.menu_key(k);
        }
        if self.st.field == Some(Field::PropKey) && !matches!(k, VK_TAB | VK_ESCAPE | VK_RETURN) {
            if let Some(key) = props::pressed(k.0, ctrl, shift, alt) {
                if let Some(l) = &mut self.st.sheet.new.link {
                    (l.key, l.keys) = (key, folder::keys_of(key));
                    self.st.drafts.insert(Field::PropKey, TextBox::new(&l.keys));
                    self.dirty |= topic::VIEW | topic::EDIT;
                }
            }
            return true;
        }
        if let Some(f) = self.st.field.filter(|_| !alt) {
            match k {
                VK_ESCAPE if f == Field::FileName => self.unname(),
                VK_ESCAPE if f == Field::Files && !self.st.draft(f).is_empty() => self.act(FileAct::Clear),
                VK_ESCAPE => self.field(None),
                VK_RETURN if f == Field::FileName => self.named(),
                VK_TAB if f == Field::FileName => {
                    self.named();
                }
                VK_RETURN if f == Field::FilePath => {
                    match folder::typed(self.st.draft(f)) {
                        Some(p) if std::path::Path::new(&p).is_dir() => self.act(FileAct::Go(p)),
                        Some(p) if self.st.files.choosing => self.give(vec![p]),
                        Some(p) => {
                            util::open(&p);
                            self.field(None);
                        }
                        None => self.say(tr("There is no such place")),
                    }
                }
                VK_RETURN | VK_DOWN if f == Field::Files => {
                    self.field(None);
                    // It is on its way already, unless this came right after the last letter.
                    if self.timers.iter().any(|t| t.0 == Tick::Search) {
                        self.search();
                    }
                    if self.st.files.lead.is_none() && !self.st.files.entries.is_empty() {
                        self.act(FileAct::Choose(0));
                    }
                }
                VK_TAB if self.files => self.field(None),
                VK_TAB => {
                    let on: Vec<Field> = self.page.as_ref().map_or(vec![], |p| p.page.fields());
                    if let Some(i) = on.iter().position(|x| *x == f) {
                        let n = (i + if shift { on.len() - 1 } else { 1 }) % on.len();
                        self.field(Some(on[n]));
                        self.st.drafts.entry(on[n]).or_default().select_all();
                    }
                }
                VK_RETURN => self.act(FileAct::Ok),
                _ => return self.edit_key(f, k, ctrl, shift),
            }
            return true;
        }
        if self.going {
            match k {
                VK_ESCAPE if self.st.going.now.ask.is_some() => self.stop(),
                VK_SPACE | VK_RETURN if self.st.going.now.ask.is_some() => {}
                VK_SPACE if self.st.going.now.end.is_none() => self.act(FileAct::Pause),
                _ => return false,
            }
            return true;
        }
        if !self.files {
            match k {
                VK_ESCAPE => self.later.push(Later::Close),
                VK_RETURN => self.act(FileAct::Ok),
                VK_W if ctrl => self.later.push(Later::Close),
                VK_TAB if ctrl && self.st.sheet.ready => {}
                _ => return false,
            }
            return true;
        }
        match k {
            VK_LEFT if alt => self.act(FileAct::Step(-1)),
            VK_RIGHT if alt => self.act(FileAct::Step(1)),
            VK_UP if alt => self.act(FileAct::Up),
            VK_RETURN if alt => self.act(FileAct::Props),
            VK_D if alt => self.act(FileAct::Path),
            _ if alt && k != VK_F10 => return false,
            // Where there is no way back it leads up.
            VK_BACK => self.act(if self.step > 0 { FileAct::Step(-1) } else { FileAct::Up }),
            VK_ESCAPE if self.st.files.asks() => self.act(FileAct::NotSure),
            VK_RETURN if self.st.files.asks() => self.act(FileAct::Sure),
            // Held down it does not answer its own question.
            VK_DELETE if self.st.files.asks() => {}
            VK_ESCAPE if self.st.files.look.is_some() => self.act(FileAct::Look),
            VK_ESCAPE if !self.st.files.query.is_empty() => self.act(FileAct::Clear),
            VK_ESCAPE if self.st.files.choosing && self.st.files.chosen.is_empty() => self.later.push(Later::Close),
            VK_ESCAPE => {
                self.st.files.chosen.clear();
                self.st.files.cut.clear();
                self.dirty |= topic::VIEW;
            }
            VK_SPACE if !ctrl => self.act(FileAct::Look),
            VK_RETURN => self.open(ctrl),
            VK_F2 => self.rename(),
            VK_F5 => {
                self.read_pins();
                self.plugged();
                self.again()
            }
            VK_DELETE => self.delete(shift),
            VK_A if ctrl => {
                self.st.files.chosen = (0..self.st.files.entries.len()).collect();
                self.dirty |= topic::VIEW;
            }
            VK_C if ctrl && shift => {
                let t = self.paths().iter().map(|p| format!("\"{p}\"")).collect::<Vec<_>>().join("\r\n");
                if !t.is_empty() {
                    clipboard::write(self.h, &clipboard::Clip::Text(t));
                    self.say(tr("Copied"));
                }
            }
            VK_C if ctrl => self.clip(false),
            VK_X if ctrl => self.clip(true),
            VK_V if ctrl => self.paste(),
            VK_N if ctrl && shift => self.act(FileAct::NewFolder),
            VK_N if ctrl => {
                open(Some(&self.st.files.at));
            }
            VK_W if ctrl => self.later.push(Later::Close),
            VK_F | VK_E if ctrl => self.field(Some(Field::Files)),
            VK_F3 | VK_TAB => self.field(Some(Field::Files)),
            VK_L if ctrl => self.act(FileAct::Path),
            VK_H if ctrl => self.act(FileAct::Secret),
            VK_APPS => self.right_by_key(),
            VK_F10 if shift => self.right_by_key(),
            VK_UP | VK_DOWN | VK_LEFT | VK_RIGHT | VK_HOME | VK_END | VK_PRIOR | VK_NEXT => self.arrow(k, ctrl, shift),
            _ => return false,
        }
        true
    }
    fn arrow(&mut self, k: VIRTUAL_KEY, ctrl: bool, shift: bool) {
        let area = view::area(&self.st.files, self.page_rect());
        let all = view::cells(&self.st.files, area.w);
        let f = &mut self.st.files;
        let n = f.entries.len();
        if n == 0 {
            return;
        }
        let was = f.lead.filter(|i| *i < n);
        let to = match (was, k) {
            (_, VK_HOME) => 0,
            (_, VK_END) => n - 1,
            (None, _) => 0,
            (Some(i), VK_LEFT) => i.saturating_sub(1),
            (Some(i), VK_RIGHT) => (i + 1).min(n - 1),
            (Some(i), k) => {
                // The nearest one in the row above or below, also across headings.
                let (at, rows) = (all.at[i], if matches!(k, VK_PRIOR | VK_NEXT) { (area.h / all.at[i].h).floor().max(1.0) } else { 1.0 });
                let up = matches!(k, VK_UP | VK_PRIOR);
                let aim = at.cy() + if up { -rows } else { rows } * (at.h + if all.across == 1 { 2.0 } else { 6.0 });
                let far = |r: &Rect| (r.cy() - aim).abs() * 4.0 + (r.cx() - at.cx()).abs();
                let there = all.at.iter().enumerate().filter(|(_, r)| if up { r.cy() < at.cy() - 1.0 } else { r.cy() > at.cy() + 1.0 });
                there.min_by(|a, b| far(a.1).total_cmp(&far(b.1))).map_or(i, |x| x.0)
            }
        };
        if shift {
            // From where one began to where one is now.
            let from = was.unwrap_or(0);
            let start = if f.chosen.first() == Some(&from) { f.chosen.last().copied().unwrap_or(from) } else { f.chosen.first().copied().unwrap_or(from) };
            let start = if f.chosen.len() <= 1 { from } else { start };
            f.chosen = (start.min(to)..=start.max(to)).collect();
        } else if !ctrl {
            f.chosen = BTreeSet::from([to]);
        }
        f.lead = Some(to);
        self.dirty |= topic::VIEW;
        if self.st.files.look.is_some() {
            self.look();
        }
        self.reveal();
    }

    // The menu of the right button. It has a window of its own, because it may be larger than this one.

    fn right_by_key(&mut self) {
        let f = &self.st.files;
        let area = view::area(f, self.page_rect());
        let at = f.lead.filter(|i| f.chosen.contains(i)).and_then(|i| view::cells(f, area.w).at.get(i).copied());
        let (x, y) = at.map_or((area.x + 20.0, area.y + 20.0), |r| (area.x + r.x + r.w.min(80.0), (area.y + r.cy() - self.scrolled()).clamp(area.y, area.bottom())));
        let paths = self.paths();
        self.ask((x * self.scale) as i32, (y * self.scale) as i32, paths, None);
    }
    /// Whether the pointer is to be followed outside the window as well.
    fn right_down(&mut self, x: i32, y: i32) -> bool {
        let (ux, uy) = self.units(x, y);
        let there = self.files && self.look.is_none() && self.down.is_none() && !self.st.files.entries.is_empty() && view::area(&self.st.files, self.page_rect()).contains(ux, uy);
        self.pull = there.then(|| (ux, uy + self.scrolled()));
        there
    }
    fn right_up(&mut self, x: i32, y: i32) {
        let drew = self.pull.take().is_some() && self.band.is_some();
        if !drew {
            // The left button may be holding something.
            return if self.down.is_none() { self.right(x, y) };
        }
        self.unband();
        self.down = None;
        self.shut_menu();
        if self.st.files.naming.is_some() {
            self.named();
        }
        let p = self.paths();
        self.ask(x, y, p, None);
    }
    fn right(&mut self, x: i32, y: i32) {
        self.shut_menu();
        if !self.files || self.look.is_some() {
            return;
        }
        let (ux, uy) = self.units(x, y);
        let hit = self.spot_at(ux, uy);
        if self.st.files.naming.is_some() {
            self.named();
        }
        match hit.and_then(|(on, p)| self.act_at(on, p?)) {
            Some((Act::Files(FileAct::Choose(i)), _)) => {
                if !self.st.files.chosen.contains(&i) {
                    self.act(FileAct::Choose(i));
                }
                let p = self.paths();
                self.ask(x, y, p, None);
            }
            Some((Act::Files(FileAct::Go(p)), _)) if ux < view::NAV => self.ask(x, y, vec![], Some(p)),
            None if ux > view::NAV && uy > view::HEAD => {
                if !self.st.files.chosen.is_empty() {
                    self.st.files.chosen.clear();
                    self.dirty |= topic::VIEW;
                }
                self.ask(x, y, vec![], None);
            }
            _ => {}
        }
    }
    /// Begin a menu at this point of the window.
    fn new_menu(&mut self, x: i32, y: i32) -> u32 {
        let mut p = POINT { x, y };
        unsafe {
            let _ = ClientToScreen(hwnd(self.h), &mut p);
        }
        let n = self.st.desk.number + 1;
        let shift = crate::win::held(VK_SHIFT);
        self.st.desk = Desk { number: n, click: Click { x: p.x, y: p.y, shift, ..Default::default() }, ..Default::default() };
        n
    }
    fn ask(&mut self, x: i32, y: i32, mut paths: Vec<String>, mut place: Option<String>) {
        let n = self.new_menu(x, y);
        // A drive is the same thing at home as on the left.
        if self.st.files.home() && paths.len() == 1 {
            place = paths.pop();
        }
        (self.about, self.place, self.looks) = (paths, place, false);
        // Windows has something to say about files, not about our own places.
        let own = self.place.as_ref().is_some_and(|p| p == HOME || p == BIN || !p.ends_with(":\\")) || self.place.is_none() && (self.st.files.in_bin() || self.about.is_empty() && self.inside().is_none());
        let files: Vec<String> = self.place.clone().map_or(self.about.clone(), |p| vec![p]);
        if own || !context::ask_paths(&self.link.post(Msg::DeskMenu), n, self.st.desk.click, &self.st.files.at.clone(), &files) {
            return self.open_menu(vec![]);
        }
        // Without an answer ours is better than nothing.
        self.later(Tick::Menu, 1500);
    }
    fn answer(&mut self, a: Answer) {
        if a.menu != self.st.desk.number {
            return;
        }
        let v: Vec<Entry> = a.entries.unwrap_or_default();
        // Views and orders are ours here.
        if a.part >= VIEWS {
            return;
        }
        if a.part == 0 {
            if self.menu.is_none() && self.timers.iter().any(|t| t.0 == Tick::Menu) {
                self.open_menu(v);
            }
            return;
        }
        self.st.desk.parts.insert(a.part, pictured(v));
        self.dirty |= topic::VIEW;
    }
    fn open_menu(&mut self, theirs: Vec<Entry>) {
        self.cancel(Tick::Menu);
        let v = self.entries(theirs);
        if v.is_empty() {
            return;
        }
        self.st.desk.parts.insert(0, pictured(v));
        for (part, list) in self.own_parts() {
            self.st.desk.parts.insert(part, pictured(list));
        }
        let c = self.st.desk.click;
        let mid = util::monitor_at(c.x, c.y);
        let Some(m) = util::monitors().into_iter().find(|m| m.id == mid) else { return };
        let scale = m.scale * self.st.cfg.general.size.factor();
        let ctx = Ctx { apps: 0, monitor: m.id, w: m.w as f32 / scale, h: m.h as f32 / scale };
        let what = What::Menu(Menu::Desk(self.st.desk.number));
        let (x, y) = ((c.x - m.x) as f32 / scale, (c.y - m.y) as f32 / scale);
        let size = views::size(&self.st, &self.gfx.shared, ctx, &what);
        let r = layout::at(&self.st, ctx, x, y, size);
        let cx = Cx { gfx: &self.gfx, st: &self.st, motion: self.motion, ctx, scale, lens: &self.lens };
        let make = || -> Result<Surface> {
            let s = Surface::new(&cx, &self.style, (m.w as f32, m.h as f32), &what, r, ((x - r.x) / r.w, (y - r.y) / r.h))?;
            self.pop_root.Children()?.InsertAtTop(&s.glass.root)?;
            s.glass.show()?;
            s.glass.pop_in((x * scale, y * scale), self.motion.popover())?;
            Ok(s)
        };
        let Ok(s) = make() else { return };
        self.menu = Some(Pop { main: s, sub: None, m: m.clone(), ctx, scale, hover: None, focus: None });
        unsafe {
            let _ = SetWindowPos(hwnd(self.pop), Some(HWND_TOPMOST), m.x, m.y, m.w, m.h, SWP_NOACTIVATE | SWP_SHOWWINDOW);
        }
    }
    fn shut_menu(&mut self) {
        self.cancel(Tick::Menu);
        self.cancel(Tick::Part);
        let Some(p) = self.menu.take() else { return };
        let time = self.motion.popover().mul_f32(0.7);
        for s in [Some(p.main), p.sub].into_iter().flatten() {
            let _ = s.glass.pop_out(time);
            self.old.push((s, true, Instant::now() + time + Duration::from_millis(40)));
        }
    }
    fn menu_hit(&self, x: i32, y: i32) -> Option<(bool, Option<Place>)> {
        let p = self.menu.as_ref()?;
        let (x, y) = (x as f32 / p.scale, y as f32 / p.scale);
        let sub = p.sub.as_ref().and_then(|s| s.local(x, y).map(|q| (true, s.page.hit(q.0, q.1))));
        sub.or_else(|| p.main.local(x, y).map(|q| (false, p.main.page.hit(q.0, q.1))))
    }
    /// One of the two pieces of the menu, with what painting needs.
    fn on_menu<R>(&mut self, sub: bool, f: impl FnOnce(&Cx, &mut Surface) -> R) -> Option<R> {
        let p = self.menu.as_mut()?;
        let cx = Cx { gfx: &self.gfx, st: &self.st, motion: self.motion, ctx: p.ctx, scale: p.scale, lens: &self.lens };
        let s = if sub { p.sub.as_mut()? } else { &mut p.main };
        Some(f(&cx, s))
    }
    fn menu_act(&self, sub: bool, at: Place) -> Option<Act> {
        let p = self.menu.as_ref()?;
        (if sub { p.sub.as_ref()? } else { &p.main }).page.spot(at).map(|s| s.act.clone())
    }
    fn menu_moved(&mut self, x: i32, y: i32) {
        let at = self.menu_hit(x, y).and_then(|(s, p)| p.map(|p| (s, p)));
        let Some(p) = &mut self.menu else { return };
        if p.hover == at {
            return;
        }
        let was = std::mem::replace(&mut p.hover, at);
        self.menu_focus(None);
        if let Some((s, _)) = was.filter(|w| at.is_none_or(|a| a.0 != w.0)) {
            self.on_menu(s, |cx, s| s.page.hover(cx, None));
        }
        if let Some((s, q)) = at {
            self.on_menu(s, |cx, s| s.page.hover(cx, Some(q)));
        }
        match at.and_then(|(s, q)| self.menu_act(s, q).map(|a| (s, a))) {
            Some((false, Act::DeskMore(n, _))) if self.st.desk.open == Some(n) => self.cancel(Tick::Part),
            // On the way to an open part the pointer may cross other entries.
            Some((false, _)) => self.later(Tick::Part, if self.st.desk.open.is_some() { 240 } else { 120 }),
            _ => self.cancel(Tick::Part),
        }
    }
    fn rest(&mut self) {
        let Some((false, q)) = self.menu.as_ref().and_then(|p| p.hover) else { return };
        match self.menu_act(false, q) {
            Some(Act::DeskMore(n, _)) => {
                if self.st.desk.parts.contains_key(&n) {
                    self.part(n, None, false, q);
                } else {
                    self.later(Tick::Part, 60);
                }
            }
            _ => self.shut_part(),
        }
    }
    fn shut_part(&mut self) {
        self.st.desk.open = None;
        let time = self.motion.popover().mul_f32(0.6);
        if let Some(s) = self.menu.as_mut().and_then(|p| p.sub.take()) {
            let _ = s.glass.pop_out(time);
            self.old.push((s, true, Instant::now() + time + Duration::from_millis(40)));
        }
        self.dirty |= topic::VIEW;
    }
    /// Open what is behind an entry, beside it.
    fn part(&mut self, n: u32, back: Option<u32>, from_sub: bool, q: Place) {
        let what = What::Menu(Menu::DeskPart(self.st.desk.number, n, back));
        let Some(p) = &self.menu else { return };
        let (ctx, scale, menu) = (p.ctx, p.scale, p.main.rect);
        let row = if from_sub { p.sub.as_ref().map(|s| s.rect.y + 7.0) } else { p.main.page.place(q).map(|r| r.y + menu.y) };
        let y = row.unwrap_or(menu.y);
        if !from_sub {
            self.st.desk.open = Some(n);
        }
        let size = views::size(&self.st, &self.gfx.shared, ctx, &what);
        let r = layout::beside(&self.st, ctx, menu, y, size);
        let over = (p.m.w as f32, p.m.h as f32);
        let old = self.menu.as_mut().and_then(|p| p.sub.take());
        let time = self.motion.popover();
        if let Some(s) = old {
            let _ = s.glass.pop_out(time.mul_f32(0.6));
            self.old.push((s, true, Instant::now() + time));
        }
        let cx = Cx { gfx: &self.gfx, st: &self.st, motion: self.motion, ctx, scale, lens: &self.lens };
        let left = r.x < menu.x;
        let edge = if left { r.right() } else { r.x };
        let make = || -> Result<Surface> {
            let s = Surface::new(&cx, &self.style, over, &what, r, (if left { 1.0 } else { 0.0 }, ((y - r.y) / r.h).clamp(0.0, 1.0)))?;
            self.pop_root.Children()?.InsertAtTop(&s.glass.root)?;
            s.glass.show()?;
            s.glass.pop_in((edge * scale, y * scale), time)?;
            Ok(s)
        };
        if let (Ok(s), Some(p)) = (make(), &mut self.menu) {
            p.sub = Some(s);
            if p.hover.is_some_and(|h| h.0) {
                p.hover = None;
            }
        }
        self.dirty |= topic::VIEW;
    }
    fn menu_press(&mut self, x: i32, y: i32) {
        match self.menu_hit(x, y) {
            None => self.shut_menu(),
            Some((s, Some(q))) => {
                self.on_menu(s, |cx, s| s.page.press(cx, q, None));
            }
            _ => {}
        }
    }
    fn menu_release(&mut self, x: i32, y: i32) {
        if let Some((s, Some(q))) = self.menu_hit(x, y) {
            self.menu_do(s, q);
        }
    }
    fn menu_do(&mut self, sub: bool, q: Place) {
        match self.menu_act(sub, q) {
            Some(Act::DeskMore(n, back)) if self.st.desk.parts.contains_key(&n) => self.part(n, back, sub, q),
            Some(Act::Desk(n)) => {
                let e = self.st.desk.parts.values().flatten().find(|e| e.0.id == n && !e.0.line && e.0.more.is_none()).map(|e| e.0.clone());
                self.shut_menu();
                if let Some(e) = e {
                    self.entry(e);
                }
            }
            _ => {}
        }
    }
    fn menu_focus(&mut self, at: Option<(bool, Place)>) {
        let Some(p) = &mut self.menu else { return };
        let was = std::mem::replace(&mut p.focus, at);
        if was == at {
            return;
        }
        for (s, q) in [was.map(|w| (w.0, None)), at.map(|a| (a.0, Some(a.1)))].into_iter().flatten() {
            self.on_menu(s, |cx, s| {
                let what = s.what.clone();
                s.page.focus(cx, &what, q)
            });
        }
    }
    fn menu_key(&mut self, k: VIRTUAL_KEY) -> bool {
        let Some(p) = &self.menu else { return false };
        let at = p.focus;
        let sub = at.is_some_and(|a| a.0) && p.sub.is_some();
        match k {
            VK_ESCAPE | VK_LEFT if sub => {
                let open = self.st.desk.open;
                self.shut_part();
                let back = self.menu.as_ref().and_then(|p| p.main.page.order().into_iter().find(|q| matches!(p.main.page.spot(*q).map(|s| &s.act), Some(Act::DeskMore(n, _)) if Some(*n) == open)));
                self.menu_focus(back.map(|b| (false, b)));
            }
            VK_ESCAPE | VK_MENU | VK_APPS => self.shut_menu(),
            VK_UP | VK_DOWN | VK_TAB | VK_HOME | VK_END => {
                let order = (if sub { p.sub.as_ref().unwrap() } else { &p.main }).page.order();
                if order.is_empty() {
                    return true;
                }
                let n = order.len();
                let i = at.and_then(|a| order.iter().position(|q| *q == a.1));
                let to = match (i, k) {
                    (_, VK_HOME) | (None, VK_DOWN | VK_TAB) => 0,
                    (_, VK_END) | (None, _) => n - 1,
                    (Some(i), VK_UP) => (i + n - 1) % n,
                    (Some(i), _) => (i + 1) % n,
                };
                self.menu_focus(Some((sub, order[to])));
            }
            VK_RETURN | VK_SPACE | VK_RIGHT => {
                let Some((s, q)) = at else { return true };
                let more = matches!(self.menu_act(s, q), Some(Act::DeskMore(..)));
                if k != VK_RIGHT || more {
                    self.menu_do(s, q);
                    if more {
                        let first = self.menu.as_ref().and_then(|p| p.sub.as_ref()?.page.order().first().copied());
                        self.menu_focus(first.map(|f| (true, f)));
                    }
                }
            }
            _ => {}
        }
        true
    }

    /// Ours and those of Windows together.
    fn entries(&self, theirs: Vec<Entry>) -> Vec<Entry> {
        let ours = |id: u32, label: &str| Entry { id, label: label.into(), ..Default::default() };
        let line = || Entry { line: true, ..Default::default() };
        let f = &self.st.files;
        if self.looks {
            let mut v = self.own_parts().remove(0).1;
            if f.at != HOME && f.query.is_empty() {
                v.extend([line(), ours(LOOKS, "Sort by").more(SORTS)]);
            }
            return v;
        }
        if let Some(p) = &self.place {
            let mut v = vec![ours(OPEN, tr("Open")), ours(WINDOW, tr("Open in new window"))];
            if p == BIN {
                v.extend([line(), ours(EMPTY, tr("Empty the Recycle Bin"))]);
            } else if drives::is_shell(p) {
                v.extend([line(), ours(DETAILS, tr("Properties"))]);
            } else if p != HOME {
                v.extend([line(), if f.pinned(p) { ours(UNPIN, tr("Unpin from Quick access")) } else { ours(PINS, tr("Pin to Quick access")) }]);
                v.extend(theirs.into_iter().filter(|e| e.line || !DOUBLE.contains(&e.verb.as_str()) && !matches!(e.verb.as_str(), "open" | "opennewwindow" | "opennewtab" | "properties" | "rename" | "copy" | "cut" | "link" | "delete" | "copyaspath")));
                v.extend([line(), ours(DETAILS, tr("Properties"))]);
            }
            return context::tidy(v);
        }
        if f.in_bin() {
            if self.about.is_empty() {
                return vec![ours(LOOKS, "View").more(VIEWS), ours(LOOKS, "Sort by").more(SORTS), line(), ours(REFRESH, tr("Refresh")), ours(EMPTY, tr("Empty the Recycle Bin"))];
            }
            return vec![ours(RESTORE, tr("Restore")), line(), ours(REMOVE, tr("Delete for good"))];
        }
        if self.about.is_empty() {
            let mut v = vec![ours(LOOKS, "View").more(VIEWS)];
            if f.at != HOME {
                v.push(ours(LOOKS, "Sort by").more(SORTS));
            }
            v.push(ours(REFRESH, tr("Refresh")));
            if self.inside().is_some() {
                v.extend([line(), Entry { off: !folder::can_paste(), ..ours(PASTE, tr("Paste")) }, ours(NEW, tr("New folder")), line()]);
                v.push(if f.pinned(&f.at) { ours(UNPIN, tr("Unpin from Quick access")) } else { ours(PINS, tr("Pin to Quick access")) });
                v.push(line());
                v.extend(theirs.into_iter().filter(|e| e.line || !matches!(e.verb.as_str(), "paste" | "pastelink" | "properties" | "undo" | "redo") && !DOUBLE.contains(&e.verb.as_str())));
                v.extend([line(), ours(DETAILS, tr("Properties"))]);
            }
            return context::tidy(v);
        }
        // Files. What Windows would do in ways of its own is done here.
        let one = f.picked();
        let folder = matches!(one[..], [e] if e.folder);
        let mut v = vec![ours(OPEN, tr("Open"))];
        if folder {
            v.push(ours(WINDOW, tr("Open in new window")));
        } else if one.len() == 1 {
            v.push(ours(LOOKING, tr("Preview")));
        }
        if !f.query.is_empty() {
            v.push(ours(SHOW, tr("Show in its folder")));
        }
        if folder {
            v.push(if f.pinned(&one[0].path) { ours(UNPIN, tr("Unpin from Quick access")) } else { ours(PINS, tr("Pin to Quick access")) });
        }
        v.push(line());
        v.extend([ours(CUT, tr("Cut")), ours(COPY, tr("Copy")), ours(MOVE, tr("Move to"))]);
        if one.len() == 1 {
            v.push(ours(RENAME, tr("Rename")));
        }
        v.extend([ours(REMOVE, tr("Delete")), line()]);
        v.extend(theirs.into_iter().filter(|e| e.line || !matches!(e.verb.as_str(), "open" | "opennewwindow" | "opennewtab" | "properties" | "rename" | "copy" | "cut" | "delete") && !DOUBLE.contains(&e.verb.as_str())));
        v.extend([line(), ours(DETAILS, tr("Properties"))]);
        context::tidy(v)
    }
    fn own_parts(&self) -> Vec<(u32, Vec<Entry>)> {
        let f = &self.st.files;
        let one = |id, label: &str, on| Entry { id, label: label.into(), checked: on, radio: true, ..Default::default() };
        let by = [("Name", Sort::Name), ("Date modified", Sort::Date), ("Item type", Sort::Type), ("Size", Sort::Size)];
        let mut sorts: Vec<Entry> = by.iter().enumerate().map(|(i, (l, s))| one(SORT + i as u32, l, f.sort == *s)).collect();
        sorts.push(Entry { line: true, ..Default::default() });
        sorts.extend([one(SORT + 8, "Ascending", !f.down), one(SORT + 9, "Descending", f.down)]);
        let line = Entry { line: true, ..Default::default() };
        let secret = Entry { radio: false, ..one(VIEW + 2, "Hidden files", f.secret) };
        vec![(VIEWS, vec![one(VIEW, "Large icons", !f.list), one(VIEW + 1, "Details", f.list), line, secret]), (SORTS, sorts)]
    }
    fn entry(&mut self, e: Entry) {
        let target = self.place.clone().or_else(|| self.about.first().cloned()).unwrap_or(self.st.files.at.clone());
        match e.id {
            OPEN => match self.place.clone() {
                Some(p) => self.act(FileAct::Go(p)),
                None => self.open(false),
            },
            WINDOW => {
                open(Some(&target));
            }
            LOOKING => self.look(),
            SHOW => {
                if let Some(d) = folder::parent(&target) {
                    self.select = vec![target];
                    self.go(d, 1.0);
                }
            }
            PINS => self.pin(&target, true),
            UNPIN => self.pin(&target, false),
            CUT => self.clip(true),
            COPY => self.clip(false),
            MOVE => self.act(FileAct::Move),
            RENAME => self.rename(),
            REMOVE => self.delete(false),
            RESTORE => self.act(FileAct::Restore),
            EMPTY => self.act(FileAct::Empty),
            PASTE => self.paste(),
            NEW => self.act(FileAct::NewFolder),
            REFRESH => self.again(),
            DETAILS => {
                let p = if self.place.is_some() || self.about.is_empty() { vec![target] } else { self.about.clone() };
                self.about_these(p);
            }
            VIEW => self.act(FileAct::List(false)),
            n if n == VIEW + 1 => self.act(FileAct::List(true)),
            n if n == VIEW + 2 => self.act(FileAct::Secret),
            n if (SORT..SORT + 4).contains(&n) => {
                self.st.files.sort = [Sort::Name, Sort::Date, Sort::Type, Sort::Size][(n - SORT) as usize];
                self.sorted();
            }
            n if n == SORT + 8 || n == SORT + 9 => {
                self.st.files.down = n == SORT + 9;
                self.sorted();
            }
            n => {
                if e.verb == "eject" {
                    // Nothing of ours may hold on to it.
                    self.serial.fetch_add(1, SeqCst);
                    self.watch.off();
                    if self.st.files.at.starts_with(&target) {
                        self.go(HOME.into(), -1.0);
                    }
                    std::thread::sleep(Duration::from_millis(450));
                }
                // Something of Windows or another program. What it makes new gets its name at once.
                if e.verb != "eject" && self.about.is_empty() && self.place.is_none() {
                    self.await_new(e.verb.is_empty() || e.verb.starts_with('.') || e.verb == "newfolder");
                }
                context::run(&self.link.post(Msg::DeskMenu), self.st.desk.number, n);
            }
        }
    }
}

// Numbers of our own entries, above those of Windows.
const OPEN: u32 = 0x9101;
const WINDOW: u32 = 0x9102;
const LOOKING: u32 = 0x9103;
const SHOW: u32 = 0x9104;
const PINS: u32 = 0x9105;
const UNPIN: u32 = 0x9106;
const CUT: u32 = 0x9107;
const COPY: u32 = 0x9108;
const MOVE: u32 = 0x9109;
const RENAME: u32 = 0x910a;
const REMOVE: u32 = 0x910b;
const RESTORE: u32 = 0x910c;
const EMPTY: u32 = 0x910d;
const PASTE: u32 = 0x910e;
const NEW: u32 = 0x910f;
const REFRESH: u32 = 0x9110;
const DETAILS: u32 = 0x9111;
const LOOKS: u32 = 0x9112;
const VIEW: u32 = 0x9120;
const SORT: u32 = 0x9130;
/// Behind entries; the same numbers the menu of the desktop has for them.
const VIEWS: u32 = 0x8000;
const SORTS: u32 = 0x8001;
/// What Windows calls things we do ourselves.
const DOUBLE: [&str; 4] = ["pintohome", "unpinfromhome", "pintohomefile", "removefromhome"];
/// The picture in front of one of our entries.
pub fn glyph(id: u32) -> Option<char> {
    Some(match id {
        OPEN => g::FOLDER,
        WINDOW => g::WINDOW,
        LOOKING => g::EYE,
        SHOW => g::PLACE,
        PINS => g::PIN,
        UNPIN => g::UNPIN,
        CUT => '\u{E8C6}',
        COPY => g::COPY,
        MOVE => g::MOVE,
        RENAME => '\u{E8AC}',
        REMOVE | EMPTY => g::DELETE,
        RESTORE => g::RESTART,
        PASTE => g::PASTE,
        NEW => g::ADD,
        REFRESH => '\u{E72C}',
        DETAILS => g::INFO,
        _ => return None,
    })
}
/// Whether it takes something away.
pub fn is_bad(id: u32) -> bool {
    matches!(id, REMOVE | EMPTY)
}
trait More {
    fn more(self, part: u32) -> Self;
}
impl More for Entry {
    fn more(mut self, part: u32) -> Self {
        (self.id, self.more) = (0, Some(part));
        self
    }
}
fn pictured(v: Vec<Entry>) -> Vec<(Entry, Option<Rc<Bitmap>>)> {
    v.into_iter().map(|e| (e.pic.as_ref().and_then(|p| p.pixels()).map(|p| Bitmap::new(p.w, p.h, p.bgra)), e)).map(|(p, e)| (e, p)).collect()
}

fn ctx(px: (i32, i32), scale: f32) -> Ctx {
    Ctx { apps: 0, monitor: 0, w: px.0 as f32 / scale, h: px.1 as f32 / scale }
}
fn modified() -> Option<std::time::SystemTime> {
    crate::app::file("config.toml").metadata().ok()?.modified().ok()
}
/// What is in a file, if that is text.
fn plain_text(b: &[u8]) -> Option<String> {
    let s = match b {
        [0xff, 0xfe, r @ ..] => String::from_utf16_lossy(&r.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect::<Vec<_>>()),
        [0xef, 0xbb, 0xbf, r @ ..] => String::from_utf8_lossy(r).into_owned(),
        _ if b.contains(&0) => return None,
        _ => match std::str::from_utf8(b) {
            Ok(s) => s.into(),
            // Cut in the middle of a letter, or in an older alphabet.
            Err(e) if e.valid_up_to() + 4 > b.len() => String::from_utf8_lossy(&b[..e.valid_up_to()]).into_owned(),
            Err(_) => return None,
        },
    };
    let lines: Vec<&str> = s.lines().take(60).collect();
    (!s.trim().is_empty()).then(|| lines.join("\n").replace('\t', "    "))
}

/// Takes what is dropped, and lets the folder under the pointer decide what becomes of it.
#[implement(IDropTarget)]
struct Target {
    win: isize,
    inner: RefCell<Option<(String, Option<IDropTarget>)>>,
    data: RefCell<Option<IDataObject>>,
    helper: Option<IDropTargetHelper>,
}
impl Target {
    fn over(&self, keys: MODIFIERKEYS_FLAGS, pt: &POINTL, may: DROPEFFECT) -> DROPEFFECT {
        let at = into_client(hwnd(self.win), (pt.x, pt.y));
        let to = with(|w| w.drop_at(Some(at))).flatten();
        let Some(data) = self.data.borrow().clone() else { return DROPEFFECT_NONE };
        let was = self.inner.borrow().as_ref().map(|i| i.0.clone());
        let mut effect = may;
        unsafe {
            if was != to {
                if let Some((_, Some(t))) = self.inner.take() {
                    let _ = t.DragLeave();
                }
                let Some(to) = to.clone() else { return DROPEFFECT_NONE };
                // Moving something to where it is would only be a question from Windows.
                let t = if folder::at_home(&data, &to) && keys.0 & MK_CONTROL.0 == 0 { None } else { folder::target(&to).ok() };
                if let Some(t) = &t {
                    let _ = t.DragEnter(&data, keys, *pt, &mut effect);
                }
                let any = t.is_some();
                self.inner.replace(Some((to, t)));
                return if any { effect } else { DROPEFFECT_NONE };
            }
            match &*self.inner.borrow() {
                Some((_, Some(t))) => {
                    let _ = t.DragOver(keys, *pt, &mut effect);
                    effect
                }
                _ => DROPEFFECT_NONE,
            }
        }
    }
    fn end(&self) {
        self.data.replace(None);
        with(|w| w.drop_at(None));
    }
}
impl IDropTarget_Impl for Target_Impl {
    fn DragEnter(&self, d: Ref<IDataObject>, keys: MODIFIERKEYS_FLAGS, pt: &POINTL, out: *mut DROPEFFECT) -> Result<()> {
        unsafe {
            self.data.replace(d.cloned());
            self.inner.replace(None);
            *out = self.over(keys, pt, *out);
            if let (Some(h), Some(d)) = (&self.helper, d.as_ref()) {
                let _ = h.DragEnter(hwnd(self.win), d, &POINT { x: pt.x, y: pt.y }, *out);
            }
        }
        Ok(())
    }
    fn DragOver(&self, keys: MODIFIERKEYS_FLAGS, pt: &POINTL, out: *mut DROPEFFECT) -> Result<()> {
        unsafe {
            *out = self.over(keys, pt, *out);
            if let Some(h) = &self.helper {
                let _ = h.DragOver(&POINT { x: pt.x, y: pt.y }, *out);
            }
        }
        Ok(())
    }
    fn DragLeave(&self) -> Result<()> {
        unsafe {
            if let Some(h) = &self.helper {
                let _ = h.DragLeave();
            }
            if let Some((_, Some(t))) = self.inner.take() {
                let _ = t.DragLeave();
            }
        }
        self.end();
        Ok(())
    }
    fn Drop(&self, d: Ref<IDataObject>, keys: MODIFIERKEYS_FLAGS, pt: &POINTL, out: *mut DROPEFFECT) -> Result<()> {
        unsafe {
            let may = *out;
            *out = self.over(keys, pt, may);
            if let (Some(h), Some(d)) = (&self.helper, d.as_ref()) {
                let _ = h.Drop(d, &POINT { x: pt.x, y: pt.y }, *out);
            }
            let inner = self.inner.take();
            // Files of a disk into a folder of a disk we carry ourselves, and show it. With the right button Windows asks what to do.
            let own = match (&inner, d.as_ref()) {
                (Some((to, Some(t))), Some(d)) if keys.0 & MK_RBUTTON.0 == 0 && std::path::Path::new(to).is_dir() => {
                    let p = folder::paths_in(d);
                    let job = match *out & (DROPEFFECT_COPY | DROPEFFECT_MOVE) {
                        _ if p.is_empty() => None,
                        DROPEFFECT_COPY => Some(Job::Copy(p, to.clone())),
                        DROPEFFECT_MOVE => Some(Job::Move(p, to.clone())),
                        _ => None,
                    };
                    job.filter(|_| t.DragLeave().is_ok())
                }
                _ => None,
            };
            if let Some(job) = own {
                // Of a move the source must not know: it would delete what it thinks was only copied.
                *out = if matches!(job, Job::Copy(..)) { DROPEFFECT_COPY } else { DROPEFFECT_NONE };
                with(|w| w.work(job, vec![]));
            } else if let (Some((_, Some(t))), Some(d)) = (inner, d.as_ref()) {
                *out = may;
                let _ = t.Drop(d, keys, *pt, out);
            } else {
                *out = DROPEFFECT_NONE;
            }
        }
        self.end();
        with(|w| w.later(Tick::Refresh, 200));
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_is_told_from_other_files() {
        assert_eq!(plain_text(b"a\tb\nc").as_deref(), Some("a    b\nc"));
        assert_eq!(plain_text(b"MZ\0\0"), None);
        assert_eq!(plain_text(&[0xff, 0xfe, b'h', 0, b'i', 0]).as_deref(), Some("hi"));
        assert_eq!(plain_text("za\u{17c}".as_bytes()[..3].into()).as_deref(), Some("za"));
        assert_eq!(plain_text(b"  \n "), None);
    }
    #[test]
    fn every_entry_of_ours_has_a_picture() {
        for id in OPEN..=DETAILS {
            assert!(glyph(id).is_some(), "{id:#x}");
        }
        assert!(is_bad(REMOVE) && !is_bad(COPY));
    }
}
