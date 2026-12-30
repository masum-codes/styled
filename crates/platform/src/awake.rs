//! Keeping the computer and its screens on. Windows forgets the wish together with the thread that had it, so one thread
//! has it for as long as it lasts.
use std::sync::mpsc::{channel, Sender};
use std::sync::OnceLock;
use windows::Win32::System::Power::*;
use windows::Win32::System::SystemInformation::GetTickCount64;

pub fn keep(on: bool) {
    static TO: OnceLock<Sender<bool>> = OnceLock::new();
    let to = TO.get_or_init(|| {
        let (to, from) = channel();
        crate::util::thread("awake", move || {
            for on in from {
                set(on);
            }
        });
        to
    });
    let _ = to.send(on);
}
fn set(on: bool) -> bool {
    let what = if on { ES_CONTINUOUS | ES_SYSTEM_REQUIRED | ES_DISPLAY_REQUIRED } else { ES_CONTINUOUS };
    unsafe { SetThreadExecutionState(what) != EXECUTION_STATE(0) }
}

/// When this computer was started, in seconds since 1970. It is worked out anew each time, so it may differ a little.
pub fn started() -> i64 {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64);
    now - unsafe { GetTickCount64() } as i64 / 1000
}
/// Whether that was the same start.
pub fn same(a: i64, b: i64) -> bool {
    (a - b).abs() < 120
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn windows_takes_the_wish_and_gives_it_back() {
        assert!(set(true));
        // What was asked for before is the answer.
        let was = unsafe { SetThreadExecutionState(ES_CONTINUOUS) };
        assert_eq!(was.0 & 3, 3);
        assert!(same(started(), started() + 5) && !same(started(), started() - 3600));
    }
}
