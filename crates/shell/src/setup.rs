//! The window in which Styled is installed, brought up to date and removed: one piece of glass with the mark of the app,
//! which puts itself together, works while something is being done, and says when it is.
//!
//! What happens is told by a thread of its own, step after step, see `Talk`; this one only paints and listens.
use crate::ui::{g, measure as pane, shine};
use std::cell::RefCell;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::time::{Duration, Instant};
use styled_compose::glass::Shape;
use styled_compose::painter::{Align, Painter, TextStyle};
use styled_compose::{Backdrop, Gfx, Glass, GlassStyle, Layer};
use styled_core::color::{rgb, Color, Palette};
use styled_core::config::{self, Config, MotionSpeed, MotionStyle, Theme};
use styled_core::{rect, Rect, APP};
use styled_motion::{Animated, Motion, Speed, Spring, Style};
use styled_platform::util;
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::Graphics::Gdi::{CreateRectRgn, ScreenToClient, SetWindowRgn};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::WinRT::Composition::ICompositorDesktopInterop;
use windows::Win32::System::WinRT::*;
use windows::Win32::UI::Controls::WM_MOUSELEAVE;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::UI::Composition::ContainerVisual;
use windows::UI::Composition::Desktop::DesktopWindowTarget;

const CLASS: PCWSTR = w!("StyledSetup");
/// The other thread has said something.
const SAID: u32 = WM_APP + 1;
/// The buttons for the keyboard and for screen readers have numbers from here on.
const FIRST: usize = 100;

const W: f32 = 392.0;
/// Around the glass, for its shadow.
const AROUND: f32 = 44.0;
/// No step is higher than this.
const HIGH: f32 = 580.0;
const PAD: f32 = 24.0;
const MARK: f32 = 62.0;
const TOP: f32 = 40.0;
const ROW: f32 = 60.0;
const GAP: f32 = 8.0;
const FOOT: f32 = 44.0;
/// The size of the words below the title of a row.
const SUB: f32 = 11.5;

#[derive(Clone, Copy, PartialEq)]
pub enum Mark {
    Rest,
    /// Its panes change places for as long as it takes.
    Busy,
    Done,
    /// The panes have drifted apart.
    Gone,
    Failed,
}
pub struct Row {
    pub title: String,
    pub sub: String,
    pub glyph: char,
    /// What most people came for.
    pub main: bool,
}
/// One step: what it says, and what can be chosen in it.
pub struct Stage {
    pub mark: Mark,
    pub head: String,
    pub sub: String,
    pub rows: Vec<Row>,
    /// What leaving without a choice is called.
    pub leave: Option<String>,
}
impl Stage {
    pub fn new(mark: Mark, head: impl Into<String>, sub: impl Into<String>) -> Stage {
        Stage { mark, head: head.into(), sub: sub.into(), rows: vec![], leave: None }
    }
    pub fn row(mut self, main: bool, glyph: char, title: impl Into<String>, sub: impl Into<String>) -> Stage {
        self.rows.push(Row { title: title.into(), sub: sub.into(), glyph, main });
        self
    }
    pub fn leave(mut self, word: &str) -> Stage {
        self.leave = Some(word.into());
        self
    }
}

enum Say {
    Stage(Stage),
    End,
}
/// The side of the thread that does the work.
pub struct Talk {
    /// `None` where there is no window: then Windows' own boxes ask.
    to: Option<(Sender<Say>, isize)>,
    back: Receiver<Option<usize>>,
}
impl Talk {
    fn say(&self, s: Say) {
        if let Some((to, h)) = &self.to {
            let _ = to.send(s);
            unsafe {
                let _ = PostMessageW(Some(util::hwnd(*h)), SAID, WPARAM(0), LPARAM(0));
            }
        }
    }
    /// Which row was chosen; `None` when it was left.
    pub fn ask(&self, s: Stage) -> Option<usize> {
        if self.to.is_none() {
            return boxed(&s);
        }
        self.say(Say::Stage(s));
        self.back.recv().ok().flatten()
    }
    /// Say what is going on. Nobody has to answer.
    pub fn show(&self, s: Stage) {
        self.say(Say::Stage(s));
    }
}
/// The same question without a window of ours.
fn boxed(s: &Stage) -> Option<usize> {
    let first = s.rows.first();
    let asks = s.leave.is_some() || s.rows.len() > 1;
    let mut text = s.head.clone();
    for t in [Some(&s.sub), first.filter(|_| asks).map(|r| &r.title)].into_iter().flatten().filter(|t| !t.is_empty()) {
        text += "\n\n";
        text += t;
    }
    let kind = if asks { MB_YESNO | MB_ICONQUESTION } else { MB_OK | if s.mark == Mark::Failed { MB_ICONERROR } else { MB_ICONINFORMATION } };
    let answer = unsafe { MessageBoxW(None, &HSTRING::from(text), &HSTRING::from(APP), kind | MB_SETFOREGROUND) };
    (answer == IDYES || answer == IDOK && first.is_some()).then_some(0)
}

/// Open the window and let `work` lead through it. Returns when both are done.
pub fn run(work: impl FnOnce(&Talk) + Send + 'static) {
    let (to, rx) = channel();
    let (answer, back) = channel();
    let win = match Win::new(rx, answer) {
        Ok(w) => w,
        Err(e) => {
            eprintln!("setup: {e}");
            return work(&Talk { to: None, back });
        }
    };
    let h = win.h;
    ME.with(|m| *m.borrow_mut() = Some(win));
    let talk = Talk { to: Some((to, util::id(h))), back };
    let worker = std::thread::spawn(move || {
        work(&talk);
        talk.say(Say::End);
    });
    turn(h);
    ME.with(|m| m.borrow_mut().take());
    let _ = worker.join();
}

/// Messages, and a picture for every one the screen shows while something moves.
fn turn(h: HWND) {
    let mut m = MSG::default();
    loop {
        let moving = with(|w| w.frame()).unwrap_or(false);
        unsafe {
            if moving {
                if DwmFlush().is_err() {
                    std::thread::sleep(Duration::from_millis(15));
                }
            } else {
                let _ = MsgWaitForMultipleObjects(None, false, u32::MAX, QS_ALLINPUT);
            }
            while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() {
                if m.message == WM_QUIT {
                    return;
                }
                if matches!(m.message, WM_KEYDOWN | WM_SYSKEYDOWN) {
                    with(|w| w.keys = true);
                }
                if !IsDialogMessageW(h, &m).as_bool() {
                    let _ = TranslateMessage(&m);
                    DispatchMessageW(&m);
                }
            }
        }
    }
}

thread_local! {
    static ME: RefCell<Option<Win>> = const { RefCell::new(None) };
}
fn with<R>(f: impl FnOnce(&mut Win) -> R) -> Option<R> {
    ME.with(|m| m.try_borrow_mut().ok()?.as_mut().map(f))
}

unsafe extern "system" fn proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe {
        let at = || ((l.0 & 0xffff) as i16 as i32, (l.0 >> 16 & 0xffff) as i16 as i32);
        match m {
            SAID => {
                // The buttons are windows too: making them sends messages, so nothing may be held meanwhile.
                if let Some(names) = with(|w| w.heard()).flatten() {
                    buttons(h, &names);
                }
            }
            WM_NCHITTEST => {
                let mut p = POINT { x: at().0, y: at().1 };
                let _ = ScreenToClient(h, &mut p);
                // Held anywhere but at a button, it can be moved.
                let on = with(|w| w.hit(p.x, p.y).is_some()).unwrap_or(false);
                return LRESULT(if on { HTCLIENT } else { HTCAPTION } as isize);
            }
            WM_MOUSEMOVE => {
                let mut t = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: h, dwHoverTime: 0 };
                let _ = TrackMouseEvent(&mut t);
                with(|w| w.moved(at().0, at().1));
            }
            WM_MOUSELEAVE => drop(with(|w| w.over(None))),
            WM_LBUTTONDOWN => {
                SetCapture(h);
                with(|w| w.down = w.hit(at().0, at().1));
            }
            WM_LBUTTONUP => {
                // Before the capture goes: losing it counts as letting go elsewhere.
                with(|w| {
                    let (down, up) = (w.down.take(), w.hit(at().0, at().1));
                    if let Some(p) = down.filter(|d| up == Some(*d)) {
                        w.choose(p);
                    }
                });
                let _ = ReleaseCapture();
            }
            WM_CAPTURECHANGED => drop(with(|w| w.down = None)),
            // From the buttons: 0 is a click, 6 and 7 are the keyboard coming and going.
            WM_COMMAND => {
                let (n, what) = (w.0 & 0xffff, w.0 >> 16);
                with(|w| match (n, what) {
                    (n, 0) if n == IDCANCEL.0 as usize => w.choose(Place::Leave),
                    (n, 0) if n == IDOK.0 as usize => {
                        if let Some(p) = w.focus {
                            w.choose(p);
                        }
                    }
                    (n, 0) if n >= FIRST => w.choose(w.place(n)),
                    (n, 6) if n >= FIRST => w.focus = Some(w.place(n)),
                    (_, 7) => w.focus = None,
                    _ => {}
                });
            }
            WM_CLOSE => drop(with(|w| w.choose(Place::Leave))),
            WM_DESTROY => PostQuitMessage(0),
            _ => return DefWindowProcW(h, m, w, l),
        }
        LRESULT(0)
    }
}

/// Real buttons that nobody sees: the keyboard goes through them, and screen readers read them out.
fn buttons(h: HWND, names: &[(usize, String)]) {
    unsafe {
        while let Ok(c) = GetWindow(h, GW_CHILD) {
            if DestroyWindow(c).is_err() {
                break;
            }
        }
        let Some((_, head)) = names.first() else { return };
        let _ = SetWindowTextW(h, &HSTRING::from(head));
        let hi = GetModuleHandleW(None).map(|m| HINSTANCE(m.0)).unwrap_or_default();
        for (i, (n, name)) in names.iter().enumerate() {
            let (class, style) = match i {
                0 => (w!("STATIC"), WINDOW_STYLE(0)),
                1 => (w!("BUTTON"), WS_TABSTOP | WS_GROUP | WINDOW_STYLE((BS_DEFPUSHBUTTON | BS_NOTIFY) as u32)),
                _ => (w!("BUTTON"), WS_TABSTOP | WINDOW_STYLE((BS_PUSHBUTTON | BS_NOTIFY) as u32)),
            };
            // What an ampersand means in a button is not meant here.
            let text = HSTRING::from(name.replace('&', "&&"));
            let c = CreateWindowExW(WS_EX_NOPARENTNOTIFY, class, &text, WS_CHILD | WS_VISIBLE | style, 60, 60 + 40 * i as i32, 200, 30, Some(h), Some(HMENU(*n as _)), Some(hi), None);
            if let Ok(c) = c {
                SetWindowRgn(c, Some(CreateRectRgn(0, 0, 0, 0)), false);
                if i == 1 {
                    let _ = SetFocus(Some(c));
                }
            }
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Place {
    Row(usize),
    Leave,
}

/// A number between 0 and 1 that starts and ends gently.
fn smooth(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}
/// Fast at first, then coming to rest.
fn rest(t: f32) -> f32 {
    1.0 - (1.0 - t.clamp(0.0, 1.0)).powi(3)
}

struct Shown {
    s: Stage,
    since: Instant,
    /// Where its rows begin.
    rows: f32,
}

struct Win {
    h: HWND,
    rx: Receiver<Say>,
    answer: Sender<Option<usize>>,
    /// Somebody waits for an answer.
    asked: bool,
    gfx: std::rc::Rc<Gfx>,
    _target: DesktopWindowTarget,
    glass: Glass,
    layer: Layer,
    pal: Palette,
    icon: Color,
    round: f32,
    corners: f32,
    motion: Motion,
    scale: f32,
    now: Option<Shown>,
    old: Option<(Shown, Instant)>,
    since: Instant,
    /// The three lines between the panes of the mark, as shares of its size, and how far apart the panes are.
    lines: [Animated; 3],
    apart: Animated,
    step: usize,
    /// The highlight under the pointer.
    plate: (Animated, Animated),
    over: Option<Place>,
    down: Option<Place>,
    focus: Option<Place>,
    /// The keyboard is being used, so it is shown where it is.
    keys: bool,
    ends: Option<Instant>,
    painted: bool,
}

impl Win {
    fn new(rx: Receiver<Say>, answer: Sender<Option<usize>>) -> Result<Win> {
        unsafe {
            RoInitialize(RO_INIT_SINGLETHREADED)?;
            // It lives as long as the program.
            std::mem::forget(CreateDispatcherQueueController(DispatcherQueueOptions { dwSize: size_of::<DispatcherQueueOptions>() as u32, threadType: DQTYPE_THREAD_CURRENT, apartmentType: DQTAT_COM_STA })?);
            let cfg = Config::load(&crate::app::file("config.toml"));
            let sys = util::system_look();
            let look = &cfg.look;
            let dark = match look.theme {
                Theme::Dark => true,
                Theme::Light => false,
                Theme::Auto => sys.dark,
            };
            let windows = sys.accent.map(|c| styled_core::color::readable(rgb(c)));
            let accent = if look.accent == "windows" { windows } else { Color::parse(&look.accent) };
            let accent = accent.or(windows).unwrap_or(rgb(0x6ea0ff));
            // All of one colour, that of the mark.
            let icon_colour = Color::parse(&look.icon).unwrap_or(accent);
            let pal = Palette::new(dark, icon_colour, look.tint).finish(look.finish);
            let motion = Motion {
                style: if look.style == MotionStyle::Calm { Style::Calm } else { Style::Springy },
                speed: match look.speed {
                    MotionSpeed::Relaxed => Speed::Relaxed,
                    MotionSpeed::Normal => Speed::Normal,
                    MotionSpeed::Snappy => Speed::Snappy,
                },
                reduced: !look.moves(sys.animations),
            };
            let (cx, cy) = util::cursor();
            let all = util::monitors();
            let here = util::monitor_at(cx, cy);
            let m = all.iter().find(|m| m.id == here).or(all.first()).cloned().ok_or_else(|| Error::from(E_FAIL))?;
            let most = (m.h as f32 - 8.0) / (HIGH + 2.0 * AROUND);
            let scale = (m.scale * cfg.general.size.factor()).min(most);
            let (w, high) = (((W + 2.0 * AROUND) * scale).round(), ((HIGH + 2.0 * AROUND) * scale).round());

            let hi = GetModuleHandleW(None)?;
            // The first icon of this file, which a build without the resource compiler lacks.
            let icon = LoadIconW(Some(hi.into()), PCWSTR(1 as _)).unwrap_or_default();
            let wc = WNDCLASSW { lpfnWndProc: Some(proc), hInstance: hi.into(), lpszClassName: CLASS, hIcon: icon, hCursor: LoadCursorW(None, IDC_ARROW)?, ..Default::default() };
            RegisterClassW(&wc);
            let (x, y) = (m.x + (m.w - w as i32) / 2, m.y + (m.h - high as i32) / 2);
            let ex = WS_EX_NOREDIRECTIONBITMAP | WS_EX_APPWINDOW | WS_EX_CONTROLPARENT;
            let h = CreateWindowExW(ex, CLASS, &HSTRING::from(APP), WS_POPUP | WS_SYSMENU | WS_MINIMIZEBOX, x, y, w as i32, high as i32, None, None, Some(hi.into()), None)?;
            let made = (|| -> Result<_> {
                let on = BOOL(1);
                let _ = DwmSetWindowAttribute(h, DWMWA_USE_HOSTBACKDROPBRUSH, &on as *const _ as _, 4);
                let gfx = Gfx::new()?;
                gfx.shared.set_family(&look.font);
                let c = &gfx.compositor;
                let target = c.cast::<ICompositorDesktopInterop>()?.CreateDesktopWindowTarget(h, false)?;
                let root: ContainerVisual = c.CreateContainerVisual()?;
                target.SetRoot(&root)?;
                let live = sys.transparency && util::win11() && look.glass != config::Glass::Solid;
                let style = GlassStyle::new(&gfx, if live { Backdrop::Live } else { Backdrop::Solid }, scale, pal.shadow, look.round())?;
                let glass = Glass::new(&gfx, (w, high))?;
                glass.style(&style, &pal)?;
                root.Children()?.InsertAtTop(&glass.root)?;
                let layer = gfx.layer()?;
                let page = c.CreateContainerVisual()?;
                page.Children()?.InsertAtTop(&layer.visual)?;
                glass.content.Children()?.InsertAtTop(&page)?;
                glass.pin(&page, W * scale, HIGH * scale)?;
                Ok((gfx, target, glass, layer))
            })();
            let (gfx, _target, glass, layer) = made.inspect_err(|_| drop(DestroyWindow(h)))?;
            let now = Instant::now();
            let mut apart = Animated::new(1.0);
            apart.go(now, 0.0, motion.shift().0);
            Ok(Win {
                h,
                rx,
                answer,
                asked: false,
                gfx,
                _target,
                glass,
                layer,
                icon: icon_colour,
                pal,
                round: look.round(),
                corners: look.corners,
                motion,
                scale,
                now: None,
                old: None,
                since: now,
                lines: STEPS[0].map(Animated::new),
                apart,
                step: 0,
                plate: (Animated::new(0.0), Animated::new(0.0)),
                over: None,
                down: None,
                focus: None,
                keys: false,
                ends: None,
                painted: false,
            })
        }
    }

    /// What the other thread said. Returns the names of the buttons there are now, after the headline.
    fn heard(&mut self) -> Option<Vec<(usize, String)>> {
        let mut names = None;
        while let Ok(s) = self.rx.try_recv() {
            match s {
                Say::Stage(s) => names = Some(self.enter(s)),
                Say::End => {
                    let time = self.motion.popover();
                    let _ = self.glass.pop_out(time);
                    self.ends = Some(Instant::now() + time);
                }
            }
        }
        names
    }
    fn enter(&mut self, s: Stage) -> Vec<(usize, String)> {
        let now = Instant::now();
        let first = self.now.is_none();
        self.asked = !s.rows.is_empty() || s.leave.is_some();
        self.apart.go(now, if s.mark == Mark::Gone { 0.42 } else { 0.0 }, self.motion.shift().0);
        self.step = 0;
        if s.mark != Mark::Busy {
            self.arrange(now, STEPS[0]);
        }
        let mut rows = TOP + MARK + 20.0 + self.gfx.shared.measure(&s.head, 20.0, 600, Some(W - 2.0 * PAD)).1.ceil();
        if !s.sub.is_empty() {
            rows += 6.0 + self.gfx.shared.measure(&s.sub, 13.0, 400, Some(W - 2.0 * PAD)).1.ceil();
        }
        rows += 24.0;
        let mut high = rows + s.rows.len() as f32 * (ROW + GAP);
        high += if s.leave.is_some() { FOOT + 8.0 } else if s.mark == Mark::Busy { 28.0 } else { 16.0 };
        let high = high.min(HIGH);
        let names = std::iter::once((0, if s.sub.is_empty() { s.head.clone() } else { format!("{}. {}", s.head, s.sub) }))
            .chain(s.rows.iter().enumerate().map(|(i, r)| (FIRST + i, if r.sub.is_empty() { r.title.clone() } else { format!("{}. {}", r.title, r.sub) })))
            .chain(s.leave.iter().map(|l| (FIRST + s.rows.len(), l.clone())))
            .collect();
        (self.over, self.down, self.focus) = (None, None, None);
        self.plate.1.go(now, 0.0, self.motion.feedback());
        self.old = self.now.replace(Shown { s, since: now, rows }).map(|o| (o, now));

        let k = self.scale;
        let at = rect((AROUND * k).round(), ((AROUND + (HIGH - high) / 2.0) * k).round(), (W * k).round(), (high * k).round());
        let shape = Shape { rect: at, radius: (self.corners.clamp(0.0, 28.0) * k).round() };
        let _ = self.glass.move_to(shape, self.motion.panel().filter(|_| !first));
        if first {
            let _ = self.frame();
            self.since = now;
            let _ = self.glass.pop_in((at.cx(), at.cy()), self.motion.popover());
            unsafe {
                let _ = ShowWindow(self.h, SW_SHOW);
                util::earn_foreground();
                let _ = SetForegroundWindow(self.h);
            }
        }
        self.painted = false;
        names
    }
    fn arrange(&mut self, now: Instant, to: [f32; 3]) {
        let spring = self.motion.turn();
        for (a, v) in self.lines.iter_mut().zip(to) {
            if a.target() != v {
                a.go(now, v, spring);
            }
        }
    }

    fn place(&self, n: usize) -> Place {
        match self.now.as_ref() {
            Some(s) if n - FIRST < s.s.rows.len() => Place::Row(n - FIRST),
            _ => Place::Leave,
        }
    }
    /// Where something is, in units of the page.
    fn spot(&self, p: Place) -> Option<Rect> {
        let s = self.now.as_ref()?;
        match p {
            Place::Row(i) => (i < s.s.rows.len()).then(|| rect(PAD - 6.0, s.rows + i as f32 * (ROW + GAP), W - 2.0 * PAD + 12.0, ROW)),
            Place::Leave => {
                let word = s.s.leave.as_ref()?;
                let w = (self.gfx.shared.measure(word, 13.0, 600, None).0 + 40.0).max(110.0);
                Some(rect((W - w) / 2.0, s.rows + s.s.rows.len() as f32 * (ROW + GAP) + 2.0, w, 34.0))
            }
        }
    }
    fn hit(&self, x: i32, y: i32) -> Option<Place> {
        let s = self.now.as_ref().filter(|_| self.asked)?;
        let r = self.glass.target().rect;
        let (x, y) = ((x as f32 - r.x) / self.scale, (y as f32 - r.y) / self.scale);
        (0..s.s.rows.len()).map(Place::Row).chain([Place::Leave]).find(|p| self.spot(*p).is_some_and(|r| r.contains(x, y)))
    }
    fn moved(&mut self, x: i32, y: i32) {
        self.keys = false;
        let p = self.hit(x, y);
        self.over(p);
    }
    fn over(&mut self, p: Option<Place>) {
        if self.over == p {
            return;
        }
        self.over = p;
        let now = Instant::now();
        match p {
            Some(Place::Row(i)) => {
                // Not from where it was last time, only from one row to another.
                let on = self.motion.wander().filter(|_| self.plate.1.value(now) > 0.05);
                self.plate.0.go(now, i as f32, on);
                self.plate.1.go(now, 1.0, self.motion.feedback());
            }
            _ => drop(self.plate.1.go(now, 0.0, self.motion.feedback())),
        }
        self.painted = false;
    }
    fn choose(&mut self, p: Place) {
        if std::mem::take(&mut self.asked) {
            let _ = self.answer.send(match p {
                Place::Row(i) => Some(i),
                Place::Leave => None,
            });
        }
    }

    /// Paint, if there is something to paint. Whether there will be more soon.
    fn frame(&mut self) -> bool {
        let now = Instant::now();
        if let Some(t) = self.ends {
            if now >= t {
                unsafe { PostQuitMessage(0) }
            }
            return true;
        }
        let Some(cur) = &self.now else { return false };
        let busy = cur.s.mark == Mark::Busy;
        if busy && !self.motion.reduced {
            let step = 1 + (now.duration_since(cur.since).as_secs_f32() / BEAT) as usize;
            if step != self.step {
                self.step = step;
                self.arrange(now, STEPS[step % STEPS.len()]);
            }
        }
        let until = if self.motion.reduced { 0.0 } else { 1.1 };
        let fresh = self.now.as_ref().is_some_and(|c| now.duration_since(c.since).as_secs_f32() < until);
        let calm = [&self.lines[0], &self.lines[1], &self.lines[2], &self.apart, &self.plate.0, &self.plate.1].iter().all(|a| a.settled(now));
        let moving = busy || fresh || !calm;
        if moving || !self.painted || self.focus.is_some() || self.down.is_some() {
            self.painted = !moving;
            if self.old.as_ref().is_some_and(|o| now.duration_since(o.1).as_secs_f32() > 0.2) {
                self.old = None;
            }
            if let Err(e) = self.layer.paint(W, HIGH, self.scale, |p| self.paint(p, now)) {
                eprintln!("setup: {e}");
                self.gfx.recover();
            }
        }
        moving
    }

    fn paint(&self, p: &mut Painter, now: Instant) {
        p.corners = self.round;
        self.mark(p, now);
        let still = self.motion.reduced;
        if let Some((o, t)) = &self.old {
            let v = if still { 1.0 } else { rest(now.duration_since(*t).as_secs_f32() / 0.13) };
            self.words(p, o, now, |_| (1.0 - v, -10.0 * v), false);
        }
        if let Some(s) = &self.now {
            let t = now.duration_since(s.since).as_secs_f32() - if self.old.is_some() || now.duration_since(self.since).as_secs_f32() > 1.2 { 0.07 } else { 0.12 };
            // One after another, from the top.
            self.words(p, s, now, |i| if still { (1.0, 0.0) } else { let v = rest((t - 0.05 * i as f32) / 0.36); (v, 16.0 * (1.0 - v)) }, true);
        }
    }
    /// `how` says for every part how much of it is seen, and how far below its place it is.
    fn words(&self, p: &mut Painter, s: &Shown, now: Instant, how: impl Fn(usize) -> (f32, f32), live: bool) {
        let c = &self.pal;
        let dim = |col: Color, o: f32| col.alpha(col.a * o);
        let middle = |text: &str, y: f32, size: f32, weight: u16, col: Color| {
            let h = p.height(text, size, weight, W - 2.0 * PAD).ceil();
            p.text(text, rect(PAD, y, W - 2.0 * PAD, h + 1.0), TextStyle { size, weight, align: Align::Center, color: col, wrap: true });
            h
        };
        let y = TOP + MARK + 20.0;
        let (o, by) = how(0);
        let h = middle(&s.s.head, y + by, 20.0, 600, dim(c.text, o));
        let (o, by) = how(1);
        if !s.s.sub.is_empty() {
            middle(&s.s.sub, y + h + 6.0 + by, 13.0, 400, dim(c.dim, o));
        }
        if s.s.mark == Mark::Busy {
            // A light that runs through a thin line, there and on again.
            let r = rect(W / 2.0 - 60.0, s.rows + 2.0 + by, 120.0, 3.0);
            p.fill(r, 1.5, dim(c.track, o));
            let t = now.duration_since(s.since).as_secs_f32() / 1.25;
            let (a, b) = (smooth(t.fract() * 1.35 - 0.35), smooth(t.fract() * 1.35));
            p.fill(rect(r.x + r.w * a, r.y, r.w * (b - a), r.h), 1.5, dim(c.accent, o));
        }
        for (i, row) in s.s.rows.iter().enumerate() {
            let (o, by) = how(2 + i);
            let place = Place::Row(i);
            let mut r = rect(PAD - 6.0, s.rows + i as f32 * (ROW + GAP) + by, W - 2.0 * PAD + 12.0, ROW);
            let over = live && self.over == Some(place);
            if live && self.down == Some(place) && over {
                r = r.inset(3.0, 1.5);
            }
            let (ink, soft) = if row.main { (c.on_accent, c.on_accent.alpha(0.72)) } else { (c.text, c.dim) };
            p.fill(r, 16.0, dim(if row.main { c.accent } else { c.well }, o));
            if !row.main {
                p.stroke(r, 16.0, 1.0, dim(c.line, o));
            }
            // How much of the highlight is on this one, while it goes past.
            let near = if live { (1.0 - (self.plate.0.value(now) - i as f32).abs()).clamp(0.0, 1.0) * self.plate.1.value(now) } else { 0.0 };
            if near > 0.0 {
                let slip = (self.plate.0.value(now) - i as f32) * (ROW + GAP);
                p.clip(r);
                p.fill(r.offset(0.0, slip), 16.0, dim(if row.main { c.on_accent.alpha(0.14) } else { c.raised.alpha(c.raised.a * 0.6) }, o * self.plate.1.value(now)));
                p.unclip();
            }
            if live && self.keys && self.focus == Some(place) {
                p.stroke(r.inset(-3.0, -3.0), 19.0, 2.0, dim(c.accent, o));
            }
            let mut a = r.inset(16.0, 0.0);
            let icon = a.cut_left(24.0);
            p.icon(row.glyph, icon, 18.0 + 1.5 * near, dim(if row.main { ink } else { c.accent }, o));
            a.cut_left(14.0);
            let arrow = a.cut_right(16.0).offset(3.0 * near, 0.0);
            p.icon(g::RIGHT, arrow, 11.0, dim(soft, o * (0.55 + 0.45 * near)));
            let line = |t: &str, y: f32, h: f32, size: f32, weight: u16, col: Color| p.text(t, rect(a.x, y, a.w - 3.0, h), TextStyle { size, weight, align: Align::Left, color: col, wrap: false });
            if row.sub.is_empty() {
                line(&row.title, r.y, r.h, 14.0, 600, dim(ink, o));
            } else if p.measure(&row.sub, SUB, 400) > a.w - 4.0 {
                line(&row.title, r.y + 6.0, 19.0, 14.0, 600, dim(ink, o));
                p.text(&row.sub, rect(a.x, r.y + 25.0, a.w - 4.0, 32.0), TextStyle { size: 11.0, weight: 400, align: Align::Left, color: dim(soft, o), wrap: true });
            } else {
                line(&row.title, r.y + 10.0, 20.0, 14.0, 600, dim(ink, o));
                line(&row.sub, r.y + 31.0, 18.0, SUB, 400, dim(soft, o));
            }
        }
        if let Some(word) = &s.s.leave {
            let (o, by) = how(2 + s.s.rows.len());
            let w = (p.measure(word, 13.0, 600) + 40.0).max(110.0);
            let r = rect((W - w) / 2.0, s.rows + s.s.rows.len() as f32 * (ROW + GAP) + 2.0 + by, w, 34.0);
            let over = live && self.over == Some(Place::Leave);
            if over {
                p.fill(r, 14.0, dim(c.track, o));
            }
            if live && self.keys && self.focus == Some(Place::Leave) {
                p.stroke(r, 14.0, 2.0, dim(c.accent, o));
            }
            p.text(word, r, TextStyle { size: 13.0, weight: 600, align: Align::Center, color: dim(if over { c.text } else { c.dim }, o), wrap: false });
        }
    }
    /// The mark of the app: a window split into four panes. They come from four sides, and while something is being done the
    /// lines between them wander.
    fn mark(&self, p: &Painter, now: Instant) {
        let r = rect((W - MARK) / 2.0, TOP, MARK, MARK);
        let [a, b, c] = [0, 1, 2].map(|i| self.lines[i].value(now));
        let (_, gap, round) = pane(MARK);
        let room = MARK - gap;
        let (a, b, c) = (a * room, b * room, c * room);
        let of = [
            rect(r.x, r.y, a, c),
            rect(r.x + a + gap, r.y, room - a, c),
            rect(r.x, r.y + c + gap, b, room - c),
            rect(r.x + b + gap, r.y + c + gap, room - b, room - c),
        ];
        let far = self.apart.value(now);
        let start = now.duration_since(self.since).as_secs_f32();
        let coming = !self.motion.reduced && start < 1.2;
        for (i, pane) in of.into_iter().enumerate() {
            let side = (if i % 2 == 0 { -1.0 } else { 1.0 }, if i < 2 { -1.0 } else { 1.0 });
            // On the way in each one waits for the one before it.
            let (far, seen) = if coming {
                let t = start - 0.06 - 0.06 * i as f32;
                (Spring::new(13.0, 0.62).sample(1.0, 0.0, 0.0, t).0, smooth(t / 0.22))
            } else {
                (far, 1.0 - 0.62 * (far / 0.42).clamp(0.0, 1.0))
            };
            let small = 1.0 - 0.3 * far.clamp(0.0, 1.0);
            let q = pane.offset(side.0 * far * 34.0, side.1 * far * 26.0).center(pane.w * small, pane.h * small);
            let stops = shine(self.icon).map(|(at, col)| (at, col.alpha(seen)));
            // One light over all of them, wherever they are.
            p.pieces(r, &[q], round, &stops);
        }
        let Some(s) = &self.now else { return };
        let (col, ok) = match s.s.mark {
            Mark::Done | Mark::Gone => (self.pal.good, true),
            Mark::Failed => (self.pal.bad, false),
            _ => return,
        };
        // A small badge, whose sign is drawn stroke by stroke, and a ring that runs out from it.
        let t = if self.motion.reduced { 9.0 } else { now.duration_since(s.since).as_secs_f32() - 0.16 };
        if t <= 0.0 {
            return;
        }
        let size = 15.0 * Spring::new(20.0, 0.55).sample(0.0, 0.0, 1.0, t).0;
        let (x, y) = if s.s.mark == Mark::Gone { (r.cx(), r.cy()) } else { (r.right() - 2.0, r.bottom() - 2.0) };
        let out = rest(t / 0.6);
        if out < 1.0 {
            p.arc(x, y, 15.0 + 26.0 * out, 2.5 * (1.0 - out), 0.0, 1.0, col.alpha(0.6 * (1.0 - out)));
        }
        p.circle(x, y, size + 3.0, self.pal.solid);
        p.circle(x, y, size, col);
        let ink = if col.contrast(Color::WHITE) > col.contrast(rgb(0x101014)) { Color::WHITE } else { rgb(0x101014) };
        let of = |from: (f32, f32), to: (f32, f32), v: f32| {
            if v > 0.0 {
                let end = (from.0 + (to.0 - from.0) * v, from.1 + (to.1 - from.1) * v);
                p.line((x + from.0, y + from.1), (x + end.0, y + end.1), 2.4, ink);
            }
        };
        if ok {
            of((-5.8, 0.4), (-1.6, 4.6), smooth((t - 0.14) / 0.1));
            of((-1.6, 4.6), (6.2, -4.2), smooth((t - 0.23) / 0.16));
        } else {
            of((0.0, -6.5), (0.0, 1.5), smooth((t - 0.14) / 0.14));
            of((0.0, 6.0), (0.0, 6.01), smooth((t - 0.27) / 0.05));
        }
    }
}
impl Drop for Win {
    fn drop(&mut self) {
        unsafe {
            let _ = DestroyWindow(self.h);
        }
    }
}

/// How long the panes stay as they are, in seconds.
const BEAT: f32 = 0.5;
const LONG: f32 = 0.657;
const SHORT: f32 = 0.343;
/// Where the lines between the panes are: the upper upright one, the lower upright one, and the level one. The first is the mark.
const STEPS: [[f32; 3]; 4] = [[LONG, SHORT, LONG], [SHORT, SHORT, LONG], [SHORT, LONG, SHORT], [LONG, LONG, SHORT]];

/// All steps with nothing behind them, to look at. Not in the program people get.
#[cfg(debug_assertions)]
pub fn sample(kind: &str) {
    use styled_core::i18n::tr;
    let kind = kind.to_string();
    run(move |t| {
        let wait = |ms| std::thread::sleep(Duration::from_millis(ms));
        let s = match kind.as_str() {
            "same" => Stage::new(Mark::Rest, "Styled 1.0.0 is installed", tr("It is up to date. Settings → About looks for newer versions.")),
            _ => Stage::new(Mark::Rest, "Smooth 0.9.32 is installed", ""),
        };
        let s = if kind == "same" { s } else { s.row(true, g::DOWNLOAD, tr("Replace it with Styled {}").replace("{}", "1.0.0"), tr("It is the same program under its new name. Your settings, notes and lists come along")) };
        let s = s.row(false, g::WINDOW, tr("Open Styled"), tr("Without changing anything")).row(false, g::DELETE, tr("Uninstall"), tr("Asks before it deletes your settings, notes and lists"));
        if t.ask(s.leave(tr("Cancel"))).is_none() {
            return;
        }
        t.show(Stage::new(Mark::Busy, tr("Installing {}").replace("{}", "Styled 1.0.0"), tr("Your settings, notes and lists stay as they are")));
        wait(2600);
        match kind.as_str() {
            "fail" => drop(t.ask(Stage::new(Mark::Failed, tr("That did not work"), tr("Styled is still running")).row(true, g::CLOSE, tr("Close"), ""))),
            "gone" => drop(t.ask(Stage::new(Mark::Gone, tr("Styled has been removed."), "").row(false, g::CLOSE, tr("Close"), ""))),
            _ => {
                t.show(Stage::new(Mark::Done, tr("{} is ready").replace("{}", "Styled 1.0.0"), ""));
                wait(1900);
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_mark_is_that_of_the_app() {
        // The first arrangement is how the icon is drawn everywhere else.
        let (small, gap, _) = pane(MARK);
        let room = MARK - gap;
        for (v, want) in STEPS[0].iter().zip([room - small, small, room - small]) {
            assert!((v * room - want).abs() < 0.1, "{v}");
        }
    }
    #[test]
    fn every_turn_moves_something() {
        for i in 0..STEPS.len() {
            assert_ne!(STEPS[i], STEPS[(i + 1) % STEPS.len()]);
        }
    }
}
