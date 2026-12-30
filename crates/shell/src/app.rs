//! The program: one thread that waits, hears what happened, changes the state and repaints
//! what the change touched. Between events it sleeps.
use crate::icons::FACE;
use crate::jobs::{self, Link, Loader, Msg};
use crate::overlay::{in_the_middle, Overlay, Panel, Scene, Shown, Side, Slot};
use crate::state::*;
use crate::surface::{Place, Poke};
use crate::update::Answer;
use crate::views::topic;
use crate::win::{self, Call, Ev};
use styled_compose::{Bitmap, Gfx};
use styled_core::agents::{Agent, Phase};
use styled_core::color::{Color, Palette};
use styled_core::config::{Agents, Config, Corner, Edge, Gadget, Hide, Island, MotionSpeed, MotionStyle, Seat, Theme};
use styled_core::edit::TextBox;
use styled_core::i18n::tr;
use styled_core::keys::{Keys, No, Shortcut};
use styled_core::release::{Memory, News, Version};
use styled_core::stash::StashKind;
use styled_core::store::{self, KeptTimer};
use styled_core::tray_menu::{self, Foreground, MenuFocus};
use styled_core::usage::{self, Turn};
use styled_core::{rect, Rect};
use styled_motion::{Motion, Speed, Style};
use styled_platform as os;
use styled_platform::still;
use styled_platform::{audio, keys, media, net, notify, power, taskbar, tray, util, wins};
use std::collections::HashMap;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::atomic::Ordering::Relaxed;
use std::sync::mpsc::{Receiver, Sender};
use std::time::{Duration, Instant};
use windows::core::Result;
use windows::Win32::System::WinRT::*;
use windows::Win32::UI::WindowsAndMessaging::*;

/// Things that happen at a time.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tick {
    Minute,
    /// How many frames has the game shown?
    Frames,
    Second,
    /// The next picture in the widget.
    Photo,
    /// What is dragged along the bar has rested on another icon.
    Into,
    Stats,
    /// Something the pill shows has run out.
    Pill,
    Windows,
    /// Is anything covering a screen?
    Look,
    Cover,
    /// Is the desktop there yet?
    Desktop,
    /// Are there texts the chosen language does not know yet?
    Tongue,
    Tip,
    /// The pointer left a preview.
    Unhover,
    /// Nothing has come of what was started.
    Passing,
    /// Put what was chosen where the user was writing.
    Paste,
    /// The picture of a screenshot reaches the pill.
    Land,
    /// What is being dragged hangs straight again.
    Level,
    Reveal,
    /// Is the window on the pointer still wanted there?
    Haul,
    /// Where is the window that another program is moving?
    Drag,
    /// The frame around icons of the desktop follows the pointer.
    Band,
    /// Is a window where it was put?
    Settle,
    /// The pointer has left the dynamic island.
    Isle,
    /// The pointer has rested on it.
    IsleIn,
    /// Nobody lets it ring for so long.
    CallOver,
    /// The next line of the song.
    Words,
    /// Has the window that is hidden behind a sheet come?
    Opening,
    /// Windows come back out of their icons.
    Back,
    Insist,
    Leaving,
    Join,
    Beneath,
    /// Icons of what is being started dive again.
    Dive,
    Switcher,
    Apps,
    Files,
    Towns,
    Gifs,
    Rescan,
    Weather,
    Calendars,
    Github,
    Limits,
    Agents,
    /// Let the user hear how loud notifications are now.
    Ring,
    /// Nobody has spoken for a while.
    SpeechQuiet,
    /// The next letters.
    Type,
    /// What an update has left behind can go.
    Clean,
    Save,
    Restyle,
    Display,
    Trim,
    /// The second click of a double click on a tray icon did not come.
    TrayClick,
    /// Give a tray app time to take focus or finish exiting.
    TrayMenu,
    /// Windows does not say what is in the desktop's menu.
    Desk,
    /// The pointer has rested on an entry of it.
    DeskPart,
}

struct TrayMenu {
    window: isize,
    pid: u32,
    input: isize,
    focus: MenuFocus,
}

/// So long it takes to read a message.
const READ: Duration = Duration::from_millis(2500);
/// So many wait for their turn at most.
const WAITING: usize = 6;
/// After this many failures the taskbar comes back while we keep trying.
const GIVE_BACK: u32 = 3;
/// What a shortcut does.
fn key_of(s: Shortcut) -> keys::Key {
    match s {
        Shortcut::Spot => keys::Key::Spot,
        Shortcut::Start => keys::Key::Search,
        Shortcut::Clips => keys::Key::Clips,
        Shortcut::Quick => keys::Key::Quick,
        Shortcut::Tray => keys::Key::Tray,
        Shortcut::Mic => keys::Key::Mic,
        Shortcut::Dictate => keys::Key::Dictate,
    }
}
/// How long a login code is offered.
const CODE: Duration = Duration::from_secs(45);

/// What must be written to disk.
#[derive(Default)]
pub struct Unsaved {
    pub config: bool,
    pub todos: bool,
    pub own: bool,
    pub stash: bool,
    pub screen: bool,
    pub emoji: bool,
    pub places: bool,
}

/// A sheet lies over the place where the window of an app is about to open.
struct Cover {
    id: String,
    monitor: isize,
    since: Instant,
    /// The windows that were open before.
    known: Vec<isize>,
    /// Where the sheet lies now.
    to: Rect,
    /// The window, and when it was first seen.
    window: Option<(isize, Instant)>,
    /// Who was in front once things had settled.
    front: Option<isize>,
}
/// So long a sheet waits for its window.
const COVERED: Duration = Duration::from_secs(6);
/// A window needs a moment to draw itself, but one that never answers does not stay hidden.
const DRAWN: Duration = Duration::from_millis(80);
const UNDRAWN: Duration = Duration::from_millis(500);

/// Something is being started. Until its window comes, the keyboard stays where it was, and that may be
/// with us. Windows lets the new window have it only sometimes: not after the next key, and that is
/// already the release of Enter; and not if a program hands the work to a copy that is running, as browsers do.
struct Passing {
    /// Who had the keyboard at the start, and who gets it back if nothing comes.
    holder: isize,
    pub before: isize,
    /// The windows that were open then.
    known: Vec<isize>,
}

pub struct Services {
    pub audio: Sender<audio::Cmd>,
    pub mic: Sender<audio::Cmd>,
    pub media: Sender<media::Cmd>,
    pub net: Sender<net::Cmd>,
    pub notes: Sender<notify::Cmd>,
    pub light: Sender<power::Cmd>,
    pub quiet: Sender<bool>,
    pub stats: Sender<Option<bool>>,
    pub clips: Sender<()>,
    /// The history of Windows, from this time on.
    pub past: Sender<i64>,
    pub loader: Loader,
}

/// How it was started.
#[derive(Clone, Copy, Default)]
pub struct Run {
    /// Beside the Windows taskbar: no keys taken, nothing hidden.
    pub trial: bool,
    /// Never take the keyboard; for automatic checks.
    pub hands_off: bool,
    /// Only on these screens: the first is bit 0. None of them means whatever the settings say.
    pub screens: u32,
}

/// A window on its way out of its icon.
struct Return {
    window: isize,
    screen: isize,
    /// When the window itself has to follow, and since when it has.
    when: Instant,
    there: Option<Instant>,
    still: Option<still::Still>,
    /// Since when the still clears.
    fading: Option<Instant>,
}

pub struct App {
    pub gfx: Rc<Gfx>,
    pub st: State,
    pub motion: Motion,
    pub run: Run,
    pub link: Link,
    rx: Receiver<Msg>,
    host: isize,
    pub to: Services,
    pub screens: crate::frame::Screens,
    /// The settings have the keyboard.
    pub keyed: bool,
    /// Where their window was last, and whether it was large.
    pub frame_at: Option<(Rect, bool)>,
    /// The widgets on the desktop.
    pub board: Option<crate::board::Board>,
    /// The second bar, on each screen.
    pub tops: Vec<crate::topbar::TopBar>,
    pub shown: Shown,
    pub dirty: u32,
    timers: Vec<(Tick, Instant)>,
    pub unsaved: Unsaved,
    lister: wins::Lister,
    pub walls: HashMap<isize, Rc<Bitmap>>,
    /// How full each limit was at the last look: account, limit, length.
    used_up: HashMap<(String, String, i64), f32>,
    /// When T3 Code last wrote something.
    agents_at: Option<(u64, std::time::SystemTime)>,
    // The pointer and the keyboard.
    pub hover: Option<(isize, Slot, Option<Place>)>,
    /// Where it is, on which input window.
    pub pointer: Option<(isize, f32, f32)>,
    /// Where the last event had it, on the desktop.
    pub last: (i32, i32),
    /// Cursor position when the switcher opened; hover selection waits until it moves.
    pub switch_cursor: Option<(i32, i32)>,
    /// Parts of a wheel step not used yet.
    pub turned: i32,
    /// The app whose volume is being scrolled, since when, and where the pointer was.
    pub scrolled: Option<(String, Instant, (f32, f32))>,
    /// The icon that what is dragged along the bar is over, and where the pointer was then.
    pub over: Option<(String, f32)>,
    pub grab: crate::input::Grab,
    pub focus_tray: bool,
    /// The keyboard goes on in what opens next to the menu.
    pub focus_part: bool,
    pub focus: Option<(isize, Slot, Place)>,
    /// What the place with the focus is called.
    pub focus_name: String,
    /// The panel was opened by pointing, so it leaves with the pointer and never takes the keyboard.
    pub soft: bool,
    /// Whose keyboard it was before a panel took it.
    pub before: isize,
    active: bool,
    tray_menu: Option<TrayMenu>,
    passing: Option<Passing>,
    // The world outside.
    /// Screens covered by something that is full screen, and those where a window reaches the bar.
    pub covered: Vec<isize>,
    reached: Vec<isize>,
    /// Those where a window reaches the bar at the top, and it leaves then.
    pub top_reached: Vec<isize>,
    /// Screens with a window that fills them. If the bar at the top leaves for it, it gets that strip too.
    pub top_free: Vec<isize>,
    pub band: Option<crate::desk::Band>,
    /// The process that moves our wallpaper, and which one that is.
    pub moving: Option<(String, std::process::Child)>,
    /// The process with the mate on the desktop, and how large it was told to be.
    pub mate: Option<(std::process::Child, f32)>,
    /// How it is spoken to, and what it was told last of each kind.
    pub mate_ear: Option<std::sync::mpsc::Sender<String>>,
    pub mate_said: std::collections::HashMap<&'static str, String>,
    /// Whether a call was taken or refused through it, so that it is not a missed one.
    pub mate_took: bool,
    /// What it knows of the bars: the screen, and what they take above and below.
    pub mate_told: Vec<(isize, i32, i32)>,
    /// The main screen has a maximised window on it.
    pub zoomed: bool,
    /// The game whose frames are counted.
    frames: Option<styled_platform::frames::Frames>,
    /// Screens with a maximised window, where only the Windows key brings the hidden bar.
    pub sealed: Vec<isize>,
    /// The screen where the pointer called the bar back.
    pub revealed: Option<isize>,
    /// The screen where the Windows key brought the bar over something full screen, and when.
    pub called: Option<(isize, Instant)>,
    /// Start was open since then, so the Windows key has nothing left to do but to send the bar off.
    pub start_seen: bool,
    /// The game that has lent us the keyboard and the pointer while the bar is there, and where the pointer was last.
    pub lender: isize,
    lent_at: (i32, i32),
    /// The window that was called up over something full screen, and how many more times to see to it.
    called_up: Option<(isize, u8)>,
    sent_off: bool,
    pub game: bool,
    pub visible: bool,
    /// The folder with downloads is being watched.
    loading: bool,
    /// The screens where our windows are gone for a game.
    vanished: Vec<isize>,
    /// To music, or to a call.
    listening: Vec<audio::Source>,
    used: (String, i64),
    /// The last notification shown, and when.
    said: (String, Instant),
    /// When a notification was last heard.
    rang: Option<Instant>,
    /// Messages that came while another one was shown or answered; the oldest first.
    pub waiting: std::collections::VecDeque<notify::Note>,
    /// How many times in a row the screens could not be set up.
    failed: u32,
    pub tray_click: Option<(usize, Instant)>,
    /// Apps being started, the windows each had before, how many dives are left, and how long its window is awaited.
    starting: Vec<(String, Vec<isize>, u32, Instant)>,
    /// A window that another program is moving, those on their way to a place, and those of a set that have not come yet.
    pub drag: Option<crate::arrange::Drag>,
    pub putting: Vec<(isize, wins::Landing, u8)>,
    /// The windows that were put in a part, and where that is.
    pub seated: Vec<(isize, Rect)>,
    pub coming: Option<crate::arrange::Coming>,
    covers: Vec<Cover>,
    /// Windows on their way out of their icons: on which screen, when the window itself has to follow, and since when it is there.
    returns: Vec<Return>,
    /// Windows that were told to go, under their picture, and since when.
    leaving: Vec<(isize, Instant)>,
    /// The top bar is on its way: whether the island will be one with it.
    join: Option<bool>,
    /// Stills that lie over a window until its picture has grown to its size.
    grown: Vec<(isize, Instant)>,
    /// Windows whose effects of Windows are off, because they have ours.
    stilled: std::collections::HashSet<isize>,
    /// Where the window of each app was last.
    places: styled_core::places::Places,
    pub switch_all: Vec<isize>,
    // What was copied; see `clips`.
    pub pasting: Option<crate::clips::Pasting>,
    pub flight: Option<crate::clips::Flight>,
    pub shots: styled_core::stash::ShotOffers,
    /// The last version of a screenshot that is being drawn on.
    /// GIPHY did not give any more; ask again only then.
    pub gifs_rest: Option<Instant>,
    pub sketch: Option<u64>,
    /// What is being dragged into another program.
    pub taking: Option<crate::clips::Taking>,
    /// Bring what is selected into view after the next painting.
    pub reveal: bool,
    pub dictation: crate::dictate::Dictation,
    apps_at: Option<Instant>,
    /// How long to wait before each further look at them, the next one last.
    apps_again: Vec<u64>,
    /// About updates, from one run to the next.
    memory: Memory,
    /// The pins the order of the apps was made for.
    pins_were: Vec<String>,
    quit: bool,
    /// Started before the desktop: since when there is a taskbar.
    desk_seen: Option<Instant>,
}

pub fn file(name: &str) -> PathBuf {
    util::data_dir().join(name)
}

impl App {
    pub fn new(run: Run) -> Result<App> {
        let _ = std::fs::create_dir_all(util::data_dir());
        let cfg = Config::load(&file("config.toml"));
        let look = util::system_look();
        win::register()?;
        let host = win::host()?;
        let (link, rx) = Link::new(host);
        let gfx = Gfx::new()?;
        gfx.shared.set_family(&cfg.look.font);
        let mut st = State::new(cfg, look);
        st.user = util::user_name();
        st.todos = store::load(&file("todos.json"));
        st.own = store::load(&file("events.json"));
        st.stash = store::load(&file("stash.json"));
        st.screen = store::load(&file("screen.json"));
        st.emoji_used = store::load(&file("emoji.json"));
        st.battery = power::battery();
        st.autostart = crate::install::autostart();
        st.look_before = crate::looks::has_before();
        st.installed = crate::install::installed();
        // Automatic checks leave what the user copied alone.
        let past = if run.hands_off { std::sync::mpsc::channel().0 } else { jobs::past(&link) };
        let to = Services {
            audio: audio::start(link.post(Msg::Sound), link.post(Msg::Heard)),
            media: media::start(link.post(Msg::Track), link.post(Msg::Players)),
            // Automatic checks leave the microphone of the user alone.
            mic: if run.hands_off { std::sync::mpsc::channel().0 } else { audio::microphone(link.post(Msg::Mic)) },
            net: net::start(link.post(Msg::Net)),
            notes: {
                os::calls::watch(os::calls::OWN_WINDOW, link.post(Msg::Ring));
                notify::start(link.post(Msg::Notes))
            },
            light: power::brightness(link.post(Msg::Screens)),
            // Automatic checks leave the switch of Windows alone unless they are about it.
            quiet: if !run.hands_off || std::env::var("STYLED_TEST").is_ok_and(|v| v == "quiet") {
                os::quiet::start(link.post(Msg::Quiet))
            } else {
                std::sync::mpsc::channel().0
            },
            stats: jobs::stats(&link),
            clips: jobs::clips(&link, past.clone()),
            past,
            loader: Loader::new(&link),
        };
        let mut a = App {
            gfx,
            st,
            motion: Motion::default(),
            run,
            link,
            rx,
            host,
            to,
            screens: Default::default(),
            keyed: false,
            frame_at: None,
            board: None,
            tops: vec![],
            shown: Shown::default(),
            dirty: topic::ALL,
            timers: vec![],
            unsaved: Unsaved::default(),
            lister: wins::Lister::default(),
            walls: HashMap::new(),
            used_up: HashMap::new(),
            agents_at: None,
            hover: None,
            pointer: None,
            last: (0, 0),
            switch_cursor: None,
            turned: 0,
            scrolled: None,
            over: None,
            grab: crate::input::Grab::None,
            focus_tray: false,
            focus_part: false,
            focus: None,
            focus_name: String::new(),
            soft: false,
            before: 0,
            passing: None,
            active: false,
            tray_menu: None,
            covered: vec![],
            reached: vec![],
            top_reached: vec![],
            top_free: vec![],
            band: None,
            moving: None,
            mate: None, mate_ear: None, mate_said: Default::default(), mate_took: false, mate_told: vec![],
            zoomed: false,
            frames: None,
            sealed: vec![],
            revealed: None,
            called: None,
            start_seen: false,
            lender: 0,
            lent_at: (0, 0),
            called_up: None,
            sent_off: false,
            game: false,
            visible: true,
            loading: false,
            vanished: vec![],
            listening: vec![],
            used: (String::new(), util::now()),
            said: (String::new(), Instant::now()),
            rang: None,
            waiting: Default::default(),
            failed: 0,
            tray_click: None,
            starting: vec![],
            drag: None,
            putting: vec![],
            seated: vec![],
            coming: None,
            covers: vec![],
            returns: vec![],
            leaving: vec![],
            join: None,
            grown: vec![],
            stilled: Default::default(),
            places: store::load(&file("places.json")),
            switch_all: vec![],
            pasting: None,
            flight: None,
            shots: Default::default(),
            gifs_rest: None,
            sketch: None,
            taking: None,
            reveal: false,
            dictation: Default::default(),
            apps_at: None,
            apps_again: vec![],
            memory: store::load(&crate::update::memory_file()),
            pins_were: vec![],
            quit: false,
            desk_seen: None,
        };
        a.tidy();
        a.look();
        a.windows();
        a.build()?;
        a.take_over();
        // Everything else arrives while the bar is already there.
        wins::watch(a.link.post(Msg::Windows));
        still::watch(a.link.post(Msg::Grown));
        os::privacy::watch(a.link.post(Msg::InUse));
        os::coming::devices(a.link.post(Msg::Came));
        a.follow_downloads();
        os::apps::watch(a.link.post(|()| Msg::AppsChanged));
        a.refresh_apps();
        a.wallpaper();
        a.wall(None);
        a.mates();
        a.power();
        let now = Instant::now();
        for t in [Tick::Minute, Tick::Weather, Tick::Calendars, Tick::Github, Tick::Limits, Tick::Agents, Tick::Look] {
            a.at(t, now);
        }
        // It was connected through the status line, which knew only what happened in a terminal.
        if crate::install::claude_line_is_ours() {
            a.set(|c| c.ai.claude = true);
            let _ = crate::install::claude_undo();
        }
        if !run.trial && !run.hands_off {
            os::setstyle::tidy();
        }
        a.speech_start();
        a.watch_corners();
        if a.st.awake() {
            os::awake::keep(true);
        }
        a.arrived();
        a.ask_windows();
        if taskbar::early() {
            a.after(Tick::Desktop, 250);
        }
        if !a.st.cfg.general.welcomed && !run.hands_off {
            a.open(What::Welcome(0), None, None);
        }
        Ok(a)
    }

    /// Listen to the corners that have something to do.
    fn watch_corners(&mut self) {
        let used = self.st.cfg.corners.at.map(|c| c != Corner::Nothing);
        // A practice copy leaves the pointer of the user alone.
        if !self.run.hands_off {
            os::corners::watch(used, self.link.post(Msg::Corner));
        }
    }
    /// The pointer was pushed into a corner.
    pub fn corner(&mut self, monitor: isize, i: usize) {
        // Not over a game or a film.
        if self.game || wins::fullscreen(wins::foreground()) == Some(monitor) || !self.screens.iter().any(|s| s.m.id == monitor) {
            return;
        }
        let what = match self.st.cfg.corners.at[i] {
            Corner::Nothing => return,
            Corner::Desktop => return self.act(Act::ShowDesktop, self.keyboard()),
            Corner::Windows => return self.act(Act::Url(crate::search::TASK_VIEW.into()), self.keyboard()),
            Corner::Lock => return self.act(Act::Session(Session::Lock), self.keyboard()),
            Corner::Search => What::Spot,
            Corner::Start => What::Start,
            Corner::Quick => What::Quick(Quick::Main),
            Corner::Notifications => What::Widget(Island::Notifications),
            Corner::Clips => What::Clips,
        };
        if self.panel() == Some(&what) && !self.soft {
            self.close(true)
        } else {
            self.open(what, Some(monitor), None)
        }
    }
    pub fn next_photo(&mut self) {
        self.st.photo = self.st.photo.wrapping_add(1);
        self.cancel(Tick::Photo);
        self.dirty |= topic::VIEW;
    }

    // Time.

    /// Do this at `when`; an earlier appointment is kept.
    pub fn at(&mut self, t: Tick, when: Instant) {
        match self.timers.iter_mut().find(|x| x.0 == t) {
            Some(x) => x.1 = x.1.min(when),
            None => self.timers.push((t, when)),
        }
    }
    pub fn after(&mut self, t: Tick, ms: u64) {
        self.at(t, Instant::now() + Duration::from_millis(ms));
    }
    /// Do this `ms` from now, however often it was asked for before.
    pub fn later(&mut self, t: Tick, ms: u64) {
        self.cancel(t);
        self.after(t, ms);
    }
    pub fn cancel(&mut self, t: Tick) {
        self.timers.retain(|x| x.0 != t);
    }
    pub fn waiting(&self, t: Tick) -> bool {
        self.timers.iter().any(|x| x.0 == t)
    }

    pub fn main_loop(&mut self) {
        while !self.quit {
            let next = self.settle();
            // The compositor sends what was changed from inside `GetMessageW`. Waiting in any
            // other way, however similar, leaves its changes lying around until something else happens.
            unsafe {
                let mut m = MSG::default();
                let due = next.is_some_and(|t| t <= Instant::now());
                if !due {
                    let ms = next.map_or(60_000, |t| t.saturating_duration_since(Instant::now()).as_millis().min(60_000) as u32 + 1);
                    SetTimer(Some(util::hwnd(self.host)), 1, ms, None);
                    if !GetMessageW(&mut m, None, 0, 0).as_bool() {
                        self.quit = true;
                    }
                    // Without this the key that wakes us up types nothing.
                    let _ = TranslateMessage(&m);
                    DispatchMessageW(&m);
                }
                while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() {
                    if m.message == WM_QUIT {
                        self.quit = true;
                    }
                    let _ = TranslateMessage(&m);
                    DispatchMessageW(&m);
                }
            }
            while let Some(e) = win::next() {
                self.event(e);
            }
            self.link.awake();
            while let Ok(m) = self.rx.try_recv() {
                self.message(m);
            }
            let now = Instant::now();
            let due: Vec<Tick> = self.timers.iter().filter(|t| t.1 <= now).map(|t| t.0).collect();
            for t in due {
                self.cancel(t);
                self.tick(t);
            }
        }
        self.leave();
    }

    /// Repaint what changed and find out when something happens next.
    fn settle(&mut self) -> Option<Instant> {
        crate::cursor::hold(self.carries());
        if self.dirty != 0 {
            self.aside();
            let dirty = std::mem::take(&mut self.dirty);
            self.refresh(dirty);
        }
        if self.more_gifs() {
            self.refresh(topic::PICK);
        }
        let now = Instant::now();
        let mut next = None::<Instant>;
        for s in self.screens.with_frame_mut() {
            if let Some(t) = s.tick(now) {
                next = Some(next.map_or(t, |n| n.min(t)));
            }
        }
        let board = self.tick_board(now);
        let top = self.tick_top(now);
        self.timers.iter().map(|t| t.1).chain(next).chain(board).chain(top).min()
    }

    fn refresh(&mut self, dirty: u32) {
        let mut failed = false;
        self.shown.placing = self.placing();
        // In the settings one sees what they do to it.
        // A call is worth being seen in a game, and so is a message for as long as it lasts, and the clipboard.
        let news = self.clips_show() || self.st.call.is_some() || self.st.isle().is_some_and(|i| i.note || i.flash || i.speech);
        let vanished: Vec<isize> = self.screens.iter().map(|s| s.m.id).filter(|m| !news && self.only_seen(*m)).collect();
        for s in &self.screens {
            let gone = vanished.contains(&s.m.id);
            if self.vanished.contains(&s.m.id) != gone {
                s.vanish(gone);
            }
        }
        self.vanished = vanished;
        // Attached or always there, it stays when the bar goes, and has its border again.
        let c = &self.st.cfg;
        let with_bar = c.docked() && !c.joined() && !c.island.always;
        let under = if with_bar { self.top_reached.contains(&self.st.main) } else { self.zoomed && c.island.yields };
        self.st.isle_under = under && !self.keyed;
        for s in &mut self.screens {
            failed |= s.refresh(&self.st, self.motion, &self.shown, dirty).is_err();
        }
        failed |= !self.refresh_frame(dirty);
        failed |= !self.refresh_board(dirty);
        failed |= !self.refresh_top(dirty);
        self.open_top();
        // The graphics device can be taken away at any time: a driver update, a crash, sleep.
        if failed && self.gfx.recover() {
            self.restyle();
            for s in &mut self.screens {
                let _ = s.refresh(&self.st, self.motion, &self.shown, topic::ALL);
            }
            self.refresh_frame(topic::ALL);
            self.refresh_board(topic::ALL);
            self.refresh_top(topic::ALL);
        }
        let wanted: Vec<String> = self.st.wanted.borrow_mut().drain().collect();
        self.take_off();
        if std::mem::take(&mut self.reveal) {
            if let Some((n, slot)) = self.front() {
                let _ = self.screens[n].with(&self.st, self.motion, slot, |cx, s| {
                    let what = s.what.clone();
                    s.page.reveal(cx, &what)
                });
            }
        }
        if !wanted.is_empty() {
            self.thin_out();
        }
        for k in wanted {
            // Remember that it is on its way, or it would be asked for with every repaint.
            if self.st.icons.borrow_mut().insert(k.clone(), None).is_none() {
                self.to.loader.load(k);
            }
        }
        self.check_focus();
        self.demand();
        self.mate_bars();
        self.mate_news();
        crate::uia::publish(self);
    }

    /// Start and stop whatever costs something, depending on what is on show.
    fn demand(&mut self) {
        let bar = self.visible && !self.game && self.screens.iter().any(|s| s.side == Side::Here);
        let widget = match self.shown.panel.as_ref().map(|p| &p.what) {
            Some(What::Widget(i)) => Some(*i),
            _ => None,
        };
        let measured = |i: &Island| matches!(i, Island::Memory | Island::Cpu | Island::Disk | Island::Network);
        let above = Island::ALL.iter().any(|i| measured(i) && self.st.cfg.island_on_top(*i));
        let stats = widget.is_some_and(|i| measured(&i)) || above && (!self.game || self.st.cfg.top.stays()) || bar && self.st.cfg.bar.order.iter().any(measured) || self.on_board(Gadget::Computer) || self.on_leaf(Leaf::Computer);
        if stats && !self.waiting(Tick::Stats) {
            // Real numbers as soon as possible: the processor's load needs two looks.
            self.after(
                Tick::Stats,
                if self.st.cpu.len() < 2 {
                    250
                } else if widget.is_some() || self.on_leaf(Leaf::Computer) {
                    1000
                } else {
                    2000
                },
            );
        } else if !stats {
            self.cancel(Tick::Stats);
        }
        // The second hand: a running timer, or a song that is being looked at.
        let home = self.shown.panel.as_ref().is_some_and(|p| p.what == What::Home);
        let playing = self.st.track.as_ref().is_some_and(|t| t.playing);
        let running = self.st.timer.as_ref().filter(|t| t.paused.is_none()).map(|t| t.left());
        if let Some(left) = running {
            let ms = left.subsec_millis() as u64 + 2;
            self.after(Tick::Second, if ms > 990 || left.is_zero() { 1 } else { ms });
        } else if (home || self.st.isle_open) && playing {
            self.after(Tick::Second, 1000);
        }
        self.board_demand();
        // When does what the pill shows run out?
        let now = Instant::now();
        let ends = [self.st.volume_until, self.st.toast.as_ref().map(|t| t.until), self.st.code.as_ref().map(|c| c.until), self.st.shot.map(|s| s.until), self.st.flash.as_ref().map(|f| f.1)];
        self.cancel(Tick::Words);
        if let (true, Some(w), Some(t)) = (self.st.cfg.island.lyrics && playing, &self.st.words, &self.st.track) {
            let now = t.now();
            if let Some(l) = w.iter().find(|l| l.0 > now) {
                self.after(Tick::Words, ((l.0 - now) * 1000.0) as u64 + 10);
            }
        }
        if let Some(t) = ends.into_iter().flatten().filter(|t| *t > now).min() {
            self.cancel(Tick::Pill);
            self.at(Tick::Pill, t);
        }
        // Every app that is heard moves its own bars, as long as they can be seen.
        let seen: Vec<audio::Of> = if self.visible && !self.motion.reduced { self.screens.with_frame().flat_map(|s| s.waves()).collect() } else { vec![] };
        let mut wanted = if seen.is_empty() { vec![] } else { self.st.sources() };
        wanted.retain(|s| seen.contains(&s.of) && !(self.game && matches!(s.of, audio::Of::Player(_))));
        if wanted != self.listening {
            for s in std::mem::replace(&mut self.listening, wanted).iter().filter(|s| !self.listening.iter().any(|n| n.of == s.of)) {
                for screen in self.screens.with_frame() {
                    screen.levels(s.of, &[0.0; 5], Duration::from_millis(250));
                }
            }
            if self.listening.is_empty() {
                audio::stop_listening();
            } else {
                audio::listen(self.link.post(Msg::Levels), self.listening.clone());
            }
        }
    }
    fn tick(&mut self, t: Tick) {
        match t {
            Tick::Minute => {
                self.st.now = util::local_now();
                self.dirty |= topic::CLOCK | topic::AGENDA;
                self.power();
                self.screen_time();
                self.after(Tick::Minute, (60 - self.st.now.rem_euclid(60)) as u64 * 1000 + 20);
            }
            Tick::Second => {
                if self.st.timer.as_ref().is_some_and(|t| t.paused.is_none() && t.left().is_zero()) {
                    self.timer_done();
                }
                if self.on_board(Gadget::Dial) || self.on_board(Gadget::Music) {
                    self.st.now = util::local_now();
                    self.dirty |= topic::SECOND;
                }
                self.dirty |= topic::TIMER | if self.st.isle_open || self.shown.panel.as_ref().is_some_and(|p| p.what == What::Home) { topic::MEDIA } else { 0 };
            }
            Tick::Photo => {
                self.next_photo();
                self.dirty |= topic::VIEW;
            }
            Tick::Stats => {
                let top = match self.shown.panel.as_ref().map(|p| &p.what) {
                    Some(What::Widget(Island::Memory)) => Some(true),
                    Some(What::Widget(Island::Cpu)) => Some(false),
                    _ => None,
                };
                let _ = self.to.stats.send(top);
            }
            Tick::Frames => self.count_frames(),
            Tick::Pill => {
                let now = Instant::now();
                if !self.st.isle_open && self.st.toast.as_ref().is_some_and(|t| t.until <= now) {
                    self.st.toast = None;
                    self.next_note();
                }
                if self.st.code.as_ref().is_some_and(|c| c.until <= now) {
                    self.st.code = None;
                    if self.soft && self.panel() == Some(&What::Code) {
                        self.close(false);
                    }
                }
                self.shot_expires();
                self.st.flash.take_if(|f| f.1 <= now);
                self.dirty |= topic::PILL | topic::NOTES;
            }
            Tick::Words => self.dirty |= topic::MEDIA,
            Tick::Paste => self.go_on_pasting(),
            Tick::Land => self.land(),
            Tick::Level => self.level(),
            Tick::Windows => {
                self.windows();
                self.look_around();
            }
            Tick::Passing => {
                if let Some(p) = self.passing.take() {
                    let ours = self.screens.iter().any(|s| s.input == p.holder);
                    if ours && wins::foreground() == p.holder && self.shown.panel.is_none() && wins::exists(p.before) {
                        wins::activate(p.before);
                    }
                }
            }
            Tick::Haul => self.haul(),
            Tick::Drag => self.follow_drag(),
            Tick::Band => self.stretch_band(),
            Tick::Settle => self.settle_windows(),
            Tick::Look => {
                self.look_around();
                self.after(Tick::Look, 2000);
            }
            Tick::Cover => taskbar::cover(),
            // Explorer says so itself; this is in case it was not heard.
            Tick::Desktop if taskbar::early() => {
                if self.desk_seen.is_some_and(|t| t.elapsed() > Duration::from_secs(3)) {
                    self.desktop_came();
                } else {
                    if self.desk_seen.is_none() && !taskbar::explorer_bars().is_empty() {
                        self.desk_seen = Some(Instant::now());
                    }
                    self.after(Tick::Desktop, 250);
                }
            }
            Tick::Desktop => {}
            Tick::Tongue => self.catch_up(false),
            Tick::Tip => self.show_tip(),
            Tick::CallOver => {
                self.st.call = None;
                self.dirty |= topic::NOTES;
            }
            Tick::Ring => self.ring_out(),
            Tick::SpeechQuiet => self.stop_dictating(),
            Tick::Type => self.type_on(),
            Tick::IsleIn => {
                if self.st.cfg.island.hover && !self.st.isle_open && !self.st.moving && matches!(self.hover, Some((_, Slot::Isle, _))) && self.st.isle().is_some_and(|i| !(i.call && i.note)) {
                    self.st.isle_open = true;
                    self.move_sound("open");
                    self.dirty |= topic::VIEW;
                }
            }
            Tick::Isle => {
                self.shut_isle();
            }
            Tick::Unhover => {
                if self.soft {
                    self.close(false);
                }
            }
            Tick::Reveal => {
                if let Some(s) = self.screens.iter().find(|s| s.side != Side::Here && !self.covered.contains(&s.m.id) && !self.sealed.contains(&s.m.id) && self.at_edge(s)) {
                    self.revealed = Some(s.m.id);
                    self.look_around();
                }
            }
            Tick::Opening => self.opening(),
            Tick::Back => self.returning(),
            Tick::Insist => self.insist(),
            Tick::Leaving => self.leaves(),
            Tick::Join => self.joins(),
            Tick::Beneath => {
                if let Some(at) = self.screens.iter().find(|s| s.m.id == self.st.main).and_then(|s| s.beside_isle()).filter(|_| self.over_window()) {
                    let link = self.link().clone();
                    util::thread("behind the island", move || {
                        if let Some([r, g, b]) = os::still::mean(&at) {
                            link.send(Msg::Beneath(Color { r, g, b, a: 1.0 }));
                        }
                    });
                }
            }
            Tick::Dive => self.dive(),
            Tick::Into => self.rests_on_icon(),
            Tick::Switcher => self.open_switcher(),
            Tick::Apps => {
                self.apps_at = None;
                self.refresh_apps();
                if let Some(ms) = self.apps_again.pop() {
                    self.after(Tick::Apps, ms);
                }
            }
            Tick::Files => {
                let q = self.st.draft(Field::Search).trim().to_string();
                if self.st.cfg.search.files && q.chars().count() >= 2 {
                    jobs::files(&self.link, q);
                }
            }
            Tick::Towns => {
                let q = self.st.draft(Field::Town).trim().to_string();
                if q.chars().count() >= 2 {
                    jobs::towns(&self.link, &q);
                }
            }
            Tick::Gifs => self.ask_gifs(),
            Tick::Rescan => {
                if matches!(self.panel(), Some(What::Quick(Quick::Wifi | Quick::Bluetooth))) {
                    let _ = self.to.net.send(net::Cmd::Scan);
                    self.after(Tick::Rescan, 10_000);
                }
            }
            Tick::Weather => {
                if let Some(t) = &self.st.cfg.weather.town {
                    jobs::weather(&self.link, t);
                    self.after(Tick::Weather, 30 * 60_000);
                }
            }
            Tick::Calendars => {
                let urls = self.st.cfg.feeds.calendars.clone();
                if !urls.is_empty() {
                    jobs::calendars(&self.link, urls);
                    self.after(Tick::Calendars, 30 * 60_000);
                }
            }
            Tick::Github => {
                if !self.st.cfg.feeds.github.is_empty() {
                    jobs::github(&self.link, &self.st.cfg.feeds.github);
                    self.after(Tick::Github, 60 * 60_000);
                }
            }
            Tick::Limits => {
                // While somebody is looking, the numbers should be of this minute.
                let seen = matches!(self.panel(), Some(What::Widget(Island::Ai))) || self.settings_seen() == Some(Page::Ai);
                jobs::limits(&self.link, &self.st.cfg.ai, Duration::from_secs(if seen { 50 } else { 290 }), seen);
                self.after(Tick::Limits, if self.st.cfg.bar.order.contains(&Island::Ai) || self.st.cfg.island_on_top(Island::Ai) || self.on_board(Gadget::Limits) { 60_000 } else { 600_000 });
            }
            Tick::Agents if self.st.cfg.alerts.agents != Agents::Off => {
                let now = styled_platform::agents::root().and_then(|r| styled_platform::agents::stamp(&r));
                if now != self.agents_at {
                    self.agents_at = now;
                    jobs::agents(&self.link);
                }
                self.after(Tick::Agents, 2000);
            }
            Tick::Agents => {
                (self.agents_at, self.st.agents) = (None, None);
                self.dirty |= topic::APPS | topic::PILL;
            }
            Tick::Clean if self.st.update.busy() => {}
            Tick::Clean => crate::update::clean(),
            Tick::Save => self.save(),
            Tick::Restyle => self.restyle(),
            Tick::Display => {
                self.rebuild();
                self.cursors(false);
            }
            Tick::Trim => {
                if self.shown.panel.is_none() {
                    self.thin_out();
                    self.gfx.trim();
                    util::give_back();
                }
            }
            Tick::TrayClick => self.tray_click = None,
            Tick::TrayMenu => self.tray_foreground(true),
            Tick::Desk => self.desk_lost(),
            Tick::DeskPart => self.desk_rest(),
        }
    }

    // What the system says.

    fn event(&mut self, e: Ev) {
        match e {
            Ev::Frame(gone) => {
                if gone {
                    self.shut_settings();
                } else {
                    self.frame_sized();
                }
            }
            Ev::Active(h, on) if self.screens.frame.as_ref().is_some_and(|f| f.input == h) => self.frame_active(on),
            Ev::Active(h, on) => {
                if !self.screens.iter().any(|s| s.input == h) {
                    return;
                }
                self.active = on;
                if !on {
                    self.choose_keys(None);
                }
                if self.tray_menu.is_some() {
                    self.tray_foreground(false);
                    return;
                }
                // Clicking anywhere else closes what is open.
                if !on && !self.soft && self.shown.panel.is_some() && !matches!(self.panel(), Some(What::Switcher | What::Welcome(_))) {
                    self.close(false);
                } else if !on {
                    self.close_menu();
                }
            }
            Ev::Shell(code, h) => self.shell(code, h),
            Ev::Clipboard => {
                if self.st.cfg.feeds.clipboard {
                    let _ = self.to.clips.send(());
                }
            }
            Ev::Settings(what) => {
                // SPI_SETDESKWALLPAPER
                if what == 0x14 {
                    self.wall_changed();
                    self.wallpaper();
                }
                // SPI_SETCURSORS, and the size of them in the settings of Windows.
                if matches!(what, 0x57 | 0x2029) && self.st.cfg.cursor.on {
                    self.cursors(true);
                }
                self.system_look();
                self.after(Tick::Display, 400);
            }
            Ev::Display => self.after(Tick::Display, 400),
            Ev::Resumed => {
                self.after(Tick::Display, 800);
                self.after(Tick::Minute, 0);
                for t in [Tick::Weather, Tick::Calendars, Tick::Github] {
                    self.later(t, 8000);
                }
                let _ = self.to.net.send(net::Cmd::Refresh);
            }
            Ev::Visible(on) => {
                self.screen_time();
                self.visible = on;
                self.dirty |= topic::CLOCK;
            }
            Ev::Power => self.power(),
            Ev::Explorer => {
                self.desktop_came();
                // A new taskbar knows nothing about the old one, nor about our strips.
                if !self.run.trial {
                    taskbar::cover_again();
                }
                for s in &mut self.screens {
                    s.forget_strip();
                }
                self.reserve();
                self.after(Tick::Cover, 1500);
            }
            Ev::Ending => {
                self.screen_time();
                self.save();
            }
            Ev::Mate(size) => self.mate_sized(size),
            Ev::Wish(about, what) => self.mate_wishes(about, what),
            // Windows does not tell us of our own windows as it does of others.
            Ev::Held(h, true) => self.drag_starts(h),
            Ev::Held(h, false) => {
                self.drag_ends(h);
                self.after(Tick::Windows, 40);
            }
            Ev::Call(Call::Quit) => self.quit(),
            Ev::Call(Call::Show) => self.open(What::Settings(Page::General), None, None),
            Ev::Drop(h, files, text) => self.dropped(h, files, text),
            Ev::Drag(h, at) => self.dragged(h, at),
            Ev::Ask(h, n, a) => self.asked(h, n, a),
            e => self.input(e),
        }
    }

    fn shell(&mut self, code: u32, h: isize) {
        const ACTIVATED: [u32; 2] = [4, 0x8004];
        const FLASH: u32 = 0x8006;
        if code == FLASH && self.pass_to(h) {
            return;
        }
        if code == FLASH {
            if h != self.st.active && self.st.attention.insert(h) {
                self.dirty |= topic::APPS;
                if let Some(id) = self.st.owner.get(&h).cloned() {
                    self.poke(&id, Poke::Here);
                }
            }
            return;
        }
        if ACTIVATED.contains(&code) {
            self.activated();
            for s in &self.screens {
                // A tray app's own popup must be free to appear over the panel with the icons.
                if !self.tray_menu.as_ref().is_some_and(|menu| menu.input == s.input) {
                    s.raise();
                }
            }
        }
        self.after(Tick::Windows, 40);
    }
    /// Something is about to be started: its window is to have the keyboard.
    pub fn expect(&mut self) {
        let known = self.st.wins.iter().filter(|w| !w.minimized).map(|w| w.hwnd).collect();
        let holder = wins::foreground();
        self.lent(0);
        self.passing = Some(Passing { holder, before: self.before, known });
        // Started from the bar, the keyboard is with another program, where somebody may go on typing.
        let ours = self.screens.iter().any(|s| s.input == holder);
        self.later(Tick::Passing, if ours { 15_000 } else { 5000 });
        wins::let_forward();
    }
    /// This is the window that was started, or one that wants to come forward and may not.
    fn pass_to(&mut self, h: isize) -> bool {
        let Some(p) = self.passing.take() else { return false };
        self.cancel(Tick::Passing);
        // Somebody else has the keyboard by now, most likely the right one.
        let still = wins::foreground() == p.holder && h != p.holder;
        if still {
            self.call_up(h);
            wins::activate(h);
        }
        still
    }
    /// Let the icon of an app feel something, wherever it can be seen.
    pub fn poke(&mut self, id: &str, p: Poke) {
        for s in self.screens.iter_mut().filter(|s| s.side == Side::Here) {
            let _ = s.with(&self.st, self.motion, Slot::Bar(Island::Apps), |cx, s| s.page.poke(cx, &cx.st.stands_for(id), p));
        }
    }
    /// The icon dives again and again until the app has a new window, or it takes too long.
    pub fn starts(&mut self, id: &str) {
        let had = self.windows_open(id);
        self.starting.retain(|s| s.0 != id);
        // An app that is open already may only come to the front.
        let dives = if had.is_empty() { 6 } else { 1 };
        self.starting.push((id.into(), had, dives, Instant::now() + Duration::from_secs(20)));
        self.later(Tick::Dive, 0);
    }
    fn windows_open(&self, id: &str) -> Vec<isize> {
        self.st.tasks.iter().find(|t| t.id == id).map_or(vec![], |t| t.windows.clone())
    }
    /// Has one of the apps that were started got its window?
    fn opened_window(&mut self) {
        let mut list = std::mem::take(&mut self.starting);
        list.retain(|(id, had, _, until)| {
            let new = self.windows_open(id).into_iter().find(|h| !had.contains(h) && self.st.wins.iter().any(|w| w.hwnd == *h && !w.minimized));
            if new.is_some() {
                self.poke(id, Poke::Here);
            }
            new.is_none() && Instant::now() < *until
        });
        self.starting = list;
    }
    /// A window and its icon move as one. `None` if there is nothing to be seen of it.
    fn tuck(&mut self, h: isize, back: bool) -> Option<(isize, Duration)> {
        if self.game || wins::fullscreen(h).is_some() {
            return None;
        }
        let id = self.st.owner.get(&h)?.clone();
        let at = self.st.wins.iter().find(|w| w.hwnd == h)?.monitor;
        let place = wins::seen(h)?;
        let s = self.screens.iter_mut().find(|s| s.m.id == at)?;
        Some((at, s.tuck(self.motion, &self.st.stands_for(&id), h, place, back)?))
    }
    /// It was put away by its own button, by a key or by us: it slips into its icon.
    fn slip(&mut self, h: isize) {
        self.forget_return(h);
        // All of them at once would only be a mess, and one that is on its way goes on.
        if self.screens.iter().all(|s| !s.has_tuck(h)) && self.screens.iter().map(|s| s.tuck_count()).sum::<usize>() < 3 {
            // Most are gone by now. What lies there then is their picture, and that is kept for when they come back.
            self.hold(h);
        }
    }
    pub fn put_away(&mut self, h: isize) {
        self.forget_return(h);
        // Its picture lies over it first, so nothing blinks.
        self.hold(h);
        wins::minimize(h);
    }
    /// Its picture sets off only when the window itself is gone. Some programs take their time, and there would be two.
    fn hold(&mut self, h: isize) {
        if self.game || wins::fullscreen(h).is_some() || self.leaving.iter().any(|l| l.0 == h) {
            return;
        }
        let Some(id) = self.st.owner.get(&h).cloned() else { return };
        let Some(at) = self.st.wins.iter().find(|w| w.hwnd == h).map(|w| w.monitor) else { return };
        let Some(place) = wins::seen(h) else { return };
        let motion = self.motion;
        if let Some(lies) = self.screens.iter_mut().find(|s| s.m.id == at).and_then(|s| s.lay_over(motion, &self.st.stands_for(&id), h, place)) {
            still::keep(h, lies);
            self.leaving.push((h, Instant::now()));
            self.after(Tick::Leaving, 0);
        }
    }
    fn leaves(&mut self) {
        /// It does not want to go, or its program hangs.
        const PATIENCE: Duration = Duration::from_millis(2000);
        for (h, since) in std::mem::take(&mut self.leaving) {
            if wins::gone(h) {
                if self.tuck(h, false).is_none() {
                    self.screens.iter_mut().filter(|s| s.has_tuck(h)).for_each(|s| s.landed(h));
                }
            } else if since.elapsed() > PATIENCE {
                self.screens.iter_mut().filter(|s| s.has_tuck(h)).for_each(|s| s.landed(h));
            } else {
                self.leaving.push((h, since));
            }
        }
        if !self.leaving.is_empty() {
            self.after(Tick::Leaving, 8);
        }
    }
    fn forget_return(&mut self, h: isize) {
        if let Some(n) = self.returns.iter().position(|r| r.window == h) {
            let r = self.returns.remove(n);
            self.screens.iter_mut().filter(|s| s.m.id == r.screen).for_each(|s| s.landed(h));
        }
    }
    /// Bring a window to the front. One that was put away comes out of its icon.
    pub fn bring(&mut self, h: isize) {
        self.call_up(h);
        if self.leaving.iter().any(|l| l.0 == h) {
            self.leaving.retain(|l| l.0 != h);
            self.screens.iter_mut().filter(|s| s.has_tuck(h)).for_each(|s| s.landed(h));
        }
        if self.returns.iter().any(|r| r.window == h && r.fading.is_none()) {
            return;
        }
        if wins::away(h) {
            if let Some((at, time)) = self.tuck(h, true) {
                still::forget(h);
                self.returns.push(Return { window: h, screen: at, when: Instant::now() + time + Duration::from_millis(10), there: None, still: None, fading: None });
                return self.after(Tick::Back, 0);
            }
        }
        wins::activate(h);
    }
    /// It is to be seen, whatever fills the screen now.
    fn call_up(&mut self, h: isize) {
        // The keyboard is for that window now, not for the game that lent it.
        self.lent(0);
        self.called_up = (!self.covered.is_empty() && !self.run.hands_off).then_some((h, 4));
        if self.called_up.is_some() {
            self.later(Tick::Insist, 300);
        }
    }
    /// Some games lie on top even without the keyboard, and some apps need to be told twice.
    fn insist(&mut self) {
        let Some((h, left)) = self.called_up.take() else { return };
        if !wins::exists(h) {
            return;
        }
        let m = wins::monitor_of(h);
        let over = self.st.wins.iter().map(|w| w.hwnd).find(|g| *g != h && !wins::away(*g) && wins::fullscreen(*g) == Some(m));
        let front = wins::root_owner(wins::foreground());
        let ours = self.screens.iter().any(|s| s.input == front);
        let there = front == wins::root_owner(h);
        if !there && !ours && front != 0 && Some(front) != over {
            // Somebody went on to another one.
            return;
        }
        if ours && self.shown.panel.is_some() {
            return;
        }
        let away = wins::away(h);
        if away || !there {
            wins::activate(h);
        }
        let hidden = over.filter(|g| !away && wins::lies_over(*g, h));
        if let Some(g) = hidden {
            wins::put_below(g, h);
        }
        if (away || !there || hidden.is_some()) && left > 1 {
            self.called_up = Some((h, left - 1));
            self.later(Tick::Insist, 300);
        }
    }
    fn returning(&mut self) {
        /// How long a still takes to clear.
        const CLEAR: f32 = 90.0;
        let now = Instant::now();
        let mut list = std::mem::take(&mut self.returns);
        list.retain_mut(|r| {
            if now < r.when {
                return true;
            }
            let Some(there) = r.there else {
                // A window that comes back is black until it has drawn itself, and so is its picture. A still of what
                // is to be seen now hides that.
                r.still = wins::seen(r.window).and_then(still::Still::take);
                if let Some(s) = &r.still {
                    s.show();
                    still::settle();
                    // The picture above it would get black as well.
                    self.screens.iter_mut().filter(|s| s.m.id == r.screen).for_each(|s| s.landed(r.window));
                    still::settle();
                }
                wins::activate(r.window);
                r.there = Some(Instant::now());
                return true;
            };
            if let Some(f) = r.fading {
                let k = 1.0 - (now - f).as_secs_f32() * 1000.0 / CLEAR;
                r.still.iter().for_each(|s| s.fade((k.clamp(0.0, 1.0) * 255.0) as u8));
                return k > 0.0;
            }
            let since = now.saturating_duration_since(there).as_millis();
            if since < 700 && (wins::away(r.window) || since < 130) {
                return true;
            }
            self.screens.iter_mut().filter(|s| s.m.id == r.screen).for_each(|s| s.landed(r.window));
            r.fading = Some(now);
            r.still.is_some()
        });
        self.returns = list;
        self.grown.retain(|(s, t)| {
            let more = now < *t;
            if !more {
                still::close(*s);
            }
            more
        });
        if !self.returns.is_empty() || !self.grown.is_empty() {
            self.after(Tick::Back, 12);
        }
    }
    /// A window was maximised, or got its size back, under a still of how it was.
    fn grew(&mut self, g: still::Grown) {
        self.forget_return(g.window);
        let (x, y) = (g.to.cx() as i32, g.to.cy() as i32);
        let s = self.screens.iter_mut().find(|s| x >= s.m.x && x < s.m.x + s.m.w && y >= s.m.y && y < s.m.y + s.m.h);
        let time = s.filter(|_| !self.game).and_then(|s| s.grow(self.motion, &g));
        // One that gets smaller covers the place it leaves, and what is behind it has to be seen.
        match time.filter(|_| g.maximized) {
            Some(t) => {
                self.grown.push((g.still, Instant::now() + t));
                self.after(Tick::Back, 12);
            }
            None => still::close(g.still),
        }
    }
    /// Windows leaves out its own effects where ours are.
    fn still_windows(&mut self) {
        let ours = !self.motion.tuck().is_zero();
        let now: std::collections::HashSet<isize> = self.st.wins.iter().map(|w| w.hwnd).filter(|_| ours).collect();
        now.difference(&self.stilled).for_each(|h| wins::still(*h, true));
        self.stilled.difference(&now).for_each(|h| wins::still(*h, false));
        self.stilled = now;
        still::GROW.store(ours && !self.game, Relaxed);
    }
    /// Cover the place where the window of this app is about to open, from the moment it is started.
    pub fn cover(&mut self, id: &str) {
        // One that has a window may only bring that to the front.
        if self.game || !self.windows_open(id).is_empty() {
            return;
        }
        let here = self.here();
        let screens: Vec<Rect> = self.screens.iter().map(|s| rect(s.m.x as f32, s.m.y as f32, s.m.w as f32, s.m.h as f32)).collect();
        let n = self.screens.iter().position(|s| s.m.id == here).unwrap_or(0);
        let Some((n, to)) = self.places.expect(id, &screens, n) else { return };
        let Some(s) = self.screens.get_mut(n) else { return };
        if s.cover(&self.st, self.motion, id, to) {
            let known = self.st.wins.iter().map(|w| w.hwnd).collect();
            self.covers.retain(|c| c.id != id);
            self.covers.push(Cover { id: id.into(), monitor: self.screens[n].m.id, since: Instant::now(), known, to, window: None, front: None });
            self.later(Tick::Opening, 50);
        }
    }
    /// Remember where the windows are, and find those that are awaited behind a sheet.
    fn place_windows(&mut self) {
        still::tidy();
        let mut seen: Vec<&str> = vec![];
        let mut new = false;
        // From front to back, so the first one of an app is the one used last.
        for w in self.st.wins.iter().filter(|w| !w.minimized) {
            let Some(id) = self.st.owner.get(&w.hwnd).filter(|id| !seen.contains(&id.as_str())) else { continue };
            seen.push(id);
            if let Some(r) = wins::seen(w.hwnd).filter(|_| wins::fullscreen(w.hwnd).is_none()) {
                new |= self.places.see(id, r);
            }
        }
        if new {
            self.unsaved.places = true;
            self.after(Tick::Save, 5000);
        }
        let only = self.covers.len() == 1;
        let mut met = vec![];
        for c in self.covers.iter_mut().filter(|c| c.window.is_none()) {
            let fresh = |w: &&wins::Win| !w.minimized && !c.known.contains(&w.hwnd);
            let own = self.st.wins.iter().filter(fresh).find(|w| self.st.owner.get(&w.hwnd) == Some(&c.id));
            // What was started may hand the work to another program, whose window has another name.
            let other = || self.st.wins.iter().find(fresh).filter(|_| only);
            if let Some(w) = own.or_else(other) {
                c.window = Some((w.hwnd, Instant::now()));
                if own.is_none() {
                    met.push(c.id.clone());
                }
            }
        }
        for id in met {
            self.starting.retain(|s| s.0 != id);
            self.poke(&id, Poke::Here);
        }
        if self.covers.iter().any(|c| c.window.is_some()) {
            self.after(Tick::Opening, 0);
        }
    }
    /// Look after the sheets: they follow their window and clear when it can be seen.
    fn opening(&mut self) {
        let front = wins::foreground();
        let (grow, clear) = (self.motion.cover(), self.motion.uncover());
        let mut list = std::mem::take(&mut self.covers);
        list.retain_mut(|c| {
            let Some(s) = self.screens.iter_mut().find(|s| s.m.id == c.monitor) else { return false };
            let age = c.since.elapsed();
            if c.window.is_some_and(|w| !wins::exists(w.0)) {
                // That was only a picture shown while it starts.
                c.window = None;
            }
            let Some((h, at)) = c.window else {
                if age > COVERED {
                    self.unsaved.places |= self.places.missed(&c.id);
                    s.uncover(&c.id, clear);
                    return false;
                }
                // Somebody went on to another window, and is not to look at a sheet instead.
                if age > Duration::from_millis(700) {
                    let was = *c.front.get_or_insert(front);
                    if front != was && c.known.contains(&front) {
                        s.uncover(&c.id, clear);
                        return false;
                    }
                }
                return true;
            };
            let there = wins::seen(h).filter(|r| r.w >= 40.0 && r.h >= 40.0);
            let m = &s.m;
            let elsewhere = there.is_some_and(|r| !rect(m.x as f32, m.y as f32, m.w as f32, m.h as f32).contains(r.cx(), r.cy()));
            if elsewhere || wins::fullscreen(h).is_some() {
                s.uncover(&c.id, clear);
                return false;
            }
            if let Some(r) = there {
                let far = [r.x - c.to.x, r.y - c.to.y, r.right() - c.to.right(), r.bottom() - c.to.bottom()].iter().any(|d| d.abs() > 1.5);
                if far {
                    c.to = r;
                    // Quickly, as the window is there already.
                    s.cover_goes(&c.id, r, grow / 3);
                }
            }
            let shown = at.elapsed();
            if age >= grow && shown >= DRAWN && (shown >= UNDRAWN || wins::answers(h)) {
                self.unsaved.places |= self.places.see(&c.id, c.to);
                s.uncover(&c.id, clear);
                return false;
            }
            true
        });
        self.covers = list;
        if self.unsaved.places {
            self.after(Tick::Save, 5000);
        }
        if !self.covers.is_empty() {
            self.after(Tick::Opening, 16);
        }
    }
    fn dive(&mut self) {
        let mut list = std::mem::take(&mut self.starting);
        for (id, _, left, _) in list.iter_mut().filter(|s| s.2 > 0) {
            *left -= 1;
            self.poke(id, Poke::Start);
        }
        let more = list.iter().any(|s| s.2 > 0);
        self.starting = list;
        let time = self.motion.dive();
        if more && !time.is_zero() {
            self.after(Tick::Dive, time.as_millis() as u64 + 40);
        }
    }
    /// Another window came to the front.
    fn activated(&mut self) {
        let h = wins::root_owner(wins::foreground());
        if self.screens.iter().any(|s| s.input == h) || h == 0 {
            return;
        }
        if self.st.active != h {
            self.screen_time();
            self.st.active = h;
            self.st.attention.remove(&h);
            self.dirty |= topic::APPS;
        }
        self.used.0 = self.st.owner.get(&h).cloned().unwrap_or_default();
        // Whoever has the program in front sees its call there.
        if self.st.ringing.is_none() && self.st.call.as_ref().is_some_and(|c| c.in_words() && self.st.sender(c) == self.used.0) {
            self.st.call = None;
            self.cancel(Tick::CallOver);
            self.dirty |= topic::NOTES;
        }
    }

    pub fn message(&mut self, m: Msg) {
        let st = &mut self.st;
        match m {
            Msg::Key(k) => self.key(k),
            Msg::Corner((m, i)) => self.corner(m, i),
            Msg::Photo(Some(f)) => {
                self.set(|c| {
                    c.widgets.photos.retain(|p| *p != f);
                    c.widgets.photos.push(f);
                });
                self.st.photo = self.st.cfg.widgets.photos.len() - 1;
            }
            Msg::Photo(None) => self.say(tr("This file cannot be shown"), tr("Choose a JPG, a PNG or another picture")),
            Msg::Explorer(_) => {}
            Msg::Players(players) => {
                st.players = players;
                self.dirty |= topic::PLAYERS;
            }
            Msg::Track(t) => {
                let new = t.as_ref().and_then(|t| t.cover.clone());
                match new {
                    Some(p) => {
                        if !st.cover.as_ref().is_some_and(|c| std::sync::Arc::ptr_eq(&c.0, &p)) {
                            let tint = styled_core::color::accent(&p.rgba());
                            st.cover = Some((p.clone(), Bitmap::new(p.w, p.h, p.bgra.clone()), tint));
                        }
                    }
                    None => st.cover = None,
                }
                st.track = t;
                self.dirty |= topic::MEDIA;
                self.ask_words();
            }
            Msg::Levels(all) => {
                // What was paused meanwhile has bars that rest.
                for (of, v) in all.into_iter().filter(|l| self.listening.iter().any(|s| s.of == l.0)) {
                    for s in &self.screens {
                        s.levels(of, &v, Duration::from_millis(60));
                    }
                }
            }
            Msg::Sound(s) => {
                // While a slider is being dragged it knows better.
                let mine = matches!(&self.grab, crate::input::Grab::Slide(Slide::Volume | Slide::App(_), ..)) || self.board.as_ref().is_some_and(|b| b.sliding());
                if !mine && st.sound != s {
                    st.sound = s;
                    self.dirty |= topic::SOUND;
                }
            }
            Msg::Heard(h) => self.volume_shown(Some(h)),
            Msg::Net(n) => {
                if st.net != n {
                    st.net = n;
                    self.dirty |= topic::NET | if st.isle_open { topic::PILL } else { 0 };
                }
            }
            Msg::Screens(v) => {
                if !matches!(&self.grab, crate::input::Grab::Slide(Slide::Brightness(_), ..)) {
                    st.screens = v;
                    self.dirty |= topic::SOUND;
                }
            }
            Msg::InUse(v) => {
                st.in_use = v;
                // That it listens, the island says itself.
                let own = std::env::current_exe().map(|e| e.to_string_lossy().into_owned()).unwrap_or_default();
                st.in_use.microphone.retain(|p| !p.eq_ignore_ascii_case(&own));
                self.dirty |= topic::PRIVACY;
            }
            Msg::Mic((news, muted)) => {
                st.mic = muted;
                self.dirty |= topic::PRIVACY;
                if news && self.st.cfg.island.signs {
                    self.flash(Flash::Mic(muted), 1800);
                }
            }
            Msg::Lock(caps, on) => {
                if st.cfg.island.locks {
                    self.flash(Flash::Lock(caps, on), 1500);
                }
            }
            Msg::Came(c) => {
                if self.on_leaf(Leaf::Devices) {
                    let _ = self.to.net.send(net::Cmd::Scan);
                }
                if self.st.cfg.island.devices {
                    self.flash(Flash::Came(c), 3000);
                }
            }
            Msg::Load(l) => {
                let arrived = !l.done.is_empty();
                st.loads = l.now;
                for p in l.done {
                    st.loaded.retain(|x| *x != p);
                    st.loaded.insert(0, p);
                }
                let new = st.loaded.first().cloned();
                st.loaded.truncate(4);
                self.dirty |= topic::PILL;
                if let (true, Some(p)) = (self.st.cfg.island.downloads && arrived, new) {
                    self.flash(Flash::Loaded(p), 5000);
                }
            }
            Msg::Words(key, w) => {
                if st.words_for == key {
                    st.words = w;
                    self.dirty |= topic::MEDIA;
                }
            }
            Msg::Notes(e) => self.notes(e),
            Msg::Ring(r) => self.ring(r),
            Msg::Show(aumid) => {
                let n = notify::Note { id: 0, app: String::new(), aumid, title: String::new(), body: String::new(), at: 0, face: None, link: None, call: None, back: Default::default() };
                self.show(&self.st.sender(&n));
            }
            Msg::ChosenSound(p) => {
                self.set(|c| (c.alerts.own_sound, c.alerts.tune, c.alerts.sound) = (p, "own".into(), true));
                self.ring_out();
            }
            Msg::Quiet(on) => {
                self.st.windows_quiet = Some(on);
                self.set(|c| c.alerts.do_not_disturb = on);
            }
            Msg::Tray(e) => self.tray(e),
            Msg::Grown(g) => self.grew(g),
            Msg::Desk(c) => self.desk_click(c),
            Msg::DeskMenu(a) => self.desk_menu(a),
            Msg::DeskBand(c) => self.desk_band(c),
            Msg::Windows(wins::Change::List) => self.after(Tick::Windows, 40),
            Msg::Windows(wins::Change::Taken(h)) => self.drag_starts(h),
            Msg::Windows(wins::Change::Dropped(h)) => {
                self.drag_ends(h);
                self.after(Tick::Windows, 40);
            }
            Msg::Windows(wins::Change::Minimized(h)) => {
                self.slip(h);
                self.after(Tick::Windows, 40);
            }
            Msg::Windows(wins::Change::Foreground) => {
                self.tray_foreground(false);
                self.settle_board();
            }
            Msg::Windows(wins::Change::Start) => {
                let g = &self.st.cfg.general;
                // With its taskbar there, its button may have been meant.
                if g.win_key && (!self.run.trial && g.replace_taskbar || crate::desk::tried()) && keys::shut_start() {
                    self.key(keys::Key::Win);
                }
                self.tray_foreground(false);
            }
            Msg::Windows(wins::Change::Moved) => self.after(Tick::Look, 60),
            Msg::Windows(wins::Change::Folder(h)) => crate::explorer::instead(h),
            Msg::Windows(wins::Change::Ask(h)) => crate::explorer::asked(h),
            Msg::Windows(wins::Change::Run(h)) => self.run_instead(h),
            Msg::Ran(e) => self.ran(e),
            Msg::RunFile(p) => self.run_file(p),
            Msg::Windows(wins::Change::Taskbar) => {
                if !self.run.trial {
                    taskbar::cover();
                    self.after(Tick::Cover, 300);
                }
            }
            Msg::Stats(s, top) => {
                st.cpu.push_back(s.cpu);
                st.traffic.push_back((s.down as f32, s.up as f32));
                while st.cpu.len() > 60 {
                    st.cpu.pop_front();
                }
                while st.traffic.len() > 60 {
                    st.traffic.pop_front();
                }
                st.stats = s;
                if let Some(t) = top {
                    st.top = t;
                }
                self.dirty |= topic::STATS | if self.on_leaf(Leaf::Computer) { topic::PILL } else { 0 };
            }
            Msg::Copied(c) => self.copied(c),
            Msg::Past(v, till) => self.missed(v, till),
            Msg::Dragged => self.drag_on(),
            Msg::Taken(yes) => self.taken(yes),
            Msg::Icon(k, p) => {
                // Whatever is still in use will be asked for again.
                if st.icons.borrow().len() > 500 {
                    st.icons.borrow_mut().retain(|k, _| k.starts_with("tray:"));
                }
                st.icons.borrow_mut().insert(k, p.map(|p| Bitmap::new(p.w, p.h, p.bgra)));
                self.dirty |= topic::ICONS;
            }
            Msg::Options(v) => {
                st.options = v;
                self.refresh_search();
                self.dirty |= topic::SEARCH;
            }
            Msg::Apps(v) => {
                if st.apps.is_empty() {
                    // After the bar is there, as nobody waits for them.
                    jobs::options(&self.link);
                }
                if st.apps == v {
                    return;
                }
                let gone: Vec<String> = st.apps.iter().map(|a| a.id.clone()).filter(|id| !v.iter().any(|a| a.id == *id)).collect();
                if !gone.is_empty() {
                    let mut icons = st.icons.borrow_mut();
                    for id in &gone {
                        icons.remove(id);
                    }
                    self.dirty |= topic::ICONS;
                }
                st.apps = v;
                self.mend_pins();
                self.windows();
                self.refresh_search();
                self.dirty |= topic::APPS | topic::SEARCH;
            }
            Msg::AppsChanged => {
                self.apps_changed(1200);
            }
            Msg::Uninstalled(_, name, Err(e)) => self.say(&format!("{}: {name}", tr("That did not work")), &e),
            Msg::Uninstalled(id, name, Ok(())) => {
                st.apps.retain(|a| a.id != id);
                st.icons.borrow_mut().remove(&id);
                let start = st.cfg.bar.start_pins.clone().filter(|v| v.contains(&id));
                let bar = Some(st.pins().to_vec()).filter(|v| v.contains(&id));
                if start.is_some() || bar.is_some() {
                    let without = |v: Vec<String>| v.into_iter().filter(|p| *p != id).collect::<Vec<_>>();
                    let (start, bar) = (start.map(without), bar.map(without));
                    self.set(|c| {
                        c.bar.start_pins = start.or(c.bar.start_pins.take());
                        c.bar.pins = bar.or(c.bar.pins.take());
                    });
                }
                self.windows();
                self.refresh_search();
                self.dirty |= topic::APPS | topic::SEARCH | topic::ICONS;
                // Its shortcut may go a moment later, so rescan once it has settled.
                self.apps_changed(2000);
                self.say(&tr("{} is uninstalled").replace("{}", &name), "");
            }
            Msg::Pins(v) => {
                st.taskbar_pins = v.iter().map(|p| p.id.clone()).collect();
                st.shortcuts = v;
                self.mend_pins();
                self.windows();
            }
            Msg::Name(exe, name) => {
                st.names.insert(exe, name);
                self.dirty |= topic::APPS | topic::STATS;
            }
            Msg::Recent(v) => {
                st.recent = v;
                self.dirty |= topic::SEARCH;
            }
            Msg::Files(q, v) => {
                if st.draft(Field::Search).trim() == q {
                    st.results.retain(|h| !matches!(h.icon, IconRef::File(_)));
                    st.results.extend(v.iter().map(crate::search::file_hit));
                    crate::search::sort(&mut st.results);
                    self.dirty |= topic::SEARCH;
                }
            }
            Msg::Weather(w) => match w {
                Some(w) => {
                    st.weather = Some(w);
                    self.dirty |= topic::WEATHER;
                }
                // Perhaps there is no network yet.
                None => self.later(Tick::Weather, 60_000),
            },
            Msg::Faces(px, v) => {
                if st.faces_px == px {
                    st.faces.extend(v.into_iter().map(|(t, p)| (t, Bitmap::new(p.w, p.h, p.bgra))));
                    if st.sort == styled_core::stash::Sort::Emoji {
                        self.dirty |= topic::LISTS;
                    }
                }
            }
            Msg::Gifs(ask, r) => self.gifs_here(ask, r),
            Msg::GifHere(id, path) => self.gif_here(id, path),
            Msg::Towns(v) => {
                st.towns = v;
                self.dirty |= topic::VIEW;
            }
            Msg::Events(v) => {
                st.events = v;
                self.dirty |= topic::AGENDA;
            }
            Msg::Github(v) => {
                st.github = v;
                self.dirty |= topic::GITHUB;
            }
            Msg::SignedIn => {
                self.after(Tick::Limits, 0);
            }
            Msg::Live(id, t) => self.live(id, t),
            Msg::Tongue(code, s) => self.learned(code, s),
            Msg::KeyIs(g) => {
                st.speech.good = g;
                self.dirty |= topic::SPEECH;
                if g == Some(true) {
                    self.catch_up(true);
                }
            }
            Msg::Limits(accounts, found) => {
                if st.accounts != accounts || st.found != found {
                    (st.accounts, st.found) = (accounts, found);
                    self.dirty |= topic::LIMITS;
                }
                self.limits();
            }
            Msg::Release(a) => self.newest(a),
            Msg::Fetched(v) => {
                if st.update.busy() {
                    st.update.stage = Stage::Fetching(v);
                    self.dirty |= topic::UPDATE;
                }
            }
            Msg::Updated(Ok(())) => {
                st.update.stage = Stage::Ready;
                self.dirty |= topic::UPDATE;
                self.keep_timer();
                self.quit();
            }
            Msg::Updated(Err(e)) => {
                if self.panel() != Some(&What::Update) {
                    self.say(tr("That did not work"), &e);
                }
                self.st.update.stage = Stage::Failed(e);
                self.dirty |= topic::UPDATE;
            }
            Msg::Agents(now) => {
                if now != st.agents {
                    self.agents(now);
                }
            }
            Msg::Wallpaper(small, accent, blurred) => {
                let ground = jobs::mean(&small);
                let other = jobs::other_ground(st.ground, ground);
                if other {
                    st.ground = Some(ground);
                }
                st.wallpaper = Some(Bitmap::new(small.w, small.h, small.bgra));
                self.walls = blurred.into_iter().map(|(id, p)| (id, Bitmap::new(p.w, p.h, p.bgra))).collect();
                let accent = accent.unwrap_or(styled_core::color::rgb(0x7aa2f7));
                let glass = !self.walls.is_empty();
                if accent != st.accent || glass || other {
                    st.accent = accent;
                    self.look();
                    self.restyle();
                }
                self.dirty |= topic::WALL;
            }
            Msg::WallBefore(p) => {
                if self.st.cfg.wall.before.is_empty() || !self.st.cfg.wall.picture.is_empty() {
                    self.set(|c| c.wall.before = p);
                }
            }
            Msg::Look(t) => self.look_ready(t),
            Msg::LookPicture(f) => self.look_picture(f),
            Msg::WallThere => self.wallpaper(),
            // Whoever chooses a video wants to see it move.
            Msg::WallOwn(Some(f)) => self.set(|c| {
                c.wall.moves |= styled_platform::film::kind(&f) != Some(styled_platform::film::Kind::Picture);
                (c.wall.picture, c.wall.file) = (styled_core::config::Wall::OWN.into(), f);
            }),
            Msg::WallOwn(None) => self.say(tr("This file cannot be shown"), tr("Windows cannot open it. Try an MP4, a GIF, a JPG or a PNG")),
            Msg::Beneath(c) => {
                if self.over_window() {
                    self.beneath(Some(c));
                }
            }
            Msg::LockStays => self.say(tr("The lock screen keeps its picture"), tr("Windows did not take another one")),
            Msg::WallGone => self.set(|c| (c.wall.picture, c.wall.before) = Default::default()),
            Msg::Wallpapers(v) => {
                st.wallpapers = v;
                self.dirty |= topic::WALL;
            }
            Msg::ChosenIcon(id, path) => self.set(move |c| {
                c.bar.icons.insert(id.clone(), path.clone());
            }),
            Msg::Picked(p) => self.picked(p),
        }
    }

    // The desktop around.

    /// Everything about how it looks: language, colours, motion.
    pub fn look(&mut self) {
        let (cfg, sys) = (&self.st.cfg, self.st.look);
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
        self.st.plain_shadow = pal.shadow;
        self.st.pal = self.st.ground.map_or(pal, |g| pal.over(g));
        self.gfx.air.set(self.st.ground.map_or(Color::BLACK, Palette::black_over));
        self.cursors(false);
    }
    /// Without transparency in Windows nothing behind can be blurred. The picture of the wallpaper is ours, and needs none.
    pub fn blurs(&self) -> bool {
        self.st.look.transparency && util::win11()
    }
    pub fn wallpaper_glass(&self) -> bool {
        self.st.cfg.look.glass.of_wall(self.blurs())
    }
    /// What the glass on a screen is made of: whether it is solid, and the wallpaper if it is that.
    pub fn ground(&self, screen: isize) -> (bool, Option<Rc<Bitmap>>) {
        let wall = self.walls.get(&screen).filter(|_| self.wallpaper_glass()).cloned();
        (self.st.cfg.look.glass.solid(self.blurs(), wall.is_some()), wall)
    }
    /// Windows may have changed how it looks.
    fn system_look(&mut self) {
        let look = util::system_look();
        if look != self.st.look {
            self.st.look = look;
            self.look();
            self.restyle();
            self.wallpaper();
        }
    }
    pub fn restyle(&mut self) {
        let grounds: Vec<_> = self.screens.iter().map(|s| self.ground(s.m.id)).collect();
        for (s, (solid, wall)) in self.screens.iter_mut().zip(grounds) {
            let _ = s.restyle(&self.st, self.motion, solid, wall.as_ref());
        }
        self.frame_style();
        self.restyle_board();
        self.restyle_top();
        self.style_windows();
        self.dirty = topic::ALL;
    }
    pub fn wallpaper(&self) {
        let v = if self.wallpaper_glass() { self.screens.iter().map(|s| (s.m.id, s.m.x, s.m.y, s.m.w, s.m.h)).collect() } else { vec![] };
        let main = self.screens.first().map_or((0, 0), |s| (s.m.x + s.m.w / 2, s.m.y + s.m.h / 2));
        jobs::wallpaper(&self.link, main, v, crate::wall::shown(&self.st.cfg.wall));
    }

    fn monitors(&self) -> Vec<util::Monitor> {
        let all = util::monitors();
        match self.run.screens {
            0 if self.st.cfg.bar.all_screens => all,
            0 => all.into_iter().take(1).collect(),
            bits => all.into_iter().enumerate().filter(|(n, _)| bits >> n & 1 == 1).map(|m| m.1).collect(),
        }
    }
    fn build(&mut self) -> Result<()> {
        self.board = None;
        self.tops.clear();
        self.screens.clear();
        for m in self.monitors() {
            self.screens.push(Overlay::new(&self.gfx, &self.st, &m)?);
        }
        for s in &self.screens {
            crate::drop::accept(s.input);
        }
        self.st.monitor = self.screens.first().map_or(0, |s| s.m.id);
        self.st.main = self.st.monitor;
        let px = if self.screens.iter().any(|s| s.scale > 1.55) { 96 } else { 64 };
        if crate::icons::SIZE.swap(px, Relaxed) != px {
            self.st.icons.borrow_mut().retain(|k, _| k.starts_with("tray:"));
        }
        self.restyle();
        self.build_board();
        self.build_top();
        self.reserve();
        Ok(())
    }
    /// Screens came, went or changed size.
    fn rebuild(&mut self) {
        let same = {
            let now = self.monitors();
            now.len() == self.screens.len() && now.iter().zip(&self.screens).all(|(a, b)| *a == b.m)
        };
        if same {
            if self.gfx.recover() {
                self.restyle();
            }
            return;
        }
        self.start_over();
        let _ = self.to.light.send(power::Cmd::Refresh);
    }
    pub fn start_over(&mut self) {
        (self.shown, self.hover, self.pointer, self.focus, self.switch_cursor) = (self.frame_kept(), None, None, None, None);
        self.grab = crate::input::Grab::None;
        self.gfx.recover();
        self.frame_again();
        if self.build().is_ok() {
            if self.failed >= GIVE_BACK {
                self.take_over();
            }
            self.failed = 0;
        } else {
            self.after(Tick::Display, 2000);
            self.failed += 1;
            if self.failed == GIVE_BACK && !self.run.trial {
                // Nothing to show, so nobody should have to do without the real one.
                keys::stop();
                tray::stop();
                taskbar::give_back(Duration::ZERO);
            }
        }
        self.wallpaper();
        self.look_around();
    }

    /// Take the keys the settings name. A game keeps all but the Windows key, which brings the bar.
    fn take_keys(&self) {
        let g = &self.st.cfg.general;
        let on = !self.run.trial;
        let all = on && !self.game;
        // The list of Windows does the job when ours has nothing to show.
        let clips = g.clips_key && self.st.cfg.feeds.clipboard;
        let (own, usual) = (&self.st.cfg.keys, Keys::default());
        let mut bound = vec![];
        for s in Shortcut::ALL {
            let c = own.get(s);
            // What Windows has on these keys goes with the switch for its key; other keys were asked for.
            let wanted = match s {
                Shortcut::Clips => clips,
                Shortcut::Spot | Shortcut::Dictate => true,
                _ => g.win_key || c != usual.get(s),
            };
            // In a game only what goes with the Windows key stays, and speaking and the clipboard, for there is much to write
            // in one.
            let writes = matches!(s, Shortcut::Dictate | Shortcut::Clips);
            let wanted = wanted && if !writes && (s == Shortcut::Spot || c != usual.get(s)) { all } else { on };
            if !c.is_none() && wanted {
                bound.push((c, key_of(s)));
            }
            if s == Shortcut::Start && c == usual.start && wanted {
                // Win+Q searches as well, unless it is wanted for something else.
                bound.push((keys::Combo::win(0x51), key_of(s)));
            }
        }
        if all && g.files {
            bound.push((keys::Combo::win(0x45), keys::Key::Files));
        }
        if all && g.run {
            bound.push((keys::Combo::win(0x52), keys::Key::Run));
        }
        // The first that fits counts, so what was chosen goes before Win+Q.
        bound.sort_by_key(|b| b.0 == keys::Combo::win(0x51) && b.1 == keys::Key::Search);
        self.take_desk(!self.game);
        let any = !bound.is_empty() || all && self.st.choosing.is_some();
        keys::bind(bound);
        keys::CHOOSING.store(all && self.st.choosing.is_some(), Relaxed);
        keys::WIN.store(on && g.win_key, Relaxed);
        keys::ALT_TAB.store(all && g.alt_tab, Relaxed);
        keys::VOLUME.store(all && g.media_keys, Relaxed);
        if self.game {
            keys::SWITCHING.store(false, Relaxed);
        }
        if on && g.win_key || all && (g.alt_tab || g.media_keys) || any {
            keys::start(self.link.post(Msg::Key));
        } else {
            keys::stop();
        }
    }
    /// Wait for the keys a shortcut is to have.
    pub fn choose_keys(&mut self, s: Option<Shortcut>) {
        if self.st.choosing == s && self.st.refused.is_none() {
            return;
        }
        (self.st.choosing, self.st.refused) = (s, None);
        self.take_keys();
        self.dirty |= topic::VIEW;
    }
    /// They were pressed.
    pub fn chosen(&mut self, c: keys::Combo) {
        let Some(s) = self.st.choosing else { return };
        if c == (keys::Combo { key: 0x1B, ..keys::Combo::NONE }) {
            return self.choose_keys(None);
        }
        let no = match c.allowed() {
            Err(No::Alone) => Some(tr("Add Win, Ctrl or Alt").to_string()),
            Err(No::Windows) => Some(format!("{} {}", c.show(), tr("belongs to Windows"))),
            Err(No::Programs) => Some(format!("{} {}", c.show(), tr("is needed by programs"))),
            Err(No::Apps) => Some(format!("{} {}", c.show(), tr("opens the apps on the bar"))),
            Err(No::Unknown) => Some(tr("That key cannot be used").to_string()),
            Ok(()) => self.st.cfg.keys.taken(s, c).map(|o| format!("{} {} {}", c.show(), tr("is already used for:"), crate::views::settings::shortcut_name(o))),
        };
        self.dirty |= topic::VIEW;
        if let Some(no) = no {
            // Keep waiting for better ones.
            self.st.refused = Some((s, no));
            return;
        }
        (self.st.choosing, self.st.refused) = (None, None);
        self.set(|k| k.keys.set(s, c));
        self.take_keys();
    }
    /// What we have on this screen is there to look at only: something full screen has the pointer, which may be anywhere
    /// without being seen.
    pub fn only_seen(&self, m: isize) -> bool {
        let used = self.called.is_some() || self.shown.panel.is_some() || self.shown.menu.is_some();
        self.game || !used && !self.run.hands_off && self.covered.contains(&m) && wins::fullscreen(wins::foreground()) == Some(m)
    }
    /// The windows that take clicks are back.
    fn reappear(&mut self) {
        for m in std::mem::take(&mut self.vanished) {
            if let Some(s) = self.screens.iter().find(|s| s.m.id == m) {
                s.vanish(false);
            }
        }
    }
    /// The Windows key was pressed: over something full screen it is the only way to the bar.
    /// `alone`: nothing is opened with it, so it stays for a while.
    pub fn call_bar(&mut self, alone: bool) {
        let m = self.here();
        if (self.shown.panel.is_none() || self.soft) && (self.covered.contains(&m) || self.sealed.contains(&m)) {
            if self.called.is_none() {
                self.start_seen = false;
            }
            let front = wins::foreground();
            let taken = !self.run.hands_off && self.lender == 0 && wins::fullscreen(front) == Some(m);
            self.called = Some((m, Instant::now() + Duration::from_millis(if alone { 4000 } else { 600 })));
            self.look_around();
            if taken {
                self.borrow(m, front);
            }
        }
    }
    /// A game keeps the pointer for as long as it has the keyboard, and a bar that cannot be clicked is of no use.
    fn borrow(&mut self, m: isize, game: isize) {
        self.reappear();
        let Some(s) = self.screens.iter_mut().find(|s| s.m.id == m) else { return };
        s.take_whole(&self.st, true);
        s.raise();
        let input = s.input;
        win::focus(input);
        if wins::foreground() != input {
            // It does not let go.
            return self.lent(0);
        }
        win::free_pointer();
        (self.before, self.lent_at) = (game, util::cursor());
        self.lent(game);
        self.after(Tick::Look, 400);
    }
    fn lent(&mut self, game: isize) {
        self.lender = game;
        if game == 0 {
            for s in &mut self.screens {
                s.take_whole(&self.st, false);
            }
        }
    }
    /// The bar goes, and the game has everything back, unless something else has come up or it was put away.
    fn hand_back(&mut self) {
        let game = self.lender;
        self.lent(0);
        let front = wins::foreground();
        if game != 0 && self.passing.is_none() && self.screens.iter().any(|s| s.input == front) && wins::exists(game) && !wins::away(game) {
            wins::activate(game);
        }
    }
    /// Hide the taskbar, take the keys: whatever the settings say.
    pub fn take_over(&mut self) {
        self.take_keys();
        let g = &self.st.cfg.general;
        let on = !self.run.trial;
        if on && g.replace_taskbar {
            taskbar::hide();
            self.after(Tick::Cover, 500);
            if taskbar::early() {
                // Explorer must find no other tray when it makes its own, and nobody keeps strips yet. See `desktop_came`.
                return;
            }
            // Better before there is a tray host of ours in between, but not at any price.
            taskbar::finish(Duration::from_millis(300));
            tray::start(self.link.post(Msg::Tray));
        } else if on {
            tray::stop();
            taskbar::give_back(Duration::ZERO);
            self.st.tray.clear();
        }
        self.reserve();
    }
    /// We were there before the desktop, and now it has come: what had to wait for it.
    fn desktop_came(&mut self) {
        if !taskbar::early() {
            return;
        }
        taskbar::settled();
        self.take_over();
        // Some of it could not be known yet.
        self.st.icons.borrow_mut().retain(|_, p| p.is_some());
        self.apps_at = None;
        self.refresh_apps();
        self.wallpaper();
        self.settle_board();
        self.dirty |= topic::ALL;
    }
    /// Keep maximised windows off the bar, or keep an eye on whether they reach it.
    pub fn reserve(&mut self) {
        let c = &self.st.cfg;
        let catch = !self.run.trial || std::env::var("STYLED_TEST").is_ok_and(|v| v == "caught");
        os::caught::CATCH.store(c.general.files && catch, Relaxed);
        os::caught::RUN.store(c.general.run && catch, Relaxed);
        wins::FOLLOW.store(c.bar.marks.style == styled_core::config::MarkStyle::Frame || c.bar.hide == Hide::Covered || c.island.on && c.island.yields || c.top.leaves() && c.top_height() > 0.0, Relaxed);
        let on = c.bar.reserve_space && c.bar.hide == Hide::Never && c.general.replace_taskbar && !self.run.trial;
        for s in &mut self.screens {
            s.reserve(&self.st, on);
        }
        self.reserve_top();
    }

    pub fn refresh_apps(&mut self) {
        if self.apps_at.is_none_or(|t| t.elapsed().as_secs() > 600) {
            self.apps_at = Some(Instant::now());
            jobs::apps(&self.link);
        }
    }
    /// Look at the apps again in `ms`, and twice more: Windows takes some seconds to put a new shortcut into its own
    /// list, or to drop one, and does not say when it has.
    fn apps_changed(&mut self, ms: u64) {
        self.apps_at = None;
        self.apps_again = vec![10_000, 4000];
        self.later(Tick::Apps, ms);
    }
    fn refresh_search(&mut self) {
        if !self.panel().is_some_and(What::searches) {
            return;
        }
        let q = self.st.draft(Field::Search).to_string();
        if q.trim().is_empty() {
            return;
        }
        self.st.results = crate::search::refresh(&self.st, &q, &self.st.results);
        self.st.selected = self.st.selected.min(self.st.results.len().saturating_sub(1));
        if !self.st.found().contains(&self.st.selected) {
            self.st.sift(self.st.part);
        }
    }

    /// Exchange pins that cannot be started for the apps they stand for.
    fn mend_pins(&mut self) {
        let st = &mut self.st;
        let apps: Vec<(&str, &str)> = st.apps.iter().map(|a| (a.id.as_str(), a.target.as_str())).collect();
        let mend = |v: &[String]| styled_core::tasks::mend(v, &st.shortcuts, &apps);
        let (bar, start) = (st.cfg.bar.pins.as_deref().map(mend), st.cfg.bar.start_pins.as_deref().map(mend));
        st.taskbar_pins = mend(&st.taskbar_pins);
        self.set(|c| (c.bar.pins, c.bar.start_pins) = (bar, start));
    }

    /// Read the list of windows and match them with apps.
    pub fn windows(&mut self) {
        let list = self.lister.list();
        let st = &mut self.st;
        let apps: Vec<(&str, &str)> = st.apps.iter().map(|a| (a.id.as_str(), a.target.as_str())).collect();
        let mut owner = HashMap::new();
        for w in &list {
            let own = styled_core::tasks::own_shortcut(&w.aumid, &st.shortcuts, &apps).map(str::to_string);
            let app = || styled_core::tasks::match_app(&w.aumid, &w.exe, &apps).map(|i| st.apps[i].id.clone());
            let id = own.or_else(app).unwrap_or_else(|| {
                // A pinned program that is not in the app list goes by its path.
                if !w.exe.is_empty() {
                    w.exe.clone()
                } else {
                    w.aumid.clone()
                }
            });
            owner.insert(w.hwnd, id);
        }
        let pairs: Vec<(isize, String)> = list.iter().map(|w| (w.hwnd, owner[&w.hwnd].clone())).collect();
        let pins = st.pins().to_vec();
        if st.cfg.bar.pins.is_none() && self.pins_were != pins {
            // The taskbar's pins arrive after the first look at the windows, and again with better ids. An arrangement
            // of one's own is in the settings.
            styled_core::tasks::pins_first(&mut st.order, &pins);
            self.pins_were.clone_from(&pins);
        }
        let tasks = styled_core::tasks::arrange(&mut st.order, &pins, &pairs, &st.cfg.bar.hidden_apps);
        for id in owner.values() {
            if id.contains(":\\") && !st.apps.iter().any(|a| a.id == *id) && !st.names.contains_key(id) {
                st.names.insert(id.clone(), util::file_stem(id));
                jobs::describe(&self.link, id.clone());
            }
        }
        if tasks != st.tasks || list != st.wins {
            self.dirty |= topic::APPS;
        }
        st.attention.retain(|h| owner.contains_key(h));
        (st.wins, st.owner, st.tasks) = (list, owner, tasks);
        self.place_windows();
        self.still_windows();
        self.opened_window();
        self.seat_new();
        self.activated();
        if let Some(p) = &self.passing {
            if let Some(h) = self.st.wins.iter().find(|w| !w.minimized && !p.known.contains(&w.hwnd)).map(|w| w.hwnd) {
                self.pass_to(h);
            }
        }
    }

    fn known_game(&self, h: isize) -> bool {
        let exe = self.st.wins.iter().find(|w| w.hwnd == h).map(|w| w.exe.to_lowercase()).unwrap_or_default();
        exe.contains("\\steamapps\\common\\") || self.st.cfg.games.exes.iter().any(|e| exe.ends_with(&e.to_lowercase())) || wins::listed_game(&exe)
    }
    /// Which game's frames to count: the one in front, or else the one so far until it ends, or else any that is there.
    fn find_game(&mut self, front: isize) {
        let top = &self.st.cfg.top;
        if !(top.on && top.frames) || self.run.hands_off {
            self.frames = None;
            self.no_frames();
            return;
        }
        let own = &self.st.cfg.games.exes;
        let sure = |w: &&wins::Win| wins::playing(w.hwnd, &w.exe) == wins::Playing::Game || own.iter().any(|e| w.exe.to_lowercase().ends_with(&e.to_lowercase()));
        let ahead = self.st.wins.iter().find(|w| w.hwnd == front);
        let game = ahead.filter(|w| sure(w) || self.frames.is_none() && wins::fullscreen(front).is_some() && wins::playing(front, &w.exe) == wins::Playing::Perhaps);
        let game = game.or_else(|| self.st.wins.iter().filter(|_| self.frames.is_none()).find(sure));
        let Some(pid) = game.map(|w| wins::pid(util::hwnd(w.hwnd))) else { return };
        if pid == 0 || self.frames.as_ref().is_some_and(|f| f.pid == pid) {
            return;
        }
        if let Some(f) = styled_platform::frames::Frames::of(pid) {
            self.frames = Some(f);
            self.no_frames();
            self.count_frames();
        }
    }
    fn no_frames(&mut self) {
        self.cancel(Tick::Frames);
        if !self.st.fps.is_empty() {
            self.st.fps.clear();
            self.dirty |= topic::FRAMES;
        }
    }
    fn count_frames(&mut self) {
        let Some(f) = self.frames.as_mut().filter(|f| f.alive()) else {
            self.frames = None;
            return self.no_frames();
        };
        if let Some(n) = f.read() {
            self.st.add_frames(n);
            self.dirty |= topic::FRAMES;
        }
        self.after(Tick::Frames, 1000);
    }

    /// Step aside on screens where something covers everything; let go of the keys during games.
    pub fn look_around(&mut self) {
        self.settle_board();
        let front = wins::foreground();
        let mut covered: Vec<isize> = vec![];
        self.reached.clear();
        let (mut above, mut free) = (vec![], vec![]);
        for s in &self.screens {
            let top = &self.st.cfg.top;
            if let Some(t) = self.tops.iter().find(|t| t.m.id == s.m.id && top.leaves()) {
                let area = t.area(&self.st);
                let mut open = self.st.wins.iter().filter(|w| !w.minimized);
                if open.clone().any(|w| w.monitor == s.m.id && wins::maximized(w.hwnd)) {
                    free.push(s.m.id);
                    above.push(s.m.id);
                } else if top.hides && open.any(|w| wins::reaches(w.hwnd, s.m.id, area)) {
                    above.push(s.m.id);
                }
            }
            let reaches = |w: &wins::Win| !w.minimized && wins::reaches(w.hwnd, s.m.id, s.area(&self.st));
            if self.st.cfg.bar.hide == Hide::Covered && self.st.wins.iter().any(reaches) {
                self.reached.push(s.m.id);
            }
            // What is in front on that screen decides, not only what has the keyboard.
            let top = self.st.wins.iter().find(|w| w.monitor == s.m.id && !w.minimized).map(|w| w.hwnd);
            if [Some(front), top].into_iter().flatten().any(|h| wins::fullscreen(h) == Some(s.m.id)) {
                covered.push(s.m.id);
            }
        }
        // The marks around the icons tell them from the others.
        for w in &mut self.st.wins {
            let now = wins::maximized(w.hwnd);
            if std::mem::replace(&mut w.maximized, now) != now {
                self.dirty |= topic::APPS;
            }
        }
        let large: Vec<isize> = self.st.wins.iter().filter(|w| !w.minimized && wins::maximized(w.hwnd)).map(|w| w.monitor).collect();
        let zoomed = large.contains(&self.st.main);
        let b = &self.st.cfg.bar;
        // Without the key nothing would be left to bring it.
        self.sealed = if b.hide != Hide::Never && !b.over_maximized && self.st.cfg.general.win_key { large } else { vec![] };
        if std::mem::replace(&mut self.zoomed, zoomed) != zoomed {
            self.dirty |= topic::VIEW;
        }
        let busy = self.shown.panel.is_some() || self.shown.menu.is_some() || !matches!(self.grab, crate::input::Grab::None);
        if self.lender != 0 {
            if front == self.lender {
                // Clicked, or brought back by a panel that was closed.
                self.called = None;
                self.lent(0);
            } else if !self.screens.iter().any(|s| s.input == front) {
                self.lent(0);
            } else {
                win::free_pointer();
                let at = util::cursor();
                if let (true, Some(c)) = (at != self.lent_at, &mut self.called) {
                    // It is being used.
                    self.lent_at = at;
                    c.1 = c.1.max(Instant::now() + Duration::from_secs(4));
                }
            }
        }
        if let Some((m, until)) = self.called {
            // Gone again once nothing of it is used, and at the latest when what it covers has the keyboard back.
            let near = wins::fullscreen(front).is_none() && self.screens.iter().any(|s| s.m.id == m && self.near(s));
            if (covered.contains(&m) || self.sealed.contains(&m)) && (busy || near || Instant::now() < until) {
                self.after(Tick::Look, 400);
            } else {
                self.called = None;
                self.hand_back();
            }
        }
        self.find_game(front);
        // The clipboard has the keyboard while it is open over a game, and that still goes on.
        let borrowed = self.game && (self.clips_show() || self.pasting.is_some());
        let game = self.st.cfg.games.step_aside && self.called.is_none() && !covered.is_empty() && (borrowed || {
            wins::fullscreen(front).is_some() && self.known_game(front) || wins::game_running()
        });
        if game != self.game {
            self.game = game;
            if game {
                self.close(false);
                // In a game nobody could close it.
                self.st.isle_open = false;
                self.take_keys();
            } else if self.called.is_some() {
                self.take_keys();
            } else {
                self.take_over();
            }
            self.dirty |= topic::CLOCK;
        }
        if let Some(m) = self.revealed {
            // Shown by the pointer at the edge; hidden again once the pointer is elsewhere.
            let near = !covered.contains(&m) && self.screens.iter().any(|s| s.m.id == m && self.near(s));
            if !near && !busy {
                self.revealed = None;
            } else {
                self.after(Tick::Look, 400);
            }
        }
        self.covered = covered;
        if free != self.top_free {
            self.top_free = free;
            self.reserve_top();
        }
        if above != self.top_reached {
            // The island in its middle goes with it.
            self.top_reached = above;
            self.dirty |= topic::VIEW;
        }
        self.aside();
        self.banners();
        if self.screens.iter().any(|s| self.only_seen(s.m.id) != self.vanished.contains(&s.m.id)) {
            self.dirty |= topic::PILL;
        }
        for s in self.screens.iter().filter(|s| self.covered.contains(&s.m.id) && wins::fullscreen(front) == Some(s.m.id)) {
            let top = self.tops.iter().any(|t| t.m.id == s.m.id && t.keep_over(front));
            s.keep_over(front, top);
        }
        // Looking at the picture of a game would cost it time.
        if !self.over_window() || self.game {
            self.beneath(None);
        } else if !self.waiting(Tick::Beneath) {
            // Once the bar is out of the picture.
            self.after(Tick::Beneath, 350);
        }
    }
    /// The island is on its own, with whatever is behind it.
    fn over_window(&self) -> bool {
        self.st.isle().is_some() && !(self.st.cfg.top.on && self.st.top_here)
    }
    /// Its shadow suits that, as the others suit the wallpaper.
    fn beneath(&mut self, c: Option<Color>) {
        let same = match (self.st.beneath, c) {
            (Some(a), Some(b)) => (a.r - b.r).abs().max((a.g - b.g).abs()).max((a.b - b.b).abs()) < 0.06,
            (a, b) => a.is_none() && b.is_none(),
        };
        if !same {
            self.st.beneath = c;
            for s in &mut self.screens {
                let _ = s.shade_isle(&self.st);
            }
        }
    }
    /// One place for the news is enough: the pop-ups of Windows go while the island shows the same.
    fn banners(&self) {
        let (a, now) = (&self.st.cfg.alerts, util::now());
        let alarm = self.st.notes.iter().any(|n| n.back.insists && now - n.at < 600);
        os::banner::hide(self.st.cfg.island.on && a.in_pill && a.hide_banners && !self.st.notes_denied && !alarm && !self.run.hands_off);
        if !self.run.trial && !self.run.hands_off {
            let heard = !self.st.notes_denied;
            os::chime::hush(heard && a.hush_windows, heard && a.sound && a.hush_apps);
        }
    }
    fn joins(&mut self) {
        self.cancel(Tick::Join);
        if let Some(here) = self.join.take() {
            self.st.top_here = here;
            self.dirty |= topic::VIEW;
        }
    }
    /// Show as much of the bar on each screen as is wanted there.
    pub fn aside(&mut self) {
        self.aside_top();
        let main = &self.st.main;
        let here = (self.st.cfg.top.stays() || !self.game && !self.covered.contains(main)) && !self.top_reached.contains(main);
        if self.st.top_here == here {
            self.cancel(Tick::Join);
        } else if self.join != Some(here) || !self.waiting(Tick::Join) {
            // One with the bar, it is so from the moment the border of the bar touches it.
            let wait = if self.st.cfg.joined() { self.touch() } else { Duration::ZERO };
            self.join = Some(here);
            if wait.is_zero() {
                self.joins();
            } else {
                self.later(Tick::Join, wait.as_millis() as u64);
            }
        }
        for n in 0..self.screens.len() {
            let id = self.screens[n].m.id;
            let full = self.covered.contains(&id);
            if id == self.st.main {
                self.st.isle_full = full;
            }
            let sealed = self.sealed.contains(&id);
            if self.screens[n].keep_off(&self.st, full, sealed) {
                self.dirty |= topic::VIEW;
            }
            let s = &self.screens[n];
            let away = full || self.st.cfg.bar.hide == Hide::Always || self.reached.contains(&id);
            // It does not leave from under the pointer, except for something that is full screen.
            if away && !full && !self.sent_off && s.side == Side::Here && self.revealed.is_none() && self.near(s) {
                self.revealed = Some(id);
                self.after(Tick::Look, 400);
            }
            let s = &self.screens[n];
            let panel = self.shown.panel.as_ref().filter(|p| p.monitor == id).map(|p| in_the_middle(&p.what) || p.what == What::Clips);
            let cargo = self.shown.cargo.as_ref().is_some_and(|c| s.concerns(c)) || self.taking.as_ref().is_some_and(|t| s.touches(t.size, t.at));
            let menu = self.shown.menu.as_ref().is_some_and(|p| p.monitor == id);
            // A screenshot preview can float above the pill while the other islands stay hidden.
            let shot = panel.is_some() && self.panel() == Some(&What::Shot);
            // Nor does the pill, while it is pointed at.
            let pointed = s.side == Side::Pill && matches!(self.hover, Some((w, Slot::Bar(Island::Pill), _)) if w == s.input);
            let side = Side::of(Scene {
                away,
                revealed: self.revealed == Some(id) || self.called.is_some_and(|c| c.0 == id),
                used: panel == Some(false) && !shot || panel.is_none() && menu,
                middle: panel == Some(true) || cargo || self.st.volume_shows() || self.st.zone.as_ref().is_some_and(|z| z.monitor == id) || self.shown.picker.as_ref().is_some_and(|p| p.monitor == id),
                news: pointed || shot || self.news(full),
            });
            if s.side != side {
                let from = self.along(&self.screens[n]);
                self.screens[n].step_aside(&self.st, self.motion, side, from);
                self.dirty |= topic::CLOCK;
            }
            if pointed {
                self.after(Tick::Look, 400);
            }
        }
        self.mate_bars();
    }
    /// Has the pill something to say that is worth coming out for? Not over a video.
    fn news(&self, full: bool) -> bool {
        let (st, now) = (&self.st, Instant::now());
        let secs = Duration::from_secs(st.cfg.alerts.seconds as u64);
        // A code is offered for longer than anyone wants the pill in the way.
        let code = st.code.as_ref().is_some_and(|c| c.until > now && (c.copied || c.until - now + secs > CODE));
        let shot = st.shot.is_some_and(|s| s.until > now);
        !full && (shot || st.toast.as_ref().is_some_and(|t| t.until > now) || code)
    }
    /// Where the pointer is on the desktop. Automatic checks only pretend to have one.
    pub fn pointer(&self) -> (i32, i32) {
        if self.run.hands_off {
            self.last
        } else {
            util::cursor()
        }
    }
    /// How far the pointer is from the edge the bar is at, if it is on that screen.
    pub fn depth(&self, s: &Overlay) -> Option<i32> {
        let (x, y) = self.pointer();
        (util::monitor_at(x, y) == s.m.id).then_some(if self.st.cfg.bar.edge == Edge::Bottom { s.m.y + s.m.h - y } else { y - s.m.y })
    }
    /// Where along the bar the pointer is, if it is on that screen.
    fn along(&self, s: &Overlay) -> Option<f32> {
        let (x, y) = self.pointer();
        (util::monitor_at(x, y) == s.m.id).then(|| s.point(x - s.m.x, 0).0)
    }
    pub fn at_edge(&self, s: &Overlay) -> bool {
        self.depth(s).is_some_and(|d| (d as f32) <= (6.0 * s.scale).max(4.0))
    }
    fn near(&self, s: &Overlay) -> bool {
        let up = crate::layout::lift(&self.st, s.ctx);
        // Up to a bar in the middle of the screen the way from the edge counts too, but not beside it.
        let on_the_way = up == 0.0 || self.along(s).zip(s.row()).is_some_and(|(x, r)| x > r.x - 150.0 && x < r.right() + 150.0);
        self.at_edge(s) || on_the_way && self.depth(s).is_some_and(|d| (d as f32) < (80.0 + up) * s.scale)
    }

    fn power(&mut self) {
        let b = power::battery();
        if b != self.st.battery {
            if let (true, Some(was), Some(now)) = (self.st.cfg.island.battery, self.st.battery, b) {
                let below = |n| was.percent > n && now.percent <= n;
                if was.plugged != now.plugged || !now.plugged && (below(20) || below(10)) {
                    self.flash(Flash::Battery(now), 3000);
                }
            }
            let saver = |b: Option<power::Battery>| b.is_some_and(|b| b.saver);
            let other = saver(b) != saver(self.st.battery);
            self.st.battery = b;
            self.dirty |= topic::POWER;
            if other {
                self.system_look();
            }
        }
    }
    /// Give the time since the last look to the app that was in front, unless nobody was there.
    fn screen_time(&mut self) {
        let now = util::now();
        let secs = now - self.used.1;
        self.used.1 = now;
        if self.visible && (1..=300).contains(&secs) && util::idle_seconds() < 180 && !self.used.0.is_empty() {
            let id = self.used.0.clone();
            self.st.screen.add(self.st.today(), &id, secs);
            self.unsaved.screen = true;
            self.after(Tick::Save, 60_000);
            self.dirty |= topic::SCREEN;
        }
    }

    // Panels.

    pub fn panel(&self) -> Option<&What> {
        self.shown.panel.as_ref().map(|p| &p.what)
    }
    /// The screen to open something on when nobody said which.
    pub fn here(&self) -> isize {
        let (x, y) = util::cursor();
        let m = util::monitor_at(x, y);
        if self.screens.iter().any(|s| s.m.id == m) {
            m
        } else {
            self.st.monitor
        }
    }
    pub fn screen(&self, id: isize) -> Option<&Overlay> {
        self.screens.with_frame().find(|s| s.m.id == id)
    }

    /// Open a panel. `from`: what it belongs to; found out when not given.
    pub fn open(&mut self, what: What, monitor: Option<isize>, from: Option<Rect>) {
        if let What::Settings(p) = what {
            return self.open_settings(p);
        }
        // The keyboard is about to go there.
        self.frame_rests();
        self.clear_tray_menu();
        self.close_menu();
        self.cancel(Tick::Unhover);
        // A screen that has just lost its bar cannot show anything.
        let monitor = monitor.filter(|m| *m != crate::frame::ID && self.screen(*m).is_some()).unwrap_or_else(|| match &self.shown.panel {
            Some(p) => p.monitor,
            None => self.here(),
        });
        let island = match &what {
            What::Widget(i) => *i,
            What::Quick(Quick::Tray) => Island::Tray,
            What::Weather | What::Quick(_) => Island::Status,
            What::Start if self.st.cfg.bar.floating_panels => Island::Apps,
            What::Windows(_) | What::Folder(_) => Island::Apps,
            _ => Island::Pill,
        };
        let from = match &what {
            What::Clips => self.at_pointer(monitor),
            What::Run => self.run_place(monitor),
            _ => from,
        };
        let from = from.or_else(|| {
            if let Some(r) = self.top_button(monitor, &what) {
                return Some(r);
            }
            let s = self.screen(monitor)?;
            if !self.st.cfg.bar.floating_panels || crate::overlay::panel_owner(&what).is_none() {
                return s.island(island).or_else(|| s.row());
            }
            // Keyboard shortcuts and deeper Quick settings pages use the same button as a click.
            let target = if matches!(what, What::Quick(_)) { &What::Quick(Quick::Main) } else { &what };
            let bar = s.surface(Slot::Bar(island)).filter(|_| what != What::Home).or_else(|| s.surface(Slot::Bar(Island::Status)))?;
            let button = bar.page.out.spots.iter().find(|b| matches!(&b.act, Act::Toggle(w) if w == target));
            Some(button.map_or(bar.rect, |b| b.r.offset(bar.rect.x, bar.rect.y)))
        });
        let fresh = self.panel() != Some(&what);
        self.start_seen |= what == What::Start;
        let was = std::mem::take(&mut self.soft);
        self.shown.panel = Some(Panel { what: what.clone(), monitor, from: from.unwrap_or(rect(0.0, 0.0, 0.0, 0.0)) });
        self.passing = None;
        self.shown.tip = None;
        self.st.monitor = monitor;
        self.focus = None;
        self.set_field(None);
        if fresh {
            self.switch_cursor = matches!(what, What::Switcher).then(|| self.pointer());
        }
        if fresh || was {
            self.prepare(&what);
        }
        self.dirty |= topic::VIEW;
        if what != What::Switcher && !self.run.hands_off {
            if let Some(h) = self.screen(monitor).map(|s| s.input) {
                let front = wins::foreground();
                if front != h {
                    if !self.screens.iter().any(|s| s.input == front) {
                        self.before = front;
                    }
                    self.reappear();
                    win::focus(h);
                }
            }
            if self.covered.contains(&monitor) {
                // Games keep the pointer to themselves.
                win::free_pointer();
            }
        }
    }
    /// The bar that was called over something large goes at once.
    pub fn send_bar_off(&mut self) {
        self.called = None;
        self.hand_back();
        self.revealed = None;
        self.sent_off = true;
        self.look_around();
        self.sent_off = false;
    }
    pub fn clips_show(&self) -> bool {
        self.panel() == Some(&What::Clips)
    }
    /// Where the clipboard opens: beside the pointer.
    fn at_pointer(&self, monitor: isize) -> Option<Rect> {
        let s = self.screen(monitor)?;
        let (x, y) = self.pointer();
        Some(crate::layout::near(&self.st, s.ctx, s.point(x - s.m.x, y - s.m.y), crate::views::clips::size(s.ctx)))
    }
    /// Open by pointing: no keyboard, and it leaves with the pointer.
    pub fn open_soft(&mut self, what: What, monitor: isize, from: Rect) {
        self.shown.panel = Some(Panel { what, monitor, from });
        self.shown.tip = None;
        self.soft = true;
        self.dirty |= topic::VIEW;
    }
    /// How loud each app is: asked for only while something shows it.
    pub fn hear_apps(&self, on: bool) {
        let w = &self.st.cfg.widgets;
        let card = w.on && w.list.iter().any(|c| (c.kind, c.size) == (Gadget::Sound, styled_core::config::Extent::Large));
        let _ = self.to.audio.send(audio::Cmd::Watch(on || card));
    }
    /// Have ready what a panel is going to show.
    pub fn prepare(&mut self, w: &What) {
        self.st.mixer = false;
        let watch = matches!(w, What::Quick(Quick::Sound));
        self.hear_apps(watch);
        match w {
            What::Start | What::Spot => {
                self.st.drafts.insert(Field::Search, TextBox::default());
                (self.st.results, self.st.selected, self.st.part) = (vec![], 0, None);
                self.set_field(Some(Field::Search));
                self.refresh_apps();
                if self.st.cfg.search.recent && *w == What::Start {
                    jobs::recent(&self.link);
                }
            }
            What::Folder(k) => {
                if let Some(f) = self.st.folder(k).cloned() {
                    self.st.drafts.insert(Field::Folder(f.id), TextBox::new(&f.name));
                }
            }
            What::Clips => self.open_clips(),
            What::Run => self.run_ready(),
            What::Settings(Page::Speech) => self.check_key(),
            What::Home => {
                self.st.day = self.st.today();
                self.st.now = util::local_now();
            }
            What::Quick(q) => {
                self.st.mode = power::mode();
                self.st.plans = power::plans();
                let _ = self.to.light.send(power::Cmd::Refresh);
                match q {
                    Quick::Wifi | Quick::Bluetooth => {
                        self.forget_password();
                        self.after(Tick::Rescan, 0);
                    }
                    Quick::Main => {
                        let _ = self.to.net.send(net::Cmd::Refresh);
                    }
                    _ => {}
                }
            }
            What::Update if self.st.update.release.is_none() => self.look_for_update(),
            What::Widget(Island::Wallpaper) => jobs::wallpapers(&self.link),
            What::Widget(Island::Ai) => self.after(Tick::Limits, 0),
            What::Widget(Island::ScreenTime) => {
                self.st.screen_day = 0;
                self.screen_time();
            }
            What::Widget(Island::Memory | Island::Cpu | Island::Disk | Island::Network) => {
                self.st.top.clear();
                self.later(Tick::Stats, 0);
            }
            What::Settings(_) => {
                let c = &self.st.cfg;
                for (f, t) in [(Field::Name, &c.general.name), (Field::Font, &c.look.font), (Field::Github, &c.feeds.github)] {
                    self.st.drafts.insert(f, TextBox::new(t));
                }
                [Dye::Bell, Dye::Icon].into_iter().chain(Dye::RINGS).for_each(|d| self.show_dye(d));
                self.st.autostart = crate::install::autostart();
                self.st.installed = crate::install::installed();
            }
            _ => {}
        }
    }
    /// Close what is open. `back`: return the keyboard to whoever had it.
    pub fn close(&mut self, back: bool) {
        self.choose_keys(None);
        self.st.moving = false;
        self.clear_tray_menu();
        self.close_menu();
        self.shown.tip = None;
        let Some(p) = self.shown.panel.take() else { return };
        self.commit_field();
        self.set_field(None);
        self.forget_password();
        if matches!(p.what, What::Welcome(_)) && !self.st.cfg.general.welcomed {
            self.set(|c| c.general.welcomed = true);
        }
        self.hear_apps(false);
        self.focus = None;
        self.soft = false;
        self.switch_cursor = None;
        self.dirty |= topic::VIEW;
        self.later(Tick::Trim, 5000);
        let mine = wins::foreground();
        if back && self.before != 0 && self.screens.iter().any(|s| s.input == mine) && wins::exists(self.before) {
            wins::activate(self.before);
        }
        self.before = 0;
    }
    pub fn forget_password(&mut self) {
        self.st.wifi_ask = None;
        self.st.drafts.remove(&Field::WifiPassword);
    }
    pub fn close_menu(&mut self) {
        self.shown.sub = None;
        self.st.desk.open = None;
        os::rightclick::OPEN.store(false, Relaxed);
        if let Some(p) = self.shown.menu.take() {
            if matches!(p.what, What::Menu(Menu::Desk(_))) {
                self.desk_shut(p.monitor);
            }
            self.focus = None;
            self.dirty |= topic::VIEW;
        }
    }
    pub fn open_menu(&mut self, what: What, monitor: isize, x: f32, y: f32) {
        self.clear_tray_menu();
        self.shown.tip = None;
        self.cancel(Tick::Tip);
        self.focus = None;
        self.shown.menu = Some(Panel { what, monitor, from: rect(x, y, 0.0, 0.0) });
        os::rightclick::OPEN.store(true, Relaxed);
        self.dirty |= topic::VIEW;
        if !self.run.hands_off {
            if let Some(h) = self.screen(monitor).map(|s| s.input) {
                if wins::foreground() != h {
                    self.before = wins::foreground();
                    win::focus(h);
                }
            }
        }
    }
    /// Whether this is already open, in any of its variants.
    pub fn is_open(&self, w: &What, monitor: isize) -> bool {
        self.shown.panel.as_ref().is_some_and(|p| p.monitor == monitor && (p.what == *w || matches!((&p.what, w), (What::Quick(_), What::Quick(_)))))
    }

    // Things that happen to the user.

    fn notes(&mut self, e: notify::Event) {
        match e {
            notify::Event::Denied => self.st.notes_denied = true,
            notify::Event::All(v, new) => {
                self.st.notes_denied = false;
                self.st.notes = v;
                // Pictures of people go when their messages do.
                let notes = &self.st.notes;
                self.st.icons.borrow_mut().retain(|k, _| k.strip_prefix(FACE).is_none_or(|p| notes.iter().any(|n| n.face.as_ref().is_some_and(|f| f.path == p))));
                let fresh: Vec<_> = self.st.notes.iter().filter(|n| new.contains(&n.id) && !self.st.cfg.alerts.muted.contains(&n.aumid)).cloned().collect();
                // One that has been answered or missed is no longer there.
                if self.st.ringing.is_none() && self.st.call.as_ref().is_some_and(|c| !self.st.notes.iter().any(|n| n.id == c.id)) {
                    self.st.call = None;
                }
                for n in fresh.into_iter().rev() {
                    if n.call.is_some() && self.st.cfg.island.on {
                        crate::uia::announce(self, &format!("{}: {}", tr("Incoming call"), n.title));
                        // One that is only known from words does not tell when it is over.
                        let words = n.in_words();
                        // The window of the same call knows better when it is over. Another one is news.
                        if self.st.ringing.is_some() {
                            if words {
                                self.toast(n);
                            }
                            continue;
                        }
                        self.st.call = Some(n);
                        self.later(Tick::CallOver, if words { 35_000 } else { 60_000 });
                        continue;
                    }
                    self.toast(n);
                }
            }
        }
        self.banners();
        self.dirty |= topic::NOTES;
    }
    /// Say something for a moment.
    pub fn flash(&mut self, f: Flash, ms: u64) {
        if self.st.cfg.island.on {
            let w = crate::views::dynamic::flash_words(&f);
            crate::uia::announce(self, &format!("{} {}", w.1, w.2));
            self.st.flash = Some((f, Instant::now() + Duration::from_millis(ms)));
            self.dirty |= topic::PILL;
        }
    }
    /// Whether this page of the island is being looked at.
    pub fn on_leaf(&self, l: Leaf) -> bool {
        self.st.isle_open && self.st.leaf() == l
    }
    pub fn turn_leaf(&mut self, l: Leaf) {
        self.st.leaf = l;
        if l == Leaf::Devices {
            let _ = self.to.net.send(net::Cmd::Scan);
        }
        self.dirty |= topic::VIEW;
    }
    /// The microphone, for every program.
    pub fn turn_mic(&mut self) {
        if self.run.hands_off {
            self.st.mic = Some(self.st.mic != Some(true));
            return self.flash(Flash::Mic(self.st.mic), 1800);
        }
        let _ = self.to.mic.send(audio::Cmd::ToggleMute);
    }
    fn follow_downloads(&mut self) {
        if self.st.cfg.island.downloads && !std::mem::replace(&mut self.loading, self.st.cfg.island.downloads) {
            os::coming::downloads(None, self.link.post(Msg::Load));
        }
    }
    /// The words of another song. Only if somebody wants them, for the title goes out for it.
    fn ask_words(&mut self) {
        let st = &mut self.st;
        let song = st.track.as_ref().filter(|t| st.cfg.island.on && st.cfg.island.lyrics && !t.title.is_empty() && !t.artist.is_empty() && t.duration > 0.0);
        let key = song.map_or(String::new(), |t| format!("{}\n{}", t.title, t.artist));
        if key == st.words_for {
            return;
        }
        (st.words, st.words_for) = (None, key.clone());
        if let Some(t) = song.filter(|_| !self.run.hands_off) {
            jobs::words(&self.link, key, t.title.clone(), t.artist.clone(), t.duration);
        }
    }
    /// Small again. A message whose time is over goes with it.
    fn shut_isle(&mut self) {
        self.st.leaf = Leaf::Main;
        if std::mem::take(&mut self.st.isle_open) {
            self.move_sound("close");
        }
        if self.st.toast.as_ref().is_some_and(|t| t.until <= Instant::now()) {
            self.st.toast = None;
            self.next_note();
            self.dirty |= topic::NOTES;
        }
        self.dirty |= topic::VIEW;
    }
    /// A call in a window of the app itself. It is there for as long as it rings.
    fn ring(&mut self, r: Option<os::calls::Ring>) {
        self.dirty |= topic::NOTES;
        let Some(r) = r else {
            if self.st.ringing.take().is_some() {
                (self.st.call, self.st.talk) = (None, None);
            }
            self.st.answered = None;
            return;
        };
        let (call, talk) = match r.stage {
            // The buttons stay for a moment after they were pressed.
            os::calls::Stage::Rings(_) if self.st.answered == Some(r.win) => return,
            os::calls::Stage::Rings(c) => (Some(c), None),
            os::calls::Stage::On(t) => (None, Some(t)),
        };
        if !self.st.cfg.island.on || self.st.cfg.alerts.muted.contains(&r.aumid) {
            return;
        }
        if self.st.ringing != Some(r.win) && call.is_some() {
            crate::uia::announce(self, &format!("{}: {}", tr("Incoming call"), r.who));
        }
        self.cancel(Tick::CallOver);
        self.st.ringing = Some(r.win);
        audio::hush(talk.as_ref().is_some_and(|t| t.muted));
        self.st.talk = talk;
        let app = self.st.app_name(&r.aumid);
        let body = if r.about.is_empty() { tr("Incoming call").into() } else { r.about };
        self.st.call = Some(notify::Note { id: u32::MAX, app, aumid: r.aumid, title: r.who, body, at: self.st.now, face: None, link: None, call, back: Default::default() });
    }
    pub fn quiet(&self) -> bool {
        self.st.cfg.alerts.do_not_disturb || self.st.timer.as_ref().is_some_and(|t| t.focus && t.paused.is_none())
    }
    /// Let the pill say something.
    pub fn toast(&mut self, n: notify::Note) {
        // The same thing said twice: by a program and by the phone, or as a balloon that Windows
        // turns into a notification.
        let text = format!("{}\n{}", n.title, n.body);
        let again = self.said.0 == text && self.said.1.elapsed() < Duration::from_secs(4);
        self.said = (text, Instant::now());
        if again || self.told_by_shot(&n.aumid) {
            return;
        }
        // In the island it is heard as it appears, which may be later.
        if !self.st.cfg.alerts.in_pill {
            self.sound(&n);
        }
        // The agents of T3 Code are told about by `agents`, which knows the thread.
        if self.st.cfg.alerts.agents != Agents::Off && self.st.t3().is_some_and(|a| a.id == self.st.sender(&n)) {
            return;
        }
        let secs = Duration::from_secs(self.st.cfg.alerts.seconds as u64);
        if self.st.cfg.alerts.codes {
            if let Some(d) = styled_core::codes::find(&format!("{}\n{}", n.title, n.body)) {
                let from = if n.title.is_empty() { n.app.clone() } else { n.title.clone() };
                if self.st.cfg.alerts.in_pill {
                    self.sound(&n);
                }
                self.keep(StashKind::Code { code: d.clone(), from: from.clone() });
                self.st.code = Some(Code { digits: d, from, copied: false, until: Instant::now() + CODE });
                self.dirty |= topic::PILL;
                return;
            }
        }
        if !self.st.cfg.alerts.in_pill || self.quiet() {
            return;
        }
        // Nobody can read one that is gone at once.
        let left = self.st.toast.as_ref().map_or(Duration::ZERO, |t| t.until.saturating_duration_since(Instant::now()));
        let new = left > secs.saturating_sub(READ);
        if self.waiting.len() == WAITING {
            self.waiting.pop_front();
        }
        self.waiting.push_back(n);
        if !new && (left.is_zero() || self.waiting.len() == 1) {
            self.st.toast = None;
            self.next_note();
        }
    }
    /// The island does something. Nothing is heard on top of a message that has just come.
    pub fn move_sound(&self, what: &str) {
        let a = &self.st.cfg.alerts;
        if self.st.cfg.island.on && a.island_sounds && !self.quiet() && self.rang.is_none_or(|t| t.elapsed() > Duration::from_millis(1500)) {
            os::chime::play(what, "", a.volume);
        }
    }
    /// The sound the user has chosen.
    pub fn ring_out(&self) {
        os::chime::play(&self.st.cfg.alerts.tune, &self.st.cfg.alerts.own_sound, self.st.cfg.alerts.volume);
    }
    /// It is heard once, even if several come together, and never on top of another sound for the same thing.
    fn sound(&mut self, n: &notify::Note) {
        use styled_core::toast::Sound;
        let a = &self.st.cfg.alerts;
        let ours = match n.back.sound {
            Sound::Usual => a.hush_windows,
            // Discord says that it is silent and plays a sound itself. That one can be turned off there.
            Sound::Silent => a.discord && os::calls::DISCORD.iter().any(|r| n.aumid.to_lowercase().contains(r)),
            Sound::Long => false,
            // This time it was still heard, from the next one on it is not.
            Sound::Own => a.hush_apps && !self.run.trial && !self.run.hands_off && os::chime::hush_app(&n.aumid),
        };
        if a.sound && ours && !self.quiet() && self.rang.is_none_or(|t| t.elapsed() > Duration::from_secs(1)) {
            self.rang = Some(Instant::now());
            self.ring_out();
        }
    }
    fn present(&mut self, n: notify::Note, time: Duration) {
        self.sound(&n);
        self.mate_note(&n);
        self.st.toast = Some(Toast { note: n, until: Instant::now() + time, to: To::Sender });
        self.dirty |= topic::NOTES;
    }
    /// The place is free again for one that had to wait.
    pub fn next_note(&mut self) {
        if self.st.toast.is_some() {
            return;
        }
        if self.quiet() {
            return self.waiting.clear();
        }
        while let Some(n) = self.waiting.pop_front() {
            // Read or answered elsewhere in the meantime.
            if n.id != 0 && !self.st.notes.iter().any(|x| x.id == n.id) {
                continue;
            }
            let secs = Duration::from_secs(self.st.cfg.alerts.seconds as u64);
            return self.present(n, if self.waiting.is_empty() { secs } else { secs.min(READ * 2) });
        }
    }
    /// The island tells about a screenshot like about anything else.
    pub fn tell_shot(&mut self, until: Instant) {
        if !self.st.cfg.island.on || !self.st.cfg.alerts.in_pill || self.quiet() {
            return;
        }
        // What was there goes on afterwards, unless it has been read by now.
        if let Some(t) = self.st.toast.take().filter(|t| t.to == To::Sender && t.note.id != 0 && t.until > Instant::now()) {
            self.waiting.push_front(t.note);
        }
        self.say(tr("Screenshot"), tr("Copied"));
        if let Some(t) = &mut self.st.toast {
            (t.to, t.until) = (To::Shot, until);
        }
        self.move_sound("shot");
    }
    /// A message of our own.
    pub fn say(&mut self, title: &str, body: &str) {
        let n = notify::Note { id: 0, app: styled_core::APP.into(), aumid: String::new(), title: title.into(), body: body.into(), at: util::now(), face: None, link: None, call: None, back: Default::default() };
        self.st.toast = Some(Toast { note: n, until: Instant::now() + Duration::from_secs(self.st.cfg.alerts.seconds as u64), to: To::Sender });
        crate::uia::announce(self, &format!("{title} {body}"));
        self.dirty |= topic::NOTES;
    }
    /// Whether the tray icons are shown in a panel, which has the keyboard. On the bar they leave it where it is.
    fn tray_in_panel(&self) -> bool {
        self.panel() == Some(&What::Widget(Island::Tray))
    }
    /// A tray app can only take focus for its menu if the foreground app grants it. Until the menu is gone the bar stays
    /// below it.
    pub fn begin_tray_menu(&mut self, input: isize, window: isize, pid: u32) {
        if pid == 0 || self.run.hands_off {
            return;
        }
        let panel = self.tray_in_panel();
        if panel && wins::foreground() != input {
            win::focus(input);
        }
        self.tray_menu = Some(TrayMenu { window, pid, input, focus: MenuFocus::Waiting });
        // On the bar nothing waits to be closed, so a slow program may take its time.
        self.later(Tick::TrayMenu, if panel { 500 } else { 3000 });
    }

    pub fn resume_tray_input(&mut self, input: isize) {
        if !self.run.hands_off && self.tray_in_panel() && self.tray_menu.as_ref().is_some_and(|menu| menu.input == input) && wins::foreground() != input {
            win::focus(input);
        }
    }

    fn clear_tray_menu(&mut self) {
        self.tray_menu = None;
        self.cancel(Tick::TrayMenu);
    }

    fn tray_foreground(&mut self, settled: bool) {
        let Some(menu) = &mut self.tray_menu else { return };
        let front = wins::foreground();
        let foreground = if front == menu.input {
            Foreground::Panel
        } else if wins::pid(util::hwnd(front)) == menu.pid {
            Foreground::Owner
        } else {
            Foreground::Elsewhere
        };
        match menu.focus.change(foreground, settled, wins::exists(menu.window)) {
            tray_menu::Action::KeepWaiting => {}
            tray_menu::Action::TrackOwner => {
                menu.focus = MenuFocus::App;
                self.cancel(Tick::TrayMenu);
            }
            tray_menu::Action::WaitForExit => self.later(Tick::TrayMenu, 120),
            tray_menu::Action::Clear => self.clear_tray_menu(),
            tray_menu::Action::Close => self.close(false),
            tray_menu::Action::Restore => {
                let input = menu.input;
                self.clear_tray_menu();
                if self.tray_in_panel() {
                    win::focus(input);
                }
            }
        }
    }

    fn tray(&mut self, e: tray::Event) {
        match e {
            tray::Event::Icons(v) => {
                let mut icons = self.st.icons.borrow_mut();
                icons.retain(|k, _| !k.starts_with("tray:"));
                for (i, t) in v.iter().enumerate() {
                    let b = t.image.as_ref().map(|p| Bitmap::new(p.w, p.h, p.bgra.clone()));
                    icons.insert(format!("tray:{i}"), b);
                }
                drop(icons);
                self.st.tray = v;
                self.dirty |= topic::TRAY;
            }
            tray::Event::Balloon { hwnd, title, body } => {
                let exe = self.st.tray.iter().find(|i| i.hwnd == hwnd).and_then(|i| util::process_path(tray::owner_pid(i))).unwrap_or_default();
                let id = self.st.apps.iter().find(|a| a.target.eq_ignore_ascii_case(&exe)).map_or(exe, |a| a.id.clone());
                if !self.st.cfg.alerts.muted.contains(&id) {
                    let app = self.st.app_name(&id);
                    self.toast(notify::Note { id: 0, app, aumid: id, title, body, at: util::now(), face: None, link: None, call: None, back: Default::default() });
                }
            }
        }
    }
    /// Say when a limit is nearly used up, and when it is back.
    fn limits(&mut self) {
        let now = util::now();
        let seats = usage::seats(&self.st.cfg.ai, &self.st.accounts);
        let mut news = vec![];
        for (p, seat) in self.st.accounts.iter().zip(seats) {
            for w in &p.windows {
                let is = w.current(now);
                let was = self.used_up.insert((p.id.clone(), w.label.clone(), w.length), is.used);
                if let Some(t) = was.and_then(|was| usage::turn(was, is.used)).filter(|_| seat != Seat::Hidden) {
                    news.push((p.name.clone(), t, is));
                }
            }
        }
        if self.st.cfg.ai.warn && !self.quiet() {
            for (name, t, w) in news {
                let what = crate::views::widgets::window_name(&w);
                let limit = |used| crate::views::bar::limit(&self.st.cfg.ai, used);
                match t {
                    Turn::NearlyOut if w.resets_at > now => {
                        self.say(&format!("{name}: {}", tr("limit nearly used up")), &format!("{what}: {}, {} {}", limit(w.used), tr("resets in"), styled_core::date::span(w.resets_at - now)))
                    }
                    Turn::NearlyOut => self.say(&format!("{name}: {}", tr("limit nearly used up")), &format!("{what}: {}", limit(w.used))),
                    Turn::Fresh => self.say(&format!("{name}: {}", tr("limit is back")), &what),
                }
            }
        }
    }
    /// Agents have moved on. What matters most is told, unless the user is looking at T3 Code anyway.
    fn agents(&mut self, now: Option<Vec<Agent>>) {
        let was = std::mem::replace(&mut self.st.agents, now);
        self.dirty |= topic::APPS | topic::PILL;
        let (Some(was), Some(now)) = (was, &self.st.agents) else { return };
        let mut news = styled_core::agents::news(&was, now);
        news.retain(|a| a.phase.wanted(self.st.cfg.alerts.agents));
        let Some(a) = news.into_iter().max_by_key(|a| (a.phase.waits(), a.phase == Phase::Failed)).cloned() else { return };
        let app = self.st.t3().map_or(String::new(), |a| a.id.clone());
        let looking = !app.is_empty() && self.st.owner.get(&self.st.active) == Some(&app);
        if looking || self.quiet() {
            return;
        }
        let body = [crate::views::bar::doing(a.phase), a.project.as_str()].into_iter().filter(|t| !t.is_empty()).collect::<Vec<_>>().join(" · ");
        self.say(&a.title, &body);
        if let Some(t) = &mut self.st.toast {
            (t.note.app, t.note.aumid, t.to) = ("T3 Code".into(), app, To::Thread(a.id));
        }
    }
    // New versions.

    /// The first moments of this copy. If it is an update, or one that had to be taken back, that is worth a word.
    fn arrived(&mut self) {
        let kept = file("timer.json");
        if kept.exists() {
            let t: KeptTimer = store::load(&kept);
            let _ = std::fs::remove_file(kept);
            if let Some(ms) = t.now(util::now()) {
                let left = Duration::from_millis(ms as u64);
                self.st.timer = Some(Timer { total: t.total, ends: Instant::now() + left, paused: t.paused.then_some(left), focus: t.focus });
            }
        }
        let was = self.memory.clone();
        let own = Version::own();
        let news = self.memory.begin(own);
        if self.memory != was {
            crate::install::refresh();
            let _ = store::save(&crate::update::memory_file(), &self.memory);
        }
        // By then the old copy has seen that this one is well.
        self.after(Tick::Clean, 40_000);
        let own = own.to_string();
        match news {
            Some(News::Updated) => self.say_update(&tr("Styled is now {}").replace("{}", &own), tr("Click to see what is new")),
            Some(News::Failed(v)) => self.say_update(&tr("Styled {} did not start").replace("{}", &v), &tr("So this is {} again").replace("{}", &own)),
            None => {}
        }
    }
    /// A word about a version; a click on it shows more.
    fn say_update(&mut self, title: &str, body: &str) {
        self.say(title, body);
        if let Some(t) = &mut self.st.toast {
            t.to = To::Update;
            t.until += Duration::from_secs(6);
        }
    }
    pub fn look_for_update(&mut self) {
        if !self.st.update.busy() {
            self.st.update.stage = Stage::Looking;
            self.dirty |= topic::UPDATE;
            crate::update::look(&self.link);
        }
    }
    /// Only somebody who asked for it gets an answer: Styled never looks by itself.
    fn newest(&mut self, a: Answer) {
        let u = &mut self.st.update;
        if u.busy() {
            return;
        }
        u.stage = Stage::Rest;
        match a {
            Answer::Newest(r) => (u.release, u.looked) = (Some(r), Some(util::local_now())),
            Answer::Nothing => u.looked = Some(util::local_now()),
            Answer::Silence => u.stage = Stage::Failed(tr("GitHub does not answer").into()),
        }
        self.dirty |= topic::UPDATE;
    }
    /// A timer goes on in the next copy.
    fn keep_timer(&self) {
        if let Some(t) = &self.st.timer {
            let t = KeptTimer { total: t.total, left: t.left().as_millis() as i64, at: util::now(), paused: t.paused.is_some(), focus: t.focus };
            let _ = store::save(&file("timer.json"), &t);
        }
    }

    fn timer_done(&mut self) {
        let Some(t) = self.st.timer.take() else { return };
        // Without the island, or its sounds, it still has to be heard.
        if self.st.cfg.island.on && self.st.cfg.alerts.island_sounds {
            os::chime::play("done", "", self.st.cfg.alerts.volume);
        } else {
            let _ = unsafe { windows::Win32::System::Diagnostics::Debug::MessageBeep(MB_ICONASTERISK) };
        }
        let len = styled_core::date::exact(t.total);
        self.say(if t.focus { tr("Focus is over") } else { tr("Time is up") }, &len);
        self.dirty |= topic::TIMER;
        let pause = std::mem::take(&mut self.st.pause);
        if self.st.cfg.island.on && self.st.cfg.island.rounds && (t.focus || pause) {
            let minutes = if t.focus {
                self.st.round += 1;
                // Every fourth break is a long one.
                if self.st.round % 4 == 0 { 15 } else { 5 }
            } else {
                self.st.cfg.home.focus_minutes
            };
            self.st.pause = t.focus;
            self.st.timer = Some(Timer { total: minutes * 60, ends: Instant::now() + Duration::from_secs(minutes as u64 * 60), paused: None, focus: !t.focus });
        }
    }

    // Settings and files.

    /// Change the settings and do whatever follows from the change.
    pub fn set(&mut self, f: impl FnOnce(&mut Config)) {
        let was = self.st.cfg.clone();
        f(&mut self.st.cfg);
        self.st.cfg.repair();
        let now = self.st.cfg.clone();
        if was == now {
            return;
        }
        self.unsaved.config = true;
        // Folder windows are programs of their own and read it from the file: they change together with the rest.
        let kind = |c: &Config| (c.look.finish, c.look.theme, c.look.accent.clone(), c.look.glass);
        self.after(Tick::Save, if kind(&was) == kind(&now) { 400 } else { 20 });
        if !now.general.on {
            // Those who start it by hand want it on, Windows must not decide that. An older entry does not say so.
            if !self.run.trial && !self.run.hands_off && self.st.autostart {
                let _ = crate::install::set_autostart(true);
            }
            return self.quit();
        }
        let on = now.alerts.do_not_disturb;
        if was.alerts.do_not_disturb != on && self.st.windows_quiet.is_some_and(|w| w != on) {
            self.st.windows_quiet = Some(on);
            let _ = self.to.quiet.send(on);
        }
        if was.alerts.do_not_disturb != on && now.island.quiet {
            self.flash(Flash::Quiet(on), 1800);
        }
        if was.island != now.island {
            self.follow_downloads();
            self.ask_words();
        }
        if was.alerts.badge_colour != now.alerts.badge_colour {
            self.show_dye(Dye::Bell);
        }
        if was.look.icon != now.look.icon {
            self.show_dye(Dye::Icon);
        }
        if was.widgets.rings != now.widgets.rings {
            Dye::RINGS.into_iter().for_each(|d| self.show_dye(d));
        }
        if was.look != now.look || was.general.language != now.general.language {
            if was.look.font != now.look.font {
                self.gfx.shared.set_family(&now.look.font);
            }
            self.look();
            if was.look.glass != now.look.glass {
                self.wallpaper();
            }
            self.after(Tick::Restyle, 25);
        }
        if was.general.language != now.general.language {
            self.catch_up(true);
        }
        if was.general.size != now.general.size || was.bar.edge != now.bar.edge || was.bar.all_screens != now.bar.all_screens {
            let open = self.shown.panel.clone();
            self.start_over();
            // Stay in the settings while trying things out.
            if let Some(p) = open {
                self.open(p.what, Some(p.monitor), None);
            }
        }
        let g = |c: &Config| {
            let g = &c.general;
            (g.replace_taskbar, (g.win_key, g.menus), g.alt_tab, g.media_keys, g.clips_key && c.feeds.clipboard, c.bar.reserve_space, c.bar.hide)
        };
        if g(&was) != g(&now) {
            self.take_over();
            self.look_around();
        }
        if (was.island.on, was.island.yields) != (now.island.on, now.island.yields) {
            self.reserve();
        }
        // While it is still being moved, windows need not know.
        if was.bar.place != now.bar.place && !self.placing() {
            self.reserve();
            self.look_around();
        }
        if was.keys != now.keys {
            self.take_keys();
        }
        if was.corners != now.corners {
            self.watch_corners();
        }
        if was.general.settings != now.general.settings {
            self.style_windows();
        }
        if (was.top.hides, was.top.hides_full, was.top_height()) != (now.top.hides, now.top.hides_full, now.top_height()) && !matches!(self.grab, crate::input::Grab::Slide(..)) {
            self.reserve();
            self.look_around();
        }
        if was.top != now.top || was.bar.edge != now.bar.edge || was.docked() != now.docked() {
            self.build_top();
            // Windows move out of the way once the slider is let go, not all the time.
            if !matches!(self.grab, crate::input::Grab::Slide(..)) {
                self.reserve_top();
            }
        }
        // A slider is let go first.
        if was.cursor != now.cursor && !matches!(self.grab, crate::input::Grab::Slide(..)) {
            self.cursors(false);
        }
        if was.wall != now.wall {
            self.wall(Some(&was.wall));
        }
        if was.mate != now.mate {
            self.mates();
        }
        if was.widgets != now.widgets {
            if was.widgets.scale != now.widgets.scale {
                self.board = None;
            }
            self.build_board();
            self.hear_apps(matches!(self.panel(), Some(What::Quick(Quick::Sound))) || self.st.mixer);
            self.dirty |= topic::VIEW;
        }
        if !now.alerts.shots || !now.feeds.clipboard {
            self.drop_shot();
        }
        if was.weather.town != now.weather.town {
            self.st.weather = None;
            self.st.towns.clear();
            self.later(Tick::Weather, 0);
        }
        if was.feeds.calendars != now.feeds.calendars {
            self.st.events.clear();
            self.later(Tick::Calendars, 0);
        }
        // What was copied while it was off is nobody's business.
        if now.feeds.clipboard && !was.feeds.clipboard {
            self.st.stash.seen = (util::now() + 11_644_473_600) * 10_000_000;
            self.ask_windows();
        }
        self.banners();
        if was.alerts.agents != now.alerts.agents {
            self.after(Tick::Agents, 0);
        }
        if was.ai != now.ai {
            self.after(Tick::Limits, 0);
        }
        if was.feeds.github != now.feeds.github {
            self.st.github.clear();
            self.later(Tick::Github, 0);
        }
        if was.bar.pins != now.bar.pins || was.bar.hidden_apps != now.bar.hidden_apps {
            self.windows();
        }
        if was.bar.pins != now.bar.pins || was.bar.start_pins != now.bar.start_pins {
            crate::search::pins_changed(&mut self.st);
        }
        if was.bar.icons != now.bar.icons || was.bar.magnify != now.bar.magnify || was.bar.icon_size != now.bar.icon_size {
            self.after(Tick::Restyle, 0);
        }
        self.dirty = topic::ALL;
    }

    pub fn save(&mut self) {
        let u = std::mem::take(&mut self.unsaved);
        let st = &self.st;
        let mut ok = true;
        if u.config {
            ok &= st.cfg.save(&file("config.toml")).is_ok();
            crate::win::tell_look();
        }
        if u.todos {
            ok &= store::save(&file("todos.json"), &st.todos).is_ok();
        }
        if u.own {
            ok &= store::save(&file("events.json"), &st.own).is_ok();
        }
        if u.stash {
            ok &= store::save(&file("stash.json"), &st.stash).is_ok();
        }
        if u.emoji {
            ok &= store::save(&file("emoji.json"), &st.emoji_used).is_ok();
        }
        if u.screen {
            ok &= store::save(&file("screen.json"), &st.screen).is_ok();
        }
        if u.places {
            ok &= store::save(&file("places.json"), &self.places).is_ok();
        }
        if !ok {
            // The disk may be full or busy; what is not written yet is not forgotten.
            self.unsaved = u;
            self.later(Tick::Save, 30_000);
        }
    }

    pub fn quit(&mut self) {
        self.quit = true;
    }
    fn stir_windows(&mut self) {
        self.stilled.drain().for_each(|h| wins::still(h, false));
        still::GROW.store(false, Relaxed);
    }
    fn leave(&mut self) {
        self.stir_windows();
        self.screen_time();
        self.save();
        audio::stop_listening();
        self.dictation_ends();
        os::banner::hide(false);
        os::setstyle::end();
        if !self.run.trial && !self.run.hands_off {
            os::chime::hush(false, false);
        }
        keys::stop();
        self.take_desk(false);
        self.band = None;
        self.wall_rests();
        self.mate_leaves();
        self.cursors_leave();
        tray::stop();
        self.shut_settings();
        self.screens.clear();
        if !self.run.trial {
            taskbar::give_back(Duration::from_secs(2));
        }
    }

    // For the parts of the program that live in other files.

    pub fn link(&self) -> &Link {
        &self.link
    }
    pub fn link_host(&self) -> isize {
        self.host
    }
    /// Whose keyboard it was before a panel took it, or 0.
    pub fn before(&self) -> isize {
        self.before
    }
}

/// Start the interface and stay in it until the end.
pub fn start(run: Run) -> Result<()> {
    unsafe { RoInitialize(RO_INIT_SINGLETHREADED)? };
    // Animations need it for as long as the thread runs.
    let _queue =
        unsafe { CreateDispatcherQueueController(DispatcherQueueOptions { dwSize: size_of::<DispatcherQueueOptions>() as u32, threadType: DQTYPE_THREAD_CURRENT, apartmentType: DQTAT_COM_STA })? };
    // For dragging things onto the bar.
    unsafe { windows::Win32::System::Ole::OleInitialize(None)? };
    App::new(run)?.main_loop();
    Ok(())
}
