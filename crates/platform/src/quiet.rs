//! Windows' own "do not disturb". There is no documented way to it, so everything here may find nothing;
//! then nobody hears from it and the shell keeps to its own switch.
#![allow(non_snake_case)] // for `IQuietHoursSettings`, whose names are not ours
use crate::util::thread;
use crate::Post;
use std::ffi::c_void;
use std::sync::mpsc::{channel, RecvTimeoutError, Sender};
use std::time::Duration;
use windows::core::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::LibraryLoader::*;

#[interface("6bff4732-81ec-4ffb-ae67-b6c1bc29631f")]
unsafe trait IQuietHoursSettings: IUnknown {
    fn GetUserSelectedProfile(&self, id: *mut PWSTR) -> HRESULT;
    fn SetUserSelectedProfile(&self, id: PCWSTR) -> HRESULT;
}
const SETTINGS: GUID = GUID::from_u128(0xf53321fa_34f8_4b7f_b9a3_361877cb94cf);
const OFF: PCWSTR = w!("Microsoft.QuietHoursProfile.Unrestricted");
const ON: PCWSTR = w!("Microsoft.QuietHoursProfile.PriorityOnly");
/// WNF_SHEL_QUIETHOURS_ACTIVE_PROFILE_CHANGED: 0 off, 1 priority only, 2 alarms only.
const STATE: u64 = 0x0d83_063e_a3bf_1c75;
/// How long Windows has to follow before it is asked what came of it.
const FOLLOW: Duration = Duration::from_millis(600);

/// How often to ask whether the user wants it too, while a rule of Windows keeps it on.
const AGAIN: Duration = Duration::from_secs(5);

type Heard = unsafe extern "system" fn(u64, u32, *const c_void, *const c_void, *const c_void, u32) -> i32;
type Subscribe = unsafe extern "system" fn(*mut *mut c_void, u64, u32, Heard, *const c_void, *const c_void, u32, u32) -> i32;
type Query = unsafe extern "system" fn(*const u64, *const c_void, *const c_void, *mut u32, *mut c_void, *mut u32) -> i32;

fn ntdll(name: PCSTR) -> Option<unsafe extern "system" fn() -> isize> {
    unsafe { GetProcAddress(GetModuleHandleW(w!("ntdll.dll")).ok()?, name) }
}

unsafe extern "system" fn heard(_: u64, _: u32, _: *const c_void, post: *const c_void, data: *const c_void, len: u32) -> i32 {
    let on = len >= 4 && !data.is_null() && unsafe { data.cast::<u32>().read_unaligned() } != 0;
    // Given in `start`, and never taken back.
    let _ = unsafe { &*post.cast::<Sender<bool>>() }.send(on);
    0
}

/// Whether it is on now.
fn state() -> Option<bool> {
    unsafe {
        let f: Query = std::mem::transmute(ntdll(s!("NtQueryWnfStateData"))?);
        let (mut stamp, mut value, mut len) = (0u32, 0u32, 4u32);
        (f(&STATE, std::ptr::null(), std::ptr::null(), &mut stamp, (&raw mut value).cast(), &mut len) >= 0).then_some(len >= 4 && value != 0)
    }
}

/// Whether the user has switched it on. Windows also does so by itself, for whatever fills the screen for one, and
/// leaves the choice of the user alone.
fn chosen() -> Option<bool> {
    unsafe {
        let s: IQuietHoursSettings = CoCreateInstance(&SETTINGS, None, CLSCTX_ALL).ok()?;
        let mut id = PWSTR::null();
        s.GetUserSelectedProfile(&mut id).ok().ok()?;
        let on = !id.is_null() && id.as_wide() != OFF.as_wide();
        CoTaskMemFree(Some(id.0.cast_const().cast()));
        Some(on)
    }
}
/// It is on, and not just by a rule of Windows: those would keep the news away from the very films they are to lie over.
fn wanted(on: bool) -> bool {
    on && chosen().unwrap_or(true)
}

fn set(on: bool) -> Result<()> {
    unsafe {
        let s: IQuietHoursSettings = CoCreateInstance(&SETTINGS, None, CLSCTX_ALL)?;
        s.SetUserSelectedProfile(if on { ON } else { OFF }).ok()
    }
}

/// Tells the state at once and whenever it changes. What is sent back switches it.
pub fn start(post: Post<bool>) -> Sender<bool> {
    let (tx, rx) = channel::<bool>();
    let (hear, heard_of) = channel::<bool>();
    let tell = post.clone();
    thread("quiet rules", move || {
        let (mut on, mut told) = (false, None);
        loop {
            // Nothing is reported when the user switches it on while a rule has done so already.
            match if on && told == Some(false) { heard_of.recv_timeout(AGAIN) } else { heard_of.recv().map_err(|_| RecvTimeoutError::Disconnected) } {
                Ok(now) => (on, told) = (now, None),
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => return,
            }
            let now = wanted(on);
            if told != Some(now) {
                told = Some(now);
                tell(now);
            }
        }
    });
    thread("quiet", move || {
        crate::taskbar::await_desktop();
        unsafe {
            if let Some(f) = ntdll(s!("RtlSubscribeWnfStateChangeNotification")) {
                let f: Subscribe = std::mem::transmute(f);
                let mut sub = std::ptr::null_mut();
                // Lives as long as the program does.
                let hear: &'static Sender<bool> = Box::leak(Box::new(hear));
                f(&mut sub, STATE, 0, heard, (hear as *const Sender<bool>).cast(), std::ptr::null(), 0, 0);
            }
        }
        let mut next = rx.recv().ok();
        while let Some(mut on) = next {
            // Only the last of several counts.
            while let Ok(later) = rx.try_recv() {
                on = later;
            }
            // Someone who lets only alarms through keeps it that way.
            let done = state().map(wanted) == Some(on) || set(on).is_ok();
            next = match rx.recv_timeout(FOLLOW) {
                Ok(later) => Some(later),
                Err(RecvTimeoutError::Disconnected) => None,
                Err(RecvTimeoutError::Timeout) => {
                    // A rule of Windows may hold it where it was. Then the bell should not say otherwise.
                    if let (true, Some(now)) = (done, state().map(wanted)) {
                        if now != on {
                            post(now);
                        }
                    }
                    rx.recv().ok()
                }
            };
        }
    });
    tx
}

#[cfg(test)]
mod tests {
    use super::*;
    /// Only looks: `cargo test -p styled-platform who_wants_quiet -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn who_wants_quiet() {
        unsafe { CoInitializeEx(None, COINIT_MULTITHREADED).ok().unwrap() };
        for _ in 0..14 {
            println!("Windows is quiet: {:?}, the user chose that: {:?}", state(), chosen());
            std::thread::sleep(Duration::from_secs(1));
        }
    }
}