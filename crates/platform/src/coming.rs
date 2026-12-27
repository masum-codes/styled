//! What comes and goes: Bluetooth devices, sticks and memory cards, and downloads. Nothing runs while nothing happens.
use crate::Post;
use styled_core::isle::{unfinished, Fetch, Fetching};
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Devices::Bluetooth::{BluetoothConnectionStatus, BluetoothDevice, BluetoothLEDevice};
use windows::Devices::Enumeration::{DeviceClass, DeviceInformation, DeviceInformationUpdate, DeviceWatcher};
use windows::Foundation::TypedEventHandler;
use windows::Win32::Foundation::*;
use windows::Win32::Storage::FileSystem::*;
use windows::Win32::System::Threading::*;
use windows::Win32::UI::Shell::FOLDERID_Downloads;

#[derive(Clone, Debug, PartialEq)]
pub struct Came {
    pub name: String,
    /// A stick or a memory card, not something with Bluetooth.
    pub drive: bool,
    /// It is here now; otherwise it has gone.
    pub here: bool,
    pub battery: Option<u8>,
}

type Told = Arc<Mutex<Vec<(String, bool, Instant)>>>;

fn follow(w: &DeviceWatcher, drive: bool, told: Told, post: Post<Came>) -> Result<()> {
    let names: Arc<Mutex<HashMap<String, String>>> = Default::default();
    // Those that are there already are no news.
    let begun = Arc::new(AtomicBool::new(false));
    let tell = move |name: String, here: bool| {
        // Many are there twice: as a classic device and as a small one.
        let mut t = told.lock().unwrap_or_else(|e| e.into_inner());
        t.retain(|x| x.2.elapsed() < Duration::from_secs(6));
        if name.is_empty() || t.iter().any(|x| x.0 == name && x.1 == here) {
            return;
        }
        t.push((name.clone(), here, Instant::now()));
        drop(t);
        let post = post.clone();
        crate::util::thread("came", move || {
            let mut battery = None;
            if here && !drive {
                // Windows learns how full it is a moment later.
                std::thread::sleep(Duration::from_millis(1200));
                battery = crate::net::battery_of(&name);
            }
            post(Came { name, drive, here, battery });
        });
    };
    let tell = Arc::new(tell);
    let (n, b, t) = (names.clone(), begun.clone(), tell.clone());
    w.Added(&TypedEventHandler::<DeviceWatcher, DeviceInformation>::new(move |_, d| {
        if let Some(d) = d.as_ref() {
            let name = d.Name()?.to_string().trim().to_string();
            n.lock().unwrap_or_else(|e| e.into_inner()).insert(d.Id()?.to_string(), name.clone());
            if b.load(SeqCst) {
                t(name, true);
            }
        }
        Ok(())
    }))?;
    // Without a listener for these, the watcher does not say either that something has gone.
    w.Updated(&TypedEventHandler::<DeviceWatcher, DeviceInformationUpdate>::new(|_, _| Ok(())))?;
    w.Removed(&TypedEventHandler::<DeviceWatcher, DeviceInformationUpdate>::new(move |_, d| {
        if let Some(d) = d.as_ref() {
            let name = names.lock().unwrap_or_else(|e| e.into_inner()).remove(&d.Id()?.to_string());
            if let Some(name) = name {
                tell(name, false);
            }
        }
        Ok(())
    }))?;
    w.EnumerationCompleted(&TypedEventHandler::<DeviceWatcher, IInspectable>::new(move |_, _| {
        begun.store(true, SeqCst);
        Ok(())
    }))?;
    w.Start()
}

/// Tells of each device as it connects and as it leaves.
pub fn devices(post: Post<Came>) {
    crate::util::thread("devices", move || {
        crate::taskbar::await_desktop();
        let told = Told::default();
        let on = BluetoothConnectionStatus::Connected;
        let radio = |s: Result<HSTRING>| s.and_then(|s| DeviceInformation::CreateWatcherAqsFilter(&s));
        let all = [
            (radio(BluetoothDevice::GetDeviceSelectorFromConnectionStatus(on)), false),
            (radio(BluetoothLEDevice::GetDeviceSelectorFromConnectionStatus(on)), false),
            (DeviceInformation::CreateWatcherDeviceClass(DeviceClass::PortableStorageDevice), true),
        ];
        let kept: Vec<DeviceWatcher> = all.into_iter().filter_map(|(w, drive)| w.ok().filter(|w| follow(w, drive, told.clone(), post.clone()).is_ok())).collect();
        // They only live as long as somebody holds them.
        while !kept.is_empty() {
            std::thread::park();
        }
    });
}

/// The downloads that are under way, and the paths of those that have just arrived.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Load {
    pub now: Vec<Fetch>,
    pub done: Vec<String>,
}

/// Follow the downloads in a folder, without one in that of the user. Sleeps until a file appears there.
pub fn downloads(folder: Option<String>, post: Post<Load>) {
    crate::util::thread("downloads", move || unsafe {
        let Some(dir) = folder.or_else(|| crate::folder::known_folder(&FOLDERID_Downloads)) else { return };
        let Ok(h) = FindFirstChangeNotificationW(&HSTRING::from(&dir), false, FILE_NOTIFY_CHANGE_FILE_NAME) else { return };
        let (begin, mut all, mut last) = (Instant::now(), Fetching::default(), Load::default());
        loop {
            let files: Vec<(String, u64)> = std::fs::read_dir(&dir)
                .into_iter()
                .flatten()
                .flatten()
                .filter_map(|f| {
                    let name = f.file_name().to_string_lossy().into_owned();
                    // What the folder says about a file that is being written is old; the file itself knows.
                    let m = if unfinished(&name).is_some() { std::fs::metadata(f.path()) } else { f.metadata() }.ok()?;
                    m.is_file().then_some((name, m.len()))
                })
                .collect();
            let done = all.look(&files, begin.elapsed().as_secs_f64());
            let new = Load { now: all.now(), done: done.iter().map(|n| format!("{}\\{n}", dir.trim_end_matches('\\'))).collect() };
            if new != last {
                last = Load { now: new.now.clone(), done: vec![] };
                post(new);
            }
            match WaitForSingleObject(h, if last.now.is_empty() { INFINITE } else { 1000 }) {
                WAIT_OBJECT_0 => {
                    if FindNextChangeNotification(h).is_err() {
                        break;
                    }
                    // A rename is two changes.
                    std::thread::sleep(Duration::from_millis(120));
                }
                WAIT_TIMEOUT => {}
                _ => break,
            }
        }
        let _ = FindCloseChangeNotification(h);
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn sees_a_download() {
        let dir = std::env::temp_dir().join(format!("styled-load-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let (tx, rx) = std::sync::mpsc::channel();
        let tx = Mutex::new(tx);
        downloads(Some(dir.to_string_lossy().into_owned()), Arc::new(move |l| {
            let _ = tx.lock().unwrap().send(l);
        }));
        std::thread::sleep(Duration::from_millis(300));
        let (part, whole) = (dir.join("film.mp4.crdownload"), dir.join("film.mp4"));
        std::fs::write(&part, [1; 5000]).unwrap();
        let wait = Duration::from_secs(5);
        let l: Load = rx.recv_timeout(wait).unwrap();
        assert_eq!((l.now.len(), l.now[0].name.as_str()), (1, "film.mp4"));
        std::fs::rename(&part, &whole).unwrap();
        let done = std::iter::from_fn(|| rx.recv_timeout(wait).ok()).find(|l| !l.done.is_empty()).unwrap();
        assert_eq!((done.now.len(), done.done), (0, vec![whole.to_string_lossy().into_owned()]));
        std::fs::remove_file(&whole).unwrap();
        let _ = std::fs::remove_dir(&dir);
    }
}
