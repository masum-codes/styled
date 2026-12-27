//! Notifications that other apps show.
use crate::sqlite::Db;
use crate::Post;
use styled_core::toast::{back, call, calls_in_words, face, lines, link, Back, Call, Face};
use std::collections::HashSet;
use std::ffi::CStr;
use std::path::Path;
use std::sync::mpsc::{channel, RecvTimeoutError, Sender};
use std::time::Duration;
use windows::core::*;
use windows::UI::Notifications::Management::*;
use windows::UI::Notifications::*;
use windows::Win32::Foundation::PROPERTYKEY;
use windows::Win32::System::Com::*;
use windows::Win32::System::Registry::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE};
use windows::Win32::UI::Notifications::*;
use windows::Win32::UI::Shell::{IShellItem2, SHCreateItemFromParsingName};

#[derive(Clone, Debug, PartialEq)]
pub struct Note {
    pub id: u32,
    pub app: String,
    pub aumid: String,
    pub title: String,
    pub body: String,
    /// Seconds since 1970, UTC.
    pub at: i64,
    pub face: Option<Face>,
    /// Where a click leads, when the notification says so itself.
    pub link: Option<String>,
    /// Somebody is calling.
    pub call: Option<Call>,
    pub back: Back,
}
impl Note {
    /// A call known from its words alone.
    pub fn in_words(&self) -> bool {
        self.call.as_ref().is_some_and(|c| c.accept.is_empty())
    }
}
#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    /// Windows does not let us read them.
    Denied,
    /// Everything there is, and which of it is new.
    All(Vec<Note>, Vec<u32>),
}
#[derive(Clone, Copy, Debug)]
pub enum Cmd {
    Look,
    Remove(u32),
    Clear,
}

/// Read them from the list that Windows itself keeps. The official way to the words of a notification brings
/// some builds of Windows 11 down, along with whoever asked, as soon as there are three of them. It also leaves
/// out the pictures. `None` when the list cannot be read or looks different than expected. `known` are those
/// from the last time.
fn read(ids: &[u32], known: &[Note]) -> Option<Vec<Note>> {
    const ONE: &CStr = c"SELECT n.Payload, h.PrimaryId, n.ArrivalTime FROM Notification n JOIN NotificationHandler h ON h.RecordId = n.HandlerId WHERE n.Id = ?1 ORDER BY n.ArrivalTime DESC LIMIT 1";
    let dir = std::env::var_os("LOCALAPPDATA")?;
    let db = Db::open(&Path::new(&dir).join(r"Microsoft\Windows\Notifications\wpndatabase.db"))?;
    let mut out = vec![];
    for id in ids {
        let Some([xml, sender, at]) = db.rows(ONE, *id as i64)?.pop().and_then(|r| <[String; 3]>::try_from(r).ok()) else { continue };
        let mut lines = lines(&xml);
        let title = if lines.is_empty() { String::new() } else { lines.remove(0) };
        out.push(Note {
            id: *id,
            app: known.iter().find(|n| n.aumid == sender).map_or_else(|| crate::apps::sender_name(&sender), |n| n.app.clone()),
            // Without names for the buttons: the program is opened for it.
            call: call(&xml, sender.contains("WhatsApp")).or_else(|| {
                let words: Vec<&str> = std::iter::once(title.as_str()).chain(lines.iter().map(String::as_str)).collect();
                calls_in_words(&sender, &words).then(|| Call { accept: String::new(), decline: None })
            }),
            aumid: sender,
            title,
            body: lines.join("\n"),
            at: at.parse::<i64>().unwrap_or(0) / 10_000_000 - 11_644_473_600,
            face: face(&xml),
            link: link(&xml),
            back: back(&xml),
        });
    }
    Some(out)
}
/// The official way, in case the other one stops working.
fn ask(n: &UserNotification) -> Result<Note> {
    // Windows does not say who sent it when the program was not installed as a package.
    let info = n.AppInfo().ok();
    let mut lines = vec![];
    for b in n.Notification()?.Visual()?.Bindings()? {
        for t in b.GetTextElements()? {
            let t = t.Text()?.to_string();
            if !t.trim().is_empty() {
                lines.push(t.trim().to_string());
            }
        }
    }
    let title = if lines.is_empty() { String::new() } else { lines.remove(0) };
    Ok(Note {
        id: n.Id()?,
        app: info.as_ref().and_then(|i| i.DisplayInfo().ok()?.DisplayName().ok()).map(|s| s.to_string()).unwrap_or_default(),
        aumid: info.and_then(|i| i.AppUserModelId().ok()).map(|s| s.to_string()).unwrap_or_default(),
        title,
        body: lines.join("\n"),
        at: n.CreationTime()?.UniversalTime / 10_000_000 - 11_644_473_600,
        face: None,
        link: None,
        call: None,
        back: Back::default(),
    })
}

/// What starts when a notification of that program is clicked.
fn activator(aumid: &str) -> Option<GUID> {
    const KEY: PROPERTYKEY = PROPERTYKEY { fmtid: GUID::from_u128(0x9f4c2855_9f79_4b39_a8d0_e1d42de1d5f3), pid: 26 };
    let app = || unsafe { SHCreateItemFromParsingName::<_, _, IShellItem2>(&HSTRING::from(format!(r"shell:AppsFolder\{aumid}")), None)?.GetCLSID(&KEY) };
    let parse = |s: &str| s.trim().trim_matches(['{', '}']).replace('-', "").as_str().get(..32).and_then(|h| u128::from_str_radix(h, 16).ok()).map(GUID::from_u128);
    let registered = || {
        let key = format!(r"Software\Classes\AppUserModelId\{aumid}");
        [HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE].into_iter().find_map(|r| crate::util::reg_text(r, &key, "CustomActivator")).and_then(|s| parse(&s))
    };
    // A package says it in its description.
    let packed = || {
        let family = aumid.split_once('!')?.0;
        let all = windows::Management::Deployment::PackageManager::new().ok()?.FindPackagesByUserSecurityIdPackageFamilyName(h!(""), &HSTRING::from(family)).ok()?;
        let dir = all.into_iter().next()?.InstalledLocation().ok()?.Path().ok()?.to_string();
        let text = std::fs::read_to_string(Path::new(&dir).join("AppxManifest.xml")).ok()?;
        parse(text.split("ToastActivatorCLSID=\"").nth(1)?.split('"').next()?)
    };
    app().ok().filter(|g| *g != GUID::zeroed()).or_else(registered).or_else(packed)
}
/// Tell a program that its notification was clicked: just what Windows does itself.
/// `false` when the program has no way to be told.
pub fn tell(aumid: &str, args: &str) -> bool {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED).ok();
    }
    activator(aumid).is_some_and(|id| tell_to(id, aumid, args).is_ok())
}
fn tell_to(id: GUID, aumid: &str, args: &str) -> Result<()> {
    unsafe {
        let a: INotificationActivationCallback = CoCreateInstance(&id, None, CLSCTX_LOCAL_SERVER)?;
        // It may want to come forward.
        let _ = CoAllowSetForegroundWindow(&a, None);
        a.Activate(&HSTRING::from(aumid), &HSTRING::from(args), &[])
    }
}

pub fn start(post: Post<Event>) -> Sender<Cmd> {
    let (tx, rx) = channel();
    crate::util::thread("notifications", move || {
        crate::taskbar::await_desktop();
        let Ok(l) = UserNotificationListener::Current() else { return post(Event::Denied) };
        let allowed = |s: Result<UserNotificationListenerAccessStatus>| s.is_ok_and(|s| s == UserNotificationListenerAccessStatus::Allowed);
        if !allowed(l.GetAccessStatus()) && !allowed(l.RequestAccessAsync().and_then(|a| a.join())) {
            post(Event::Denied);
        }
        let mut last: Vec<Note> = vec![];
        // What there was at the last look, words or not.
        let (mut looked, mut late): (Vec<u32>, u32) = (vec![], 0);
        let mut seen: Option<HashSet<u32>> = None;
        loop {
            // The change event only works for packaged apps, so look every now and then.
            // One look costs well under a millisecond when nothing changed.
            let mut clear = false;
            match rx.recv_timeout(Duration::from_millis(1500)) {
                Ok(Cmd::Remove(id)) => {
                    let _ = l.RemoveNotification(id);
                }
                Ok(Cmd::Clear) => {
                    let _ = l.ClearNotifications();
                    clear = true;
                }
                Ok(Cmd::Look) | Err(RecvTimeoutError::Timeout) => {}
                Err(_) => break,
            }
            if !allowed(l.GetAccessStatus()) {
                continue;
            }
            let Ok(list) = l.GetNotificationsAsync(NotificationKinds::Toast).and_then(|a| a.join()) else { continue };
            let ids: Vec<u32> = (&list).into_iter().filter_map(|n| n.Id().ok()).collect();
            if clear {
                // Some may still be there, so each is taken away by itself. The next look tells about any that
                // Windows does not give up: whoever asked has an empty list by now.
                for id in ids.iter().filter(|i| looked.contains(i)) {
                    let _ = l.RemoveNotification(*id);
                }
                (looked, last) = (vec![u32::MAX], vec![]);
                continue;
            }
            if seen.is_some() && ids.len() == looked.len() && ids.iter().all(|i| looked.contains(i)) {
                continue;
            }
            let mut now = match read(&ids, &last) {
                Some(v) => v,
                None if late < 5 => {
                    late += 1;
                    continue;
                }
                None => list.into_iter().filter_map(|n| ask(&n).ok()).collect(),
            };
            // One that is not written down yet is there the next time. If it never is, that is that.
            late = if now.len() < ids.len() && late < 5 { late + 1 } else { 0 };
            looked = if late == 0 { ids } else { vec![] };
            now.retain(|n| !n.title.is_empty() || !n.body.is_empty());
            now.sort_by_key(|n| std::cmp::Reverse((n.at, n.id)));
            let ids: HashSet<u32> = now.iter().map(|n| n.id).collect();
            // What was there before we started is not news.
            let new = seen.as_ref().map_or(vec![], |s| ids.difference(s).copied().collect());
            seen = Some(ids);
            if now != last {
                last = now.clone();
                post(Event::All(now, new));
            }
        }
    });
    tx
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    static GOT: Mutex<Vec<String>> = Mutex::new(vec![]);
    #[implement(INotificationActivationCallback)]
    struct Practice;
    impl INotificationActivationCallback_Impl for Practice_Impl {
        fn Activate(&self, app: &PCWSTR, args: &PCWSTR, _: *const NOTIFICATION_USER_INPUT_DATA, n: u32) -> Result<()> {
            let s = |p: PCWSTR| unsafe { p.to_string() }.unwrap_or_default();
            assert!(n == 0, "nothing was typed");
            *GOT.lock().unwrap() = vec![s(*app), s(*args)];
            Ok(())
        }
    }
    #[implement(IClassFactory)]
    struct Factory;
    impl IClassFactory_Impl for Factory_Impl {
        fn CreateInstance(&self, _: Ref<IUnknown>, id: *const GUID, out: *mut *mut std::ffi::c_void) -> Result<()> {
            let p: INotificationActivationCallback = Practice.into();
            unsafe { p.query(id, out).ok() }
        }
        fn LockServer(&self, _: BOOL) -> Result<()> {
            Ok(())
        }
    }
    #[test]
    fn a_click_reaches_the_program() {
        const ID: GUID = GUID::from_u128(0x5b0f5a0c_3f63_4a53_9a53_6f2a7c0d9e11);
        unsafe {
            CoInitializeEx(None, COINIT_MULTITHREADED).ok().unwrap();
            let f: IClassFactory = Factory.into();
            let key = CoRegisterClassObject(&ID, &f, CLSCTX_LOCAL_SERVER, REGCLS_MULTIPLEUSE).unwrap();
            tell_to(ID, "Practice", "chat=7").unwrap();
            assert_eq!(*GOT.lock().unwrap(), ["Practice", "chat=7"]);
            CoRevokeClassObject(key).unwrap();
        }
    }
    /// Which programs of this PC can be told: `cargo test -p styled-platform knows_who -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn knows_who_listens() {
        unsafe { CoInitializeEx(None, COINIT_MULTITHREADED).ok().unwrap() };
        for a in ["5319275A.WhatsAppDesktop_cv1g1gvanyjgm!App", "com.squirrel.Discord.Discord", "nobody.at.all"] {
            println!("{a}: {:?}", activator(a));
        }
        assert_eq!(activator("nobody.at.all"), None);
    }
}