//! Everything the interface can show, and everything it can ask for.
use styled_compose::Bitmap;
use styled_core::agents::{Agent, Phase};
use styled_core::color::{Color, Palette};
use styled_core::config::{Agents, AppsOn, Config, Island};
use styled_core::date::Date;
use styled_core::edit::TextBox;
use styled_core::feeds::{Town, Weather};
use styled_core::ics::Event;
use styled_core::keys::Shortcut;
use styled_core::release::{Release, Version};
use styled_core::stash::{Sort, Stash};
use styled_core::store::{OwnEvent, ScreenTime, Todo};
use styled_core::tasks::Task;
use crate::accounts::Maker;
use styled_core::usage::Plan;
use styled_platform as os;
use styled_platform::image::Pixels;
use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// Something that can be shown in a piece of glass.
#[derive(Clone, Debug, PartialEq)]
pub enum What {
    Island(Island),
    Home,
    Start,
    /// Only the search, in the middle of the screen.
    Spot,
    Code,
    /// What was copied, to choose from.
    Clips,
    /// A line to be started.
    Run,
    /// The screenshot that was just taken.
    Shot,
    /// A new version, and what is new in it.
    Update,
    Switcher,
    /// The file explorer, what can be done with the chosen files, and a closer look at one.
    Files,
    FileBar,
    /// Files on their way.
    Going,
    FileLook,
    /// The properties of files.
    Props,
    Quick(Quick),
    Widget(Island),
    /// A widget on the desktop.
    Card(styled_core::config::Gadget, styled_core::config::Extent),
    Weather,
    /// What is in a folder on the bar.
    Folder(String),
    /// The windows of one app.
    Windows(String),
    /// One of them, taken from there by the pointer.
    Carried(isize),
    Menu(Menu),
    Tip(String),
    /// How loud it is now, for a moment after that changed.
    Volume,
    /// The pill at the top of the screen.
    Dynamic,
    /// The second bar.
    TopBar,
    /// The layouts for a window that is being dragged.
    Zones,
    Settings(Page),
    Welcome(u8),
}

impl What {
    /// Has the field that finds apps and files.
    pub fn searches(&self) -> bool {
        matches!(self, What::Start | What::Spot)
    }
}

/// Stands for the notifications where the volume of an app is shown.
pub const BELL: &str = "bell:";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Quick {
    Main,
    Tray,
    Wifi,
    Bluetooth,
    Sound,
    Power,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Menu {
    App(String),
    /// Of a folder on the bar.
    Folder(String),
    StartApp(String),
    /// Asks first: many uninstallers do not.
    Uninstall(String),
    File(String),
    Bar,
    /// Of the icon of Styled: the ways into Windows.
    Start,
    /// Of the mark on the second bar.
    Mark,
    Power,
    Stash(u64),
    /// Of the bell.
    Notes,
    /// Of a widget on the desktop, by its number.
    Card(u32),
    /// A program that may have nothing but its icon in the notification area.
    Tray(Option<u32>, String),
    /// Of the desktop, with the number of the click.
    Desk(u32),
    /// What is behind one of its entries: the click, the part, and the part to go back to.
    DeskPart(u32, u32, Option<u32>),
}

/// Stands for the menu with sleep and shut down among the numbers of parts.
pub const PART_POWER: u32 = u32::MAX;

/// The menu Windows has for the desktop, as it was at the last right click.
#[derive(Default)]
pub struct Desk {
    pub number: u32,
    pub click: os::context::Click,
    /// How often it was asked for in vain.
    pub tries: usize,
    /// Part 0 is the menu itself.
    pub parts: std::collections::HashMap<u32, Vec<(os::context::Entry, Option<Rc<Bitmap>>)>>,
    /// The part that is open next to it.
    pub open: Option<u32>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    General,
    Look,
    Wall,
    Cursor,
    Mate,
    Bar,
    Top,
    Isle,
    Home,
    Widgets,
    Windows,
    Search,
    Alerts,
    Keys,
    Speech,
    Ai,
    Feeds,
    Privacy,
    About,
}
impl Page {
    pub const ALL: [Page; 19] = [Page::General, Page::Look, Page::Wall, Page::Cursor, Page::Mate, Page::Bar, Page::Top, Page::Isle, Page::Home, Page::Widgets, Page::Windows, Page::Search, Page::Alerts, Page::Keys, Page::Speech, Page::Ai, Page::Feeds, Page::Privacy, Page::About];
}

/// A window that is dragged is over the layouts.
#[derive(Clone, Debug, PartialEq)]
pub struct Zone {
    pub monitor: isize,
    /// The layout and its part under the pointer, and where that would take the window.
    pub at: Option<(usize, usize)>,
    pub to: Option<styled_platform::wins::Landing>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Field {
    Search,
    Todo,
    /// What a set of windows is to be called.
    Layout,
    /// The name of a folder on the bar.
    Folder(u32),
    /// What a setup is to be called.
    Setup,
    Agenda,
    Timer,
    WifiPassword,
    Town,
    Github,
    Calendar,
    /// A file or address with limits.
    Limits,
    Name,
    Font,
    /// The code of a colour.
    Colour(Dye),
    Filter,
    /// The search in what was copied.
    Clips,
    /// What is to be started.
    Run,
    /// The key for GIPHY.
    Giphy,
    /// The search in the settings.
    Setting,
    /// The key for Gemini.
    Gemini,
    /// The search in the languages.
    Tongue,
    /// The search in the file explorer, the path, and the new name of a file.
    Files,
    FilePath,
    FileName,
    /// What can be written in the window with the properties.
    PropName,
    PropTarget,
    PropArgs,
    PropIn,
    PropNote,
    PropUrl,
    /// Not written, but pressed.
    PropKey,
}

impl Field {
    /// Nobody else is to read it.
    pub fn secret(self) -> bool {
        matches!(self, Field::WifiPassword | Field::Gemini)
    }
}

/// What the file explorer and the window with the properties can do.
#[derive(Clone, Debug, PartialEq)]
pub enum FileAct {
    Go(String),
    Back,
    /// So many steps through where one has been.
    Step(isize),
    Up,
    Minimize,
    Maximize,
    List(bool),
    /// How the files are shown: the menu for it.
    Looks,
    /// Hidden files are shown, or no longer.
    Secret,
    Sort(os::folder::Sort),
    Path,
    Clear,
    Choose(usize),
    /// Open this one at once.
    Open,
    /// A closer look, or no longer.
    Look,
    NewFolder,
    Copy,
    Move,
    Rename,
    Delete,
    Restore,
    /// Yes, for good.
    Sure,
    NotSure,
    /// The Recycle Bin.
    Empty,
    Props,
    Tab(crate::views::props::Tab),
    ReadOnly,
    Hidden,
    Archive,
    Index,
    Pack,
    /// The shortcut starts as administrator.
    Admin,
    Comp(Comp),
    /// One of the pages Windows has for this.
    Page(&'static str),
    Unblock,
    Window(i32),
    Icon,
    Program,
    Find,
    /// The window Windows has for this.
    More,
    Ok,
    Cancel,
    Apply,
    /// Files on their way wait, or go on.
    Pause,
    /// What is to become of what is there already, or an end to it.
    Say(styled_platform::going::Answer),
    /// Show the speed as well, or not.
    Unfold,
}

/// How Windows is to run a program.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Comp {
    Admin,
    Restart,
    Full,
    Small,
    Mode(&'static str),
    Colours(u8),
    Scale(u8),
}

#[derive(Clone, Debug, PartialEq)]
pub enum Slide {
    /// Of what is around the icons of the apps.
    Mark(styled_core::config::MarkSize),
    Volume,
    TopHeight,
    TopWidth,
    TopGap,
    Brightness(isize),
    App(String),
    Seek,
    Tint,
    Corners,
    VolumeCorners,
    IslandCorners,
    CursorSize,
    MateSize,
    /// How loud the sounds for notifications are.
    Ring,
    BarX,
    BarY,
    IsleX,
    IsleY,
    IsleSize,
    IsleWidth,
    IsleHeight,
    IconSize,
    /// Hue, saturation or brightness of a colour.
    Hue(Dye, usize),
}

/// What any colour can be chosen for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Dye {
    Bell,
    Icon,
    /// One ring of the computer on the desktop.
    Processor,
    Memory,
    Disk,
    Network,
}
impl Dye {
    pub const RINGS: [Dye; 4] = [Dye::Processor, Dye::Memory, Dye::Disk, Dye::Network];
    pub const COUNT: usize = 6;
    pub fn ring(self) -> Option<usize> {
        Dye::RINGS.iter().position(|d| *d == self)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Session {
    Lock,
    Sleep,
    SignOut,
    Restart,
    ShutDown,
}

/// A change to the settings.
pub type Change = Rc<dyn Fn(&mut Config)>;

/// What the Run window shows besides its line.
#[derive(Default)]
pub struct RunBox {
    /// What was typed before, the newest first, whether that is shown, and which one is chosen.
    pub list: Vec<String>,
    pub open: bool,
    pub at: Option<usize>,
    pub failed: String,
}
/// What happens when something is clicked.
#[derive(Clone)]
pub enum Act {
    None,
    Files(FileAct),
    /// Start what was typed, show what was typed before, take one of those, look for a file.
    RunGo,
    RunList,
    RunPick(usize),
    RunBrowse,
    /// Speak, and have it typed in English; or stop that.
    Dictate,
    ForgetKey,
    /// Shows the languages to speak in, or puts them away.
    Languages,
    /// By its code; empty to have it found out.
    Language(&'static str),
    /// The same for the interface itself.
    Open(What),
    Toggle(What),
    Close,
    /// The buttons at the top of the settings: away to the bar, and as large as the screen or back.
    Shrink,
    Enlarge,
    App(String),
    Windows(String),
    Launch(String),
    Admin(String),
    NewWindow(String),
    Pin(String),
    Unpin(String),
    /// Out of its folder on the bar; and a folder that is not wanted any more.
    TakeOut(String),
    Unfold(String),
    StartPin(String, bool),
    Uninstall(String),
    HideApp(String),
    ChooseIcon(String),
    ResetIcon(String),
    CloseApp(String),
    EndTask(String),
    EndProcess(u32),
    /// The terminal, or PowerShell where there is none; true for as administrator.
    Terminal(bool),
    /// An entry of the desktop's menu, or the menu behind one.
    Desk(u32),
    DeskMore(u32, Option<u32>),
    Window(isize),
    CloseWindow(isize),
    /// Keep the windows as they are now, or open those that were kept under this name.
    KeepSet,
    OpenSet(String),
    Media(os::media::Cmd),
    /// Everything out of the way, or back again.
    ShowDesktop,
    /// Windows asks first.
    EmptyBin,
    /// The computer does not go to sleep, and neither do the screens; or as usual again.
    Awake(bool),
    /// A page of the open island.
    Leaf(Leaf),
    /// Mute the microphone for every program, or not any more.
    Mic,
    Timer(i64),
    Focus,
    TimerPause,
    TimerStop,
    /// Open the dynamic island, or close it.
    Isle,
    /// Take the bar and the dynamic island with the pointer, or leave them where they are.
    Moving,
    /// Copy it and put it where the user was writing.
    Paste(u64),
    StashCopy(u64),
    /// Put it where the user is writing.
    Emoji(&'static str),
    Gif(String),
    ForgetGiphy,
    StashPin(u64),
    StashDelete(u64),
    StashClear,
    Sort(Sort),
    /// Draw on a picture.
    Edit(String),
    TodoDone(usize),
    TodoDelete(usize),
    NoteOpen(u32),
    /// End the call that is on, and silence the microphone in it.
    HangUp,
    Hush,
    /// Show a thread of T3 Code.
    Agent(String),
    NoteDismiss(u32),
    /// A closer look at the screenshot that was just taken.
    ShotLook,
    /// This is how notifications sound from now on.
    Tune(&'static str),
    /// This ring of the computer gets the colour.
    PickRing(usize),
    ChooseSound,
    ChooseWall,
    /// The animations of Windows itself.
    WindowsMoves(bool),
    /// This corner of the screen is chosen in the settings.
    PickCorner(usize),
    /// Another picture for the widget, the next one, and a picture that is not wanted any more.
    AddPhoto,
    NextPhoto,
    /// Put on one of our setups, or one of the user; keep how it is now.
    ReadySetup(usize),
    Setup(String),
    KeepSetup,
    /// The code of the look, with the picture on the desktop or without it.
    LookCopy(bool),
    LookPaste,
    LookBack,
    NotesClear,
    CopyCode,
    Day(Date),
    Month,
    EventDelete(usize),
    Field(Field),
    Submit(Field),
    Slide(Slide),
    Result(usize),
    /// Only results of this kind, or all of them again.
    Part(Part),
    Session(Session),
    Wifi(bool),
    Bluetooth(bool),
    Connect(String, bool),
    Disconnect,
    Output(String),
    Mixer,
    Mute,
    MuteApp(String, bool),
    Mode(os::power::Mode),
    Plan(u128),
    Tray(usize),
    TrayMenu(usize),
    Wallpaper(String),
    ScreenDay(i64),
    Url(String),
    /// A single setting of Windows.
    Setting(styled_core::options::Way),
    Reveal(String),
    Copy(String),
    Town(Town),
    Set(Change),
    /// Wait for the keys this is to have, or stop waiting.
    Choose(Shortcut),
    Autostart(bool),
    /// Show the limits of an account, or sign in to it first.
    UseAccount(Maker),
    InstallAi(Maker),
    /// Ask for a new version now.
    LookForUpdate,
    Update,
    ColorPicker,
    /// Put this program among the user's programs, or take it away from there.
    SetUp(bool),
    Quit,
    RestartExplorer,
}

#[derive(Clone, Debug, PartialEq)]
pub enum IconRef {
    Glyph(char),
    App(String),
    File(String),
}

#[derive(Clone)]
pub struct Hit {
    pub title: String,
    pub sub: String,
    pub icon: IconRef,
    pub act: Act,
    pub kind: &'static str,
    /// Further things to do: glyph, name, action.
    pub more: Vec<(char, &'static str, Act)>,
    pub score: i32,
}
impl Hit {
    pub fn part(&self) -> Part {
        match &self.act {
            Act::Launch(_) => Part::Apps,
            Act::Setting(_) => Part::Settings,
            Act::Window(_) => Part::Windows,
            Act::Paste(_) => Part::Clips,
            _ if matches!(self.icon, IconRef::File(_)) => Part::Files,
            Act::Url(u) if u.starts_with("ms-settings:") || u.starts_with("windowsdefender:") => Part::Settings,
            Act::Url(u) if u.starts_with("http") => Part::Web,
            _ => Part::Commands,
        }
    }
}
/// What kinds of things a search finds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    Apps,
    Windows,
    Settings,
    Files,
    Commands,
    /// What was copied.
    Clips,
    Web,
}
impl Part {
    pub const ALL: [Part; 7] = [Part::Apps, Part::Windows, Part::Settings, Part::Files, Part::Commands, Part::Clips, Part::Web];
}

#[derive(Clone, Debug)]
pub struct Timer {
    pub total: i64,
    pub ends: Instant,
    pub paused: Option<Duration>,
    pub focus: bool,
}
impl Timer {
    pub fn left(&self) -> Duration {
        self.paused.unwrap_or_else(|| self.ends.saturating_duration_since(Instant::now()))
    }
}

/// Something the pill says for a few seconds.
#[derive(Clone, Debug)]
pub struct Toast {
    pub note: os::notify::Note,
    pub until: Instant,
    /// Where a click leads.
    pub to: To,
}
#[derive(Clone, Debug, PartialEq)]
pub enum To {
    /// Whoever sent it.
    Sender,
    /// A thread of T3 Code.
    Thread(String),
    Update,
    /// The screenshot that was just taken.
    Shot,
}

/// What is known about new versions.
#[derive(Clone, Debug, Default)]
pub struct Update {
    /// The newest one, which may be the one that is running.
    pub release: Option<Release>,
    pub stage: Stage,
    /// When GitHub answered last, in local time.
    pub looked: Option<i64>,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Stage {
    #[default]
    Rest,
    Looking,
    Fetching(f32),
    /// In place; this copy is about to end.
    Ready,
    Failed(String),
}
impl Update {
    /// A version newer than this one.
    pub fn newer(&self) -> Option<&Release> {
        self.release.as_ref().filter(|r| r.version > Version::own())
    }
    pub fn busy(&self) -> bool {
        matches!(self.stage, Stage::Fetching(_) | Stage::Ready)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Code {
    pub digits: String,
    pub from: String,
    pub copied: bool,
    pub until: Instant,
}

/// A screenshot the pill has on offer.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shot {
    pub id: u64,
    pub until: Instant,
    /// Its picture is still on the way there.
    pub away: bool,
}

/// What the pill is showing while closed; the first that applies.
#[derive(Clone, Debug, PartialEq)]
pub enum Pill {
    /// Agents that wait or work, when there is nothing else to tell.
    Agents,
    Toast,
    Shot,
    Code,
    Timer,
    Media,
    Next(usize),
    Idle,
}

/// What the dynamic island shows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Isle {
    pub open: bool,
    pub music: bool,
    pub timer: bool,
    /// A notification: small it is all there is, open it is among the rest.
    pub note: bool,
    /// Somebody is calling.
    pub call: bool,
    /// How many more players are listed.
    pub others: usize,
    /// A short word about something, which is all there is.
    pub flash: bool,
    /// Something uses the microphone or the camera.
    pub signs: bool,
    /// Something is being downloaded.
    pub load: bool,
    /// Somebody speaks to have it typed. Then that is all there is.
    pub speech: bool,
}

/// What the island says for a moment, when there is nothing more important.
#[derive(Clone, Debug, PartialEq)]
pub enum Flash {
    /// Plugged in or not, or getting empty.
    Battery(os::power::Battery),
    Came(os::coming::Came),
    /// Caps Lock, or else Num Lock.
    Lock(bool, bool),
    Quiet(bool),
    /// Whether it is muted; `None` if there is none.
    Mic(Option<bool>),
    Copied(String),
    /// The path of what was downloaded.
    Loaded(String),
}

/// The pages of the open island.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Leaf {
    /// What goes on.
    #[default]
    Main,
    Weather,
    Computer,
    Devices,
    Clips,
    Downloads,
    Calendar,
}

pub struct State {
    /// What the file explorer shows.
    pub files: crate::views::files::Files,
    pub sheet: crate::views::props::Sheet,
    pub going: crate::views::going::Show,
    pub cfg: Config,
    pub desk: Desk,
    pub look: os::util::SystemLook,
    pub pal: Palette,
    /// Taken from the wallpaper.
    pub accent: Color,
    /// Local time in seconds.
    pub now: i64,
    pub user: String,

    pub apps: Vec<os::apps::App>,
    /// The single settings of Windows.
    pub options: Vec<styled_core::options::Setting>,
    pub wins: Vec<os::wins::Win>,
    /// Window → app id.
    pub owner: HashMap<isize, String>,
    pub names: HashMap<String, String>,
    pub active: isize,
    pub attention: HashSet<isize>,
    pub tasks: Vec<Task>,
    pub order: Vec<String>,
    pub taskbar_pins: Vec<String>,
    /// The same pins as Windows keeps them.
    pub shortcuts: Vec<styled_core::tasks::Shortcut>,
    pub icons: RefCell<HashMap<String, Option<Rc<Bitmap>>>>,
    pub wanted: RefCell<HashSet<String>>,

    pub track: Option<os::media::Track>,
    pub run: RunBox,
    pub players: Vec<os::media::Player>,
    pub cover: Option<(Arc<Pixels>, Rc<Bitmap>, Option<Color>)>,
    pub sound: os::audio::Sound,
    pub mixer: bool,
    pub net: os::net::Net,
    pub battery: Option<os::power::Battery>,
    pub screens: Vec<os::power::Screen>,
    pub mode: Option<os::power::Mode>,
    pub plans: Vec<os::power::Plan>,
    pub in_use: os::privacy::InUse,
    /// Whether the microphone is muted for every program; `None` without one.
    pub mic: Option<bool>,
    pub flash: Option<(Flash, Instant)>,
    pub leaf: Leaf,
    pub loads: Vec<styled_core::isle::Fetch>,
    /// Where the last downloads are, the newest first.
    pub loaded: Vec<String>,
    /// The words of the song, and of which one they were asked for.
    pub words: Option<styled_core::isle::Words>,
    pub words_for: String,
    /// The timer that runs is a break, and how many times of focus there were.
    pub pause: bool,
    pub round: u8,

    pub stats: os::stats::Stats,
    pub cpu: VecDeque<f32>,
    pub traffic: VecDeque<(f32, f32)>,
    pub top: Vec<os::stats::Process>,

    pub notes: Vec<os::notify::Note>,
    pub notes_denied: bool,
    pub toast: Option<Toast>,
    /// Who is calling right now.
    pub call: Option<os::notify::Note>,
    /// The window it rings in, when there is no notification of it.
    pub ringing: Option<isize>,
    /// The layouts are offered on this screen.
    pub zone: Option<Zone>,
    /// It has been answered; `call` says who it is.
    pub talk: Option<os::calls::Talk>,
    /// The call that was opened from here, so its ringing is over for us.
    pub answered: Option<isize>,
    /// The threads of T3 Code, once they are known.
    pub agents: Option<Vec<Agent>>,
    pub code: Option<Code>,
    pub shot: Option<Shot>,
    /// The window with the settings is as large as the screen.
    pub maxed: bool,
    pub volume_until: Option<Instant>,
    /// The bar and the dynamic island are being arranged with the pointer.
    pub moving: bool,
    /// There is a look of one's own to go back to.
    pub look_before: bool,
    /// The shortcut whose new keys are waited for, and what was wrong with those pressed last.
    pub choosing: Option<Shortcut>,
    pub refused: Option<(Shortcut, String)>,
    /// The dynamic island has been opened.
    pub isle_open: bool,
    /// Something is full screen where the island is.
    pub isle_full: bool,
    /// A maximised window is, and the dynamic island makes way for it.
    pub isle_under: bool,
    /// The top bar of the main screen has not made way for anything.
    pub top_here: bool,
    /// Frames a second of the game that runs, the newest last.
    pub fps: Vec<f32>,
    /// Whose volume that is; `None` for that of the computer.
    pub volume_of: Option<os::audio::Heard>,
    pub tray: Vec<os::tray::Icon>,

    pub weather: Option<Weather>,
    pub towns: Vec<Town>,
    pub events: Vec<Event>,
    pub own: Vec<OwnEvent>,
    pub todos: Vec<Todo>,
    pub stash: Stash,
    pub screen: ScreenTime,
    pub accounts: Vec<Plan>,
    pub found: crate::jobs::Found,
    pub speech: crate::dictate::Speech,
    pub tongue: crate::tongue::Tongue,
    pub github: Vec<(Date, u8, u32)>,
    pub update: Update,
    pub wallpaper: Option<Rc<Bitmap>>,
    /// Its colour on average, once it is known.
    pub ground: Option<Color>,
    /// The colour of what is right behind the dynamic island, while that is not the wallpaper.
    pub beneath: Option<Color>,
    /// The shadow as it is before anything is known of what it falls on.
    pub plain_shadow: Color,
    pub wallpapers: Vec<String>,
    pub recent: Vec<(String, String)>,
    pub timer: Option<Timer>,

    // The interface itself.
    pub day: Date,
    pub month: bool,
    /// How do not disturb is in Windows, or was last asked to be. `None` if Windows does not say; then ours stands alone.
    pub windows_quiet: Option<bool>,
    /// Where the colour pickers are. A grey or black colour would not remember its hue.
    pub hsv: [[f32; 3]; Dye::COUNT],
    /// Which ring of the computer gets a colour in the settings.
    pub ring: usize,
    /// The icon on the bar that would become a folder if the one in the hand were let go now.
    pub into: Option<String>,
    /// The corner of the screen that is chosen in the settings.
    pub corner: usize,
    /// Which picture the widget shows, counted on for ever.
    pub photo: usize,
    pub drafts: BTreeMap<Field, TextBox>,
    pub field: Option<Field>,
    pub results: Vec<Hit>,
    /// The only kind of them that is shown.
    pub part: Option<Part>,
    /// What the list of copied things shows, and which part of them.
    pub clips: Vec<u64>,
    /// The emojis on offer, and those used last.
    pub emoji: Vec<styled_core::emoji::Group>,
    pub emoji_used: Vec<String>,
    /// Emojis that were drawn already, and how large.
    pub faces: HashMap<&'static str, Rc<Bitmap>>,
    pub faces_px: u32,
    /// What GIPHY has, for which words, and what it answered instead.
    pub gifs: Vec<styled_core::feeds::Gif>,
    pub gifs_for: Option<String>,
    pub gifs_error: Option<u32>,
    /// How many to skip for the next ones, if there are more.
    pub gifs_more: Option<usize>,
    /// The selection in the clipboard panel was moved with the keyboard. Only then does it need a frame:
    /// under the pointer things light up.
    pub by_key: bool,
    /// What was asked last and is not answered yet.
    pub gifs_asked: Option<(String, usize)>,
    /// This one is on its way.
    pub gif_busy: Option<String>,
    pub sort: Sort,
    /// Which of them, in search, in that list and in the switcher.
    pub selected: usize,
    pub screen_day: i64,
    pub wifi_ask: Option<String>,
    pub switch: Vec<isize>,
    pub monitor: isize,
    /// The main one of the screens with a bar.
    pub main: isize,
    pub autostart: bool,
    /// Whether there is a copy among the user's programs.
    pub installed: bool,
}

impl State {
    /// So many seconds are remembered.
    pub const FRAMES: usize = 24;
    /// What the game showed in the last second. After three without any there is no number.
    pub fn add_frames(&mut self, n: f32) {
        self.fps.push(n);
        if self.fps.iter().rev().take(3).all(|f| *f == 0.0) && (self.fps.len() < 2 || self.fps.len() >= 3) {
            self.fps.clear();
        }
        let over = self.fps.len().saturating_sub(Self::FRAMES);
        self.fps.drain(..over);
    }
    /// Whether the computer is kept from sleeping. That was asked for since it was started, or it is over.
    pub fn awake(&self) -> bool {
        self.cfg.general.awake != 0 && os::awake::same(self.cfg.general.awake, os::awake::started())
    }
    /// The results that are shown, by their place among all of them.
    pub fn found(&self) -> Vec<usize> {
        (0..self.results.len()).filter(|i| self.part.is_none_or(|p| self.results[*i].part() == p)).collect()
    }
    /// The kinds there are among the results.
    pub fn parts(&self) -> Vec<Part> {
        Part::ALL.into_iter().filter(|p| self.results.iter().any(|h| h.part() == *p)).collect()
    }
    /// Show only one kind, as long as there is one of it, and choose the best of them.
    pub fn sift(&mut self, part: Option<Part>) {
        self.part = part.filter(|p| self.results.iter().any(|h| h.part() == *p));
        self.selected = self.found().first().copied().unwrap_or(0);
    }
    pub fn new(cfg: Config, look: os::util::SystemLook) -> State {
        let accent = styled_core::color::rgb(0x7aa2f7);
        let now = os::util::local_now();
        State {
            files: Default::default(),
            sheet: Default::default(),
            going: Default::default(),
            desk: Desk::default(),
            pal: Palette::new(true, accent, cfg.look.tint).finish(cfg.look.finish),
            cfg,
            look,
            accent,
            now,
            user: String::new(),
            apps: vec![],
            options: vec![],
            wins: vec![],
            owner: Default::default(),
            names: Default::default(),
            active: 0,
            attention: Default::default(),
            agents: None,
            tasks: vec![],
            order: vec![],
            taskbar_pins: vec![],
            shortcuts: vec![],
            icons: Default::default(),
            wanted: Default::default(),
            track: None,
            run: Default::default(),
            players: vec![],
            cover: None,
            sound: Default::default(),
            mixer: false,
            net: Default::default(),
            battery: None,
            screens: vec![],
            mode: None,
            plans: vec![],
            in_use: Default::default(),
            mic: None,
            flash: None,
            leaf: Leaf::Main,
            loads: vec![],
            loaded: vec![],
            words: None,
            words_for: String::new(),
            pause: false,
            round: 0,
            stats: Default::default(),
            cpu: Default::default(),
            traffic: Default::default(),
            top: vec![],
            notes: vec![],
            notes_denied: false,
            toast: None,
            call: None,
            ringing: None,
            zone: None,
            talk: None,
            answered: None,
            code: None,
            shot: None,
            maxed: false,
            volume_until: None,
            moving: false,
            look_before: false,
            choosing: None,
            refused: None,
            isle_open: false,
            isle_full: false,
            isle_under: false,
            top_here: true,
            fps: vec![],
            volume_of: None,
            tray: vec![],
            weather: None,
            towns: vec![],
            events: vec![],
            own: vec![],
            todos: vec![],
            stash: Default::default(),
            screen: Default::default(),
            accounts: vec![],
            found: Default::default(),
            speech: Default::default(),
            tongue: Default::default(),
            github: vec![],
            update: Update::default(),
            wallpaper: None,
            ground: None,
            beneath: None,
            plain_shadow: Color::BLACK.alpha(0.0),
            wallpapers: vec![],
            recent: vec![],
            timer: None,
            day: Date::of(now),
            month: false,
            windows_quiet: None,
            hsv: [[0.0; 3]; Dye::COUNT],
            ring: 0,
            into: None,
            corner: 0,
            photo: 0,
            drafts: Default::default(),
            field: None,
            results: vec![],
            part: None,
            clips: vec![],
            emoji: vec![],
            emoji_used: vec![],
            faces: Default::default(),
            faces_px: 0,
            gifs: vec![],
            gifs_for: None,
            gifs_error: None,
            gifs_more: None,
            gifs_asked: None,
            by_key: false,
            gif_busy: None,
            sort: Sort::All,
            selected: 0,
            screen_day: 0,
            wifi_ask: None,
            switch: vec![],
            monitor: 0,
            main: 0,
            autostart: false,
            installed: false,
        }
    }
    pub fn today(&self) -> Date {
        Date::of(self.now)
    }
    pub fn h24(&self) -> bool {
        use styled_core::config::Clock;
        match self.cfg.general.clock {
            Clock::Auto => self.look.h24,
            Clock::H24 => true,
            Clock::H12 => false,
        }
    }
    pub fn clock(&self, minutes: i64) -> String {
        styled_core::date::clock(minutes, self.h24())
    }
    /// Lists that are long enough to need something to hold on to.
    pub fn lists_have_bars(&self, w: &What) -> bool {
        matches!(w, What::Clips | What::Files)
    }
    pub fn draft(&self, f: Field) -> &str {
        self.drafts.get(&f).map_or("", |t| t.text.as_str())
    }
    /// Which of the listed clips to begin with: the one copied last. Those kept for good stand above
    /// it. In a search the best is always the first.
    pub fn newest(&self) -> usize {
        let kept = |id: &u64| self.stash.get(*id).is_some_and(|i| i.pinned);
        self.clips.iter().position(|id| !kept(id)).filter(|_| self.draft(Field::Clips).trim().is_empty()).unwrap_or(0)
    }
    /// The picture for an app or file, or nothing yet; a missing one is asked for.
    pub fn icon(&self, key: &str) -> Option<Rc<Bitmap>> {
        if self.ours(key) {
            // At once: while a colour is being chosen there is another one all the time.
            let key = format!("{}{}", crate::icons::MARK, self.icon_colour().hex());
            let mut icons = self.icons.borrow_mut();
            if !icons.contains_key(&key) {
                icons.retain(|k, _| !k.starts_with(crate::icons::MARK));
                let p = crate::ui::mark(self.icon_colour(), 128);
                icons.insert(key.clone(), Some(Bitmap::new(p.w, p.h, p.bgra)));
            }
            return icons[&key].clone();
        }
        let icons = self.icons.borrow();
        match icons.get(key) {
            Some(i) => i.clone(),
            None => {
                self.wanted.borrow_mut().insert(key.to_string());
                None
            }
        }
    }
    /// Whether this app is Styled itself. Its icon has the colour of the one of Start.
    fn ours(&self, id: &str) -> bool {
        thread_local!(static ME: String = std::env::current_exe().map(|e| e.to_string_lossy().into_owned()).unwrap_or_default());
        ME.with(|me| !me.is_empty() && (id.eq_ignore_ascii_case(me) || !id.contains(":\\") && self.app(id).is_some_and(|a| a.target.eq_ignore_ascii_case(me))))
    }
    /// The app behind a notification. Some programs send theirs under a name of their own.
    pub fn sender(&self, n: &os::notify::Note) -> String {
        let (id, name) = (&n.aumid, &n.app);
        let under = |a: &str| id.strip_prefix(a).is_some_and(|r| r.starts_with('.'));
        let app = self.apps.iter().find(|a| a.id == *id).or_else(|| self.apps.iter().filter(|a| under(&a.id)).max_by_key(|a| a.id.len()));
        app.or_else(|| self.apps.iter().find(|a| !name.is_empty() && a.name == *name)).map_or(id, |a| &a.id).clone()
    }
    pub fn app_name(&self, id: &str) -> String {
        if let Some(a) = self.app(id) {
            return a.name.clone();
        }
        self.names.get(id).cloned().unwrap_or_else(|| os::util::file_stem(id))
    }
    pub fn app(&self, id: &str) -> Option<&os::apps::App> {
        self.apps.iter().find(|a| a.id == id)
    }
    pub fn pins(&self) -> &[String] {
        self.cfg.bar.pins.as_deref().unwrap_or(&self.taskbar_pins)
    }
    /// Whether the bar of a screen leaves out what is on the others.
    fn own_only(&self, monitor: isize) -> bool {
        let b = &self.cfg.bar;
        b.all_screens && (b.apps_on == AppsOn::Own || b.apps_on == AppsOn::MainAndOwn && monitor != self.main)
    }
    /// The app buttons of one screen.
    pub fn tasks_on(&self, monitor: isize) -> Vec<Task> {
        styled_core::folders::fold(self.each_on(monitor), &self.cfg.bar.folders)
    }
    /// The same without folders.
    pub fn each_on(&self, monitor: isize) -> Vec<Task> {
        if !self.own_only(monitor) {
            return self.tasks.clone();
        }
        styled_core::tasks::only(&self.tasks, monitor == self.main, |h| self.wins.iter().any(|w| w.hwnd == h && w.monitor == monitor))
    }
    /// The icon that stands for an app on the bar: its own, or that of its folder.
    pub fn stands_for(&self, id: &str) -> String {
        styled_core::folders::of(&self.cfg.bar.folders, id).map_or(id.into(), |f| f.key())
    }
    pub fn folder(&self, key: &str) -> Option<&styled_core::folders::Folder> {
        styled_core::folders::find(&self.cfg.bar.folders, key)
    }
    pub fn folder_name(&self, key: &str) -> String {
        self.folder(key).map(|f| f.name.trim()).filter(|n| !n.is_empty()).unwrap_or(styled_core::i18n::tr("Folder")).into()
    }
    /// What is in it, as far as it is here, in the order of the bar.
    pub fn in_folder(&self, key: &str, monitor: isize) -> Vec<Task> {
        let Some(f) = self.folder(key) else { return vec![] };
        let mut v = self.each_on(monitor);
        v.retain(|t| f.apps.contains(&t.id));
        v
    }
    /// The windows an app button of that screen stands for, front to back. If they are all elsewhere, those.
    pub fn windows_on(&self, id: &str, monitor: isize) -> Vec<&os::wins::Win> {
        let all: Vec<_> = self.wins.iter().filter(|w| self.owner.get(&w.hwnd).is_some_and(|o| o == id)).collect();
        let own: Vec<_> = all.iter().copied().filter(|w| w.monitor == monitor).collect();
        if own.is_empty() || !self.own_only(monitor) {
            all
        } else {
            own
        }
    }
    /// By what the sound of an app is known. It may play on without a window, so its own program counts too.
    pub fn who(&self, id: &str) -> os::audio::Who {
        let wins = || self.wins.iter().filter(|w| self.owner.get(&w.hwnd).is_some_and(|o| o == id));
        let known = self.app(id).map(|a| a.target.clone()).into_iter().chain([id.to_string()]).filter(|p| p.to_lowercase().ends_with(".exe"));
        let mut exes: Vec<String> = wins().map(|w| w.exe.clone()).chain(known).filter(|e| !e.is_empty()).collect();
        let mut pids: Vec<u32> = wins().map(|w| w.pid).collect();
        exes.sort();
        exes.dedup();
        pids.sort();
        pids.dedup();
        os::audio::Who { id: id.into(), exes, pids }
    }
    /// Whatever may have bars of its own now, and how to know the sound of each.
    pub fn sources(&self) -> Vec<os::audio::Source> {
        use os::audio::{Of, Source, Who};
        let window = |of, h: isize| Source { of, who: Who { pids: vec![os::wins::pid(os::util::hwnd(h))], ..Who::default() } };
        let mut v = vec![];
        v.extend(self.ringing.filter(|_| self.talk.is_some()).map(|h| window(Of::Call, h)));
        let wins = self.wins.iter().filter_map(|w| Some((self.owner.get(&w.hwnd)?.as_str(), w.aumid.as_str(), w.exe.as_str())));
        let track = self.track.iter().filter(|t| t.playing).map(|t| (t.key, &t.app));
        for (key, app) in track.chain(self.others().into_iter().filter(|p| p.playing).map(|p| (p.key, &p.app))) {
            // The player names itself, the bar may know which windows are its own.
            let who = styled_core::tasks::media_owner(app, wins.clone()).map(|id| self.who(id)).unwrap_or_default();
            v.push(Source { of: Of::Player(key), who: Who { id: app.clone(), ..who } });
        }
        v
    }
    /// Whether the volume was changed just now.
    pub fn volume_shows(&self) -> bool {
        self.volume_until.is_some_and(|t| t > Instant::now())
    }
    /// The island is one piece with the top bar.
    /// That of the dynamic island, which can lie over a window while the bars lie on the wallpaper.
    pub fn isle_shadow(&self) -> Color {
        let Some(b) = self.beneath else { return self.pal.shadow };
        let mut p = self.pal;
        p.shadow = self.plain_shadow;
        p.over(b).shadow
    }
    /// Whether the island lies in the second bar. Once that has made way, or is only signs and words without a background,
    /// the island has the size and the place it has without the bar.
    pub fn in_bar(&self) -> bool {
        self.cfg.docked() && self.cfg.top.background && self.top_here
    }
    pub fn attached(&self) -> bool {
        self.cfg.joined() && self.top_here
    }
    /// `None` when there is no island.
    pub fn isle(&self) -> Option<Isle> {
        if !self.cfg.island.on {
            return None;
        }
        let now = Instant::now();
        // While it is open a message stays.
        let open = self.isle_open;
        let note = self.toast.as_ref().is_some_and(|t| t.until > now || open);
        let code = self.code.as_ref().is_some_and(|c| c.until > now);
        let used = self.cfg.island.signs && !(self.in_use.microphone.is_empty() && self.in_use.camera.is_empty());
        let load = self.cfg.island.downloads && !self.loads.is_empty();
        let rest = || Isle { open, music: self.track.is_some(), timer: self.timer.is_some(), note, others: self.others().len(), signs: used, load, ..Isle::default() };
        let flash = self.flash.as_ref().filter(|f| !open && f.1 > now).map(|f| &f.0);
        let mic = matches!(flash, Some(Flash::Mic(_)));
        let brief = Some(Isle { flash: true, ..Isle::default() });
        if self.call.is_some() {
            return Some(match (self.talk.is_some(), open) {
                (false, _) => Isle { note: true, call: true, ..Isle::default() },
                (true, true) => Isle { call: true, ..rest() },
                // A message has its moment, then the call is all there is.
                (true, false) if note => Isle { note: true, ..Isle::default() },
                (true, false) if mic => Isle { flash: true, ..Isle::default() },
                (true, false) => Isle { call: true, ..Isle::default() },
            });
        }
        let over = if self.isle_full { !(self.cfg.island.always && self.cfg.island.over_full) } else { self.isle_under };
        // Whoever speaks wants to see that it listens, wherever they are.
        if self.speech.mood != crate::dictate::Mood::Rest {
            return Some(Isle { speech: true, ..Isle::default() });
        }
        if !open && (note || code) || over && code && !note {
            return Some(Isle { note: true, ..Isle::default() });
        }
        // Whoever turns the microphone off wants to know that it is, wherever they are.
        if mic || !over && flash.is_some() {
            return brief;
        }
        // Nothing but news lies over a film, a game or a maximised window.
        if over {
            return (open && note).then(|| Isle { open, note, ..Isle::default() });
        }
        if open {
            return Some(rest());
        }
        // An island that is always there keeps what is paused, instead of being empty.
        let music = self.track.as_ref().is_some_and(|t| t.playing || self.cfg.island.always && !t.title.is_empty());
        let i = Isle { music, timer: self.timer.is_some(), signs: used, load, ..Isle::default() };
        (self.cfg.island.always || self.moving || i.music || i.timer || i.signs || i.load).then_some(i)
    }
    /// The pages the open island has at the moment.
    pub fn leaves(&self) -> Vec<Leaf> {
        let mut v = vec![Leaf::Main];
        if self.cfg.island.pages {
            v.extend(self.weather.is_some().then_some(Leaf::Weather));
            v.push(Leaf::Computer);
            v.extend((self.net.bluetooth == Some(true)).then_some(Leaf::Devices));
            v.extend(self.cfg.feeds.clipboard.then_some(Leaf::Clips));
            v.extend(self.cfg.island.downloads.then_some(Leaf::Downloads));
            v.push(Leaf::Calendar);
        }
        v
    }
    /// The page that is open, which may have gone meanwhile.
    pub fn leaf(&self) -> Leaf {
        if self.leaves().contains(&self.leaf) { self.leaf } else { Leaf::Main }
    }
    /// The line of the song that is sung now, and the one after it.
    pub fn sung(&self) -> Option<(&str, &str)> {
        let (w, t) = (self.words.as_ref().filter(|_| self.cfg.island.lyrics)?, self.track.as_ref()?);
        let i = styled_core::isle::sung(w, t.now());
        let line = |i: usize| w.get(i).map_or("", |l| l.1.as_str());
        Some(i.map_or(("", line(0)), |i| (line(i), line(i + 1))))
    }
    /// The players besides the one that has the controls.
    pub fn others(&self) -> Vec<&os::media::Player> {
        let now = self.track.as_ref().map(|t| t.key);
        let mut v: Vec<_> = self.players.iter().filter(|p| Some(p.key) != now && !p.title.is_empty()).collect();
        v.sort_by_key(|p| !p.playing);
        v.truncate(3);
        v
    }    pub fn pill(&self) -> Pill {
        let now = Instant::now();
        // The dynamic island shows the news too.
        let news = !self.cfg.island.on;
        let toast = self.toast.as_ref().map(|t| t.until).filter(|t| news && *t > now);
        let shot = self.shot.map(|s| s.until).filter(|t| *t > now);
        // The dynamic island shows the music, so the bar does not.
        let track = self.track.as_ref().filter(|_| !self.cfg.island.on);
        if shot.is_some() && shot > toast {
            // Of these two whichever came last.
            Pill::Shot
        } else if toast.is_some() {
            Pill::Toast
        } else if news && self.code.as_ref().is_some_and(|c| c.until > now) {
            Pill::Code
        } else if self.timer.is_some() {
            Pill::Timer
        } else if track.is_some_and(|t| t.playing) {
            Pill::Media
        } else if let Some(i) = self.next_event() {
            Pill::Next(i)
        } else if !self.busy_agents().is_empty() {
            Pill::Agents
        } else if track.is_some() {
            Pill::Media
        } else {
            Pill::Idle
        }
    }
    /// T3 Code, if it is installed.
    pub fn t3(&self) -> Option<&os::apps::App> {
        self.apps.iter().find(|a| a.name.starts_with("T3 Code"))
    }
    /// The agents that wait for the user, or else those at work, if that is of interest.
    pub fn busy_agents(&self) -> Vec<&Agent> {
        let all = || self.agents.iter().flatten();
        let waiting: Vec<_> = all().filter(|a| a.phase.waits()).collect();
        if waiting.is_empty() && self.cfg.alerts.agents == Agents::All {
            all().filter(|a| a.phase == Phase::Working).collect()
        } else {
            waiting
        }
    }
    /// Does a program want the user?
    pub fn alert(&self, t: &Task) -> bool {
        t.windows.iter().any(|w| self.attention.contains(w)) || !t.windows.is_empty() && self.t3().is_some_and(|a| a.id == t.id) && self.agents.iter().flatten().any(|a| a.phase.waits())
    }
    /// An event starting within the hour.
    fn next_event(&self) -> Option<usize> {
        self.events.iter().position(|e| !e.all_day && e.start >= self.now - 300 && e.start <= self.now + 3600)
    }
    /// Events of one day, own ones included, in order: start, end, title, place, index of an own event.
    pub fn agenda(&self, day: Date) -> Vec<(i64, i64, String, String, Option<usize>)> {
        let (a, b) = (day.at(0), day.add(1).at(0));
        let mut v: Vec<_> = self
            .events
            .iter()
            .filter(|e| e.start < b && e.end.max(e.start + 1) > a)
            .map(|e| (if e.all_day { a } else { e.start }, if e.all_day { b } else { e.end }, e.title.clone(), e.place.clone(), None))
            .collect();
        v.extend(self.own.iter().enumerate().filter(|(_, e)| e.start >= a && e.start < b).map(|(i, e)| (e.start, e.start, e.title.clone(), String::new(), Some(i))));
        v.sort_by(|a, b| a.0.cmp(&b.0).then(a.2.cmp(&b.2)));
        v
    }
    pub fn badge_colour(&self) -> styled_core::color::Color {
        styled_core::color::Color::parse(&self.cfg.alerts.badge_colour).unwrap_or(self.pal.accent)
    }
    pub fn icon_colour(&self) -> styled_core::color::Color {
        styled_core::color::Color::parse(&self.cfg.look.icon).unwrap_or(self.pal.accent)
    }
    /// White, unless another was chosen; on light glass that would not be seen.
    pub fn ring_colour(&self, i: usize) -> styled_core::color::Color {
        let own = self.cfg.widgets.rings.get(i).and_then(|r| styled_core::color::Color::parse(r));
        own.unwrap_or(if self.pal.dark { styled_core::color::Color::WHITE } else { self.pal.text })
    }
    pub fn dye(&self, of: Dye) -> styled_core::color::Color {
        match of {
            Dye::Bell => self.badge_colour(),
            Dye::Icon => self.icon_colour(),
            Dye::Processor | Dye::Memory | Dye::Disk | Dye::Network => self.ring_colour(of.ring().unwrap_or(0)),
        }
    }
    /// What the colour picker shows.
    pub fn hsv(&self, of: Dye) -> [f32; 3] {
        let (now, [h, s, v]) = (self.dye(of), self.hsv[of as usize]);
        if styled_core::color::Color::from_hsv((h, s, v)).hex() == now.hex() {
            return self.hsv[of as usize];
        }
        let (h, s, v) = now.hsv();
        [h, s, v]
    }
    pub fn unread(&self) -> usize {
        self.notes.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn frames_go_when_none_come() {
        let mut st = State::new(Config::default(), os::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, polish: false, accent: None });
        st.add_frames(0.0);
        assert!(st.fps.is_empty(), "a game that shows nothing has no number");
        for _ in 0..40 {
            st.add_frames(60.0);
        }
        assert_eq!(st.fps.len(), State::FRAMES);
        st.add_frames(0.0);
        assert_eq!(st.fps.last(), Some(&0.0), "it hangs for a moment");
        st.add_frames(0.0);
        st.add_frames(0.0);
        assert!(st.fps.is_empty(), "it is minimised");
        st.add_frames(30.0);
        assert_eq!(st.fps, [30.0]);
    }
    #[test]
    fn the_island_has_its_own_size_without_the_top_bar() {
        let mut st = State::new(Config::default(), os::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, polish: false, accent: None });
        (st.cfg.island.on, st.cfg.island.always, st.cfg.island.height) = (true, true, 1.5);
        let alone = crate::views::dynamic::size(&st);
        assert!(alone.1 > 40.0, "{alone:?}");
        st.cfg.top.on = true;
        assert_eq!(crate::views::dynamic::size(&st).1, st.cfg.top.height - 4.0, "in the bar it fits");
        st.top_here = false;
        assert_eq!(crate::views::dynamic::size(&st), alone, "the bar has made way");
        assert!(!st.in_bar());
        (st.top_here, st.cfg.top.background) = (true, true);
        assert!(st.in_bar());
        st.cfg.top.background = false;
        assert!(!st.in_bar());
        assert_eq!(crate::views::dynamic::size(&st), alone, "there is nothing it has to fit in");
    }
    #[test]
    fn a_second_screen_shows_what_is_on_it() {
        let mut st = State::new(Config::default(), os::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, polish: false, accent: None });
        st.main = 1;
        for (hwnd, id, monitor) in [(10, "a", 1), (11, "a", 2), (12, "b", 1)] {
            st.wins.push(os::wins::Win { hwnd, title: "x".into(), aumid: id.into(), exe: String::new(), pid: 1, minimized: false, maximized: false, monitor });
            st.owner.insert(hwnd, id.into());
        }
        let task = |id: &str, windows: &[isize], pinned| Task { id: id.into(), windows: windows.to_vec(), pinned };
        st.tasks = vec![task("pin", &[], true), task("a", &[10, 11], false), task("b", &[12], false)];
        let shown = |st: &State, m| st.tasks_on(m).iter().map(|t| format!("{}{}", t.id, t.windows.len())).collect::<Vec<_>>().join(" ");
        let windows = |st: &State, id, m| st.windows_on(id, m).iter().map(|w| w.hwnd).collect::<Vec<_>>();
        assert_eq!((shown(&st, 1), shown(&st, 2)), ("pin0 a2 b1".into(), "pin0 a2 b1".into()));
        st.cfg.bar.apps_on = AppsOn::MainAndOwn;
        assert_eq!((shown(&st, 1), shown(&st, 2)), ("pin0 a2 b1".into(), "a1".into()));
        assert_eq!((windows(&st, "a", 1), windows(&st, "a", 2)), (vec![10, 11], vec![11]));
        assert_eq!(windows(&st, "b", 2), [12], "better the one elsewhere than a second one");
        st.cfg.bar.apps_on = AppsOn::Own;
        assert_eq!((shown(&st, 1), shown(&st, 2)), ("pin0 a1 b1".into(), "a1".into()));
        // With a single bar nothing may go missing.
        st.cfg.bar.all_screens = false;
        assert_eq!(shown(&st, 1), "pin0 a2 b1");
    }
    #[test]
    fn the_island_shows_what_matters_most() {
        let mut st = State::new(Config::default(), os::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, polish: false, accent: None });
        let track = |app: &str, playing| {
            Some(os::media::Track { app: app.into(), title: "t".into(), artist: String::new(), cover: None, playing, position: 0.0, duration: 9.0, at: Instant::now(), can_next: true, can_prev: true, can_seek: true, sources: 1, key: 1 })
        };
        st.track = track("MSEdge", true);
        assert!(st.isle().is_some_and(|i| i.music), "a video too");
        st.track = track("Spotify.exe", false);
        st.players = vec![os::media::Player { key: 2, app: "MSEdge".into(), playing: true, can_play_pause: true, can_prev: false, can_next: false, title: "v".into(), artist: String::new() }];
        st.isle_open = true;
        assert_eq!(st.isle().map(|i| (i.music, i.others)), Some((true, 1)), "opened, all of it");
        // A message: small at first, and as long as it takes once it is open.
        let n = os::notify::Note { id: 3, app: String::new(), aumid: "a".into(), title: "Jo".into(), body: String::new(), at: 0, face: None, link: None, call: None, back: Default::default() };
        st.toast = Some(Toast { note: n, until: Instant::now() - std::time::Duration::from_secs(1), to: To::Sender });
        assert!(st.isle().is_some_and(|i| i.note && i.open));
        st.isle_open = false;
        assert!(st.isle().is_none_or(|i| !i.note), "its time is over");
        st.toast.as_mut().unwrap().until = Instant::now() + std::time::Duration::from_secs(60);
        st.isle_under = true;
        assert!(st.isle().is_some_and(|i| i.note && !i.music) && matches!(st.pill(), Pill::Idle), "news in the island, not in the bar");
    }
    #[test]
    fn what_can_be_heard_has_bars_of_its_own() {
        use os::audio::Of;
        let mut st = State::new(Config::default(), os::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, polish: false, accent: None });
        let player = |key, app: &str, playing| os::media::Player { key, app: app.into(), playing, can_play_pause: true, can_prev: false, can_next: false, title: "v".into(), artist: String::new() };
        st.players = vec![player(1, "Spotify.exe", true), player(2, "MSEdge", true), player(3, "vlc.exe", false)];
        st.track = Some(os::media::Track { app: "Spotify.exe".into(), title: "t".into(), artist: String::new(), cover: None, playing: true, position: 0.0, duration: 9.0, at: Instant::now(), can_next: true, can_prev: true, can_seek: true, sources: 3, key: 1 });
        (st.ringing, st.talk) = (Some(5), Some(Default::default()));
        let of = |st: &State| st.sources().into_iter().map(|s| s.of).collect::<Vec<_>>();
        assert_eq!(of(&st), [Of::Call, Of::Player(1), Of::Player(2)], "what is paused makes no sound");
        assert_eq!(st.sources()[2].who.id, "MSEdge");
        st.track.as_mut().unwrap().playing = false;
        assert_eq!(of(&st), [Of::Call, Of::Player(2)]);
    }
    #[test]
    fn music_is_in_one_place() {
        let mut st = State::new(Config::default(), os::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, polish: false, accent: None });
        assert_eq!(st.isle(), None, "nothing goes on");
        st.moving = true;
        assert!(st.isle().is_some(), "to be put somewhere else");
        st.moving = false;
        st.cfg.island.always = true;
        assert_eq!(st.isle(), Some(Isle::default()));
        st.cfg.island.always = false;
        st.track = Some(os::media::Track {
            app: "a".into(),
            title: "t".into(),
            artist: String::new(),
            cover: None,
            playing: true,
            position: 0.0,
            duration: 9.0,
            at: Instant::now(),
            can_next: true,
            can_prev: true,
            can_seek: true,
            sources: 1,
            key: 1,
        });
        assert!(st.isle().unwrap().music && matches!(st.pill(), Pill::Idle));
        st.track.as_mut().unwrap().playing = false;
        assert_eq!(st.isle(), None, "paused");
        st.cfg.island.always = true;
        assert!(st.isle().is_some_and(|i| i.music), "one that is always there keeps it");
        st.cfg.island.always = false;
        st.isle_open = true;
        assert!(st.isle().unwrap().music, "paused in the open island: the song stays");
        st.isle_full = true;
        assert_eq!(st.isle(), None, "not over what is full screen");
        (st.cfg.island.always, st.isle_under) = (true, true);
        assert!(st.isle().is_some(), "but one that is always there is");
        st.cfg.island.over_full = false;
        assert_eq!(st.isle(), None, "unless that is not wanted");
        (st.cfg.island.always, st.isle_under) = (false, false);
        let soon = Instant::now() + std::time::Duration::from_secs(60);
        st.code = Some(Code { digits: "123456".into(), from: "x".into(), copied: false, until: soon });
        assert_eq!(st.isle(), Some(Isle { open: false, music: false, timer: false, note: true, call: false, ..Isle::default() }), "except for news");
        (st.code, st.isle_full) = (None, false);
        st.isle_under = true;
        assert_eq!(st.isle(), None, "nor over a maximised window");
        st.call = Some(os::notify::Note { id: 1, app: String::new(), aumid: String::new(), title: "Ola".into(), body: String::new(), at: 0, face: None, link: None, call: None, back: Default::default() });
        assert!(st.isle().is_some_and(|i| i.call), "a call is always shown");
        assert!(st.isle().is_some_and(|i| i.note && !i.music), "ringing comes before the music");
        (st.isle_open, st.talk) = (false, Some(Default::default()));
        assert_eq!(st.isle(), Some(Isle { open: false, music: false, timer: false, note: false, call: true, ..Isle::default() }), "and so does talking");
        let n = st.call.clone().unwrap();
        st.toast = Some(Toast { note: n, until: soon, to: To::Sender });
        assert_eq!(st.isle(), Some(Isle { note: true, ..Isle::default() }), "a message is told in a call as well");
        st.toast.as_mut().unwrap().until = Instant::now();
        assert!(st.isle().is_some_and(|i| i.call && !i.note), "and the call is back after it");
        st.toast = None;
        st.isle_open = true;
        assert_eq!(st.isle().map(|i| (i.open, i.call, i.music)), Some((true, true, st.track.is_some())), "opened, it has everything");
        (st.isle_open, st.talk) = (false, None);
        (st.call, st.isle_under) = (None, false);
        st.cfg.island.on = false;
        assert!(st.isle().is_none() && matches!(st.pill(), Pill::Media), "without the island the bar shows it");
    }
    #[test]
    fn a_short_word_waits_for_nothing_and_hides_nothing() {
        let mut st = State::new(Config::default(), os::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, polish: false, accent: None });
        let soon = Instant::now() + std::time::Duration::from_secs(60);
        st.flash = Some((Flash::Lock(true, true), soon));
        assert!(st.isle().is_some_and(|i| i.flash));
        st.code = Some(Code { digits: "123456".into(), from: "x".into(), copied: false, until: soon });
        assert!(st.isle().is_some_and(|i| i.note && !i.flash), "news come first");
        st.code = None;
        st.isle_full = true;
        assert_eq!(st.isle(), None, "not over a film");
        st.flash = Some((Flash::Mic(Some(true)), soon));
        assert!(st.isle().is_some_and(|i| i.flash), "but the microphone is");
        st.isle_full = false;
        st.isle_open = true;
        assert!(st.isle().is_some_and(|i| i.open && !i.flash));
        (st.isle_open, st.flash) = (false, None);
        st.in_use.microphone = vec!["Zoom.exe".into()];
        assert!(st.isle().is_some_and(|i| i.signs));
        st.cfg.island.signs = false;
        assert_eq!(st.isle(), None);
    }
    #[test]
    fn pages_come_and_go() {
        let mut st = State::new(Config::default(), os::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, polish: false, accent: None });
        assert!(!st.leaves().contains(&Leaf::Weather), "no town");
        st.leaf = Leaf::Devices;
        assert_eq!(st.leaf(), Leaf::Main, "no Bluetooth");
        st.net.bluetooth = Some(true);
        assert_eq!(st.leaf(), Leaf::Devices);
        st.cfg.island.pages = false;
        assert_eq!((st.leaf(), st.leaves()), (Leaf::Main, vec![Leaf::Main]));
    }
    #[test]
    fn a_holiday_lasts_all_day() {
        let mut st = State::new(Config::default(), os::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, polish: false, accent: None });
        let d = Date::new(2026, 12, 24);
        st.events = vec![Event { title: "Holiday".into(), place: String::new(), start: d.at(0), end: d.add(2).at(0), all_day: true }];
        for day in [d, d.add(1)] {
            let v = st.agenda(day);
            assert_eq!((v.len(), v[0].0, v[0].1), (1, day.at(0), day.add(1).at(0)));
        }
        assert!(st.agenda(d.add(2)).is_empty());
    }
}
