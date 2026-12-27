//! Files on their way: what Windows tells about a copy, for a window of ours in place of its own.
//!
//! The one who copies tells a second process, which only shows it and says when to pause or to stop. So the copy goes on
//! whatever becomes of that window.
use crate::util::take;
use serde::{Deserialize, Serialize};
use std::cell::Cell;
use std::io::{BufRead, BufReader, Write};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering::SeqCst};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::UI::Shell::PropertiesSystem::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;

/// How to start the window. Without it Windows shows its own.
pub static SHOW: OnceLock<fn() -> Command> = OnceLock::new();
/// What is over sooner than this needs no window.
const SOON: Duration = Duration::from_millis(450);

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub enum Kind {
    #[default]
    Copy,
    Move,
    Delete,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Going {
    pub kind: Kind,
    /// Parts of the work, as Windows counts them.
    pub points: (u64, u64),
    pub bytes: (u64, u64),
    pub items: (u64, u64),
    pub from: String,
    pub to: String,
    /// The file that is on its way: its name, and its path for the picture.
    pub item: String,
    pub path: String,
    /// Windows still counts what there is to do.
    pub counting: bool,
    /// Something is there already: the user has to say what is to become of it.
    pub ask: Option<Ask>,
    /// It is over; whether all went well.
    pub end: Option<bool>,
}
/// What stands in the way.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Ask {
    /// Files with the same names, and folders that would be merged.
    pub files: u64,
    pub folders: u64,
    /// The first of them: its name, where it is and where the other one is.
    pub name: String,
    pub new: String,
    pub old: String,
    /// How large they are and when they were changed.
    pub new_is: (u64, i64),
    pub old_is: (u64, i64),
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Answer {
    /// Replace files, merge folders.
    Replace,
    /// Leave alone what is there already.
    Skip,
    /// The new ones get other names.
    Both,
    Stop,
}
impl Going {
    /// 0 to 1.
    pub fn part(&self) -> f32 {
        let of = |(a, b): (u64, u64)| (b > 0).then(|| (a as f64 / b as f64).clamp(0.0, 1.0) as f32);
        of(self.points).or(of(self.bytes)).unwrap_or(0.0)
    }
}

const PAUSE: u8 = 1;
const STOP: u8 = 2;
const REPLACE: u8 = 3;
const SKIP: u8 = 4;
const BOTH: u8 = 5;
/// The user has ended it.
const CANCELLED: HRESULT = HRESULT(0x8027_0000_u32 as i32);

#[derive(Default)]
struct Shared {
    now: Mutex<(Going, bool)>,
    wish: AtomicU8,
    /// There is no window.
    alone: AtomicBool,
}
impl Shared {
    /// Wait as long as the user wants it to. Windows has a word for a break as well, but its own copying stumbles over it.
    fn hold(&self) -> bool {
        while self.wish.load(SeqCst) == PAUSE {
            unsafe {
                // Windows that hang on this thread must not freeze meanwhile.
                MsgWaitForMultipleObjectsEx(None, 60, QS_ALLINPUT, MWMO_INPUTAVAILABLE);
                let mut m = MSG::default();
                while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() {
                    let _ = TranslateMessage(&m);
                    DispatchMessageW(&m);
                }
            }
        }
        self.wish.load(SeqCst) != STOP
    }
    fn with<R>(&self, f: impl FnOnce(&mut Going, &mut bool) -> R) -> R {
        let mut g = self.now.lock().unwrap_or_else(|e| e.into_inner());
        let (a, b) = &mut *g;
        f(a, b)
    }
}

#[implement(IOperationsProgressDialog)]
struct Meter {
    to: Arc<Shared>,
    since: Instant,
}
fn name(i: Option<&IShellItem>, how: SIGDN) -> Option<String> {
    unsafe { i?.GetDisplayName(how).ok().map(take) }
}
impl IOperationsProgressDialog_Impl for Meter_Impl {
    fn StartProgressDialog(&self, _: HWND, _: u32) -> Result<()> {
        Ok(())
    }
    fn StopProgressDialog(&self) -> Result<()> {
        Ok(())
    }
    fn SetOperation(&self, a: SPACTION) -> Result<()> {
        let kind = match a {
            SPACTION_COPYING => Some(Kind::Copy),
            SPACTION_MOVING | SPACTION_COPY_MOVING => Some(Kind::Move),
            SPACTION_DELETING | SPACTION_RECYCLING => Some(Kind::Delete),
            _ => None,
        };
        self.to.with(|g, _| g.kind = kind.unwrap_or(g.kind));
        Ok(())
    }
    fn SetMode(&self, mode: u32) -> Result<()> {
        self.to.with(|g, _| g.counting = mode & PDM_PREFLIGHT.0 as u32 != 0);
        Ok(())
    }
    fn UpdateProgress(&self, p: u64, ps: u64, b: u64, bs: u64, i: u64, is: u64) -> Result<()> {
        self.to.with(|g, _| (g.points, g.bytes, g.items) = ((p, ps), (b, bs), (i, is)));
        if self.to.hold() { Ok(()) } else { Err(CANCELLED.into()) }
    }
    fn UpdateLocations(&self, from: Ref<IShellItem>, to: Ref<IShellItem>, item: Ref<IShellItem>) -> Result<()> {
        let (f, t) = (name(from.as_ref(), SIGDN_NORMALDISPLAY), name(to.as_ref(), SIGDN_NORMALDISPLAY));
        let (n, p) = (name(item.as_ref(), SIGDN_NORMALDISPLAY), name(item.as_ref(), SIGDN_FILESYSPATH));
        self.to.with(|g, _| {
            // From where to where it goes as a whole; inside there are many places.
            let whole = |s: &String, new: Option<String>| new.filter(|_| s.is_empty());
            let (f, t) = (whole(&g.from, f), whole(&g.to, t));
            for (into, new) in [(&mut g.from, f), (&mut g.to, t), (&mut g.item, n), (&mut g.path, p)] {
                if let Some(new) = new {
                    *into = new;
                }
            }
        });
        Ok(())
    }
    fn ResetTimer(&self) -> Result<()> {
        Ok(())
    }
    // While Windows asks something, a new window would only be in the way.
    fn PauseTimer(&self) -> Result<()> {
        self.to.with(|_, asks| *asks = true);
        Ok(())
    }
    fn ResumeTimer(&self) -> Result<()> {
        self.to.with(|_, asks| *asks = false);
        Ok(())
    }
    fn GetMilliseconds(&self, elapsed: *mut u64, left: *mut u64) -> Result<()> {
        unsafe {
            if !elapsed.is_null() {
                *elapsed = self.since.elapsed().as_millis() as u64;
            }
            if !left.is_null() {
                *left = 0;
            }
        }
        Ok(())
    }
    fn GetOperationStatus(&self) -> Result<PDOPSTATUS> {
        Ok(if self.to.hold() { PDOPS_RUNNING } else { PDOPS_CANCELLED })
    }
}

/// One piece of work and the window that shows it.
pub struct Work {
    to: Arc<Shared>,
    told: Cell<bool>,
}
impl Work {
    pub fn new(kind: Kind) -> Work {
        let to = Arc::new(Shared::default());
        to.with(|g, _| (g.kind, g.counting) = (kind, true));
        Work { to, told: Cell::new(false) }
    }
    fn tell(&self) -> bool {
        let Some(show) = SHOW.get() else { return false };
        if !self.told.replace(true) {
            let t = self.to.clone();
            crate::util::thread("going", move || tell(&t, show()));
        }
        true
    }
    /// Let the user decide. `None`: there is no window that could ask.
    pub fn ask(&self, a: Ask, from: String, to: String) -> Option<Answer> {
        self.to.with(|g, _| (g.ask, g.from, g.to) = (Some(a), from, to));
        if !self.tell() {
            return None;
        }
        loop {
            let alone = self.to.alone.load(SeqCst);
            let a = match self.to.wish.load(SeqCst) {
                REPLACE => Answer::Replace,
                SKIP => Answer::Skip,
                BOTH => Answer::Both,
                STOP => Answer::Stop,
                // It never came, or it was closed.
                _ if alone => return None,
                _ => {
                    std::thread::sleep(Duration::from_millis(20));
                    continue;
                }
            };
            if a != Answer::Stop {
                self.to.wish.store(0, SeqCst);
                self.to.with(|g, _| g.ask = None);
            }
            return Some(a);
        }
    }
    /// Do what `op` was told to do, with our window beside it if it takes a while. Whether all of it was done.
    pub fn perform(&self, op: &IFileOperation) -> Result<bool> {
        let meter: IOperationsProgressDialog = Meter { to: self.to.clone(), since: Instant::now() }.into();
        let done = unsafe {
            (if self.tell() { op.SetProgressDialog(&meter) } else { Ok(()) }).and_then(|_| op.PerformOperations())
        };
        let whole = done.is_ok() && !unsafe { op.GetAnyOperationsAborted() }.is_ok_and(|b| b.as_bool());
        self.to.with(|g, _| g.end = Some(whole));
        if self.to.wish.load(SeqCst) == STOP { Ok(false) } else { done.map(|_| whole) }
    }
}
impl Drop for Work {
    fn drop(&mut self) {
        self.to.with(|g, _| g.end = g.end.or(Some(false)));
    }
}
/// The same in one step.
pub fn perform(op: &IFileOperation, kind: Kind) -> Result<()> {
    Work::new(kind).perform(op).map(|_| ())
}

fn tell(to: &Arc<Shared>, mut show: Command) {
    let mut waited = Duration::ZERO;
    let step = Duration::from_millis(50);
    while waited < SOON && to.with(|g, _| g.ask.is_none()) {
        std::thread::sleep(step);
        let (end, asks) = to.with(|g, asks| (g.end.is_some(), *asks));
        if end {
            return;
        }
        if !asks {
            waited += step;
        }
    }
    let Ok(mut c) = show.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn() else { return to.alone.store(true, SeqCst) };
    let (Some(mut w), Some(r)) = (c.stdin.take(), c.stdout.take()) else { return to.alone.store(true, SeqCst) };
    let t = to.clone();
    std::thread::spawn(move || {
        for l in BufReader::new(r).lines().map_while(|l| l.ok()) {
            let n = match l.as_str() {
                "pause" => PAUSE,
                "stop" => STOP,
                "replace" => REPLACE,
                "skip" => SKIP,
                "both" => BOTH,
                _ => 0,
            };
            t.wish.store(n, SeqCst);
        }
        // Nobody is left who could let it go on.
        let _ = t.wish.compare_exchange(PAUSE, 0, SeqCst, SeqCst);
        t.alone.store(true, SeqCst);
    });
    let mut last = None;
    loop {
        let g = to.with(|g, _| g.clone());
        let end = g.end.is_some();
        if last.as_ref() != Some(&g) {
            let Ok(s) = serde_json::to_string(&g) else { return };
            if writeln!(w, "{s}").and_then(|_| w.flush()).is_err() || end {
                return;
            }
            last = Some(g);
        }
        std::thread::sleep(Duration::from_millis(100));
    }
}

// The window's side.

/// Everything that is told, then `None` when nothing more will come.
pub fn hear(f: impl Fn(Option<Going>) + Send + 'static) {
    std::thread::spawn(move || {
        for l in std::io::stdin().lock().lines().map_while(|l| l.ok()) {
            if let Ok(g) = serde_json::from_str(&l) {
                f(Some(g));
            }
        }
        f(None);
    });
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Wish {
    Go,
    Pause,
    Answer(Answer),
}
pub fn wish(w: Wish) {
    let mut o = std::io::stdout().lock();
    let _ = writeln!(o, "{}", match w {
        Wish::Go => "go",
        Wish::Pause => "pause",
        Wish::Answer(Answer::Replace) => "replace",
        Wish::Answer(Answer::Skip) => "skip",
        Wish::Answer(Answer::Both) => "both",
        Wish::Answer(Answer::Stop) => "stop",
    })
    .and_then(|_| o.flush());
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn how_far_it_is() {
        let mut g = Going::default();
        assert_eq!(g.part(), 0.0);
        g.bytes = (50, 200);
        assert_eq!(g.part(), 0.25);
        g.points = (3, 4);
        assert_eq!(g.part(), 0.75);
        g.points = (9, 4);
        assert_eq!(g.part(), 1.0);
        let s = serde_json::to_string(&g).unwrap();
        assert_eq!(serde_json::from_str::<Going>(&s).unwrap(), g);
        assert!(!s.contains('\n'));
    }
    /// Copies `STYLED_FROM` into `STYLED_TO` with the window of the program `STYLED_EXE`.
    #[test]
    #[ignore]
    fn a_copy_with_its_window() {
        let var = |n: &str| std::env::var(n).unwrap();
        let _ = SHOW.set(|| {
            let mut c = Command::new(std::env::var("STYLED_EXE").unwrap());
            c.arg("--going");
            c
        });
        let (from, to) = (var("STYLED_FROM"), var("STYLED_TO"));
        let (tx, rx) = std::sync::mpsc::channel();
        crate::folder::apart("copy", move || {
            let since = Instant::now();
            let r = crate::folder::work(crate::folder::Job::Copy(vec![from], to), 0);
            println!("copied: {:?} after {:?}", r.map(|_| ()), since.elapsed());
            let _ = tx.send(());
        });
        rx.recv().unwrap();
        std::thread::sleep(Duration::from_secs(2));
    }
    #[test]
    fn windows_is_told_what_is_wished() {
        let to = Arc::new(Shared::default());
        let m: IOperationsProgressDialog = Meter { to: to.clone(), since: Instant::now() }.into();
        unsafe {
            assert_eq!(m.GetOperationStatus().unwrap(), PDOPS_RUNNING);
            m.SetOperation(SPACTION_MOVING).unwrap();
            m.UpdateProgress(1, 2, 3, 4, 5, 6).unwrap();
            // A break lasts until it is told to go on.
            to.wish.store(PAUSE, SeqCst);
            let (t, since) = (to.clone(), Instant::now());
            std::thread::spawn(move || {
                std::thread::sleep(Duration::from_millis(150));
                t.wish.store(0, SeqCst);
            });
            assert_eq!(m.GetOperationStatus().unwrap(), PDOPS_RUNNING);
            assert!(since.elapsed().as_millis() >= 140);
            to.wish.store(STOP, SeqCst);
            assert_eq!(m.GetOperationStatus().unwrap(), PDOPS_CANCELLED);
            assert!(m.UpdateProgress(1, 2, 3, 4, 5, 6).is_err());
        }
        to.with(|g, _| assert_eq!((g.kind, g.points, g.bytes, g.items), (Kind::Move, (1, 2), (3, 4), (5, 6))));
    }
}
