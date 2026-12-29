//! The sound that comes out of the computer, for the wallpapers that move with it. It is looked at in memory, a
//! twentieth of a second at a time, and never kept. The microphone has nothing to do with it.
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use styled_core::beat::{Beat, Sound, RATE};
use windows::core::*;
use windows::Win32::Foundation::CloseHandle;
use windows::Win32::Media::Audio::Endpoints::IAudioMeterInformation;
use windows::Win32::Media::Audio::*;
use windows::Win32::Media::Multimedia::WAVE_FORMAT_IEEE_FLOAT;
use windows::Win32::System::Com::*;
use windows::Win32::System::Threading::*;

/// As long as something listens, Windows does not go to sleep. So it ends soon after the sound does.
const PATIENCE: Duration = Duration::from_secs(5);
/// Below this there is nothing to hear.
const NOTHING: f32 = 2e-5;

pub struct Ear {
    now: Mutex<Sound>,
    /// Somebody looks.
    wanted: AtomicBool,
    /// There is a sound, or it is only just over.
    busy: AtomicBool,
}
impl Ear {
    /// Listens on a thread of its own, as long as this is kept.
    pub fn new() -> Arc<Ear> {
        let ear = Arc::new(Ear { now: Mutex::new(Sound::NONE), wanted: AtomicBool::new(false), busy: AtomicBool::new(false) });
        let theirs = Arc::downgrade(&ear);
        crate::util::thread("sound of the computer", move || {
            let (mut beat, mut open, mut left) = (Beat::default(), None::<Open>, Instant::now());
            while let Some(ear) = theirs.upgrade() {
                let wanted = ear.wanted.load(Relaxed);
                if !wanted {
                    open = None;
                } else if open.is_none() {
                    open = Open::new().ok().flatten();
                    left = Instant::now();
                }
                let mut rest = Duration::from_millis(150);
                if let Some(o) = &mut open {
                    match o.more() {
                        Ok(v) => {
                            beat.hear(&v);
                            if v.iter().any(|v| v.abs() > NOTHING) {
                                left = Instant::now();
                            }
                            rest = Duration::from_millis(8);
                            if left.elapsed() > PATIENCE {
                                open = None;
                            }
                        }
                        // Another output, or none.
                        Err(_) => open = None,
                    }
                }
                if open.is_none() {
                    beat = Beat::default();
                }
                ear.busy.store(open.is_some(), Relaxed);
                if let Ok(mut n) = ear.now.lock() {
                    *n = beat.now;
                }
                drop(ear);
                std::thread::sleep(rest);
            }
        });
        ear
    }
    pub fn want(&self, on: bool) {
        self.wanted.store(on, Relaxed);
    }
    pub fn now(&self) -> Sound {
        self.now.lock().map_or(Sound::NONE, |n| *n)
    }
    pub fn busy(&self) -> bool {
        self.busy.load(Relaxed)
    }
}

struct Open {
    client: IAudioClient,
    capture: IAudioCaptureClient,
    who: IMMDeviceEnumerator,
    id: String,
    looked: Instant,
    /// Until when there are samples. Windows gives none at all while nothing plays.
    until: Instant,
}
fn output(who: &IMMDeviceEnumerator) -> Result<(IMMDevice, String)> {
    unsafe {
        let d = who.GetDefaultAudioEndpoint(eRender, eConsole)?;
        let id = crate::util::take(d.GetId()?);
        Ok((d, id))
    }
}
impl Open {
    /// `None` while nothing plays. To see that, nothing has to be opened.
    fn new() -> Result<Option<Open>> {
        unsafe {
            let who: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
            let (d, id) = output(&who)?;
            if d.Activate::<IAudioMeterInformation>(CLSCTX_ALL, None)?.GetPeakValue()? <= NOTHING {
                return Ok(None);
            }
            let client: IAudioClient = d.Activate(CLSCTX_ALL, None)?;
            let of = WAVEFORMATEX { wFormatTag: WAVE_FORMAT_IEEE_FLOAT as u16, nChannels: 2, nSamplesPerSec: RATE, nAvgBytesPerSec: RATE * 8, nBlockAlign: 8, wBitsPerSample: 32, cbSize: 0 };
            let how = AUDCLNT_STREAMFLAGS_LOOPBACK | AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM | AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY;
            // In units of 100 nanoseconds: a fifth of a second.
            client.Initialize(AUDCLNT_SHAREMODE_SHARED, how, 2_000_000, 0, &of, None)?;
            let capture = client.GetService()?;
            client.Start()?;
            Ok(Some(Open { client, capture, who, id, looked: Instant::now(), until: Instant::now() }))
        }
    }
    /// What has come since the last time, both sides together.
    fn more(&mut self) -> Result<Vec<f32>> {
        if self.looked.elapsed() > Duration::from_secs(1) {
            self.looked = Instant::now();
            if output(&self.who)?.1 != self.id {
                return Err(AUDCLNT_E_DEVICE_INVALIDATED.into());
            }
        }
        let mut out = vec![];
        unsafe {
            while self.capture.GetNextPacketSize()? > 0 {
                let (mut at, mut n, mut flags) = (std::ptr::null_mut(), 0, 0);
                self.capture.GetBuffer(&mut at, &mut n, &mut flags, None, None)?;
                if flags & AUDCLNT_BUFFERFLAGS_SILENT.0 as u32 != 0 || at.is_null() {
                    out.resize(out.len() + n as usize, 0.0);
                } else {
                    let both = std::slice::from_raw_parts(at as *const [f32; 2], n as usize);
                    out.extend(both.iter().map(|s| (s[0] + s[1]) / 2.0));
                }
                self.capture.ReleaseBuffer(n)?;
            }
        }
        let now = Instant::now();
        if !out.is_empty() {
            self.until = now;
        } else if now - self.until > Duration::from_millis(60) {
            let gap = (now - self.until).as_secs_f32().min(0.2);
            out.resize((gap * RATE as f32) as usize, 0.0);
            self.until = now;
        }
        Ok(out)
    }
}
impl Drop for Open {
    fn drop(&mut self) {
        unsafe {
            let _ = self.client.Stop();
        }
    }
}

/// Waits a given time to the millisecond, or for something else. The usual waiting is only good to a sixtieth.
pub struct Pace(windows::Win32::Foundation::HANDLE);
impl Pace {
    pub fn new() -> Result<Pace> {
        unsafe { Ok(Pace(CreateWaitableTimerExW(None, None, CREATE_WAITABLE_TIMER_HIGH_RESOLUTION, TIMER_ALL_ACCESS.0)?)) }
    }
    /// Whether the other one came first.
    pub fn wait(&self, ms: u32, other: windows::Win32::Foundation::HANDLE) -> bool {
        unsafe {
            if SetWaitableTimer(self.0, &(-10_000 * ms as i64), 0, None, None, false).is_err() {
                return WaitForSingleObject(other, ms).0 == 0;
            }
            WaitForMultipleObjects(&[other, self.0], false, INFINITE).0 == 0
        }
    }
}
impl Drop for Pace {
    fn drop(&mut self) {
        unsafe {
            let _ = CloseHandle(self.0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// Needs an output, but plays nothing: whatever is there, it has to end well.
    #[test]
    fn it_opens_and_closes() {
        let ear = Ear::new();
        ear.want(true);
        std::thread::sleep(Duration::from_millis(400));
        assert!(ear.now().bands.iter().all(|v| (0.0..=1.0).contains(v)));
        ear.want(false);
        std::thread::sleep(Duration::from_millis(400));
        assert!(!ear.busy());
    }
    #[test]
    fn it_waits_as_long_as_it_should() {
        let p = Pace::new().unwrap();
        let other = unsafe { CreateEventW(None, true, false, None).unwrap() };
        let t = Instant::now();
        (0..20).for_each(|_| assert!(!p.wait(5, other)));
        assert!((100..400).contains(&t.elapsed().as_millis()), "{:?}", t.elapsed());
        unsafe { SetEvent(other).unwrap() };
        assert!(p.wait(5000, other));
    }
}
