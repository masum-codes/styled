//! Doing what was asked for.
use crate::accounts::Maker;
use crate::app::{App, Tick};
use crate::jobs;
use crate::overlay::{grows_from, panel_owner, Slot};
use crate::state::*;
use crate::surface::Poke;
use crate::views::topic;
use styled_core::config::Island;
use styled_core::edit::TextBox;
use styled_core::folders;
use styled_core::i18n::tr;
use styled_core::removal::Remove;
use styled_core::stash::StashKind;
use styled_core::store::{OwnEvent, Todo};
use styled_core::{quickadd, Rect};
use styled_platform::{apps, audio, awake, clipboard, folder, media, net, notify, power, taskbar, tray, util, wallpaper, wins};
use std::time::{Duration, Instant};

/// Where an action was started.
#[derive(Clone, Copy)]
pub struct At {
    pub monitor: isize,
    pub slot: Slot,
    pub from: Rect,
    pub x: f32,
    pub y: f32,
}

impl App {
    pub fn act(&mut self, a: Act, at: At) {
        // A menu is gone once something was chosen from it.
        if matches!(at.slot, Slot::Menu | Slot::Sub) && !matches!(a, Act::DeskMore(..)) {
            self.close_menu();
        }
        if !matches!(a, Act::Choose(_) | Act::None) {
            self.choose_keys(None);
        }
        match a {
            Act::None | Act::Slide(_) => {}
            Act::Open(What::Menu(m)) => {
                // A menu of the bar has nothing to do with the panel that is open next to it.
                if matches!(at.slot, Slot::Bar(i) if self.panel().is_some_and(|p| grows_from(&self.st, p) != Some(i))) {
                    self.close(false);
                }
                self.open_menu(What::Menu(m), at.monitor, at.x, at.y)
            }
            // It must not take the keyboard from whatever the screenshot is for.
            Act::Open(What::Shot) => self.open_soft(What::Shot, at.monitor, at.from),
            Act::Open(w) => {
                let from = matches!(w, What::Windows(_) | What::Folder(_)).then_some(at.from);
                self.open(w, Some(at.monitor), from)
            }
            Act::Toggle(w) => {
                if self.is_open(&w, at.monitor) && !self.soft {
                    self.close(true)
                } else {
                    let from = (crate::overlay::grows_from(&self.st, &w).is_none() && panel_owner(&w).is_some() || matches!(w, What::Widget(styled_core::config::Island::Apps) | What::Folder(_))
                        // On both bars, it opens where it was clicked.
                        || matches!(at.slot, Slot::Bar(_)) && self.top_button(at.monitor, &w).is_some())
                    .then_some(at.from);
                    self.open(w, Some(at.monitor), from)
                }
            }
            Act::Close if at.monitor == crate::frame::ID => self.shut_settings(),
            Act::Close => self.close(true),
            Act::Shrink => self.frame_small(),
            Act::RunGo => self.run_go(false),
            Act::RunList => self.run_list(),
            Act::RunPick(i) => self.run_pick(i),
            Act::RunBrowse => self.run_browse(),
            Act::Enlarge => self.frame_large(),

            Act::App(k) if self.st.folder(&k).is_some() => self.act(Act::Toggle(What::Folder(k)), at),
            Act::App(id) => self.app(&id, at.monitor),
            Act::Windows(id) => self.open(What::Windows(id), Some(at.monitor), Some(at.from)),
            Act::Launch(id) => self.find_or_start(id),
            Act::Admin(id) => self.launch(id, true),
            Act::NewWindow(id) => self.launch(id, false),
            Act::Pin(id) => {
                let mut v = self.st.pins().to_vec();
                if !v.contains(&id) {
                    v.push(id);
                }
                self.set(|c| c.bar.pins = Some(v));
            }
            Act::Unpin(id) => {
                let mut v = self.st.pins().to_vec();
                v.retain(|p| *p != id);
                self.set(|c| {
                    c.bar.pins = Some(v);
                    folders::take_out(&mut c.bar.folders, &id);
                });
            }
            Act::TakeOut(id) => {
                self.set(|c| folders::take_out(&mut c.bar.folders, &id));
                // One that is left alone needs no folder.
                if matches!(self.panel(), Some(What::Folder(k)) if self.st.folder(k).is_none()) {
                    self.close(true);
                }
            }
            Act::Unfold(k) => {
                self.close(true);
                self.set(|c| c.bar.folders.retain(|f| f.key() != k));
            }
            Act::StartPin(id, on) => {
                let mut v = crate::views::start::pinned(&self.st);
                v.retain(|p| *p != id);
                if on {
                    v.push(id);
                }
                self.set(|c| c.bar.start_pins = Some(v));
            }
            Act::Uninstall(id) => {
                self.expect();
                self.close(false);
                if let Some(a) = self.st.app(&id).cloned() {
                    if matches!(a.remove, Remove::Package(_)) {
                        self.say(&tr("Uninstalling {}").replace("{}", &a.name), "");
                    }
                    jobs::uninstall(&self.link, a);
                }
            }
            Act::HideApp(id) => self.set(|c| c.bar.hidden_apps.push(id)),
            Act::ChooseIcon(id) => {
                self.close(false);
                jobs::choose_icon(&self.link, id);
            }
            Act::ResetIcon(id) => self.set(|c| {
                c.bar.icons.remove(&id);
            }),
            Act::CloseApp(id) => {
                for h in self.windows_of(&id, at.monitor) {
                    wins::close(h);
                }
            }
            Act::EndTask(id) => {
                let mut pids: Vec<u32> = self.st.wins.iter().filter(|w| self.st.owner.get(&w.hwnd) == Some(&id)).map(|w| w.pid).collect();
                pids.sort_unstable();
                pids.dedup();
                let failed = pids.into_iter().filter(|p| !wins::end_task(*p)).count();
                if failed > 0 {
                    self.say(tr("Windows did not allow it"), &self.st.app_name(&id));
                }
            }
            Act::Terminal(admin) => {
                self.expect();
                self.close(false);
                util::thread("terminal", move || {
                    let there = std::env::var_os("LOCALAPPDATA").is_some_and(|d| std::path::Path::new(&d).join("Microsoft\\WindowsApps\\wt.exe").symlink_metadata().is_ok());
                    util::run(if there { "wt.exe" } else { "powershell.exe" }, "", admin);
                });
            }
            Act::Desk(id) => self.desk_run(id),
            Act::DeskMore(part, back) => self.desk_more(part, back, at),
            Act::EndProcess(pid) => {
                if !wins::end_task(pid) {
                    self.say(tr("Windows did not allow it"), "");
                }
            }
            Act::Window(h) => {
                self.close(false);
                self.bring(h);
            }
            Act::CloseWindow(h) => {
                wins::close(h);
                self.after(Tick::Windows, 200);
            }

            // The desktop is no place for a panel that is still going away.
            Act::ShowDesktop => {
                self.close(false);
                if !self.run.hands_off {
                    util::thread("desktop", wins::show_desktop);
                }
            }
            Act::EmptyBin => {
                self.close(true);
                if !self.run.hands_off {
                    util::thread("bin", folder::empty_bin);
                }
            }
            Act::Awake(on) => {
                self.set(|c| c.general.awake = if on { awake::started() } else { 0 });
                awake::keep(on);
                self.say(if on { tr("The PC stays awake") } else { tr("The PC may sleep again") }, "");
            }
            Act::Media(c) => {
                if c == media::Cmd::Toggle {
                    // Do not wait for the player to answer.
                    if let Some(t) = &mut self.st.track {
                        (t.position, t.at, t.playing) = (t.now(), Instant::now(), !t.playing);
                        self.dirty |= topic::MEDIA;
                    }
                }
                let _ = self.to.media.send(c);
            }
            Act::Leaf(l) => self.turn_leaf(l),
            Act::Mic => self.turn_mic(),
            Act::Timer(s) => self.timer(s, false),
            Act::Focus => self.timer(self.st.cfg.home.focus_minutes * 60, true),
            Act::TimerPause => {
                if let Some(t) = &mut self.st.timer {
                    match t.paused.take() {
                        Some(left) => t.ends = Instant::now() + left,
                        None => t.paused = Some(t.left()),
                    }
                }
                self.cancel(Tick::Second);
                self.dirty |= topic::TIMER;
            }
            Act::TimerStop => {
                self.st.timer = None;
                (self.st.pause, self.st.round) = (false, 0);
                self.cancel(Tick::Second);
                self.dirty |= topic::TIMER;
            }

            Act::Choose(s) => self.choose_keys(Some(s).filter(|s| self.st.choosing != Some(*s))),
            Act::Moving => {
                self.st.moving ^= true;
                self.dirty |= topic::VIEW;
            }
            Act::Isle => {
                self.st.isle_open ^= true;
                self.st.leaf = Leaf::Main;
                self.move_sound(if self.st.isle_open { "open" } else { "close" });
                self.cancel(Tick::Isle);
                // Opened without a pointer on it, nothing would ever leave it.
                if self.st.isle_open && !matches!(self.hover, Some((_, Slot::Isle, _))) {
                    self.after(Tick::Isle, 5000);
                }
                self.dirty |= topic::VIEW;
            }

            Act::Paste(id) => self.paste(id),
            Act::KeepSet => self.keep_set(),
            Act::OpenSet(name) => self.open_set(&name),
            Act::Emoji(t) => self.use_emoji(t, false),
            Act::Gif(id) => self.use_gif(&id, false),
            Act::ForgetGiphy => {
                self.set(|c| c.feeds.giphy.clear());
                self.forget_gifs();
            }
            Act::StashCopy(id) => self.copy_item(id),
            Act::Sort(s) => self.sort_clips(s),
            Act::Edit(p) => self.draw_on(p),
            Act::StashPin(id) => {
                if let Some(i) = self.st.stash.items.iter_mut().find(|i| i.id == id) {
                    i.pinned ^= true;
                }
                self.forget_pictures(vec![]);
            }
            Act::StashDelete(id) => {
                let gone = self.st.stash.remove(id, styled_platform::util::now());
                self.forget_pictures(gone);
            }
            Act::StashClear => {
                let gone = self.st.stash.clear(styled_platform::util::now());
                self.forget_pictures(gone);
                // Automatic checks leave the clipboard of the user alone.
                if !self.run.hands_off && !clipboard::clear(self.link_host()) {
                    self.say(tr("Windows kept its own clipboard history"), tr("Win+I, System, Clipboard clears it"));
                }
            }
            Act::TodoDone(i) => {
                if let Some(t) = self.st.todos.get_mut(i) {
                    t.done ^= true;
                }
                self.todos_changed();
            }
            Act::TodoDelete(i) => {
                if i < self.st.todos.len() {
                    self.st.todos.remove(i);
                }
                self.todos_changed();
            }
            Act::Agent(id) => {
                if self.st.toast.as_ref().is_some_and(|t| t.to == To::Thread(id.clone())) {
                    self.st.toast = None;
                    self.dirty |= topic::NOTES;
                }
                if let Some(link) = styled_platform::agents::root().and_then(|r| styled_platform::agents::link(&r, &id)) {
                    self.act(Act::Url(link), at);
                }
            }
            Act::NoteOpen(id) => {
                let mut note = self.st.notes.iter().find(|n| n.id == id).or(self.st.toast.as_ref().map(|t| &t.note)).cloned();
                if let Some(n) = self.st.call.take_if(|c| c.id == id) {
                    // It is taken or refused in the program. Its notification stays: without it the call might be over.
                    self.cancel(Tick::CallOver);
                    self.dirty |= topic::NOTES;
                    if let Some(w) = self.st.ringing.take() {
                        self.st.answered = Some(w);
                        self.st.isle_open = false;
                        return self.bring(w);
                    }
                    note = Some(n);
                } else {
                    self.dismiss(id);
                }
                self.st.isle_open = false;
                match note {
                    Some(notify::Note { link: Some(l), .. }) => self.act(Act::Url(l), at),
                    // The program opens just what it is about, if it can be told.
                    Some(notify::Note { aumid, back, .. }) if back.open.is_some() && !self.run.hands_off => {
                        let post = self.link.post(crate::jobs::Msg::Show);
                        util::thread("open", move || {
                            if !notify::tell(&aumid, &back.open.unwrap_or_default()) {
                                post(aumid);
                            }
                        });
                    }
                    Some(n) if !n.aumid.is_empty() => self.show(&self.st.sender(&n)),
                    _ => {}
                }
            }
            what @ (Act::HangUp | Act::Hush) => {
                let (Some(w), Some(t)) = (self.st.ringing, &mut self.st.talk) else { return };
                let label = if matches!(what, Act::HangUp) { Some(t.end.clone()) } else { t.mute.clone() };
                let Some(label) = label.filter(|l| !l.is_empty()) else { return };
                if matches!(what, Act::Hush) {
                    t.muted ^= true;
                    audio::hush(t.muted);
                }
                self.dirty |= topic::NOTES;
                util::thread("call", move || {
                    styled_platform::calls::press_in(w, &label);
                });
            }
            Act::NoteDismiss(id) => self.dismiss(id),
            Act::PickRing(i) => {
                self.commit_field();
                self.st.ring = i;
                self.show_dye(Dye::RINGS[i]);
                self.dirty |= topic::VIEW;
            }
            Act::Tune(t) => {
                self.set(|c| (c.alerts.tune, c.alerts.sound) = (t.into(), true));
                self.ring_out();
            }
            Act::LookCopy(picture) => self.look_copy(picture),
            Act::LookPaste => self.look_paste(),
            Act::LookBack => self.look_back(),
            Act::ChooseSound => jobs::choose_sound(&self.link),
            Act::PickCorner(i) => {
                self.st.corner = i;
                self.dirty |= topic::VIEW;
            }
            Act::AddPhoto => {
                let link = self.link().clone();
                let last = self.st.cfg.widgets.photos.last().cloned();
                util::thread("choose a picture", move || {
                    if let Some(f) = crate::explorer::choose_picture(last) {
                        let good = styled_platform::image::load(&f, 64).is_ok();
                        link.send(crate::jobs::Msg::Photo(good.then_some(f)));
                    }
                });
            }
            Act::NextPhoto => self.next_photo(),
            Act::ReadySetup(i) => self.setup_ready(i),
            Act::Setup(n) => self.setup_own(&n),
            Act::KeepSetup => self.setup_keep(),
            Act::ChooseWall => {
                crate::wall::choose(&self.link, self.st.cfg.wall.own().map(String::from));
            }
            Act::WindowsMoves(on) => {
                if styled_platform::util::set_animations(on) {
                    self.st.look.animations = on;
                    self.look();
                    self.restyle();
                    self.dirty |= topic::VIEW;
                } else {
                    self.say(tr("That did not work"), tr("Windows did not change its animations"));
                }
            }
            Act::ShotLook => {
                self.st.toast = None;
                self.dirty |= topic::NOTES;
                self.open(What::Shot, Some(at.monitor), None)
            }
            Act::NotesClear => {
                let _ = self.to.notes.send(notify::Cmd::Clear);
                self.st.notes.clear();
                self.waiting.clear();
                self.st.toast = None;
                self.dirty |= topic::NOTES;
            }
            Act::CopyCode => {
                if let Some(c) = self.st.code.clone() {
                    if self.copy(&c.digits) {
                        self.st.code = Some(Code { copied: true, until: Instant::now() + Duration::from_millis(1800), ..c });
                        self.dirty |= topic::PILL;
                    }
                }
            }

            Act::Day(d) => {
                self.st.day = d;
                self.dirty |= topic::VIEW;
            }
            Act::Month => {
                self.st.month ^= true;
                self.dirty |= topic::VIEW;
            }
            Act::EventDelete(i) => {
                if i < self.st.own.len() {
                    self.st.own.remove(i);
                }
                self.events_changed();
            }
            Act::Field(f) => self.set_field(Some(f)),
            Act::Submit(f) => self.submit(f),
            Act::Part(p) => {
                let on = self.st.part != Some(p);
                self.st.sift(on.then_some(p));
                self.dirty |= topic::SEARCH;
            }
            Act::Result(i) => {
                if let Some(h) = self.st.results.get(i).cloned() {
                    self.act(h.act, at);
                }
            }

            Act::Session(s) => {
                self.close(false);
                self.save();
                match s {
                    Session::Lock => util::session::lock(),
                    Session::Sleep => util::session::sleep(),
                    Session::SignOut => util::session::sign_out(),
                    Session::Restart => util::session::restart(),
                    Session::ShutDown => util::session::shut_down(),
                }
            }

            Act::Wifi(on) => {
                self.st.net.wifi = Some(on);
                let _ = self.to.net.send(net::Cmd::WifiPower(on));
                self.dirty |= topic::NET;
            }
            Act::Bluetooth(on) => {
                self.st.net.bluetooth = Some(on);
                let _ = self.to.net.send(net::Cmd::BluetoothPower(on));
                self.dirty |= topic::NET;
            }
            Act::Connect(ssid, ask) => {
                if ask {
                    self.st.drafts.insert(Field::WifiPassword, TextBox::default());
                    self.st.wifi_ask = Some(ssid);
                    self.set_field(Some(Field::WifiPassword));
                    self.dirty |= topic::VIEW;
                } else {
                    self.st.wifi_ask = None;
                    let _ = self.to.net.send(net::Cmd::Connect(ssid, None));
                }
            }
            Act::Disconnect => {
                let _ = self.to.net.send(net::Cmd::Disconnect);
            }
            Act::Output(id) => {
                self.st.sound.device.clone_from(&id);
                let _ = self.to.audio.send(audio::Cmd::Device(id));
                self.dirty |= topic::SOUND;
            }
            Act::Mixer => {
                self.st.mixer ^= true;
                self.hear_apps(self.st.mixer);
                self.dirty |= topic::SOUND;
            }
            Act::Mute => {
                self.st.sound.muted ^= true;
                let _ = self.to.audio.send(audio::Cmd::ToggleMute);
                self.dirty |= topic::SOUND;
            }
            Act::MuteApp(exe, on) => {
                for s in self.st.sound.sessions.iter_mut().filter(|s| s.exe == exe) {
                    s.muted = on;
                }
                let _ = self.to.audio.send(audio::Cmd::SessionMute(exe, on));
                self.dirty |= topic::SOUND;
            }
            Act::Mode(m) => {
                power::set_mode(m);
                self.st.mode = power::mode();
                self.dirty |= topic::POWER;
            }
            Act::Plan(id) => {
                power::set_plan(id);
                self.st.plans = power::plans();
                self.st.mode = power::mode();
                self.dirty |= topic::POWER;
            }

            Act::Tray(i) => {
                let again = self.tray_click.take().is_some_and(|(k, t)| k == i && t.elapsed() < tray::double_click_time());
                if !again {
                    self.tray_click = Some((i, Instant::now()));
                    self.later(Tick::TrayClick, tray::double_click_time().as_millis() as u64);
                }
                self.tray_icon(i, at, if again { tray::Click::Double } else { tray::Click::Left });
            }
            Act::TrayMenu(i) => self.tray_icon(i, at, tray::Click::Right),

            Act::Wallpaper(p) => util::thread("set wallpaper", move || {
                wallpaper::set(&p);
            }),
            Act::ScreenDay(d) => {
                self.st.screen_day = d.clamp(-59, 0);
                self.dirty |= topic::VIEW | topic::SCREEN;
            }
            Act::Url(u) => {
                self.expect();
                self.close(false);
                let shot = u.starts_with("ms-screenclip:");
                let ours = self.st.cfg.general.files;
                util::thread("open", move || {
                    if shot {
                        // Our own panel should not be in the picture.
                        std::thread::sleep(Duration::from_millis(350));
                    }
                    if !ours || !std::path::Path::new(&u).is_dir() || !crate::explorer::open(Some(&u)) {
                        util::open(&u);
                    }
                });
            }
            Act::Setting(way) => {
                self.expect();
                self.close(false);
                util::thread("open", move || {
                    styled_platform::options::open(&way);
                });
            }
            // These belong to the windows with files, which are processes of their own.
            Act::Files(_) => {}
            Act::Reveal(p) => {
                self.expect();
                self.close(false);
                let ours = self.st.cfg.general.files;
                util::thread("open", move || {
                    if !ours || !crate::explorer::show(&p) {
                        util::reveal(&p);
                    }
                });
            }
            Act::Copy(t) => {
                if self.copy(&t) {
                    self.close(true);
                    self.say(tr("Copied"), &t);
                    self.keep_own(t);
                }
            }
            Act::Town(t) => {
                self.st.drafts.insert(Field::Town, TextBox::default());
                self.set_field(None);
                self.set(|c| c.weather.town = Some(t));
            }
            Act::Set(f) => self.set(|c| f(c)),
            Act::Autostart(on) => {
                if let Err(e) = crate::install::set_autostart(on) {
                    self.say(tr("That did not work"), &e.message());
                }
                self.st.autostart = crate::install::autostart();
                self.dirty |= topic::VIEW;
            }
            Act::UseAccount(m) => {
                // Whoever connects it wants to see it.
                self.set(|c| {
                    match m {
                        Maker::Claude => c.ai.claude = true,
                        Maker::Codex => c.ai.codex = true,
                        Maker::Antigravity => c.ai.antigravity = true,
                    }
                    if !c.bar.order.contains(&Island::Ai) {
                        c.bar.order.push(Island::Ai);
                    }
                });
                crate::accounts::connect(m, &self.link);
            }
            Act::Dictate => self.dictate(),
            Act::ForgetKey => self.forget_key(),
            Act::Languages => self.show_tongues(),
            Act::Language(code) => self.choose_spoken(code),
            Act::InstallAi(m) => crate::accounts::install_app(m, &self.link),
            Act::LookForUpdate => self.look_for_update(),
            Act::Update => {
                if let (Some(r), false) = (self.st.update.newer().cloned(), self.st.update.busy()) {
                    self.st.update.stage = Stage::Fetching(0.0);
                    self.dirty |= topic::UPDATE;
                    crate::update::fetch(&self.link, r, self.run.trial);
                }
            }
            Act::ColorPicker => {
                self.close(false);
                crate::pick::colour(&self.link);
            }
            // Another process does it, because this one has to end for it.
            Act::SetUp(on) => {
                let how = if on { "--install" } else { "--uninstall" };
                let done = std::env::current_exe().and_then(|e| std::process::Command::new(e).arg(how).spawn());
                if let Err(e) = done {
                    self.say(tr("That did not work"), &e.to_string());
                }
            }
            Act::Quit => self.quit(),
            Act::RestartExplorer => util::thread("explorer", || {
                let mut pids: Vec<u32> = taskbar::explorer_bars().into_iter().map(wins::pid).collect();
                pids.dedup();
                for p in pids {
                    wins::end(p);
                }
                // Windows usually starts it again by itself.
                std::thread::sleep(Duration::from_secs(3));
                if taskbar::explorer_bars().is_empty() {
                    util::run("explorer.exe", "", false);
                }
            }),
        }
    }

    fn windows_of(&self, id: &str, monitor: isize) -> Vec<isize> {
        self.st.windows_on(id, monitor).iter().map(|w| w.hwnd).collect()
    }
    /// A click on an app: start it, bring it forward, put it away, or go to its next window.
    fn app(&mut self, id: &str, monitor: isize) {
        let w = self.windows_of(id, monitor);
        let front = w.iter().position(|h| *h == self.st.active);
        let away = front.is_some_and(|i| self.st.wins.iter().any(|x| x.hwnd == w[i] && x.minimized));
        let Some(first) = w.first().copied() else {
            return self.launch(id.to_string(), false);
        };
        match front.filter(|_| !away) {
            Some(i) if w.len() == 1 => {
                self.close(false);
                self.poke(id, Poke::Dip);
                self.put_away(w[i]);
            }
            Some(_) => {
                self.close(false);
                self.poke(id, Poke::Front);
                // The one at the very back comes next, so clicking again goes through all of them.
                self.bring(*w.last().unwrap());
            }
            None => {
                self.close(false);
                self.poke(id, Poke::Front);
                self.bring(first);
            }
        }
    }
    /// A click on something an app said: bring it forward. Unlike a click on its icon, this never puts it away.
    pub fn show(&mut self, id: &str) {
        // On whatever screen it is.
        let all: Vec<isize> = self.st.wins.iter().filter(|w| self.st.owner.get(&w.hwnd).is_some_and(|o| o == id)).map(|w| w.hwnd).collect();
        let Some(w) = styled_core::tasks::to_show(&all, self.st.active) else {
            return self.launch(id.to_string(), false);
        };
        self.close(false);
        self.poke(id, Poke::Front);
        self.bring(w);
    }
    /// Chosen in Start or the search. Started once more, many apps only tell the window they have, and that stays
    /// minimised or behind a game.
    fn find_or_start(&mut self, id: String) {
        let mut all = self.st.wins.iter().filter(|w| self.st.owner.get(&w.hwnd) == Some(&id)).peekable();
        let hidden = all.peek().is_some() && (self.covered.contains(&self.here()) || all.all(|w| wins::away(w.hwnd)));
        if hidden { self.show(&id) } else { self.launch(id, false) }
    }
    fn launch(&mut self, id: String, admin: bool) {
        self.expect();
        self.close(false);
        self.starts(&id);
        // Windows asks before it starts something as an administrator, and nobody knows for how long.
        if !admin {
            self.cover(&id);
        }
        let ours = self.st.cfg.general.files && !admin && id == styled_core::tasks::EXPLORER;
        util::thread("launch", move || {
            if !ours || !crate::explorer::open(None) {
                apps::launch(&id, admin);
            }
        });
    }
    /// A new window with files, whether there are others or not.
    pub fn do_launch_files(&mut self) {
        self.launch(styled_core::tasks::EXPLORER.into(), false);
    }
    fn timer(&mut self, secs: i64, focus: bool) {
        self.st.timer = Some(Timer { total: secs, ends: Instant::now() + Duration::from_secs(secs.max(1) as u64), paused: None, focus });
        (self.st.pause, self.st.round) = (false, 0);
        self.cancel(Tick::Second);
        self.dirty |= topic::TIMER;
        if self.panel().is_some_and(What::searches) {
            self.close(true);
        }
    }
    pub fn dismiss(&mut self, id: u32) {
        if id != 0 {
            let _ = self.to.notes.send(notify::Cmd::Remove(id));
            self.st.notes.retain(|n| n.id != id);
        }
        if self.st.toast.as_ref().is_some_and(|t| t.note.id == id) {
            self.st.toast = None;
        }
        self.waiting.retain(|n| n.id != id);
        self.next_note();
        self.dirty |= topic::NOTES;
    }
    fn tray_icon(&mut self, i: usize, at: At, c: tray::Click) {
        // Keyboard users can have their pointer on an entirely different monitor.
        if let (Some(t), Some(screen)) = (self.st.tray.get(i).cloned(), self.screen(at.monitor)) {
            let x = screen.m.x + (at.x * screen.scale).round() as i32;
            let y = screen.m.y + (at.y * screen.scale).round() as i32;
            // Some programs open their menu with the left button too.
            if c == tray::Click::Right || self.shown.panel.is_none() {
                self.begin_tray_menu(screen.input, t.hwnd, tray::owner_pid(&t));
            }
            tray::click(&t, c, x, y);
        }
    }
    pub fn copy(&self, t: &str) -> bool {
        // Automatic checks leave the user's clipboard alone.
        if self.run.hands_off {
            return true;
        }
        clipboard::write(self.link_host(), &clipboard::Clip::Text(t.into()))
    }
    fn todos_changed(&mut self) {
        self.unsaved.todos = true;
        self.after(Tick::Save, 500);
        self.dirty |= topic::LISTS;
    }
    fn events_changed(&mut self) {
        self.unsaved.own = true;
        self.after(Tick::Save, 500);
        self.dirty |= topic::AGENDA;
    }

    /// Enter in a field, or the button next to it.
    pub fn submit(&mut self, f: Field) {
        let text = self.st.draft(f).trim().to_string();
        let clear = |a: &mut App| {
            a.st.drafts.insert(f, TextBox::default());
            a.dirty |= topic::EDIT;
        };
        match f {
            Field::Search | Field::Filter | Field::Clips | Field::Setting | Field::Run => {}
            Field::Tongue => self.first_tongue(),
            // Of the windows with files.
            Field::Files | Field::FilePath | Field::FileName | Field::PropName | Field::PropTarget | Field::PropArgs | Field::PropIn | Field::PropNote | Field::PropUrl | Field::PropKey => {}
            Field::Gemini => {
                if !text.is_empty() && self.take_key(&text) {
                    clear(self);
                    self.set_field(None);
                }
            }
            Field::Todo | Field::Agenda => {
                let today = self.st.today();
                let Some(e) = quickadd::parse(&text, today) else { return };
                // On another day's page a day has to be named only to mean a different one.
                let day = if f == Field::Agenda && e.day == today { self.st.day } else { e.day };
                match (f, e.minutes) {
                    (Field::Todo, None) => {
                        self.st.todos.push(Todo { text: e.title, done: false, day });
                        self.todos_changed();
                    }
                    (_, m) => {
                        self.st.own.push(OwnEvent { title: e.title, start: day.at(m.unwrap_or(0)) });
                        self.events_changed();
                        if f == Field::Todo {
                            self.st.day = day;
                        }
                    }
                }
                clear(self);
            }
            Field::Timer => {
                if let Some(s) = quickadd::duration(&text) {
                    clear(self);
                    self.set_field(None);
                    self.timer(s, false);
                }
            }
            Field::WifiPassword => {
                if let Some(ssid) = self.st.wifi_ask.take() {
                    let _ = self.to.net.send(net::Cmd::Connect(ssid, Some(self.st.draft(f).to_string())));
                }
                clear(self);
                self.set_field(None);
                self.dirty |= topic::VIEW;
            }
            Field::Layout => self.keep_set(),
            Field::Setup => self.setup_keep(),
            Field::Folder(_) => self.close(true),
            Field::Town => {
                if let Some(t) = self.st.towns.first().cloned() {
                    clear(self);
                    self.set_field(None);
                    self.set(|c| c.weather.town = Some(t));
                }
            }
            Field::Calendar => {
                let url = text.replacen("webcal://", "https://", 1);
                if url.starts_with("http://") {
                    self.say(tr("Only addresses that start with https:// work"), "");
                } else if url.starts_with("https://") {
                    clear(self);
                    self.set_field(None);
                    self.set(|c| {
                        if !c.feeds.calendars.contains(&url) {
                            c.feeds.calendars.push(url)
                        }
                    });
                }
            }
            Field::Giphy => {
                // They are letters and digits; anything else was copied along with it.
                let key: String = text.chars().filter(char::is_ascii_alphanumeric).collect();
                if key.len() < 16 || key.len() > 64 {
                    if !text.is_empty() {
                        self.say(tr("That is not a GIPHY key"), "");
                    }
                    return;
                }
                clear(self);
                self.set(|c| c.feeds.giphy = key);
                self.forget_gifs();
                if self.panel() == Some(&What::Clips) {
                    self.sort_clips(self.st.sort);
                } else {
                    self.set_field(None);
                }
            }
            Field::Limits => {
                // Explorer copies paths in quotes.
                let from = text.trim().trim_matches('"').to_string();
                if from.starts_with("http://") {
                    self.say(tr("Only addresses that start with https:// work"), "");
                } else if from.starts_with("https://") || std::path::Path::new(&from).is_file() {
                    clear(self);
                    self.set_field(None);
                    self.set(|c| {
                        if !c.ai.sources.contains(&from) {
                            c.ai.sources.push(from)
                        }
                    });
                } else if !from.is_empty() {
                    self.say(tr("There is no such file"), &from);
                }
            }
            Field::Name | Field::Font | Field::Github | Field::Colour(_) => self.set_field(None),
        }
    }
    pub fn set_dye(&mut self, of: Dye, hex: String) {
        self.set(|c| match (of, of.ring()) {
            (_, Some(i)) => c.widgets.rings[i] = hex,
            (Dye::Bell, _) => c.alerts.badge_colour = hex,
            _ => c.look.icon = hex,
        });
    }
    /// The field says what the colour is, however it was chosen.
    pub fn show_dye(&mut self, of: Dye) {
        let hex = self.st.dye(of).hex();
        self.st.drafts.insert(Field::Colour(of), TextBox::new(&hex));
        self.dirty |= topic::EDIT;
    }
    /// Fields that hold a setting take effect when they are left.
    pub fn commit_field(&mut self) {
        let Some(f) = self.st.field else { return };
        let t = self.st.draft(f).trim().to_string();
        match f {
            Field::Name => self.set(|c| c.general.name = t),
            Field::Folder(id) => self.set(|c| {
                if let Some(f) = c.bar.folders.iter_mut().find(|f| f.id == id) {
                    f.name = t.chars().take(30).collect();
                }
            }),
            Field::Font => self.set(|c| c.look.font = t),
            Field::Colour(of) => {
                if let Some(col) = styled_core::color::Color::parse(&t) {
                    self.set_dye(of, col.hex());
                }
                self.show_dye(of);
            }
            Field::Github => {
                // A pasted address of the profile is fine too.
                let name = t.trim_end_matches('/').rsplit(['/', '@']).next().unwrap_or("").to_string();
                self.set(|c| c.feeds.github = name)
            }
            _ => {}
        }
    }

    /// The colour under the pointer, and the click that takes it.
    pub fn picked(&mut self, p: Option<(styled_core::color::Color, i32, i32, bool)>) {
        self.shown.picker = None;
        self.dirty |= topic::VIEW;
        let Some((c, x, y, taken)) = p else { return };
        let hex = c.hex();
        if taken {
            self.copy(&hex);
            self.keep(StashKind::Text(hex.clone()));
            self.say(tr("Copied"), &hex);
        } else {
            self.cursor_tip(hex, x, y);
        }
    }

    /// To-dos ticked off before today have done their duty.
    pub fn tidy(&mut self) {
        let today = self.st.today();
        self.st.todos.retain(|t| !(t.done && t.day < today));
        let old = self.st.now - 90 * 86400;
        self.st.own.retain(|e| e.start > old);
    }
}
