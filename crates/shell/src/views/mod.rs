//! What each piece of glass shows. Views only read the state; clicking returns an `Act`.
pub mod bar;
pub mod cards;
pub mod clips;
pub mod desk;
pub mod dynamic;
pub mod files;
pub mod going;
pub mod home;
pub mod menu;
pub mod props;
pub mod quick;
pub mod run;
pub mod settings;
pub mod speech;
pub mod start;
pub mod switcher;
pub mod topbar;
pub mod update;
pub mod welcome;
pub mod widgets;
pub mod zones;

use crate::state::*;
use crate::ui::{Ctx, Ui};
use styled_compose::painter::Shared;

/// Parts of the state. A view is painted again only when one of its parts changed.
pub mod topic {
    pub const CLOCK: u32 = 1;
    pub const MEDIA: u32 = 1 << 1;
    pub const SOUND: u32 = 1 << 2;
    pub const NET: u32 = 1 << 3;
    pub const POWER: u32 = 1 << 4;
    pub const STATS: u32 = 1 << 5;
    pub const APPS: u32 = 1 << 6;
    pub const ICONS: u32 = 1 << 7;
    pub const NOTES: u32 = 1 << 8;
    pub const TRAY: u32 = 1 << 9;
    pub const WEATHER: u32 = 1 << 10;
    pub const AGENDA: u32 = 1 << 11;
    pub const LISTS: u32 = 1 << 12;
    pub const TIMER: u32 = 1 << 13;
    pub const SEARCH: u32 = 1 << 14;
    pub const LIMITS: u32 = 1 << 15;
    pub const GITHUB: u32 = 1 << 16;
    pub const SCREEN: u32 = 1 << 17;
    pub const WALL: u32 = 1 << 18;
    pub const EDIT: u32 = 1 << 19;
    pub const PRIVACY: u32 = 1 << 20;
    pub const PILL: u32 = 1 << 21;
    pub const VIEW: u32 = 1 << 22;
    pub const UPDATE: u32 = 1 << 23;
    pub const PLAYERS: u32 = 1 << 24;
    /// Only another thing in the list is selected.
    pub const PICK: u32 = 1 << 25;
    pub const SPEECH: u32 = 1 << 26;
    /// Another second, for the widgets on the desktop.
    pub const SECOND: u32 = 1 << 27;
    /// How smoothly the game runs.
    pub const FRAMES: u32 = 1 << 28;
    pub const ALL: u32 = u32::MAX;
}

/// What a surface is called, for those who cannot see it.
pub fn title(st: &State, w: &What) -> String {
    use styled_core::i18n::tr;
    match w {
        What::Home => tr("Home").into(),
        What::Start => tr("Start").into(),
        What::Spot => tr("Search").into(),
        What::Code => tr("Login code").into(),
        What::Clips => tr("Clipboard").into(),
        What::Run => tr("Run").into(),
        What::Shot => tr("Screenshot").into(),
        What::Update => tr("New version").into(),
        What::Quick(_) => tr("Quick settings").into(),
        What::Weather => tr("Weather").into(),
        What::Windows(id) => st.app_name(id),
        What::Folder(k) => st.folder_name(k),
        What::Carried(w) => st.wins.iter().find(|x| x.hwnd == *w).map_or(String::new(), |x| x.title.clone()),
        What::Settings(_) => tr("Settings").into(),
        What::Welcome(_) => styled_core::APP.into(),
        What::Switcher => tr("Switch windows").into(),
        What::Files | What::FileBar => tr("Files").into(),
        What::FileLook => tr("Preview").into(),
        What::Props => tr("Properties").into(),
        What::Going => going::title(&st.going),
        What::Menu(Menu::Uninstall(id)) => menu::question(st, id),
        What::Menu(_) => tr("Menu").into(),
        What::Tip(t) => t.clone(),
        What::Volume => tr("Volume").into(),
        What::Zones => tr("Window layouts").into(),
        What::Dynamic => tr("Dynamic island").into(),
        What::TopBar => tr("Top bar").into(),
        What::Card(k, _) => cards::name(*k).into(),
        What::Island(i) | What::Widget(i) => settings::island_name(*i).into(),
    }
}

/// Do not disturb, on or off.
pub fn toggle_quiet() -> Act {
    Act::Set(std::rc::Rc::new(|c| c.alerts.do_not_disturb ^= true))
}

pub fn topics(w: &What) -> u32 {
    use styled_core::config::Island as I;
    use topic::*;
    match w {
        What::Island(I::Pill) => PILL | MEDIA | TIMER | NOTES | ICONS | AGENDA | CLOCK | SOUND | LISTS,
        What::Island(I::Status) => CLOCK | NET | SOUND | POWER | WEATHER | PRIVACY,
        What::Island(I::Tray) | What::Widget(I::Tray) => TRAY | ICONS,
        What::Island(I::Apps) | What::Widget(I::Apps) => APPS | ICONS,
        What::Island(I::Memory | I::Cpu | I::Disk | I::Network) => STATS,
        What::Widget(I::Memory | I::Cpu | I::Disk | I::Network) => STATS | ICONS,
        What::Island(I::Ai) | What::Widget(I::Ai) => LIMITS | CLOCK,
        What::Island(I::Github) | What::Widget(I::Github) => GITHUB,
        What::Island(I::ScreenTime) | What::Widget(I::ScreenTime) => SCREEN | ICONS | VIEW,
        What::Island(I::Wallpaper) | What::Widget(I::Wallpaper) => WALL | ICONS,
        What::Island(I::Notifications) => NOTES,
        What::Widget(I::Notifications) => NOTES | ICONS | CLOCK,
        What::Widget(_) => VIEW,
        What::Home => MEDIA | TIMER | ICONS | AGENDA | CLOCK | LISTS | EDIT | VIEW | UPDATE,
        What::Start | What::Spot => SEARCH | ICONS | APPS | EDIT | VIEW,
        What::Code => PILL | VIEW,
        What::Clips => LISTS | ICONS | EDIT | VIEW | CLOCK | PICK,
        What::Shot => PILL | LISTS | ICONS | VIEW,
        What::Run => VIEW | EDIT | ICONS,
        What::Update => UPDATE | VIEW,
        What::Switcher => VIEW | ICONS | EDIT,
        What::Files => VIEW | ICONS | EDIT | STATS,
        What::FileBar | What::FileLook | What::Props | What::Going => VIEW | ICONS | EDIT,
        What::Quick(_) => SOUND | NET | POWER | TRAY | ICONS | VIEW | EDIT | TIMER,
        What::Weather => WEATHER,
        What::Card(k, _) => {
            use styled_core::config::Gadget::*;
            match k {
                Clock => CLOCK | AGENDA,
                Dial => CLOCK | SECOND,
                Calendar => CLOCK | AGENDA,
                Weather => WEATHER | VIEW,
                Music => MEDIA | SECOND | ICONS,
                Computer => STATS,
                Limits => LIMITS | CLOCK,
                Screen => SCREEN | ICONS | CLOCK,
                Sound => SOUND | ICONS,
                World => CLOCK | VIEW,
                Focus => TIMER | VIEW,
                Photo => ICONS | VIEW,
            }
        }
        What::Folder(_) => APPS | ICONS | VIEW | EDIT,
        What::Windows(_) => APPS | ICONS | PLAYERS | MEDIA | NOTES,
        What::Carried(_) => APPS | ICONS,
        What::Menu(_) => VIEW,
        What::Tip(_) => 0,
        What::TopBar => CLOCK | NET | SOUND | POWER | WEATHER | NOTES | APPS | PRIVACY | VIEW | STATS | LIMITS | GITHUB | SCREEN | WALL | TRAY | ICONS | MEDIA | FRAMES,
        What::Volume => PILL | SOUND | ICONS,
        What::Zones => PICK | VIEW,
        What::Dynamic => MEDIA | PLAYERS | TIMER | ICONS | CLOCK | VIEW | PILL | NOTES | PRIVACY | WEATHER | LISTS | AGENDA | SPEECH,
        What::Settings(Page::Speech) => VIEW | EDIT | ICONS | UPDATE | SPEECH,
        What::Settings(Page::Ai) => VIEW | EDIT | ICONS | UPDATE | LIMITS | APPS,
        What::Settings(_) | What::Welcome(_) => VIEW | EDIT | ICONS | UPDATE,
    }
}

/// What a surface is, in two parts: the panel around the list, and the list in it. The month
/// in Home is in neither: opening it only makes the panel taller, painted in place.
pub struct Key {
    shell: String,
    content: String,
}

/// How much of a surface a change replaces.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Change {
    /// The same list: paint in place.
    InPlace,
    /// The same panel, another list in it: the chrome stays, only the list cross-fades.
    Content,
    /// Another panel: the whole page cross-fades.
    Page,
}

pub fn change(old: &Key, new: &Key) -> Change {
    if old.shell != new.shell {
        Change::Page
    } else if old.content != new.content {
        Change::Content
    } else {
        Change::InPlace
    }
}

pub fn key(st: &State, w: &What) -> Key {
    use styled_core::config::Island as I;
    let (shell, content) = match w {
        What::Island(I::Pill) => (
            match st.pill() {
                Pill::Media => format!("m{}", st.track.as_ref().map_or("", |t| t.title.as_str())),
                Pill::Shot => format!("s{}", st.shot.map_or(0, |s| s.id)),
                Pill::Toast => st.toast.as_ref().map_or(String::new(), |t| format!("t{}{}", t.note.id, t.note.title)),
                p => format!("{p:?}"),
            },
            String::new(),
        ),
        What::Island(i) => (format!("{i:?}"), String::new()),
        What::Dynamic => (dynamic::key(st), String::new()),
        What::Card(styled_core::config::Gadget::Music, _) => (format!("{w:?}{}", st.track.as_ref().map_or("", |t| t.title.as_str())), String::new()),
        What::Home => ("home".into(), String::new()),
        What::Clips => ("clips".into(), format!("{:?}", st.sort)),
        // The results are chrome, not a list, and the panel changes size: a page change.
        What::Start => (format!("start{}", st.draft(Field::Search).is_empty()), String::new()),
        What::Spot => (format!("spot{}", st.draft(Field::Search).trim().is_empty()), String::new()),
        What::Update => (format!("update{:?}", std::mem::discriminant(&st.update.stage)), String::new()),
        What::Settings(p) => ("settings".into(), format!("{p:?}")),
        What::Files => ("files".into(), st.files.turn.to_string()),
        What::FileLook => (format!("look{}", st.files.look.as_ref().map_or("", |l| l.item.path.as_str())), String::new()),
        What::Props => (format!("props{}", st.sheet.ready), format!("{:?}", st.sheet.tab)),
        What::Going => (format!("going{}{}", st.going.ready, st.going.now.ask.is_some()), String::new()),
        w => (format!("{w:?}"), String::new()),
    };
    Key { shell, content }
}

/// Size in units of the interface, before scaling.
pub fn size(st: &State, sh: &Shared, ctx: Ctx, w: &What) -> (f32, f32) {
    match w {
        What::Island(i) => bar::size(st, sh, ctx, *i),
        What::Home => home::size(st, ctx),
        What::Start => start::size(st, ctx),
        What::Spot => start::spot_size(st, ctx),
        What::Code => bar::CODE_SIZE,
        What::Clips => clips::size(ctx),
        What::Run => run::size(st, sh),
        What::Shot => clips::shot_size(st),
        What::Update => update::size(st, sh, ctx),
        What::Switcher => switcher::size(st, ctx),
        What::Files => files::size(ctx),
        What::FileBar => files::bar_size(st, sh),
        What::FileLook => files::look_size(st, ctx),
        What::Props => props::SIZE,
        What::Going => going::size(&st.going),
        What::Quick(q) => quick::size(st, ctx, *q),
        What::Widget(_) | What::Weather | What::Windows(_) | What::Folder(_) => widgets::size(st, ctx, w),
        What::Carried(_) => widgets::PREVIEW,
        What::Card(_, e) => styled_core::board::extent(*e),
        What::Volume => bar::volume_size(st, sh),
        What::Zones => zones::size(ctx),
        What::Dynamic => dynamic::size(st),
        What::TopBar => (ctx.w * st.cfg.top.width, topbar::H),
        What::Menu(Menu::Desk(_) | Menu::DeskPart(..)) => desk::size(st, sh, ctx, w),
        What::Menu(m) => menu::size(st, sh, ctx, m),
        What::Tip(t) => (sh.measure(t, 12.5, 400, None).0.min(420.0).ceil() + 22.0 + if swatch(t).is_some() { 22.0 } else { 0.0 }, 30.0),
        What::Settings(_) => (settings::W.min(ctx.w - 24.0), settings::H.min(ctx.h - 90.0)),
        What::Welcome(_) => welcome::SIZE,
    }
}

/// Whether one simply takes the place of the other, as colours under a moving pointer do.
pub fn flows(a: &What, b: &What) -> bool {
    matches!((a, b), (What::Tip(a), What::Tip(b)) if swatch(a).is_some() && swatch(b).is_some())
}
/// A tip that names a colour shows it too.
fn swatch(t: &str) -> Option<styled_core::color::Color> {
    t.starts_with('#').then(|| styled_core::color::Color::parse(t)).flatten()
}

/// Corner radius of the glass.
pub fn radius(st: &State, w: &What, h: f32) -> f32 {
    let q = match w {
        What::Volume => return st.cfg.look.volume_radius().min(h / 2.0),
        // These fill a window, and Windows rounds that.
        What::Files | What::Props | What::Going | What::Settings(_) => return if st.files.maxed || st.maxed || st.cfg.look.round() < 0.1 { 0.0 } else { 8.0 },
        // It has corners of its own, in every style.
        What::Dynamic => return (h / 2.0).min(styled_core::config::Dynamic::CORNERS_MAX) * st.cfg.island.round(),
        What::Island(_) => (h / 2.0).min(24.0),
        What::TopBar if st.cfg.top.width >= 1.0 => 0.0,
        What::TopBar => h / 2.0,
        What::Menu(_) => 18.0,
        What::Carried(_) => 15.0,
        What::Tip(_) => 11.0,
        What::Clips | What::Run => 22.0,
        What::Zones => 20.0,
        What::Widget(_) | What::Weather | What::Windows(_) | What::Folder(_) | What::Card(..) => 24.0,
        _ => 28.0,
    };
    (q * st.cfg.look.round()).min(h / 2.0)
}

pub fn draw(ui: &mut Ui, w: &What) {
    match w {
        What::Island(i) => bar::draw(ui, *i),
        What::Home => home::draw(ui),
        What::Start => start::draw(ui),
        What::Spot => start::spot(ui),
        What::Code => bar::code(ui),
        What::Clips => clips::draw(ui),
        What::Run => run::draw(ui),
        What::Shot => clips::shot(ui),
        What::Update => update::draw(ui),
        What::Switcher => switcher::draw(ui),
        What::Files => files::draw(ui),
        What::FileBar => files::bar(ui),
        What::FileLook => files::look(ui),
        What::Props => props::draw(ui),
        What::Going => going::draw(ui),
        What::Quick(q) => quick::draw(ui, *q),
        What::Widget(_) | What::Weather | What::Windows(_) | What::Folder(_) | What::Carried(_) => widgets::draw(ui, w),
        What::Menu(Menu::Desk(_) | Menu::DeskPart(..)) => desk::draw(ui, w),
        What::Menu(m) => menu::draw(ui, m),
        What::Volume => bar::volume(ui),
        What::Zones => zones::draw(ui),
        What::Card(k, e) => cards::draw(ui, *k, *e),
        What::Dynamic => dynamic::draw(ui),
        What::TopBar => topbar::draw(ui),
        What::Tip(t) => {
            let mut a = ui.p.area();
            if let Some(c) = swatch(t) {
                a.cut_left(9.0);
                ui.p.fill(a.cut_left(16.0).center(16.0, 16.0), 5.0, c);
            }
            ui.center(t, a.inset(6.0, 0.0), 12.5, 400, ui.c.text)
        }
        What::Settings(p) => settings::draw(ui, *p),
        What::Welcome(n) => welcome::draw(ui, *n),
    }
}

/// The scrolled part, if `draw` declared one. The area is as wide as the window onto it.
pub fn body(ui: &mut Ui, w: &What) {
    match w {
        What::Home => home::body(ui),
        What::Start => start::body(ui),
        What::Clips => clips::body(ui),
        What::Files => files::body(ui),
        What::Props => props::body(ui),
        What::Quick(q) => quick::body(ui, *q),
        What::Settings(p) => settings::body(ui, *p),
        What::Update => update::body(ui),
        What::Widget(_) | What::Weather | What::Windows(_) => widgets::body(ui, w),
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_the_list_changes_under_the_same_chrome() {
        let look = styled_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, polish: false, accent: None };
        let mut st = State::new(Default::default(), look);
        let home = key(&st, &What::Home);
        st.month = true;
        assert_eq!(change(&home, &key(&st, &What::Home)), Change::InPlace);
        assert_eq!(change(&key(&st, &What::Settings(Page::General)), &key(&st, &What::Settings(Page::Look))), Change::Content);
        let clips = key(&st, &What::Clips);
        st.sort = styled_core::stash::Sort::Pictures;
        assert_eq!(change(&clips, &key(&st, &What::Clips)), Change::Content);
        assert_eq!(change(&key(&st, &What::Quick(Quick::Main)), &key(&st, &What::Quick(Quick::Wifi))), Change::Page);
        assert_eq!(change(&key(&st, &What::Welcome(0)), &key(&st, &What::Welcome(1))), Change::Page);
        assert_eq!(change(&home, &key(&st, &What::Settings(Page::General))), Change::Page);
    }
}
