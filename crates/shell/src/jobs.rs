//! Work done away from the interface: files, network, pictures. Each job sends its result back.
use crate::accounts::{self, Access, Maker};
use styled_core::agents::Agent;
use styled_core::color::Color;
use styled_core::date::{self, Date};
use styled_core::feeds::{self, Town, Weather};
use styled_core::i18n::tr;
use styled_core::ics::{self, Event};
use styled_core::removal::Remove;
use styled_core::stash::{is_shot, Picture, StashKind};
use styled_core::usage::{self, Plan};
use styled_platform as os;
use styled_platform::image::Pixels;
use styled_platform::util::{data_dir, hwnd, thread, to_local};
use styled_platform::Post;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::SeqCst};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::{LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::PostMessageW;

/// Everything that arrives from other threads.
pub enum Msg {
    Grown(os::still::Grown),
    /// The right button on the desktop, and what Windows has in the menu for it.
    Desk(os::context::Click),
    DeskMenu(os::context::Answer),
    /// A frame is drawn around icons of the desktop from there, or no longer.
    DeskBand(Option<os::context::Click>),
    Key(os::keys::Key),
    /// The pointer was pushed into a corner of this screen.
    Corner((isize, usize)),
    /// A picture for the widget.
    Photo(Option<String>),
    /// What was to be started is, or this went wrong; and the file that was chosen for it.
    Ran(Option<String>),
    RunFile(Option<String>),
    Track(Option<os::media::Track>),
    Players(Vec<os::media::Player>),
    Levels(os::audio::Levels),
    Sound(os::audio::Sound),
    Heard(os::audio::Heard),
    Net(os::net::Net),
    Screens(Vec<os::power::Screen>),
    /// Do not disturb was switched in Windows.
    Quiet(bool),
    InUse(os::privacy::InUse),
    /// Whether it is news, and whether the microphone is muted; `None` without one.
    Mic((bool, Option<bool>)),
    /// Caps Lock, or else Num Lock, and whether it is on.
    Lock(bool, bool),
    Came(os::coming::Came),
    Load(os::coming::Load),
    /// The words of the song that is called this.
    Words(String, Option<styled_core::isle::Words>),
    Notes(os::notify::Event),
    Ring(Option<os::calls::Ring>),
    /// Bring the program behind a notification forward.
    Show(String),
    Tray(os::tray::Event),
    Windows(os::wins::Change),
    Stats(os::stats::Stats, Option<Vec<os::stats::Process>>),
    Copied(Copied),
    /// What the history of Windows holds and when it was copied, and up to when that goes.
    Past(Vec<(Copied, i64)>, i64),
    /// The pointer moves with something dragged out of the stash.
    Dragged,
    /// It has been let go; `true` when somebody took it.
    Taken(bool),
    Icon(String, Option<Pixels>),
    /// Emojis that are drawn, and how large.
    Faces(u32, Vec<(&'static str, Pixels)>),
    /// What was asked for, and what GIPHY has, or the number of what it answered instead.
    Gifs((String, usize), Result<(Vec<feeds::Gif>, Option<usize>), u32>),
    /// The file of a GIF is here.
    GifHere(String, Option<String>),
    /// The id and the name of an app that is gone, or what went wrong.
    Uninstalled(String, String, Result<(), String>),
    Apps(Vec<os::apps::App>),
    Options(Vec<styled_core::options::Setting>),
    /// Installed apps changed on this computer.
    AppsChanged,
    /// What is pinned to the Windows taskbar.
    Pins(Vec<styled_core::tasks::Shortcut>),
    Name(String, String),
    Recent(Vec<(String, String)>),
    Files(String, Vec<os::files::Hit>),
    /// For the windows with files, which are other processes.
    Explorer(crate::explorer::Said),
    Weather(Option<Weather>),
    Towns(Vec<Town>),
    Events(Vec<Event>),
    Github(Vec<(Date, u8, u32)>),
    Limits(Vec<Plan>, Found),
    /// While somebody speaks, by the number of that.
    Live(u64, styled_core::live::Told),
    /// Whether the key for Gemini is good, if anybody could say.
    KeyIs(Option<bool>),
    /// A language is being translated.
    Tongue(&'static str, crate::tongue::Step),
    /// The window in which somebody could sign in has closed.
    SignedIn,
    Release(crate::update::Answer),
    /// How much of the new version is here, 0–1.
    Fetched(f32),
    /// It is in place, or what went wrong.
    Updated(Result<(), String>),
    /// The threads of T3 Code, if they could be read.
    Agents(Option<Vec<Agent>>),
    /// A small picture of the desktop, its colour, and blurred ones for glass, by screen.
    Wallpaper(Pixels, Option<Color>, Vec<(isize, Pixels)>),
    Wallpapers(Vec<String>),
    /// The picture that was there before the first of ours.
    WallBefore(String),
    /// The code of our look, once the picture is in it.
    Look(Option<String>),
    /// The wallpaper that came with the look of somebody else.
    LookPicture(String),
    /// Somebody else put up another picture.
    WallGone,
    /// The file the user chose as a wallpaper, or nothing if Windows cannot show it.
    WallOwn(Option<String>),
    /// The window for choosing one is closed.
    /// Ours is painted, so its colours can be looked at.
    WallThere,
    /// The colour of what is behind the dynamic island.
    Beneath(Color),
    /// Windows did not take the picture for the lock screen.
    LockStays,
    ChosenIcon(String, String),
    ChosenSound(String),
    /// The file, or why it can't be shown.
    /// Colour under the pointer while picking; `true` when it was clicked.
    Picked(Option<(Color, i32, i32, bool)>),
}

/// A way back to the interface's thread, which it wakes up.
#[derive(Clone)]
pub struct Link {
    tx: Sender<Msg>,
    host: isize,
    woken: Arc<AtomicBool>,
}
impl Link {
    pub fn new(host: isize) -> (Link, Receiver<Msg>) {
        let (tx, rx) = channel();
        (Link { tx, host, woken: Default::default() }, rx)
    }
    pub fn send(&self, m: Msg) {
        let _ = self.tx.send(m);
        // One wake-up is enough for any number of messages.
        if !self.woken.swap(true, SeqCst) {
            unsafe {
                let _ = PostMessageW(Some(hwnd(self.host)), crate::win::WAKE, WPARAM(0), LPARAM(0));
            }
        }
    }
    /// Call before reading the messages.
    pub fn awake(&self) {
        self.woken.store(false, SeqCst);
    }
    pub fn post<T: 'static>(&self, wrap: fn(T) -> Msg) -> Post<T> {
        let me = Mutex::new(self.clone());
        Arc::new(move |v| me.lock().unwrap().send(wrap(v)))
    }
}

/// Loads pictures. Windows takes some 35 ms for one icon of a store app, hence several threads.
pub struct Loader(Sender<String>);
impl Loader {
    pub fn new(link: &Link) -> Loader {
        let (tx, rx) = channel::<String>();
        let rx = Arc::new(Mutex::new(rx));
        for _ in 0..4 {
            let (rx, link) = (rx.clone(), link.clone());
            thread("pictures", move || loop {
                let Ok(key) = rx.lock().unwrap().recv() else { return };
                let p = crate::icons::load(&key);
                link.send(Msg::Icon(key, p));
            });
        }
        Loader(tx)
    }
    pub fn load(&self, key: String) {
        let _ = self.0.send(key);
    }
}

pub struct Copied {
    pub kind: StashKind,
    pub picture: Option<Picture>,
    /// A small version of a screenshot, to show at once.
    pub small: Option<Pixels>,
}

/// Reads what was copied, when told that something was. Programs may take their time to hand it over,
/// and a big picture takes a while to save.
pub fn clips(link: &Link, past: Sender<i64>) -> Sender<()> {
    let (tx, rx) = channel::<()>();
    let link = link.clone();
    thread("clipboard", move || {
        let mut sequence = 0;
        while rx.recv().is_ok() {
            // Of several in a row only the last is still there.
            while rx.try_recv().is_ok() {}
            // Programs hold it for a moment, or promise what they have to make first. All in all they get two seconds.
            let mut wait = 20;
            loop {
                // What we copied ourselves is already where it belongs.
                if os::clipboard::owner() == link.host {
                    break;
                }
                // Asked first: the program may be gone once its picture has been read.
                let from = os::clipboard::owner_program().unwrap_or_default();
                let c = match os::clipboard::read_changed(0, &mut sequence) {
                    os::clipboard::Look::Got(c) => copied(c, || is_shot(&from, os::keys::since_snip())),
                    os::clipboard::Look::Nothing => break,
                    os::clipboard::Look::Later if wait <= 640 => {
                        std::thread::sleep(Duration::from_millis(wait));
                        wait += wait / 2;
                        while rx.try_recv().is_ok() {
                            wait = 20;
                        }
                        continue;
                    }
                    os::clipboard::Look::Later => None,
                };
                match c {
                    Some(c) => link.send(Msg::Copied(c)),
                    // Windows may have been luckier.
                    None => _ = past.send(0),
                }
                break;
            }
        }
    });
    tx
}
fn copied(c: os::clipboard::Clip, shot: impl Fn() -> bool) -> Option<Copied> {
    let plain = |kind| Some(Copied { kind, picture: None, small: None });
    match c {
        os::clipboard::Clip::Text(t) => plain(StashKind::Text(t)),
        os::clipboard::Clip::Files(f) => plain(StashKind::Files(f)),
        os::clipboard::Clip::Image(p) => keep_picture(&p, None, shot()),
        os::clipboard::Clip::Png(b) => keep_picture(&os::image::decode(&b, 0).ok()?, Some(&b), shot()),
    }
}
/// Goes through the history of Windows when asked, for what was copied while nobody listened here: before the start, on
/// another device, or while the clipboard was held. It is told up to when that was done before.
pub fn past(link: &Link) -> Sender<i64> {
    let (tx, rx) = channel::<i64>();
    let link = link.clone();
    os::util::own_thread("clipboard history", move || {
        let (mut after, mut seen) = (0, std::collections::HashSet::new());
        while let Ok(t) = rx.recv() {
            after = after.max(t);
            // It takes Windows a moment to put it there.
            std::thread::sleep(Duration::from_millis(250));
            while let Ok(t) = rx.try_recv() {
                after = after.max(t);
            }
            let Some(v) = os::clipboard::history(after, &mut seen) else { continue };
            let Some(last) = v.last().map(|p| p.time) else { continue };
            let v = v.into_iter().filter_map(|p| Some((p.at(), copied(p.clip, || false)?))).map(|(at, c)| (c, at)).collect();
            link.send(Msg::Past(v, last));
        }
    });
    tx
}
/// The longer side of a picture that is looked at closely.
pub const BIG: u32 = 720;
/// Save a picture that was copied. It gets a name that says something wherever it is dragged to, in a
/// folder of its own.
fn keep_picture(p: &Pixels, png: Option<&[u8]>, shot: bool) -> Option<Copied> {
    let dir = data_dir().join("stash");
    // The same picture gets the same name, so copying it twice keeps it once.
    let sum = p.bgra.as_chunks::<8>().0.iter().fold(p.w as u64 * 31 + p.h as u64, |h, c| (h.rotate_left(5) ^ u64::from_le_bytes(*c)).wrapping_mul(0x517c_c1b7_2722_0a95));
    let own = dir.join(format!("{sum:016x}"));
    // Versions before 0.4 had no folders.
    let old = own.with_extension("png");
    let there = || std::fs::read_dir(&own).ok()?.flatten().map(|e| e.path()).find(|p| p.extension().is_some_and(|e| e == "png"));
    let path = match Some(old).filter(|o| o.exists()).or_else(there) {
        Some(p) => p,
        None => {
            std::fs::create_dir_all(&own).ok()?;
            let what = if shot { tr("Screenshot") } else { tr("Picture") };
            let path = own.join(format!("{what} {}.png", date::stamp(os::util::local_now())));
            match png {
                Some(b) => styled_core::store::write_atomic(&path, b).ok()?,
                None => os::image::save_png(&path, p).ok()?,
            }
            path
        }
    };
    let k = (BIG as f32 / p.w.max(p.h) as f32).min(1.0);
    Some(Copied {
        picture: Some(Picture { w: p.w, h: p.h, bytes: path.metadata().map_or(0, |m| m.len()), shot }),
        small: shot.then(|| p.shrink((p.w as f32 * k) as u32, (p.h as f32 * k) as u32)),
        kind: StashKind::Image(path.to_string_lossy().into_owned()),
    })
}

/// Measures the computer when asked: `Some(true)` also lists what takes the most memory, `Some(false)` processor.
pub fn stats(link: &Link) -> Sender<Option<bool>> {
    let (tx, rx) = channel::<Option<bool>>();
    let link = link.clone();
    thread("stats", move || {
        let mut s = os::stats::Sampler::default();
        while let Ok(mut top) = rx.recv() {
            while let Ok(t) = rx.try_recv() {
                top = t;
            }
            let now = s.sample();
            link.send(Msg::Stats(now, top.map(|m| s.top(6, m))));
        }
    });
    tx
}

static APPS: AtomicU64 = AtomicU64::new(0);
pub fn apps(link: &Link) {
    let link = link.clone();
    let turn = APPS.fetch_add(1, SeqCst) + 1;
    thread("apps", move || {
        // Quick to read, so the bar does not wait for the list of apps to have its pins.
        link.send(Msg::Pins(os::apps::taskbar_pins()));
        let mut v = os::apps::installed();
        for g in os::apps::steam() {
            // Steam puts shortcuts of its own into the Start menu.
            if !v.iter().any(|a| a.name == g.name) {
                v.push(g);
            }
        }
        v.sort_by_key(|a| a.name.chars().flat_map(|c| styled_core::search::fold(c).to_lowercase()).collect::<String>());
        // A newer scan has started in the meantime.
        if APPS.load(SeqCst) == turn {
            link.send(Msg::Apps(v));
        }
    });
}
/// Remove an app, and tell when it is gone. An uninstaller asks questions and starts others to do the
/// work, so what counts is the list of Windows. After ten minutes nobody waits any more.
pub fn uninstall(link: &Link, a: os::apps::App) {
    let link = link.clone();
    thread("uninstall", move || {
        let there = || match &a.remove {
            Remove::Entry(e) => os::apps::listed(e),
            Remove::Steam(_) => os::apps::steam().iter().any(|g| g.id == a.id),
            _ => false,
        };
        let done = match os::apps::uninstall(&a.remove) {
            Ok(false) => return,
            Ok(true) => {
                let mut turns = 0;
                while there() {
                    turns += 1;
                    if turns > 300 {
                        return;
                    }
                    std::thread::sleep(Duration::from_secs(2));
                }
                Ok(())
            }
            Err(e) => Err(e),
        };
        link.send(Msg::Uninstalled(a.id, a.name, done));
    });
}
pub fn describe(link: &Link, exe: String) {
    let link = link.clone();
    thread("name", move || {
        let name = os::wins::describe(&exe);
        link.send(Msg::Name(exe, name));
    });
}
pub fn options(link: &Link) {
    let link = link.clone();
    thread("options", move || link.send(Msg::Options(os::options::all())));
}
pub fn recent(link: &Link) {
    let link = link.clone();
    thread("recent", move || link.send(Msg::Recent(os::apps::recent(6))));
}
pub fn wallpapers(link: &Link) {
    let link = link.clone();
    thread("wallpapers", move || link.send(Msg::Wallpapers(os::wallpaper::choices(60))));
}

static QUERY: AtomicU64 = AtomicU64::new(0);
pub fn files(link: &Link, query: String) {
    let link = link.clone();
    let turn = QUERY.fetch_add(1, SeqCst) + 1;
    thread("files", move || {
        const MAX: usize = 8;
        // Something else may be typed in the meantime.
        let current = || QUERY.load(SeqCst) == turn;
        let mut hits = os::files::search(&query, MAX).unwrap_or_default();
        if current() {
            link.send(Msg::Files(query.clone(), hits.clone()));
        }
        if hits.len() < MAX && current() {
            let more = os::files::elsewhere(&query, MAX - hits.len());
            if !more.is_empty() && current() {
                hits.extend(more);
                link.send(Msg::Files(query.clone(), hits.clone()));
            }
        }
        // Windows does not index every folder.
        if hits.len() < MAX && current() {
            os::files::walk(&query, MAX, &mut hits, &current, |v| link.send(Msg::Files(query.clone(), v.to_vec())));
        }
    });
}

pub fn weather(link: &Link, t: &Town) {
    let url = format!(
        "https://api.open-meteo.com/v1/forecast?latitude={:.3}&longitude={:.3}&current=temperature_2m,apparent_temperature,relative_humidity_2m,wind_speed_10m,weather_code,is_day&hourly=temperature_2m,weather_code,precipitation_probability&daily=weather_code,temperature_2m_max,temperature_2m_min,sunrise,sunset,uv_index_max&timezone=auto&forecast_days=7",
        t.lat, t.lon
    );
    let link = link.clone();
    thread("weather", move || link.send(Msg::Weather(os::web::get(&url).ok().and_then(|j| feeds::weather(&j)))));
}
/// Ask LRCLIB for the words of a song.
pub fn words(link: &Link, key: String, title: String, artist: String, length: f64) {
    use styled_core::isle::{words_in, words_url};
    let link = link.clone();
    thread("words", move || {
        let ask = |exact| os::web::get(&words_url(&title, &artist, length, exact)).ok().and_then(|j| words_in(&j, length));
        let found = ask(true).or_else(|| ask(false));
        link.send(Msg::Words(key, found));
    });
}
pub fn towns(link: &Link, name: &str) {
    let other = styled_core::i18n::other();
    let lang = if styled_core::i18n::polish() { "pl" } else { other.as_deref().map_or("en", |o| o.split('-').next().unwrap_or("en")) };
    let url = format!("https://geocoding-api.open-meteo.com/v1/search?count=6&language={lang}&name={}", styled_core::search::encode(name));
    let link = link.clone();
    thread("towns", move || link.send(Msg::Towns(os::web::get(&url).map(|j| feeds::towns(&j)).unwrap_or_default())));
}
/// Draw all emojis, once.
pub fn faces(link: &Link, px: u32) {
    let link = link.clone();
    thread("emojis", move || {
        let all = styled_core::emoji::faces();
        let _ = styled_compose::faces::draw(&all, px, |from, sheet| {
            let v = all[from..].iter().zip(sheet).map(|(t, bgra)| (*t, Pixels { w: px, h: px, bgra })).collect();
            link.send(Msg::Faces(px, v));
            true
        });
    });
}
pub fn gifs(link: &Link, key: &str, ask: (String, usize)) {
    let (url, link) = (feeds::gifs_url(key, &ask.0, ask.1), link.clone());
    thread("gifs", move || {
        let r = os::web::get(&url).map(|j| feeds::gifs(&j)).map_err(|e| os::web::answer(&e));
        link.send(Msg::Gifs(ask, r));
    });
}
/// Programs take a GIF as a file. The last ones stay, since a program may read them later.
pub fn gif(link: &Link, g: feeds::Gif) {
    const KEEP: usize = 20;
    let link = link.clone();
    thread("gif", move || {
        let dir = data_dir().join("gifs");
        let path = dir.join(format!("{}.gif", g.id));
        let here = std::fs::create_dir_all(&dir).is_ok() && (path.is_file() || os::web::fetch(&g.file, 12 << 20, |_| {}).is_ok_and(|b| b.starts_with(b"GIF8") && std::fs::write(&path, b).is_ok()));
        link.send(Msg::GifHere(g.id, here.then(|| path.to_string_lossy().into_owned())));
        let files = std::fs::read_dir(&dir).into_iter().flatten().flatten().map(|f| f.path()).filter(|p| p.extension().is_some_and(|e| e == "gif"));
        let mut files: Vec<_> = files.filter_map(|p| Some((p.metadata().ok()?.modified().ok()?, p))).collect();
        files.sort();
        files.iter().rev().skip(KEEP).filter(|f| f.1 != path).for_each(|f| {
            let _ = std::fs::remove_file(&f.1);
        });
    });
}
/// Calendars from last year to next year; a calendar that cannot be fetched keeps its last copy.
pub fn calendars(link: &Link, urls: Vec<String>) {
    let link = link.clone();
    thread("calendars", move || {
        let today = Date::of(os::util::local_now());
        let dir = data_dir().join("calendars");
        let _ = std::fs::create_dir_all(&dir);
        let mut all = vec![];
        for u in &urls {
            let copy = dir.join(format!("{:016x}.ics", hash(u)));
            let text = match os::web::get(u) {
                Ok(t) if t.contains("BEGIN:VCALENDAR") => {
                    let _ = styled_core::store::write_atomic(&copy, t.as_bytes());
                    t
                }
                _ => std::fs::read_to_string(&copy).unwrap_or_default(),
            };
            all.extend(ics::events(&text, today.add(-60), today.add(370), &to_local));
        }
        all.sort_by_key(|e| e.start);
        link.send(Msg::Events(all));
    });
}
fn hash(s: &str) -> u64 {
    s.bytes().fold(0xcbf2_9ce4_8422_2325, |h, b| (h ^ b as u64).wrapping_mul(0x100_0000_01b3))
}
pub fn github(link: &Link, user: &str) {
    if user.is_empty() || !user.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') {
        return;
    }
    let url = format!("https://github.com/users/{user}/contributions");
    let link = link.clone();
    thread("github", move || {
        if let Ok(t) = os::web::get(&url) {
            link.send(Msg::Github(feeds::contributions(&t)));
        }
    });
}

/// Where the status line command leaves what Claude Code told it.
pub fn claude_file() -> PathBuf {
    data_dir().join("claude.json")
}
fn written(p: &std::path::Path) -> Option<i64> {
    Some(p.metadata().ok()?.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok()?.as_secs() as i64)
}
/// What the search for limits came upon.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Found {
    /// Accounts T3 Code knows; `None` when it is not on this PC.
    pub t3: Option<usize>,
    /// Accounts in each source of one's own.
    pub own: Vec<usize>,
    pub claude: Access,
    pub codex: Access,
    pub antigravity: Access,
}

/// Where T3 Code keeps the state of its providers, one file for each.
fn t3_files() -> Option<Vec<PathBuf>> {
    let dir = std::fs::read_dir(os::agents::root()?.join("caches")).ok()?;
    let mut v: Vec<_> = dir.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == "json")).collect();
    v.sort();
    Some(v)
}
pub fn agents(link: &Link) {
    let link = link.clone();
    thread("agents", move || {
        let rows = os::agents::root().and_then(|r| os::agents::read(&r));
        link.send(Msg::Agents(rows.map(|r| styled_core::agents::agents(&r))));
    });
}
/// Reads the limits the tools left on this computer, and whatever else the settings name. Accounts are asked again when
/// their last answer is older than ge.
pub fn limits(link: &Link, cfg: &styled_core::config::Ai, age: Duration, seen: bool) {
    let (link, cfg) = (link.clone(), cfg.clone());
    thread("limits", move || {
        let (mut all, mut found) = (vec![], Found::default());
        if cfg.claude {
            let f = claude_file();
            all.extend(std::fs::read_to_string(&f).ok().and_then(|t| usage::claude(&t, written(&f)?)));
            let (access, plan) = accounts::read(Maker::Claude, age);
            found.claude = access;
            all.extend(plan);
        }
        if cfg.codex {
            all.extend(codex());
            let (access, plan) = accounts::read(Maker::Codex, age);
            found.codex = access;
            all.extend(plan);
        }
        if cfg.antigravity {
            // Never in the background: see there.
            let (access, plan) = if seen { accounts::read(Maker::Antigravity, Duration::from_secs(290)) } else { accounts::last(Maker::Antigravity) };
            found.antigravity = access;
            all.extend(plan);
            all.push(usage::waiting_for("Antigravity"));
        }
        // Whoever wants to connect one has to know what is missing for it.
        for (on, m, access) in [(cfg.claude, Maker::Claude, &mut found.claude), (cfg.codex, Maker::Codex, &mut found.codex), (cfg.antigravity, Maker::Antigravity, &mut found.antigravity)] {
            if accounts::coming(m) {
                *access = Access::Coming;
            } else if !on && !accounts::here(m) || *access == Access::Unknown && !accounts::here(m) {
                *access = Access::Missing;
            }
        }
        let files = t3_files();
        let mut t3: Vec<Plan> = files.iter().flatten().filter_map(|f| usage::t3(&std::fs::read_to_string(f).ok()?)).collect();
        // It reads all accounts together, so one that stayed behind was removed there.
        let newest = t3.iter().map(|p| p.seen).max().unwrap_or(0);
        t3.retain(|p| p.seen > newest - 86400);
        found.t3 = files.map(|_| t3.len());
        if cfg.t3 {
            all.extend(t3);
        }
        for s in &cfg.sources {
            let own = match s.starts_with("https://") {
                true => usage::own(&fetched(s), s, os::util::now()),
                false => std::fs::read_to_string(s).map(|t| usage::own(&t, s, written(s.as_ref()).unwrap_or(0))).unwrap_or_default(),
            };
            found.own.push(own.len());
            all.extend(own);
        }
        if cfg.claude {
            all.push(usage::waiting());
        }
        all = usage::merge(all);
        // Claude and Codex first, accounts of one service together.
        let maker: Vec<String> = all.iter().map(|p| p.maker.clone()).collect();
        all.sort_by_key(|p| match p.id.as_str() {
            "claude" => 0,
            "codex" => 1,
            "antigravity" => 2,
            _ => 3 + maker.iter().position(|m| *m == p.maker).unwrap_or(0),
        });
        link.send(Msg::Limits(all, found));
    });
}
/// A page, asked for at most every five minutes.
fn fetched(url: &str) -> String {
    static KEPT: Mutex<Vec<(String, Instant, String)>> = Mutex::new(vec![]);
    let mut kept = KEPT.lock().unwrap();
    if let Some(k) = kept.iter().find(|k| k.0 == url && k.1.elapsed().as_secs() < 290) {
        return k.2.clone();
    }
    let text = os::web::get(url).unwrap_or_default();
    kept.retain(|k| k.0 != url);
    kept.push((url.into(), Instant::now(), text.clone()));
    text
}
fn codex() -> Option<Plan> {
    use std::io::{Read, Seek, SeekFrom};
    let root = PathBuf::from(std::env::var_os("USERPROFILE")?).join(r".codex\sessions");
    // Year, month, day: the newest folders are the last ones by name.
    let newest = |p: &PathBuf| {
        let mut v: Vec<PathBuf> = std::fs::read_dir(p).into_iter().flatten().flatten().map(|e| e.path()).collect();
        v.sort();
        v.reverse();
        v
    };
    let days = newest(&root).into_iter().take(2).flat_map(|y| newest(&y).into_iter().take(2)).flat_map(|m| newest(&m).into_iter().take(4));
    let mut files: Vec<_> = days.take(6).flat_map(|d| newest(&d)).filter_map(|f| Some((written(&f)?, f))).collect();
    files.sort_by_key(|f| std::cmp::Reverse(f.0));
    files.iter().take(5).find_map(|(at, f)| {
        // The limits are repeated all the time, so the end of the file is enough.
        let mut f = std::fs::File::open(f).ok()?;
        let len = f.metadata().ok()?.len();
        f.seek(SeekFrom::Start(len.saturating_sub(512 << 10))).ok()?;
        let mut b = vec![];
        f.read_to_end(&mut b).ok()?;
        usage::codex(&String::from_utf8_lossy(&b), *at)
    })
}

/// The colour of a picture on average.
pub fn mean(p: &Pixels) -> Color {
    let mut s = [0u64; 3];
    for c in p.bgra.chunks_exact(4) {
        (0..3).for_each(|i| s[i] += c[i] as u64);
    }
    let v = s.map(|v| v as f32 / 255.0 / (p.bgra.len() / 4).max(1) as f32);
    Color { r: v[2], g: v[1], b: v[0], a: 1.0 }
}
/// Whether shadows would look different on it.
pub fn other_ground(a: Option<Color>, b: Color) -> bool {
    a.is_none_or(|a| (a.r - b.r).abs().max((a.g - b.g).abs()).max((a.b - b.b).abs()) > 0.03)
}

/// `screens`: the ones that need a blurred picture, as id, x, y, width, height. `own`: the one of ours that is seen.
pub fn wallpaper(link: &Link, main: (i32, i32), screens: Vec<(isize, i32, i32, i32, i32)>, own: Option<String>) {
    let link = link.clone();
    thread("wallpaper", move || {
        let at = |x, y| own.clone().map_or_else(|| os::wallpaper::current(x, y), os::wallpaper::Picture::File);
        let small = os::wallpaper::pixels(&at(main.0, main.1), 320, 180);
        let accent = styled_core::color::accent(&small.rgba());
        let blurred = screens
            .into_iter()
            .map(|(id, x, y, w, h)| {
                let mut p = os::wallpaper::pixels(&at(x + w / 2, y + h / 2), (w / 8).max(1) as u32, (h / 8).max(1) as u32);
                p.blur(9);
                (id, p)
            })
            .collect();
        link.send(Msg::Wallpaper(small, accent, blurred));
    });
}

/// Let the user choose a sound for notifications.
pub fn choose_sound(link: &Link) {
    let link = link.clone();
    thread("sound", move || {
        if let Some(p) = crate::pick::sound() {
            link.send(Msg::ChosenSound(p));
        }
    });
}
/// Let the user choose a picture for an app.
pub fn choose_icon(link: &Link, id: String) {
    let link = link.clone();
    thread("icon", move || {
        if let Some(p) = crate::pick::file() {
            link.send(Msg::ChosenIcon(id, p));
        }
    });
}
