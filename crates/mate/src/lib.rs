//! Styled Mate: made of the tiles of Styled's logo, it lives on the desktop, among the windows.
//! Styled starts it in a process of its own and tells it how large it is; dragging moves it.
pub mod body;
pub mod cast;
pub mod climb;
pub mod coat;
mod dots;
mod draw;
pub mod eyes;
pub mod life;
pub mod pen;
mod perch;
pub mod tell;
mod ui;

use body::{Body, Heard, Moment, Wish};
use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::sync::mpsc::Receiver;
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::DwmFlush;
use windows::Win32::System::Com::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::SystemInformation::GetTickCount;
use windows::Win32::System::SystemServices::MK_CONTROL;
use windows::Win32::System::Threading::*;
use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, GetDoubleClickTime, GetLastInputInfo, LASTINPUTINFO, ReleaseCapture, SetCapture, VK_LBUTTON, VK_RBUTTON};
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;

const CLASS: PCWSTR = w!("StyledMate");
const SIZE: u32 = WM_APP + 1;
const BARS: u32 = WM_APP + 2;
/// One notch of the mouse wheel makes her this much larger.
const NOTCH: f32 = 1.05;

/// Tells the one that `pid` runs how many pixels high she shall be.
pub fn resize(pid: u32, tall: f32) {
    post(pid, CLASS, SIZE, tall.max(1.0) as usize, 0);
}
/// Tells it how many pixels the bars on a screen take above and below right now, so that it does not go behind them.
pub fn bars(pid: u32, screen: isize, above: i32, below: i32) {
    post(pid, CLASS, BARS, screen as usize, (above.clamp(0, 0x7fff) as isize) << 16 | below.clamp(0, 0x7fff) as isize);
}
fn post(pid: u32, class: PCWSTR, what: u32, w: usize, l: isize) {
    let mut at = None;
    unsafe {
        while let Ok(h) = FindWindowExW(None, at, class, None) {
            let mut whose = 0;
            GetWindowThreadProcessId(h, Some(&mut whose));
            if whose == pid {
                let _ = PostMessageW(Some(h), what, WPARAM(w), LPARAM(l));
            }
            at = Some(h);
        }
    }
}

/// Arrives at the window of class [`HOST`] of Styled when it was given another size by hand; it is in the first value.
/// Zero says that it is there now and wants to know about the bars. With one of these in the second value it is a wish, and
/// the first says about what.
pub mod wish {
    pub const CHANGE: isize = 1;
    pub const ANSWER: isize = 2;
    pub const DECLINE: isize = 3;
    pub const HANG_UP: isize = 4;
    pub const OPEN: isize = 5;
    pub const SOUND: isize = 6;
}
pub fn sized() -> u32 {
    unsafe { RegisterWindowMessageW(w!("StyledMateSized")) }
}
pub const HOST: PCWSTR = w!("StyledShellHost");

#[derive(Default)]
struct Hand {
    /// How large she shall be from now on.
    tall: Option<f32>,
    /// Notches of the wheel with Ctrl held.
    notches: f32,
    /// Where on her window she is held.
    held: Option<POINT>,
    /// Whether she was really moved since then; a mere click is no drag.
    drags: bool,
    clicks: u32,
    /// Whether the mouse is on a button of its, and where that was pressed.
    hot: bool,
    press: Option<(i32, i32)>,
    /// When the right button was pressed last, and how often twice.
    right: u32,
    doubles: u32,
    /// The file with the closed hand, and that hand while it holds her.
    file: PathBuf,
    hand: HCURSOR,
}
thread_local!(static HAND: RefCell<Hand> = RefCell::default());

unsafe extern "system" fn on(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe {
        match m {
            SIZE => HAND.with_borrow_mut(|s| s.tall = Some(w.0 as f32)),
            BARS => perch::bars(w.0 as isize, (l.0 >> 16) as i32, (l.0 & 0xffff) as i32),
            WM_LBUTTONDOWN if HAND.with_borrow(|s| s.hot) => HAND.with_borrow_mut(|s| s.press = Some((l.0 as i16 as i32, (l.0 >> 16) as i16 as i32))),
            WM_RBUTTONDOWN => HAND.with_borrow_mut(|s| {
                let now = GetTickCount().max(1);
                let twice = s.right != 0 && now.wrapping_sub(s.right) <= GetDoubleClickTime();
                s.doubles += twice as u32;
                s.right = if twice { 0 } else { now };
            }),
            WM_LBUTTONDOWN => {
                let look = HAND.with_borrow_mut(|s| {
                    s.drags = false;
                    s.held = Some(POINT { x: l.0 as i16 as i32, y: (l.0 >> 16) as i16 as i32 });
                    // Each time anew, for it changes with the style of Styled.
                    s.hand = hand(&s.file);
                    s.hand
                });
                SetCapture(h);
                SetCursor(Some(if look.is_invalid() { LoadCursorW(None, IDC_SIZEALL).unwrap_or_default() } else { look }));
            }
            WM_LBUTTONUP => {
                HAND.with_borrow_mut(|s| s.clicks += (s.held.is_some() && !s.drags) as u32);
                let _ = ReleaseCapture();
            }
            WM_CAPTURECHANGED => {
                let was = HAND.with_borrow_mut(|s| {
                    s.held = None;
                    std::mem::take(&mut s.hand)
                });
                SetCursor(LoadCursorW(None, IDC_ARROW).ok());
                if !was.is_invalid() {
                    let _ = DestroyCursor(was);
                }
            }
            WM_MOUSEWHEEL if w.0 as u32 & MK_CONTROL.0 != 0 => HAND.with_borrow_mut(|s| s.notches += (w.0 >> 16) as i16 as f32 / WHEEL_DELTA as f32),
            WM_MOUSEACTIVATE => return LRESULT(MA_NOACTIVATE as isize),
            _ => return DefWindowProcW(h, m, w, l),
        }
    }
    LRESULT(0)
}

fn hand(file: &Path) -> HCURSOR {
    unsafe { LoadImageW(None, &HSTRING::from(file), IMAGE_CURSOR, 0, 0, LR_LOADFROMFILE) }.map(|h| HCURSOR(h.0)).unwrap_or_default()
}

/// A window whose upper edge she sits on.
struct Seat {
    on: HWND,
    /// How far from its left side.
    x: i32,
    /// How far she was from the edge when she was let go, and when that was.
    off: f32,
    since: f32,
}
struct Fall {
    y: f32,
    speed: f32,
    since: f32,
    /// Whether a window on the way stops her; not when she goes down behind one.
    lands: bool,
    /// When she touched the ground.
    down: Option<f32>,
}
/// What she does on her own when a window hides her.
enum Does {
    /// Up over the edge of it; with the place it had when she was last looked at.
    Climbs { climb: climb::Climb, on: HWND, place: RECT },
    Walks(climb::Walk),
}
/// So much of her has to be hidden, for so long, before she does something about it.
const HIDDEN: f32 = 0.45;
const WAITS: f32 = 0.8;

fn say(e: Error) -> String {
    e.message().to_string()
}

/// Shows her until the process `pid` ends. Where she stands is kept in `place`; `hand` is the cursor
/// that holds her. Ctrl and the mouse wheel change her size between `sizes`, which Styled is told.
///
/// `hears` says what comes out of the computer, `lines` is what Styled says, and `as_what` which character it is and in which
/// colours.
pub fn run(pid: u32, tall: f32, sizes: (f32, f32), as_what: (cast::Who, &str), place: &Path, hand: PathBuf, hears: &dyn Fn() -> Heard, lines: &Receiver<String>) -> std::result::Result<(), String> {
    let seed = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(1, |d| d.subsec_nanos()) | 1;
    let mut fig = life::Mate::new(as_what.0, as_what.1, seed).map_err(say)?;
    let whose = unsafe { OpenProcess(PROCESS_SYNCHRONIZE, false, pid) }.map_err(say)?;
    // How large it was asked to be, without rounding, so that small steps of a fine wheel add up; and how high it is.
    let mut exact = tall.max(1.0);
    let mut tall = fig.tall(exact);
    let hwnd = unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let _ = SetPriorityClass(GetCurrentProcess(), BELOW_NORMAL_PRIORITY_CLASS);
        let me = GetModuleHandleW(None).map_err(say)?.into();
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(on), hInstance: me, hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(), lpszClassName: CLASS, ..Default::default() });
        CreateWindowExW(WS_EX_NOREDIRECTIONBITMAP | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_LAYERED | WS_EX_TRANSPARENT, CLASS, w!("Styled Mate"), WS_POPUP, 0, 0, 10, 10, None, None, Some(me), None).map_err(say)?
    };
    unsafe { SetLayeredWindowAttributes(hwnd, COLORREF(0), 255, LWA_ALPHA) }.map_err(say)?;
    let screen = perch::space(POINT::default());
    // Her feet, in the middle of her.
    let kept: Vec<i32> = std::fs::read_to_string(place).unwrap_or_default().split_whitespace().filter_map(|v| v.parse().ok()).collect();
    let mut feet = match kept[..] {
        [x, y] => POINT { x, y },
        _ => POINT { x: screen.right - (tall * 0.6) as i32, y: screen.bottom },
    };
    // Some of her is always on a screen, to take hold of.
    let inside = |p: POINT| {
        let (l, t, w, h) = unsafe { (GetSystemMetrics(SM_XVIRTUALSCREEN), GetSystemMetrics(SM_YVIRTUALSCREEN), GetSystemMetrics(SM_CXVIRTUALSCREEN), GetSystemMetrics(SM_CYVIRTUALSCREEN)) };
        POINT { x: p.x.clamp(l + 40, (l + w - 40).max(l + 40)), y: p.y.clamp(t + 80, (t + h).max(t + 80)) }
    };
    feet = inside(feet);
    let put = |corner: POINT, size: (u32, u32)| unsafe { SetWindowPos(hwnd, None, corner.x, corner.y, size.0 as i32, size.1 as i32, SWP_NOACTIVATE | SWP_NOZORDER) };
    // Where her window is, and how large.
    let (mut corner, mut large) = {
        let (w, h, floor) = fig.frame(tall);
        (POINT { x: feet.x - w as i32 / 2, y: feet.y - h as i32 + floor as i32 }, (w, h))
    };
    fig.ready(hwnd, large).map_err(say)?;
    put(corner, large).map_err(say)?;
    const STAY: SET_WINDOW_POS_FLAGS = SET_WINDOW_POS_FLAGS(SWP_NOMOVE.0 | SWP_NOSIZE.0 | SWP_NOACTIVATE.0 | SWP_NOOWNERZORDER.0);
    // Over everything as long as she is carried, and else before the other windows until one is brought before her.
    let hold = || unsafe {
        let _ = SetWindowPos(hwnd, Some(HWND_TOPMOST), 0, 0, 0, 0, STAY);
    };
    let front = || unsafe {
        hold();
        let _ = SetWindowPos(hwnd, Some(HWND_NOTOPMOST), 0, 0, 0, 0, STAY);
    };
    front();

    HAND.with_borrow_mut(|s| s.file = hand);
    let sized = sized();
    // Where the swinging saw her last.
    let mut was = feet;
    let (mut seat, mut fall, mut seated, mut last, mut stirs): (Option<Seat>, Option<Fall>, f32, f32, f32) = (None, None, 0.0, 0.0, 0.0);
    let mut glances = eyes::Glances::new(seed);
    // When the next walk is due.
    let (mut dice, mut stroll) = (seed, 25.0);
    let mut roll = move || {
        dice = dice.wrapping_mul(1664525).wrapping_add(1013904223);
        (dice >> 8) as f32 / (1u32 << 24) as f32
    };
    // What she is doing, since when, when she last looked for windows before her, and the one she found.
    let (mut does, mut began_it, mut checked, mut found): (Option<Does>, f32, f32, Option<(HWND, RECT, f32)>) = (None, 0.0, 0.0, None);
    let mut air = climb::Step::default();
    // From where she is held to her feet; and a window that did not let her before it.
    let (mut grabbed, mut shut): (Option<POINT>, Option<HWND>) = (None, None);
    // Where the mouse was, and when it moved last.
    let (mut seen, mut watched) = (POINT::default(), 0.0);
    // Whether it is before everything for what it shows, the window it was behind, and whether the mouse is pressed.
    let (mut shows, mut under, mut pressed) = (false, None, false);
    unsafe {
        let _ = GetCursorPos(&mut seen);
    }
    let start = Instant::now();
    let (mut shown, mut through, mut hidden, mut looked, mut was_held, mut lost) = (false, true, false, Instant::now(), false, 0);
    loop {
        let began = Instant::now();
        let mut msg = MSG::default();
        while unsafe { PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE) }.as_bool() {
            unsafe { DispatchMessageW(&msg) };
        }
        if unsafe { WaitForSingleObject(whose, 0) } == WAIT_OBJECT_0 {
            return Ok(());
        }
        let (mut size, held, notches, clicks, press, doubles) = HAND.with_borrow_mut(|s| (s.tall.take(), s.held, std::mem::take(&mut s.notches), std::mem::take(&mut s.clicks), s.press.take(), std::mem::take(&mut s.doubles)));
        // Out of the way while a game, film or talk fills the screen.
        if looked.elapsed() > Duration::from_secs(1) {
            looked = Instant::now();
            let busy = unsafe { SHQueryUserNotificationState() }.is_ok_and(|s| matches!(s, QUNS_BUSY | QUNS_RUNNING_D3D_FULL_SCREEN | QUNS_PRESENTATION_MODE));
            if busy != hidden {
                hidden = busy;
                unsafe {
                    let _ = ShowWindow(hwnd, if hidden { SW_HIDE } else { SW_SHOWNOACTIVATE });
                }
            }
        }
        if let Some(t) = size {
            exact = t;
        }
        if notches != 0.0 {
            let was = exact.round();
            exact = (exact * NOTCH.powf(notches)).clamp(sizes.0, sizes.1);
            if exact.round() != was {
                size = Some(exact);
                post(pid, HOST, sized, exact.round().max(1.0) as usize, 0);
            }
        }
        if size.is_some() {
            tall = fig.tall(exact);
        }
        let (w, h, floor) = fig.frame(tall);
        let mut at = POINT::default();
        unsafe {
            let _ = GetCursorPos(&mut at);
        }
        let t = start.elapsed().as_secs_f32();
        let gone = (t - std::mem::replace(&mut last, t)).clamp(0.0, 0.1);
        // A message that comes while it is out of the way is not for it.
        lines.try_iter().filter(|l| !(hidden && l.starts_with("note\t"))).for_each(|l| fig.told(&l, t));
        if shows != fig.shows() && !hidden {
            shows = !shows;
            if shows {
                under = unsafe { GetWindow(hwnd, GW_HWNDPREV) }.ok().filter(|h| unsafe { GetWindowLongPtrW(*h, GWL_EXSTYLE) } & WS_EX_TOPMOST.0 as isize == 0);
                hold();
            } else if held.is_none() {
                front();
                // Back to where it was between the windows.
                if let Some(h) = under.take() {
                    let _ = unsafe { SetWindowPos(hwnd, Some(h), 0, 0, 0, 0, STAY) };
                }
            }
        }
        let keep = |feet: POINT| {
            let _ = std::fs::write(place, format!("{} {}", feet.x, feet.y));
        };
        // From her feet up to where she sits.
        let build = fig.build(tall);
        let hips = build.seat;
        grabbed = held.map(|grip| grabbed.unwrap_or(POINT { x: feet.x - corner.x - grip.x, y: feet.y - corner.y - grip.y }));
        // Some have a place to be held at; the hand comes there little by little.
        if let (Some(g), Some(high), true) = (&mut grabbed, fig.handle(tall), was_held) {
            let k = (gone * 10.0).min(1.0);
            g.x -= (g.x as f32 * k).round() as i32;
            g.y += ((high - g.y as f32) * k).round() as i32;
        }
        let drags = grabbed.is_some_and(|to| {
            let mut to = inside(POINT { x: at.x + to.x, y: at.y + to.y });
            let r = perch::space(at);
            to.y = to.y.clamp((r.top + (tall * 1.08) as i32).min(r.bottom), r.bottom);
            HAND.with_borrow_mut(|s| {
                s.drags |= (to.x - feet.x).abs().max((to.y - feet.y).abs()) > 5;
                if s.drags {
                    feet = to;
                }
                s.drags
            })
        });
        let space = perch::space(POINT { x: feet.x, y: feet.y - hips as i32 });
        if drags {
            seat = None;
            // Picked up, she comes before everything else.
            if !was_held {
                hold();
            }
            (fall, does, found) = (None, None, None);
        } else if was_held {
            front();
            // Let go over the upper edge of a window, she sits down on it.
            seat = perch::under(hwnd, feet.x, feet.y - hips as i32, feet.y, tall).and_then(|h| perch::bounds(h).map(|r| (h, r))).map(|(on, r)| {
                let i = &space;
                fig.side(if feet.x * 2 > i.left + i.right { 1.0 } else { -1.0 });
                Seat { on, x: feet.x - r.left, off: feet.y as f32 - (r.top as f32 + hips), since: t }
            });
            if seat.is_none() {
                fall = Some(Fall { y: feet.y as f32, speed: 0.0, since: t, lands: true, down: None });
            }
        }
        was_held = drags;
        // A bar came or went, or it was left in the air: up onto it, or down to the ground.
        if feet.y != space.bottom && seat.is_none() && fall.is_none() && held.is_none() && !matches!(does, Some(Does::Climbs { .. })) {
            does = None;
            fall = Some(Fall { y: feet.y as f32, speed: 0.0, since: t, lands: true, down: None });
        }
        if let Some(s) = &seat {
            match perch::bounds(s.on).filter(|r| perch::room(s.on, r, tall)) {
                Some(r) => {
                    let k = ((t - s.since) / 0.3).clamp(0.0, 1.0);
                    let off = s.off * (1.0 - k * k * (3.0 - 2.0 * k));
                    feet = POINT { x: r.left + s.x.min(r.right - r.left - 20).max(20), y: (r.top as f32 + hips + off).round() as i32 };
                    if !shows {
                        perch::before(hwnd, s.on);
                    }
                }
                // It was closed, put away, or fills the screen: she drops to the ground.
                None => {
                    seat = None;
                    front();
                    fall = Some(Fall { y: feet.y as f32, speed: 0.0, since: t, lands: true, down: None });
                }
            }
        }
        if let Some(f) = &mut fall {
            let ground = space.bottom as f32;
            // Under way the ground may change too.
            if f.y != ground {
                f.down = None;
            }
            f.speed += tall * 6.0 * gone;
            // From below the ground she is lifted up to it.
            f.y = if f.y > ground { (f.y - tall * 3.0 * gone).max(ground) } else { (f.y + f.speed * gone).min(ground) };
            let from = feet.y - hips as i32;
            feet.y = f.y.round() as i32;
            if let Some((on, r)) = (f.lands && f.down.is_none() && feet.y - hips as i32 > from).then(|| perch::below(hwnd, feet.x, from, feet.y - hips as i32, tall)).flatten() {
                feet.y = r.top + hips as i32;
                seat = Some(Seat { on, x: feet.x - r.left, off: 0.0, since: t });
                f.lands = false;
            }
            if seat.is_none() && f.y == ground && f.down.is_none() {
                f.down = Some(t);
                feet = inside(feet);
                keep(feet);
            }
            air.air = climb::ease((t - f.since) / 0.2) * f.down.map_or(1.0, |d| 1.0 - climb::ease((t - d) / 0.12));
            air.crouch = f.down.map_or(0.0, |d| climb::lands(t - d));
            if seat.is_some() || f.down.is_some_and(|d| t - d > 0.45) {
                fall = None;
            }
        }
        // A window came before her: she waits until it is left alone, and then climbs over it or goes to the side of it.
        if does.is_none() && fall.is_none() && held.is_none() && !hidden && t - checked > 0.2 {
            checked = t;
            let (list, desk) = perch::ahead(hwnd);
            if desk && seat.is_none() {
                front();
            }
            let rects: Vec<RECT> = list.iter().map(|w| w.1).collect();
            let by = |r: &RECT| perch::hides(&[*r], feet.x, feet.y, tall);
            let one = (!desk && perch::hides(&rects, feet.x, feet.y, tall) >= HIDDEN).then(|| rects.iter().position(|r| by(r) >= 0.3)).flatten();
            found = one.map(|n| (list[n].0, list[n].1, found.filter(|f| f.0 == list[n].0 && f.1 == list[n].1).map_or(t, |f| f.2)));
            let still = unsafe { GetAsyncKeyState(VK_LBUTTON.0 as i32) >= 0 && GetAsyncKeyState(VK_RBUTTON.0 as i32) >= 0 };
            if let (Some(n), Some((on, place, _))) = (one, found.filter(|f| still && t - f.2 > WAITS)) {
                if shut != Some(on) && perch::room(on, &place, tall) && perch::climbs(&rects, n, feet.x, tall) {
                    if seat.is_none() {
                        let i = &space;
                        fig.side(if feet.x * 2 > i.left + i.right { 1.0 } else { -1.0 });
                    }
                    does = Some(Does::Climbs { climb: climb::Climb { from: (feet.x as f32, feet.y as f32), sat: seat.is_some(), edge: place.top as f32, build }, on, place });
                    (seat, found, began_it) = (None, None, t);
                } else if seat.is_some() {
                    // No way up: down to the ground first, behind it.
                    seat = None;
                    fall = Some(Fall { y: feet.y as f32, speed: 0.0, since: t, lands: false, down: None });
                } else if let Some(to) = perch::aside(&rects, feet.x, feet.y, tall, &space) {
                    does = Some(Does::Walks(climb::Walk { from: (feet.x as f32, feet.y as f32), to: to as f32, fast: fig.hurry() }));
                    (found, began_it) = (None, t);
                }
            }
        }
        // Whoever wants something of it does not have to run after it.
        if doubles > 0 && matches!(does, Some(Does::Walks(_))) {
            does = None;
            feet = inside(feet);
            keep(feet);
        }
        // A walk now and then, over the ground and not behind anything.
        if t > stroll {
            stroll = t + 30.0 + 60.0 * roll();
            let i = &space;
            if fig.strolls() && does.is_none() && seat.is_none() && fall.is_none() && held.is_none() && !hidden && feet.y == i.bottom {
                let side = (tall * 0.6) as i32;
                let to = feet.x + ((0.8 + 1.8 * roll()) * tall * if roll() < 0.5 { -1.0 } else { 1.0 }) as i32;
                // At the end of the screen the other way round.
                let to = if (i.left + side..i.right - side).contains(&to) { to } else { 2 * feet.x - to };
                let rects: Vec<RECT> = perch::ahead(hwnd).0.iter().map(|w| w.1).collect();
                if (i.left + side..i.right - side).contains(&to) && perch::hides(&rects, to, feet.y, tall) == 0.0 && perch::hides(&rects, feet.x, feet.y, tall) == 0.0 {
                    (does, began_it) = (Some(Does::Walks(climb::Walk { from: (feet.x as f32, feet.y as f32), to: to as f32, fast: fig.hurry() })), t);
                }
            }
        }
        let (mut step, mut behind) = (std::mem::take(&mut air), None);
        let (mut over, mut stays) = (None, None);
        match &mut does {
            Some(Does::Climbs { climb, on, place }) => match perch::bounds(*on).filter(|r| perch::room(*on, r, tall)) {
                Some(r) => {
                    // It may be moved meanwhile, and takes her along.
                    climb.from = (climb.from.0 + (r.left - place.left) as f32, climb.from.1 + (r.top - place.top) as f32);
                    (climb.edge, climb.build, *place) = (r.top as f32, build, r);
                    step = climb.at(t - began_it, tall);
                    feet = POINT { x: step.x.round() as i32, y: step.y.round() as i32 };
                    over = Some(climb.edge);
                    if !step.over {
                        behind = Some(r);
                        // Her window stays where it is meanwhile, and only she moves in it: a window and what is in it do not
                        // always move at once, and then there would be a gap between her and the edge.
                        let knees = climb.edge + build.knee * 0.97;
                        stays = Some((knees.round().min(climb.from.1) as i32 - h as i32 + floor as i32, climb.from.1.max(knees) as i32 + (tall * 0.03) as i32 + floor as i32));
                    }
                    // The first picture already leaves out what the window hides, only then she comes before it.
                    if began_it != t && !perch::before(hwnd, *on) {
                        // Then she goes to the side of it.
                        shut = Some(*on);
                        does = None;
                        (behind, over, stays) = (None, None, None);
                        fall = Some(Fall { y: feet.y as f32, speed: 0.0, since: t, lands: false, down: None });
                    } else if step.done {
                        seat = Some(Seat { on: *on, x: feet.x - r.left, off: 0.0, since: t - 1.0 });
                        (does, step) = (None, climb::Step { sits: 1.0, ..Default::default() });
                    }
                    seated = step.sits;
                }
                None => {
                    does = None;
                    fall = Some(Fall { y: feet.y as f32, speed: 0.0, since: t, lands: false, down: None });
                }
            },
            Some(Does::Walks(walk)) => {
                step = walk.at(t - began_it, tall);
                feet.x = step.x.round() as i32;
                if step.done {
                    does = None;
                    feet = inside(feet);
                    keep(feet);
                }
            }
            None => (),
        }
        let sits;
        if let Some(Does::Climbs { .. }) = does {
            sits = seated;
        } else {
            seated = (seated + if seat.is_some() { gone } else { -gone } / 0.35).clamp(0.0, 1.0);
            sits = climb::ease(seated);
        }
        if hidden {
            std::thread::sleep(Duration::from_millis(250));
            continue;
        }

        // The graphics card may go away, when its driver is updated for one.
        if let Err(e) = fig.ready(hwnd, large) {
            if lost > 30 {
                return Err(say(e));
            }
            lost += 1;
            std::thread::sleep(Duration::from_secs(1));
            continue;
        }
        // With bent knees she is let down that far, and her feet stay.
        let high = if over.is_some() { step.y } else { feet.y as f32 } + fig.dip(step, sits, tall);
        let to = match stays {
            Some((top, _)) => POINT { x: feet.x - w as i32 / 2, y: top },
            None => POINT { x: feet.x - w as i32 / 2, y: high.round() as i32 - h as i32 + floor as i32 },
        };
        let need = (w, stays.map_or(h, |(top, end)| (end - top).max(h as i32) as u32 & !1));
        // How far her feet are over the lower edge of the window.
        let lift = if stays.is_some() { (to.y + need.1 as i32) as f32 - high } else { floor };
        let from = std::mem::replace(&mut corner, to);
        let grows = need.1 > large.1 && size.is_none();
        let shrinks = need != large && !grows;
        large = need;
        // One with a way up of its own is behind all of the window, also where that ends; and what goes into cover does not come
        // out below.
        let own = step.own.is_some() && over.is_some();
        let floor_at = match &does {
            Some(Does::Climbs { climb, .. }) if !own && build.own.is_some() && high > climb.from.1 => Some(climb.from.1 - corner.y as f32),
            _ => None,
        };
        let behind = behind.map(|r| if own { RECT { left: -99999, top: r.top, right: 99999, bottom: 99999 } } else { r });
        let cut = behind.map(|r| [r.left - corner.x, r.top - corner.y, r.right - corner.x, r.bottom - corner.y].map(|v| v as f32));
        let look = (at.x >= corner.x && at.y >= corner.y).then(|| ((at.x - corner.x) as u32, (at.y - corner.y) as u32));
        // Now and then she looks at the mouse, if it was moved a moment ago.
        if (at.x, at.y) != (seen.x, seen.y) {
            (seen, watched) = (at, t);
        }
        let sees = (glances.look(t, watched > 0.0 && t - watched < 5.0) && does.is_none()).then(|| ((at.x - feet.x) as f32, (feet.y - at.y) as f32));
        let moved = ((feet.x - was.x) as f32, (was.y - feet.y) as f32);
        // While she is moved she keeps up with the screen, else every second picture is enough for her.
        let moves = (corner.x, corner.y) != (from.x, from.y);
        stirs = if moves || drags || fall.is_some() || does.is_some() { 0.6 } else { (stirs - gone).max(0.0) };
        let every = if stirs > 0.0 { 1 } else { 2 };
        was = feet;
        // First the place, for the picture waits for the screen.
        if grows {
            unsafe {
                let _ = DwmFlush();
            }
        }
        if (moves || grows) && !shrinks {
            let _ = put(corner, large);
        }
        let mut last_input = LASTINPUTINFO { cbSize: size_of::<LASTINPUTINFO>() as u32, dwTime: 0 };
        let idle = if unsafe { GetLastInputInfo(&mut last_input) }.as_bool() { unsafe { GetTickCount() }.wrapping_sub(last_input.dwTime) as f32 / 1000.0 } else { 0.0 };
        let heard = hears();
        if heard.plays {
            stirs = stirs.max(0.1);
        }
        // Also if it was pressed and let go since the last picture.
        let down = unsafe { GetAsyncKeyState(VK_LBUTTON.0 as i32) } != 0;
        let new = down && !pressed;
        pressed = down;
        // A finger is somewhere else at once, before the window lets anything through there.
        let out = new && press.is_none() && (through || unsafe { WindowFromPoint(at) } != hwnd);
        let room = [feet.x - space.left, feet.y - space.top, space.right - feet.x, space.bottom - feet.y].map(|v| v as f32);
        let now = Moment { doubles, press, out, room, floor: floor_at, t, gone, step, sits, edge: over.map(|edge| high - edge), sees, moved, tall, size: large, lift, cut, look, every, drags, clicks, idle, heard };
        if fig.paint(&now).is_err() {
            fig.lost();
            continue;
        }
        if shrinks {
            let _ = put(corner, large);
        }
        HAND.with_borrow_mut(|s| s.hot = fig.hot());
        for w in fig.wishes() {
            let (about, what) = match w {
                Wish::Change(who) => (who as usize, wish::CHANGE),
                Wish::Answer => (0, wish::ANSWER),
                Wish::Decline => (0, wish::DECLINE),
                Wish::HangUp => (0, wish::HANG_UP),
                Wish::Open(id) => (id as usize, wish::OPEN),
                Wish::Sound => (0, wish::SOUND),
            };
            post(pid, HOST, sized, about, what);
        }
        // The mouse goes through everything around her, and stops only on her.
        let pass = held.is_none() && !fig.solid();
        if pass != through {
            through = pass;
            unsafe {
                let style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
                let bit = WS_EX_TRANSPARENT.0 as isize;
                SetWindowLongPtrW(hwnd, GWL_EXSTYLE, if pass { style | bit } else { style & !bit });
            }
        }
        if !shown {
            shown = true;
            post(pid, HOST, sized, 0, 0);
            unsafe {
                let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
            }
        }
        // A screen that is off does not make anybody wait.
        if let Some(rest) = Duration::from_millis(if every == 1 { 5 } else { 20 }).checked_sub(began.elapsed()) {
            std::thread::sleep(rest);
        }
    }
}
