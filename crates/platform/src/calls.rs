//! Calls that ring or go on in a window of their program, and the buttons of one that is on.
use crate::util::{file_stem, id, process_path};
use crate::{wins, Post};
use styled_core::toast::{says, Call};
use std::cell::RefCell;
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::Variant::VARIANT;
use windows::Win32::UI::Accessibility::*;
use windows::Win32::UI::WindowsAndMessaging::*;

/// Programs that send no notification for a call but open a window of their own.
pub const OWN_WINDOW: &[&str] = &["whatsapp"];

/// Programs whose calls may have a window of their own, which is theirs to show.
pub const OTHERS: &[&str] = &["telegram", "signal", "messenger", "instagram", "viber", "skype", "ms-teams", "slack"];
/// Calls on these sites open a small window of the browser.
const BROWSERS: &[&str] = &["chrome", "msedge", "brave", "firefox", "opera", "vivaldi"];
const SITES: &[&str] = &["messenger", "instagram", "facebook", "whatsapp", "call"];

/// A window of a call.
#[derive(Clone, Debug, PartialEq)]
pub struct Ring {
    pub win: isize,
    pub aumid: String,
    pub who: String,
    /// "Voice call", or whatever else it says.
    pub about: String,
    pub stage: Stage,
}
#[derive(Clone, Debug, PartialEq)]
pub enum Stage {
    Rings(Call),
    On(Talk),
}
/// A call that was answered: its buttons.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Talk {
    /// Empty until the program is through with answering.
    pub end: String,
    pub mute: Option<String>,
    pub muted: bool,
    /// There is something to see in the window.
    pub video: bool,
}

/// Tells of calls in windows of `programs`, and `None` when one is over. Costs nothing until such a
/// program shows a window.
pub fn watch(programs: &'static [&'static str], post: Post<Option<Ring>>) {
    /// How long a new window may take to get its buttons.
    const NEW: Duration = Duration::from_secs(6);
    /// Between ringing and talking there may be neither the one's buttons nor the other's.
    const GAP: Duration = Duration::from_secs(5);
    thread_local! {
        static PROGRAMS: RefCell<&'static [&'static str]> = const { RefCell::new(&[]) };
        static SHOWN: RefCell<Vec<(isize, Instant)>> = const { RefCell::new(vec![]) };
    }
    fn look_at(h: isize) {
        SHOWN.with_borrow_mut(|s| {
            s.retain(|x| x.0 != h);
            s.push((h, Instant::now()));
        });
    }
    unsafe extern "system" fn hook(_: HWINEVENTHOOK, _: u32, h: HWND, obj: i32, child: i32, _: u32, _: u32) {
        if obj != OBJID_WINDOW.0 || child != 0 || h.is_invalid() || unsafe { GetAncestor(h, GA_ROOT) } != h {
            return;
        }
        let name = process_path(wins::pid(h)).map(|p| file_stem(&p).to_lowercase()).unwrap_or_default();
        if name == "shellexperiencehost" {
            return crate::banner::shown(h);
        }
        if PROGRAMS.with_borrow(|p| p.iter().chain(OTHERS).chain(BROWSERS).any(|p| name.starts_with(p))) {
            look_at(id(h));
            // We are called from inside `GetMessageW`, which goes on waiting unless there is a message.
            let _ = unsafe { PostMessageW(None, WM_NULL, WPARAM(0), LPARAM(0)) };
        }
    }
    crate::util::thread("calls", move || unsafe {
        PROGRAMS.set(programs);
        for e in [EVENT_OBJECT_SHOW, EVENT_OBJECT_UNCLOAKED] {
            SetWinEventHook(e, e, None, Some(hook), 0, 0, WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS);
        }
        let mut now: Option<Ring> = None;
        let mut missed: Option<Instant> = None;
        // Who it was a moment ago: the window of an answered call may not say.
        let mut last: Option<(String, String, Instant)> = None;
        let (mut timer, mut every) = (0, 0);
        let mut m = MSG::default();
        while GetMessageW(&mut m, None, 0, 0).as_bool() {
            DispatchMessageW(&m);
            if m.message == WM_TIMER || m.message == WM_NULL {
                let mut new = now.as_ref().and_then(|r| call_in(r.win));
                if new.is_none() {
                    let all = SHOWN.with_borrow_mut(|s| {
                        s.retain(|x| x.1.elapsed() < NEW);
                        s.clone()
                    });
                    new = all.into_iter().find_map(|x| call_in(x.0));
                }
                if let Some(r) = &mut new {
                    missed = None;
                    if let Some((who, about, at)) = &last {
                        remember(r, who, about, now.as_ref().is_some_and(|n| n.win == r.win), at.elapsed());
                    }
                    last = Some((r.who.clone(), r.about.clone(), Instant::now()));
                    SHOWN.with_borrow_mut(|s| s.retain(|x| x.0 != r.win));
                } else if let Some(r) = &now {
                    let since = *missed.get_or_insert_with(Instant::now);
                    if IsWindowVisible(crate::util::hwnd(r.win)).as_bool() && since.elapsed() < GAP {
                        new.clone_from(&now);
                    }
                }
                if new != now {
                    post(new.clone());
                    // It may go on in the same window all the same.
                    if let (Some(r), None) = (&now, &new) {
                        look_at(r.win);
                    }
                    missed = None;
                    now = new;
                }
            }
            let want = match &now {
                Some(Ring { stage: Stage::On(_), .. }) if missed.is_none() => 600,
                None if SHOWN.with_borrow(|s| s.is_empty()) => 0,
                _ => 200,
            };
            if want != every {
                if timer != 0 {
                    let _ = KillTimer(None, timer);
                }
                timer = if want == 0 { 0 } else { SetTimer(None, 0, want, None) };
                every = want;
            }
        }
    });
}

/// What a window said before counts where it says less now: it is rebuilt when the call is answered, and may be
/// caught in the middle of that. `same`: it is still the window from a moment ago.
fn remember(r: &mut Ring, who: &str, about: &str, same: bool, ago: Duration) {
    let on = matches!(r.stage, Stage::On(_));
    if who.is_empty() || !same && !(on && ago < Duration::from_secs(20)) {
        return;
    }
    // While it rings a full answer beats what was said before; while one talks there is a clock among the words.
    if on || r.about.is_empty() {
        r.who = who.into();
        r.about = about.into();
    }
    if let Stage::On(t) = &mut r.stage {
        t.video |= r.about.to_lowercase().contains("video");
    }
}

/// The call in a window: one that rings has a button to answer and another to refuse, one that is on has one to end it.
fn call_in(win: isize) -> Option<Ring> {
    unsafe {
        let h = crate::util::hwnd(win);
        if !IsWindowVisible(h).as_bool() || wins::cloaked(h) {
            return None;
        }
        let program = process_path(wins::pid(h)).map(|p| file_stem(&p).to_lowercase()).unwrap_or_default();
        let is = |l: &[&str]| l.iter().any(|p| program.starts_with(p));
        // Most windows of a browser are no calls, and looking into them costs something.
        if is(BROWSERS) && !SITES.iter().any(|s| wins::title(win).to_lowercase().contains(s)) {
            return None;
        }
        let a: IUIAutomation = CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER).ok()?;
        let w = a.ElementFromHandle(h).ok()?;
        let all = |kind: UIA_CONTROLTYPE_ID| -> Option<Vec<IUIAutomationElement>> {
            let v = w.FindAll(TreeScope_Descendants, &a.CreatePropertyCondition(UIA_ControlTypePropertyId, &VARIANT::from(kind.0)).ok()?).ok()?;
            Some((0..v.Length().ok()?).filter_map(|i| v.GetElement(i).ok()).collect())
        };
        let name = |e: &IUIAutomationElement| e.CurrentName().map(|n| n.to_string().trim().to_string()).unwrap_or_default();
        let buttons: Vec<String> = all(UIA_ButtonControlTypeId)?.iter().map(name).collect();
        let stage = stage(&buttons)?;
        let texts = all(UIA_TextControlTypeId).unwrap_or_default();
        let texts: Vec<_> = texts.iter().map(|t| (t.CurrentAutomationId().map(|i| i.to_string()).unwrap_or_default(), name(t), t.CurrentBoundingRectangle().map_or(0, |r| r.bottom - r.top))).collect();
        let (who, about) = words(texts, &wins::title(win));
        Some(Ring { win, aumid: wins::process_aumid(wins::pid(h)).unwrap_or_default(), who, about, stage })
    }
}

/// Programs that play a sound of their own and say they are silent.
pub const DISCORD: &[&str] = &["discord"];

fn stage(buttons: &[String]) -> Option<Stage> {
    let find = |f: &dyn Fn(&str) -> bool| buttons.iter().find(|b| f(&b.to_lowercase())).cloned();
    if let (Some(accept), Some(no)) = (find(&|b| says(b) == Some(true)), find(&|b| says(b) == Some(false))) {
        return Some(Stage::Rings(Call { accept, decline: Some(no) }));
    }
    let end = find(&|b| ["end call", "leave call", "hang up", "zako"].iter().any(|w| b.starts_with(w)))?;
    let mute = find(&|b| b.starts_with("mute") || b.starts_with("unmute"));
    let muted = mute.as_ref().is_some_and(|m| m.to_lowercase().starts_with("unmute"));
    Some(Stage::On(Talk { end, mute, muted, video: find(&|b| b.starts_with("turn off camera")).is_some() }))
}

/// Who is calling, and what else is said, from the words in the window: their ids, themselves and their heights.
fn words(texts: Vec<(String, String, i32)>, title: &str) -> (String, String) {
    let own = |t: &str| OWN_WINDOW.contains(&t.to_lowercase().as_str());
    let by_id = |id: &str| texts.iter().find(|t| t.0 == id && !t.1.is_empty()).map(|t| t.1.clone());
    // WhatsApp gives them names.
    if let Some(who) = by_id("ConvoName") {
        return (who, by_id("CallType").unwrap_or_default());
    }
    // Elsewhere the name is written largest. The letters in place of a picture are larger still, a clock is no name,
    // and the program's own name is no news.
    let other = |t: &str| t.chars().count() <= 2 && t.chars().all(|c| c.is_uppercase()) || t.chars().all(|c| c.is_ascii_digit() || c == ':');
    let texts: Vec<_> = texts.iter().filter(|(_, t, _)| !t.is_empty() && !other(t) && !own(t)).collect();
    let largest = texts.iter().map(|t| t.2).max().unwrap_or(0);
    let Some(i) = texts.iter().position(|t| t.2 == largest) else {
        return (if own(title) { "" } else { title }.into(), String::new());
    };
    let about = texts.iter().skip(i + 1).find(|t| t.1 != texts[i].1).map(|t| t.1.clone()).unwrap_or_default();
    (texts[i].1.clone(), about)
}

/// Press the button called `label` in that window.
pub fn press_in(win: isize, label: &str) -> bool {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED).ok();
        let go = || -> Result<()> {
            let a: IUIAutomation = CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER)?;
            let button = a.CreateAndCondition(
                &a.CreatePropertyCondition(UIA_ControlTypePropertyId, &VARIANT::from(UIA_ButtonControlTypeId.0))?,
                &a.CreatePropertyCondition(UIA_NamePropertyId, &VARIANT::from(BSTR::from(label)))?,
            )?;
            let b = a.ElementFromHandle(crate::util::hwnd(win))?.FindFirst(TreeScope_Descendants, &button)?;
            b.GetCurrentPatternAs::<IUIAutomationInvokePattern>(UIA_InvokePatternId)?.Invoke()
        };
        go().is_ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::notify::{self, Event};
    use std::sync::mpsc::channel;
    use windows::Win32::Graphics::Gdi::*;
    use windows::Data::Xml::Dom::XmlDocument;
    use windows::UI::Notifications::*;

    #[test]
    fn finds_the_name_in_the_window() {
        let t = |v: &[(&str, i32)]| words(v.iter().map(|x| (String::new(), x.0.to_string(), x.1)).collect(), "WhatsApp");
        assert_eq!(t(&[("WhatsApp", 16), ("AK", 60), ("Anna Kowalska", 28), ("Voice call", 18)]), ("Anna Kowalska".into(), "Voice call".into()));
        assert_eq!(t(&[("WhatsApp", 16), ("12:07", 22)]), (String::new(), String::new()));
        let id = |i: &str, t: &str, h| (i.to_string(), t.to_string(), h);
        let own = vec![id("WhatsAppLabel", "WhatsApp", 16), id("", "Something large", 40), id("ConvoName", "Jo", 28), id("CallType", "Voice call", 22)];
        assert_eq!(words(own, "WhatsApp"), ("Jo".into(), "Voice call".into()), "a short name is a name when it says so");
    }
    #[test]
    fn remembers_who_is_calling() {
        let ring = |who: &str, about: &str, stage| Ring { win: 1, aumid: String::new(), who: who.into(), about: about.into(), stage };
        let rings = || Stage::Rings(Call { accept: "Accept call".into(), decline: None });
        let said = |mut r: Ring, same, secs| {
            remember(&mut r, "Jo", "Video call", same, Duration::from_secs(secs));
            (r.who, matches!(r.stage, Stage::On(t) if t.video))
        };
        assert_eq!(said(ring("Practice", "", rings()), true, 0).0, "Jo", "caught while it is rebuilt");
        assert_eq!(said(ring("Anna", "Voice call", rings()), false, 5).0, "Anna", "another call");
        assert_eq!(said(ring("Some words", "00:01", Stage::On(Talk::default())), true, 1), ("Jo".into(), true));
        assert_eq!(said(ring("", "", Stage::On(Talk::default())), false, 3), ("Jo".into(), true), "answered in another window");
        assert_eq!(said(ring("Anna", "", Stage::On(Talk::default())), false, 90), ("Anna".into(), false));
    }
    #[test]
    fn knows_a_call_by_its_buttons() {
        let s = |v: &[&str]| stage(&v.iter().map(|b| b.to_string()).collect::<Vec<_>>());
        assert!(matches!(s(&["Close", "Mute microphone", "Device settings", "Accept call", "Decline call"]), Some(Stage::Rings(c)) if c.accept == "Accept call"));
        let on = |mute: &str, muted, video| Some(Stage::On(Talk { end: "End call".into(), mute: Some(mute.into()), muted, video }));
        assert_eq!(s(&["Close", "Turn on camera", "Camera settings", "Mute microphone", "End call"]), on("Mute microphone", false, false));
        assert_eq!(s(&["Turn off camera", "Unmute microphone", "End call"]), on("Unmute microphone", true, true));
        assert_eq!(s(&["Close", "New chat", "Mute microphone"]), None);
    }


    /// Opens a real window for a moment: `cargo test -p styled-platform window_of_its_own -- --ignored`.
    #[test]
    #[ignore]
    fn answers_a_call_in_a_window_of_its_own() {
        let (tx, seen) = channel();
        watch(&["powershell"], std::sync::Arc::new(move |r| {
            let _ = tx.send(r);
        }));
        std::thread::sleep(Duration::from_millis(500));
        let script = "Add-Type -AssemblyName System.Windows.Forms; $f=New-Object Windows.Forms.Form; $l=New-Object Windows.Forms.Label; $l.Text='Nobody'; $f.Controls.Add($l); \
            $y=0; foreach($n in 'Decline call','Accept call'){ $y+=40; $b=New-Object Windows.Forms.Button; $b.Text=$n; $b.Top=$y; $b.Width=150; $b.add_Click({ if($this.Text -eq 'Accept call'){ $f.Tag=7 }; $f.Close() }); $f.Controls.Add($b) }; \
            $t=New-Object Windows.Forms.Timer; $t.Interval=9000; $t.add_Tick({$f.Close()}); $t.Start(); [void]$f.ShowDialog(); exit [int]$f.Tag";
        let mut p = std::process::Command::new("powershell").args(["-NoProfile", "-Command", script]).spawn().unwrap();
        let r = seen.recv_timeout(Duration::from_secs(9)).unwrap().unwrap();
        let Stage::Rings(call) = &r.stage else { panic!("{r:?}") };
        assert_eq!((r.who.as_str(), call.accept.as_str(), call.decline.as_deref()), ("Nobody", "Accept call", Some("Decline call")));
        // It is left where it is, as its program shows it.
        std::thread::sleep(Duration::from_millis(1500));
        unsafe {
            let (h, mut at) = (crate::util::hwnd(r.win), RECT::default());
            GetWindowRect(h, &mut at).unwrap();
            assert!(!MonitorFromRect(&at, MONITOR_DEFAULTTONULL).is_invalid() && GetWindowRgnBox(h, &mut at) == RGN_ERROR, "all of it is to be seen");
        }
        assert!(press_in(r.win, &call.accept));
        assert_eq!(seen.recv_timeout(Duration::from_secs(3)), Ok(None), "it rings no more");
        assert_eq!(p.wait().unwrap().code(), Some(7), "the right button");
    }

    /// Shows a real notification for a moment: `cargo test -p styled-platform call_in_a_not -- --ignored`.
    #[test]
    #[ignore]
    fn sees_a_call_in_a_notification() {
        const TITLE: &str = "Styled test call";
        let xml = XmlDocument::new().unwrap();
        xml.LoadXml(&HSTRING::from(format!(
            r#"<toast scenario="incomingCall" launch="click"><visual><binding template="ToastGeneric"><text>{TITLE}</text><text>Nobody is calling, this goes away by itself</text></binding></visual><audio silent="true"/><actions><action content="Decline" arguments="no"/><action content="Accept" arguments="yes"/></actions></toast>"#
        )))
        .unwrap();
        let toast = ToastNotification::CreateToastNotification(&xml).unwrap();
        // Windows wants to know a program for every notification.
        let who = h!(r"{1AC14E77-02E7-4E5D-B744-2EB1AE5198B7}\WindowsPowerShell\v1.0\powershell.exe");
        let by = ToastNotificationManager::CreateToastNotifierWithId(who).unwrap();
        by.Show(&toast).unwrap();
        let (tx, seen) = channel();
        let _look = notify::start(std::sync::Arc::new(move |e| {
            let _ = tx.send(e);
        }));
        let until = Instant::now() + Duration::from_secs(10);
        let mut call = None;
        while call.is_none() && Instant::now() < until {
            if let Ok(Event::All(v, _)) = seen.recv_timeout(Duration::from_secs(1)) {
                call = v.into_iter().find(|n| n.title == TITLE).and_then(|n| n.call);
            }
        }
        println!("seen as a call: {call:?}");
        let _ = by.Hide(&toast);
        assert_eq!(call.map(|c| c.accept).as_deref(), Some("Accept"));
    }
}
