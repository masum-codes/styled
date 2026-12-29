//! Volume, outputs, per-app volume, and the live levels behind the music animation.
#![allow(non_snake_case)] // for `IPolicyConfig`, whose names are not ours
use crate::util::{process_path, take, text};
use crate::Post;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};
use std::sync::mpsc::{channel, RecvTimeoutError, Sender};
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::Devices::Properties::DEVPKEY_Device_FriendlyName;
use windows::Win32::Foundation::{CloseHandle, PROPERTYKEY};
use windows::Win32::Media::Audio::Endpoints::*;
use windows::Win32::Media::Audio::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::Diagnostics::ToolHelp::*;

#[derive(Clone, Debug, PartialEq, Default)]
pub struct Device {
    pub id: String,
    pub name: String,
    pub headphones: bool,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Session {
    /// Program path, or empty for system sounds.
    pub exe: String,
    pub volume: f32,
    pub muted: bool,
    pub playing: bool,
}
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Sound {
    pub volume: f32,
    pub muted: bool,
    /// Id of the output in use; empty when there is none.
    pub device: String,
    pub devices: Vec<Device>,
    pub sessions: Vec<Session>,
}
/// An app on the bar, as far as sound is concerned.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Who {
    pub id: String,
    pub exes: Vec<String>,
    /// The programs its windows belong to.
    pub pids: Vec<u32>,
}
/// How loud an app is now, or `None` if it has nothing to play.
#[derive(Clone, Debug, PartialEq)]
pub struct Heard {
    pub id: String,
    pub volume: Option<f32>,
}
#[derive(Clone, Debug)]
pub enum Cmd {
    Refresh,
    Volume(f32),
    /// Change by hundredths.
    Step(i32),
    ToggleMute,
    Device(String),
    Session(String, f32),
    SessionMute(String, bool),
    /// Change one app by hundredths, wherever it plays. What came of it is told apart from the rest.
    AppStep(Who, i32),
    /// The same, but to a certain loudness, 0-1.
    AppSet(Who, f32),
    /// Keep the per-app list fresh; only while someone is looking at it.
    Watch(bool),
}

#[interface("f8679f50-850a-41cf-9c72-430f290290c8")]
unsafe trait IPolicyConfig: IUnknown {
    fn a(&self) -> HRESULT;
    fn b(&self) -> HRESULT;
    fn c(&self) -> HRESULT;
    fn d(&self) -> HRESULT;
    fn e(&self) -> HRESULT;
    fn f(&self) -> HRESULT;
    fn g(&self) -> HRESULT;
    fn h(&self) -> HRESULT;
    fn i(&self) -> HRESULT;
    fn j(&self) -> HRESULT;
    fn SetDefaultEndpoint(&self, id: PCWSTR, role: ERole) -> HRESULT;
}
const POLICY: GUID = GUID::from_u128(0x870af99c_171d_4f9e_af0d_e63df40c2bc9);

#[implement(IAudioEndpointVolumeCallback, IMMNotificationClient)]
struct Listener(Sender<Cmd>);
impl IAudioEndpointVolumeCallback_Impl for Listener_Impl {
    fn OnNotify(&self, _: *mut AUDIO_VOLUME_NOTIFICATION_DATA) -> Result<()> {
        let _ = self.0.send(Cmd::Refresh);
        Ok(())
    }
}
impl IMMNotificationClient_Impl for Listener_Impl {
    fn OnDeviceStateChanged(&self, _: &PCWSTR, _: DEVICE_STATE) -> Result<()> {
        let _ = self.0.send(Cmd::Refresh);
        Ok(())
    }
    fn OnDeviceAdded(&self, _: &PCWSTR) -> Result<()> {
        Ok(())
    }
    fn OnDeviceRemoved(&self, _: &PCWSTR) -> Result<()> {
        Ok(())
    }
    fn OnDefaultDeviceChanged(&self, _: EDataFlow, _: ERole, _: &PCWSTR) -> Result<()> {
        let _ = self.0.send(Cmd::Refresh);
        Ok(())
    }
    fn OnPropertyValueChanged(&self, _: &PCWSTR, _: &PROPERTYKEY) -> Result<()> {
        Ok(())
    }
}

fn enumerator() -> Result<IMMDeviceEnumerator> {
    unsafe { CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL) }
}
/// Everything that plays, or everything that listens.
#[derive(Clone, Debug, Default)]
pub struct Ends {
    pub devices: Vec<Device>,
    /// The one in use.
    pub now: String,
    pub level: f32,
    pub muted: bool,
}
fn end(e: &IMMDeviceEnumerator, input: bool) -> Result<(IMMDevice, IAudioEndpointVolume)> {
    unsafe {
        let d = e.GetDefaultAudioEndpoint(if input { eCapture } else { eRender }, eConsole)?;
        let v = d.Activate(CLSCTX_ALL, None)?;
        Ok((d, v))
    }
}
pub fn ends(input: bool) -> Option<Ends> {
    unsafe {
        let e = enumerator().ok()?;
        let (d, v) = end(&e, input).ok()?;
        Some(Ends { devices: those(&e, if input { eCapture } else { eRender }).ok()?, now: take(d.GetId().ok()?), level: v.GetMasterVolumeLevelScalar().ok()?, muted: v.GetMute().ok()?.as_bool() })
    }
}
pub fn set_end(input: bool, level: Option<f32>, muted: Option<bool>) -> Result<()> {
    unsafe {
        let (_, v) = end(&enumerator()?, input)?;
        if let Some(l) = level {
            v.SetMasterVolumeLevelScalar(l.clamp(0.0, 1.0), std::ptr::null())?;
        }
        if let Some(m) = muted {
            v.SetMute(m, std::ptr::null())?;
        }
        Ok(())
    }
}
/// Everything uses this one from now on, for playing or for listening.
pub fn use_end(id: &str) -> Result<()> {
    unsafe {
        let p: IPolicyConfig = CoCreateInstance(&POLICY, None, CLSCTX_ALL)?;
        let id = HSTRING::from(id);
        for role in [eConsole, eMultimedia, eCommunications] {
            p.SetDefaultEndpoint(PCWSTR(id.as_ptr()), role).ok()?;
        }
        Ok(())
    }
}
/// The one that calls go to, and how to choose it.
pub fn for_calls(input: bool) -> Option<String> {
    unsafe { take_id(&enumerator().ok()?.GetDefaultAudioEndpoint(if input { eCapture } else { eRender }, eCommunications).ok()?) }
}
fn take_id(d: &IMMDevice) -> Option<String> {
    unsafe { d.GetId().ok().map(|i| take(i)) }
}
pub fn use_for_calls(id: &str) -> Result<()> {
    unsafe {
        let p: IPolicyConfig = CoCreateInstance(&POLICY, None, CLSCTX_ALL)?;
        let id = HSTRING::from(id);
        p.SetDefaultEndpoint(PCWSTR(id.as_ptr()), eCommunications).ok()
    }
}
/// How loud the left and the right are.
pub fn sides() -> Option<(f32, f32)> {
    unsafe {
        let (_, v) = end(&enumerator().ok()?, false).ok()?;
        (v.GetChannelCount().ok()? == 2).then_some((v.GetChannelVolumeLevelScalar(0).ok()?, v.GetChannelVolumeLevelScalar(1).ok()?))
    }
}
pub fn set_sides(left: f32, right: f32) -> Result<()> {
    unsafe {
        let (_, v) = end(&enumerator()?, false)?;
        v.SetChannelVolumeLevelScalar(0, left.clamp(0.0, 1.0), std::ptr::null())?;
        v.SetChannelVolumeLevelScalar(1, right.clamp(0.0, 1.0), std::ptr::null())
    }
}
/// The programs that play something, or did a moment ago.
pub fn players() -> Vec<Session> {
    enumerator().and_then(|e| end(&e, false)).map(|(d, _)| sessions(&d)).unwrap_or_default()
}
pub fn set_player(exe: &str, level: f32) -> Result<()> {
    unsafe {
        let (d, _) = end(&enumerator()?, false)?;
        for (_, v, x) in controls(&d)? {
            if x == exe {
                v.SetMasterVolume(level.clamp(0.0, 1.0), std::ptr::null())?;
            }
        }
        Ok(())
    }
}
fn devices(e: &IMMDeviceEnumerator) -> Result<Vec<Device>> {
    those(e, eRender)
}
fn those(e: &IMMDeviceEnumerator, flow: EDataFlow) -> Result<Vec<Device>> {
    unsafe {
        let c = e.EnumAudioEndpoints(flow, DEVICE_STATE_ACTIVE)?;
        let mut out = vec![];
        for i in 0..c.GetCount()? {
            let d = c.Item(i)?;
            let p = d.OpenPropertyStore(STGM_READ)?;
            let key = PROPERTYKEY { fmtid: DEVPKEY_Device_FriendlyName.fmtid, pid: DEVPKEY_Device_FriendlyName.pid };
            let form = p.GetValue(&PKEY_AudioEndpoint_FormFactor).ok().and_then(|v| u32::try_from(&v).ok()).unwrap_or(1);
            out.push(Device { id: take(d.GetId()?), name: p.GetValue(&key)?.to_string(), headphones: matches!(form as i32, 3 | 5) });
        }
        Ok(out)
    }
}

type Control = (IAudioSessionControl2, ISimpleAudioVolume, String);
fn controls(d: &IMMDevice) -> Result<Vec<Control>> {
    unsafe {
        let m: IAudioSessionManager2 = d.Activate(CLSCTX_ALL, None)?;
        let l = m.GetSessionEnumerator()?;
        let mut out = vec![];
        for i in 0..l.GetCount()? {
            let c: IAudioSessionControl2 = l.GetSession(i)?.cast()?;
            if c.GetState()? == AudioSessionStateExpired {
                continue;
            }
            let exe = if c.IsSystemSoundsSession().0 == 0 { String::new() } else { c.GetProcessId().ok().and_then(process_path).unwrap_or_default() };
            if exe.is_empty() && c.IsSystemSoundsSession().0 != 0 {
                continue;
            }
            let v = c.cast()?;
            out.push((c, v, exe));
        }
        Ok(out)
    }
}
fn sessions(d: &IMMDevice) -> Vec<Session> {
    let mut out: Vec<Session> = vec![];
    for (c, v, exe) in controls(d).unwrap_or_default() {
        unsafe {
            let s = Session { exe, volume: v.GetMasterVolume().unwrap_or(1.0), muted: v.GetMute().is_ok_and(|m| m.as_bool()), playing: c.GetState().is_ok_and(|s| s == AudioSessionStateActive) };
            match out.iter_mut().find(|o| o.exe == s.exe) {
                Some(o) => o.playing |= s.playing,
                None => out.push(s),
            }
        }
    }
    out.sort_by_key(|s| (s.exe.is_empty(), !s.playing, s.exe.to_lowercase()));
    out
}

/// The programs running now: who started each, and its file name.
fn running() -> HashMap<u32, (u32, String)> {
    let mut out = HashMap::new();
    unsafe {
        let Ok(s) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else { return out };
        let mut e = PROCESSENTRY32W { dwSize: size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        let mut more = Process32FirstW(s, &mut e).is_ok();
        while more {
            out.insert(e.th32ProcessID, (e.th32ParentProcessID, text(&e.szExeFile).to_lowercase()));
            more = Process32NextW(s, &mut e).is_ok();
        }
        let _ = CloseHandle(s);
    }
    out
}
/// The first program up the line that is another one: whom a helper works for.
fn master(pid: u32, running: &HashMap<u32, (u32, String)>) -> Option<u32> {
    let (mut up, name) = running.get(&pid)?;
    // Numbers are used again, so a line may bite its own tail.
    for _ in 0..16 {
        let (next, n) = running.get(&up)?;
        if n != name {
            return Some(up);
        }
        up = *next;
    }
    None
}
/// Is this sound that of the app? Some leave playing to a helper: one of their own, or the web view of Windows.
fn belongs(who: &Who, exe: &str, pid: u32, running: &HashMap<u32, (u32, String)>) -> bool {
    if exe.is_empty() {
        return false;
    }
    if who.exes.iter().any(|e| e.eq_ignore_ascii_case(exe)) {
        return true;
    }
    let split = |p: &str| p.to_lowercase().rsplit_once('\\').map(|(a, b)| (a.to_string(), b.to_string())).unwrap_or_default();
    let (folder, file) = split(exe);
    let helper = file == "msedgewebview2.exe" || who.exes.iter().any(|e| split(e).0 == folder);
    helper && master(pid, running).is_some_and(|m| who.pids.contains(&m))
}
/// Where a step leads: the new volume, and nothing at all when what is silent is to be quieter still.
fn stepped(volume: f32, muted: bool, steps: i32) -> Option<f32> {
    (!muted || steps > 0).then(|| (((volume * 100.0).round() + steps as f32) / 100.0).clamp(0.0, 1.0))
}
/// An app may play on any output, not only on the one everything else uses.
/// `to`: from how loud it is and whether it is muted to how loud it shall be.
fn change_app(e: &IMMDeviceEnumerator, who: &Who, unmute: bool, to: impl Fn(f32, bool) -> Option<f32>) -> Option<f32> {
    unsafe {
        let all = e.EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE).ok()?;
        let running = running();
        let mut own = vec![];
        for i in 0..all.GetCount().ok()? {
            let Ok(d) = all.Item(i) else { continue };
            let ours = |(c, _, exe): &Control| {
                let pid = c.GetProcessId().unwrap_or(0);
                // A store app is sure to be known by its id. Its window belongs to a frame of Windows, which says little about it.
                belongs(who, exe, pid, &running) || same_app(&who.id, crate::wins::process_aumid(pid).as_deref())
            };
            own.extend(controls(&d).unwrap_or_default().into_iter().filter(ours).map(|c| c.1));
        }
        if own.is_empty() {
            return None;
        }
        let volume = own.iter().map(|v| v.GetMasterVolume().unwrap_or(1.0)).fold(0.0, f32::max);
        let muted = own.iter().all(|v| v.GetMute().is_ok_and(|m| m.as_bool()));
        let Some(x) = to(volume, muted) else { return Some(0.0) };
        for v in &own {
            let _ = v.SetMasterVolume(x, std::ptr::null());
            if unmute {
                let _ = v.SetMute(false, std::ptr::null());
            }
        }
        Some(x)
    }
}

/// What we play ourselves stays as loud as it is during a call. `false` until there is something to say that about.
pub fn never_dim_us() -> bool {
    let look = || unsafe {
        let me = std::process::id();
        let d = enumerator().ok()?.GetDefaultAudioEndpoint(eRender, eConsole).ok()?;
        let all = controls(&d).ok()?;
        Some(all.iter().filter(|c| c.0.GetProcessId().is_ok_and(|p| p == me)).filter(|c| c.0.SetDuckingPreference(true).is_ok()).count() > 0)
    };
    look().unwrap_or(false)
}

/// Runs until the sender is dropped.
pub fn start(post: Post<Sound>, heard: Post<Heard>) -> Sender<Cmd> {
    let (tx, rx) = channel();
    let own = tx.clone();
    crate::util::thread("sound", move || unsafe {
        crate::taskbar::await_desktop();
        let Ok(e) = enumerator() else { return };
        let on_volume: IAudioEndpointVolumeCallback = Listener(own.clone()).into();
        let on_device: IMMNotificationClient = Listener(own.clone()).into();
        let _ = e.RegisterEndpointNotificationCallback(&on_device);
        let mut open: Option<(IMMDevice, IAudioEndpointVolume, String)> = None;
        let mut last = Sound::default();
        let mut watch = false;
        let mut next = Cmd::Refresh;
        // Taken from the queue, but not yet its turn.
        let mut kept = None;
        loop {
            let current = e.GetDefaultAudioEndpoint(eRender, eMultimedia).ok();
            let id = current.as_ref().and_then(|d| d.GetId().ok()).map(take).unwrap_or_default();
            if open.as_ref().map_or("", |o| o.2.as_str()) != id {
                if let Some(o) = open.take() {
                    let _ = o.1.UnregisterControlChangeNotify(&on_volume);
                }
                if let Some(d) = current {
                    if let Ok(v) = d.Activate::<IAudioEndpointVolume>(CLSCTX_ALL, None) {
                        let _ = v.RegisterControlChangeNotify(&on_volume);
                        open = Some((d, v, id.clone()));
                    }
                }
            }
            if let Some((d, v, _)) = &open {
                match &next {
                    Cmd::Volume(x) => {
                        let _ = v.SetMasterVolumeLevelScalar(x.clamp(0.0, 1.0), std::ptr::null());
                        let _ = v.SetMute(*x <= 0.001, std::ptr::null());
                    }
                    Cmd::Step(n) => {
                        let now = v.GetMasterVolumeLevelScalar().unwrap_or(0.0);
                        let x = ((now * 100.0).round() + *n as f32) / 100.0;
                        let _ = v.SetMasterVolumeLevelScalar(x.clamp(0.0, 1.0), std::ptr::null());
                        let _ = v.SetMute(x <= 0.001, std::ptr::null());
                    }
                    Cmd::ToggleMute => {
                        let m = v.GetMute().is_ok_and(|m| m.as_bool());
                        let _ = v.SetMute(!m, std::ptr::null());
                    }
                    Cmd::Session(exe, x) => {
                        for (_, s, _) in controls(d).unwrap_or_default().iter().filter(|c| c.2 == *exe) {
                            let _ = s.SetMasterVolume(x.clamp(0.0, 1.0), std::ptr::null());
                            let _ = s.SetMute(false, std::ptr::null());
                        }
                    }
                    Cmd::SessionMute(exe, m) => {
                        for (_, s, _) in controls(d).unwrap_or_default().iter().filter(|c| c.2 == *exe) {
                            let _ = s.SetMute(*m, std::ptr::null());
                        }
                    }
                    _ => {}
                }
            }
            match &next {
                Cmd::Device(id) => {
                    if let Ok(p) = CoCreateInstance::<_, IPolicyConfig>(&POLICY, None, CLSCTX_ALL) {
                        let id = HSTRING::from(id);
                        for role in [eConsole, eMultimedia, eCommunications] {
                            let _ = p.SetDefaultEndpoint(PCWSTR(id.as_ptr()), role).ok();
                        }
                    }
                }
                Cmd::Watch(w) => watch = *w,
                Cmd::AppStep(who, n) => heard(Heard { id: who.id.clone(), volume: change_app(&e, who, *n > 0, |v, m| stepped(v, m, *n)) }),
                Cmd::AppSet(who, x) => heard(Heard { id: who.id.clone(), volume: change_app(&e, who, *x > 0.0, |_, _| Some(x.clamp(0.0, 1.0))) }),
                _ => {}
            }
            let mut now = Sound { device: id, devices: devices(&e).unwrap_or_default(), ..Default::default() };
            if let Some((d, v, _)) = &open {
                now.volume = v.GetMasterVolumeLevelScalar().unwrap_or(0.0);
                now.muted = v.GetMute().is_ok_and(|m| m.as_bool());
                if watch {
                    now.sessions = sessions(d);
                }
            }
            if now != last {
                last = now.clone();
                post(now);
            }
            next = match kept.take() {
                Some(c) => c,
                None => match if watch { rx.recv_timeout(Duration::from_millis(900)) } else { rx.recv().map_err(|_| RecvTimeoutError::Disconnected) } {
                    Ok(c) => c,
                    Err(RecvTimeoutError::Timeout) => Cmd::Refresh,
                    Err(_) => break,
                },
            };
            // A dragged slider sends many values; only the latest matters.
            while let Ok(c) = rx.try_recv() {
                match (&next, &c) {
                    (_, Cmd::Refresh) => {}
                    (Cmd::Refresh, _) | (Cmd::Volume(_), Cmd::Volume(_)) => next = c,
                    (Cmd::Session(a, _), Cmd::Session(b, _)) if a == b => next = c,
                    (Cmd::Step(a), Cmd::Step(b)) => next = Cmd::Step(a + b),
                    (Cmd::AppStep(w, a), Cmd::AppStep(v, b)) if w == v => next = Cmd::AppStep(w.clone(), a + b),
                    _ => {
                        kept = Some(c);
                        break;
                    }
                }
            }
        }
        let _ = e.UnregisterEndpointNotificationCallback(&on_device);
    });
    tx
}
/// Follows whether the microphone is muted, whoever does it: a key, a program or the settings of Windows.
/// `Cmd::ToggleMute` does it from here, for every program. Posts whether it is news and how it is now.
pub fn microphone(post: Post<(bool, Option<bool>)>) -> Sender<Cmd> {
    let (tx, rx) = channel();
    let own = tx.clone();
    crate::util::thread("microphone", move || unsafe {
        crate::taskbar::await_desktop();
        let Ok(e) = enumerator() else { return };
        let on_volume: IAudioEndpointVolumeCallback = Listener(own.clone()).into();
        let on_device: IMMNotificationClient = Listener(own).into();
        let _ = e.RegisterEndpointNotificationCallback(&on_device);
        let mut open: Option<(IAudioEndpointVolume, String)> = None;
        let mut last: Option<Option<bool>> = None;
        let mut next = Cmd::Refresh;
        loop {
            let id = e.GetDefaultAudioEndpoint(eCapture, eConsole).and_then(|d| d.GetId()).map(take).unwrap_or_default();
            let same = open.as_ref().map_or("", |o| o.1.as_str()) == id;
            if !same {
                if let Some(o) = open.take() {
                    let _ = o.0.UnregisterControlChangeNotify(&on_volume);
                }
                if let Ok((_, v)) = end(&e, true) {
                    let _ = v.RegisterControlChangeNotify(&on_volume);
                    open = Some((v, id));
                }
            }
            let muted = || open.as_ref().and_then(|o| o.0.GetMute().ok()).map(|m| m.as_bool());
            let asked = matches!(next, Cmd::ToggleMute);
            if let (true, Some(m)) = (asked, muted()) {
                // Calls may use another one than everything else.
                for role in [eConsole, eCommunications] {
                    if let Ok(v) = e.GetDefaultAudioEndpoint(eCapture, role).and_then(|d| d.Activate::<IAudioEndpointVolume>(CLSCTX_ALL, None)) {
                        let _ = v.SetMute(!m, std::ptr::null());
                    }
                }
            }
            let now = muted();
            if last != Some(now) || asked && now.is_none() {
                // Another microphone is not one that was turned on.
                post((asked || same && last.is_some(), now));
                last = Some(now);
            }
            next = match rx.recv() {
                Ok(c) => c,
                Err(_) => break,
            };
        }
        let _ = e.UnregisterEndpointNotificationCallback(&on_device);
    });
    tx
}
pub const BANDS: usize = 5;
static LISTENING: AtomicU32 = AtomicU32::new(0);

/// Whose bars they are.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Of {
    Call,
    /// By the key of the player.
    Player(u64),
    /// The user, whose words are being typed.
    Voice,
}
/// Something that has bars of its own, and how to know its sound.
#[derive(Clone, Debug, PartialEq)]
pub struct Source {
    pub of: Of,
    pub who: Who,
}
/// Each of them with how high its bars are.
pub type Levels = Vec<(Of, [f32; BANDS])>;

pub fn stop_listening() {
    LISTENING.fetch_add(1, Relaxed);
}

/// The microphone is muted in the call.
static HUSHED: AtomicBool = AtomicBool::new(false);
pub fn hush(on: bool) {
    HUSHED.store(on, Relaxed);
}
/// How loud each of these is by itself, about 30 times a second: only what its own program plays, and in a call also
/// the microphone it uses. Windows measures both anyway, so nothing is recorded and no microphone is opened by us.
pub fn listen(post: Post<Levels>, sources: Vec<Source>) {
    let me = LISTENING.fetch_add(1, Relaxed) + 1;
    crate::util::thread("levels", move || {
        let mut found: Option<Instant> = None;
        let start = Instant::now();
        let mut all: Vec<(Ears, Bars)> = sources.iter().map(|_| Default::default()).collect();
        while LISTENING.load(Relaxed) == me {
            // The sound may begin, or move to a headset, at any time.
            if found.is_none_or(|t| t.elapsed() > Duration::from_millis(1500)) {
                for (a, ears) in all.iter_mut().zip(meters(&sources).unwrap_or_default()) {
                    a.0 = ears;
                }
                found = Some(Instant::now());
            }
            let loudest = |v: &[IAudioMeterInformation]| v.iter().map(|m| unsafe { m.GetPeakValue() }.unwrap_or(0.0)).fold(0.0, f32::max);
            let mut out = vec![];
            for (s, (ears, bars)) in sources.iter().zip(&mut all) {
                let own = if s.of != Of::Call || HUSHED.load(Relaxed) { 0.0 } else { loudest(&ears.ours) };
                if let Some(v) = bars.step(loudest(&ears.theirs).max(own), start.elapsed().as_secs_f32(), matches!(s.of, Of::Player(_))) {
                    out.push((s.of, v));
                }
            }
            if !out.is_empty() {
                post(out);
            }
            std::thread::sleep(Duration::from_millis(33));
        }
    });
}
/// How much louder than usual a player is, many times a second: only what its own program plays, as for its bars.
/// 0 is silence and about 0.55 its usual loudness. It takes the place of `listen`, and `stop_listening` ends it.
pub fn pulses(post: Post<f32>, source: Source) {
    const STEP: Duration = Duration::from_millis(12);
    let me = LISTENING.fetch_add(1, Relaxed) + 1;
    crate::util::thread("pulses", move || {
        let (mut ears, mut found, mut usual) = (Ears::default(), None::<Instant>, None);
        while LISTENING.load(Relaxed) == me {
            if found.is_none_or(|t| t.elapsed() > Duration::from_millis(1500)) {
                ears = meters(std::slice::from_ref(&source)).ok().and_then(|mut e| e.pop()).unwrap_or_default();
                found = Some(Instant::now());
            }
            let peak = ears.theirs.iter().map(|m| unsafe { m.GetPeakValue() }.unwrap_or(0.0)).fold(0.0, f32::max);
            post(above(&mut usual, peak, 0.015));
            std::thread::sleep(STEP);
        }
    });
}
/// Music is loud nearly all the time, so what counts is how it differs from its usual loudness, which follows it this fast.
fn above(usual: &mut Option<f32>, peak: f32, pace: f32) -> f32 {
    if peak < 0.0005 {
        *usual = None;
        return 0.0;
    }
    let db = 20.0 * peak.log10();
    let usual = usual.get_or_insert(db);
    *usual += (db - *usual) * pace;
    (0.55 + (db - *usual) / 11.0).clamp(0.12, 1.0)
}
/// What five bars were a moment ago.
#[derive(Default)]
struct Bars {
    out: [f32; BANDS],
    past: [f32; 3],
    usual: Option<f32>,
    quiet: u32,
}
impl Bars {
    /// `None` once there has been nothing to show for a while.
    fn step(&mut self, peak: f32, t: f32, music: bool) -> Option<[f32; BANDS]> {
        let now = if music { self.beat(peak, t) } else { voice(peak, t) };
        for (o, n) in self.out.iter_mut().zip(now) {
            // Up at once, down gently.
            *o = if n > *o { *o + (n - *o) * 0.65 } else { *o * 0.80 + n * 0.20 };
        }
        self.quiet = if self.out.iter().all(|v| *v < 0.01) { self.quiet + 1 } else { 0 };
        (self.quiet < 4).then_some(self.out)
    }
    /// Each beat starts in the middle and runs outwards.
    fn beat(&mut self, peak: f32, t: f32) -> [f32; BANDS] {
        let v = above(&mut self.usual, peak, 0.04);
        self.past = [v, self.past[0], self.past[1]];
        std::array::from_fn(|i| self.past[i.abs_diff(2)] * (0.72 + 0.28 * (t * (5.0 + 1.9 * i as f32) + 1.3 * i as f32).sin()))
    }
}
/// One loudness makes five bars: the middle ones are higher, and each has a sway of its own.
fn voice(peak: f32, t: f32) -> [f32; BANDS] {
    let v = ((20.0 * peak.max(1e-6).log10() + 48.0) / 42.0).clamp(0.0, 1.0);
    const HIGH: [f32; BANDS] = [0.6, 0.85, 1.0, 0.85, 0.6];
    std::array::from_fn(|i| v * HIGH[i] * (0.78 + 0.22 * (t * (7.0 + 2.3 * i as f32) + 1.7 * i as f32).sin()))
}
/// What measures the sound a program plays, and the microphones it listens to.
#[derive(Default)]
struct Ears {
    theirs: Vec<IAudioMeterInformation>,
    ours: Vec<IAudioMeterInformation>,
}
fn same_app(id: &str, aumid: Option<&str>) -> bool {
    !id.is_empty() && aumid.is_some_and(|a| a.eq_ignore_ascii_case(id))
}
/// Whether the name a player goes by is that of this program: "Spotify.exe", "MSEdge", or the id of an app.
fn named(id: &str, exe: &str, aumid: Option<&str>) -> bool {
    let stem = |s: &str| {
        let s = s.rsplit('\\').next().unwrap_or_default().to_lowercase();
        s.strip_suffix(".exe").map(str::to_string).unwrap_or(s)
    };
    !id.is_empty() && !exe.is_empty() && (stem(id) == stem(exe) || same_app(id, aumid))
}
fn meters(sources: &[Source]) -> Result<Vec<Ears>> {
    let mut out: Vec<Ears> = sources.iter().map(|_| Ears::default()).collect();
    // What nobody here owns.
    let mut left = vec![];
    let running = running();
    let owns = |s: &Source, exe: &str, pid: u32| match s.of {
        Of::Player(_) => belongs(&s.who, exe, pid, &running) || named(&s.who.id, exe, crate::wins::process_aumid(pid).as_deref()),
        _ => s.who.pids.iter().any(|p| helps(*p, pid, &running)),
    };
    unsafe {
        let e = enumerator()?;
        for flow in [eRender, eCapture] {
            let all = e.EnumAudioEndpoints(flow, DEVICE_STATE_ACTIVE)?;
            for i in 0..all.GetCount()? {
                let Ok(d) = all.Item(i) else { continue };
                for (c, _, exe) in controls(&d).unwrap_or_default() {
                    let pid = c.GetProcessId().unwrap_or(0);
                    let active = c.GetState().is_ok_and(|s| s == AudioSessionStateActive);
                    let mut anyone = false;
                    for (s, ears) in sources.iter().zip(&mut out).filter(|(s, _)| owns(s, &exe, pid)) {
                        anyone = true;
                        if flow == eRender {
                            ears.theirs.extend(c.cast().ok());
                        } else if active && !matches!(s.of, Of::Player(_)) {
                            ears.ours.extend(d.Activate::<IAudioMeterInformation>(CLSCTX_ALL, None));
                        }
                    }
                    // Without a name they are the sounds of Windows.
                    if !anyone && active && flow == eRender && !exe.is_empty() {
                        left.extend(c.cast::<IAudioMeterInformation>().ok());
                    }
                }
            }
        }
    }
    // A single player whose name is that of no program is most likely what is left. Any other is just silent.
    let known = |s: &Source| !s.who.exes.is_empty() || running.values().any(|r| named(&s.who.id, &r.1, None));
    let mut unknown = sources.iter().zip(&mut out).filter(|(s, e)| matches!(s.of, Of::Player(_)) && e.theirs.is_empty() && !known(s));
    if let (Some((_, e)), None) = (unknown.next(), unknown.next()) {
        e.theirs = left;
    }
    Ok(out)
}
/// Whether a process is that program or works for it.
fn helps(master: u32, mut p: u32, running: &HashMap<u32, (u32, String)>) -> bool {
    let name = running.get(&master).map(|r| r.1.as_str()).unwrap_or_default();
    for _ in 0..16 {
        let Some((up, n)) = running.get(&p) else { return false };
        if p == master || n == name {
            return true;
        }
        p = *up;
    }
    false
}
#[cfg(test)]
mod tests {
    use super::*;
    /// Mutes the real microphone for a moment, and only if nobody uses it.
    #[test]
    #[ignore]
    fn the_microphone_is_turned_off_and_on() {
        let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        assert!(ends(true).is_some_and(|e| !e.muted), "no microphone, or it is off already");
        let (tx, rx) = channel();
        let tx = std::sync::Mutex::new(tx);
        let mic = microphone(std::sync::Arc::new(move |m| {
            let _ = tx.lock().unwrap().send(m);
        }));
        let wait = Duration::from_secs(3);
        let first = rx.recv_timeout(wait);
        mic.send(Cmd::ToggleMute).unwrap();
        let off = rx.recv_timeout(wait);
        mic.send(Cmd::ToggleMute).unwrap();
        let on = rx.recv_timeout(wait);
        // Somebody else, as the settings of Windows would.
        let _ = set_end(true, None, Some(true));
        let theirs = rx.recv_timeout(wait);
        let _ = set_end(true, None, Some(false));
        assert!(ends(true).is_some_and(|e| !e.muted), "it is as it was");
        assert_eq!((first, off, on, theirs), (Ok((false, Some(false))), Ok((true, Some(true))), Ok((true, Some(false))), Ok((true, Some(true)))));
    }
    #[test]
    fn a_voice_moves_the_bars() {
        assert_eq!(voice(0.0, 3.0), [0.0; BANDS]);
        let (low, loud) = (voice(0.02, 1.0), voice(0.5, 1.0));
        assert!(low.iter().zip(loud).all(|(a, b)| 0.0 < *a && *a < b && b <= 1.0), "{low:?} {loud:?}");
    }
    #[test]
    fn music_moves_the_bars_too() {
        let mut b = Bars::default();
        assert_eq!(b.beat(0.0, 1.0), [0.0; BANDS]);
        // Steadily loud, then a beat: that stands out, and it reaches the outer bars later.
        for i in 0..200 {
            b.beat(0.4, i as f32 / 30.0);
        }
        assert!((b.past[0] - 0.55).abs() < 0.01, "{:?}", b.past);
        b.beat(0.8, 7.0);
        assert!(b.past[0] > 0.9 && b.past[1] < 0.6, "{:?}", b.past);
        assert!(b.beat(0.8, 7.1).iter().all(|v| (0.0..=1.0).contains(v)));
        let mut b = Bars::default();
        assert!((0..5).filter_map(|_| b.step(0.0, 0.0, true)).count() < 5, "silence is not told for ever");
    }
    #[test]
    fn a_player_is_known_by_its_name() {
        assert!(named("Spotify.exe", r"C:\Users\x\Spotify.exe", None) && named("MSEdge", r"C:\Edge\msedge.exe", None));
        assert!(named("Some.App_1!App", r"C:\Apps\Player.exe", Some("some.app_1!App")));
        assert!(!named("Spotify.exe", r"C:\Edge\msedge.exe", Some("MSEdge")) && !named("", "", None));
    }
    /// Who uses the microphones and speakers, whenever that changes. Only looks, and hears nothing:
    /// `WATCH=60 cargo test -p styled-platform who_uses -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn who_uses_what() {
        let secs = std::env::var("WATCH").ok().and_then(|s| s.parse().ok()).unwrap_or(5);
        let (start, mut last) = (Instant::now(), String::new());
        unsafe { windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED).ok().unwrap() };
        while start.elapsed().as_secs() < secs {
            let mut now = String::new();
            for (flow, what) in [(eCapture, "microphone"), (eRender, "speaker")] {
                let all = unsafe { enumerator().unwrap().EnumAudioEndpoints(flow, DEVICE_STATE_ACTIVE).unwrap() };
                for i in 0..unsafe { all.GetCount().unwrap() } {
                    let d = unsafe { all.Item(i).unwrap() };
                    let v: IAudioEndpointVolume = unsafe { d.Activate(CLSCTX_ALL, None).unwrap() };
                    now += &format!("  {what} {i}: muted {}, volume {:.2};", unsafe { v.GetMute().unwrap().as_bool() }, unsafe { v.GetMasterVolumeLevelScalar().unwrap() });
                    for (c, v, exe) in controls(&d).unwrap_or_default() {
                        if unsafe { c.GetState() }.is_ok_and(|s| s == AudioSessionStateActive) {
                            let own = unsafe { (v.GetMute().is_ok_and(|m| m.as_bool()), v.GetMasterVolume().unwrap_or(-1.0)) };
                            now += &format!(" [{} muted {} volume {:.2}]", crate::util::file_stem(&exe), own.0, own.1);
                        }
                    }
                    now.push('\n');
                }
            }
            if now != last {
                println!("{:.1} s\n{now}", start.elapsed().as_secs_f32());
                last = now;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
    }
    /// Whether one program's microphone can be silenced alone. Opens a stream but never starts it, so nothing is heard;
    /// the microphone may be muted for a tenth of a second.
    #[test]
    #[ignore]
    fn does_one_program_mute_all() {
        unsafe {
            CoInitializeEx(None, COINIT_MULTITHREADED).ok().unwrap();
            let every = enumerator().unwrap().EnumAudioEndpoints(eCapture, DEVICE_STATE(15)).unwrap();
            for i in 0..every.GetCount().unwrap() {
                let d = every.Item(i).unwrap();
                println!("microphone {i}: state {:?}", d.GetState().unwrap());
            }
            let d = enumerator().unwrap().GetDefaultAudioEndpoint(eCapture, eCommunications).unwrap();
            let v: IAudioEndpointVolume = d.Activate(CLSCTX_ALL, None).unwrap();
            let client: IAudioClient = d.Activate(CLSCTX_ALL, None).unwrap();
            let f = client.GetMixFormat().unwrap();
            client.Initialize(AUDCLNT_SHAREMODE_SHARED, 0, 1_000_000, 0, f, None).unwrap();
            CoTaskMemFree(Some(f as _));
            let own: ISimpleAudioVolume = client.GetService().unwrap();
            let (loud, muted) = (v.GetMasterVolumeLevelScalar().unwrap(), v.GetMute().unwrap().as_bool());
            println!("before: whole {loud:.2} {muted}, own {:.2} {}", own.GetMasterVolume().unwrap(), own.GetMute().unwrap().as_bool());
            if muted {
                return println!("muted already, nothing tried");
            }
            own.SetMute(true, std::ptr::null()).unwrap();
            std::thread::sleep(Duration::from_millis(100));
            let after = (v.GetMute().unwrap().as_bool(), own.GetMute().unwrap().as_bool());
            own.SetMute(false, std::ptr::null()).unwrap();
            std::thread::sleep(Duration::from_millis(100));
            if v.GetMute().unwrap().as_bool() {
                v.SetMute(false, std::ptr::null()).unwrap();
            }
            println!("own muted: whole muted {}, own muted {}; now whole muted {}, volume {:.2}", after.0, after.1, v.GetMute().unwrap().as_bool(), v.GetMasterVolumeLevelScalar().unwrap());
        }
    }
    /// Plays a very quiet tone: `cargo test -p styled-platform each_by_itself -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn hears_each_by_itself() {
        let script = "$n=44100*4; $m=New-Object IO.MemoryStream; $w=New-Object IO.BinaryWriter $m; $w.Write([Text.Encoding]::ASCII.GetBytes('RIFF')); $w.Write([int](36+$n)); \
            $w.Write([Text.Encoding]::ASCII.GetBytes('WAVEfmt ')); $w.Write(16); $w.Write([int16]1); $w.Write([int16]1); $w.Write(22050); $w.Write(44100); $w.Write([int16]2); $w.Write([int16]16); \
            $w.Write([Text.Encoding]::ASCII.GetBytes('data')); $w.Write([int]$n); for($i=0;$i -lt $n/2;$i++){ $w.Write([int16](700*[Math]::Sin($i*0.06))) }; $m.Position=0; (New-Object Media.SoundPlayer $m).PlaySync()";
        let mut p = std::process::Command::new("powershell").args(["-NoProfile", "-Command", script]).spawn().unwrap();
        let mut silent = std::process::Command::new("ping").args(["-n", "14", "127.0.0.1"]).stdout(std::process::Stdio::null()).spawn().unwrap();
        let who = |id: &str, pid| Who { id: id.into(), exes: vec![], pids: vec![pid] };
        let sources = vec![
            Source { of: Of::Call, who: who("", p.id()) },
            Source { of: Of::Player(4), who: who("", silent.id()) },
            Source { of: Of::Player(1), who: who("PowerShell.exe", 0) },
            Source { of: Of::Player(2), who: who("Nobody.exe", 0) },
            Source { of: Of::Player(3), who: who("Nobody else.exe", 0) },
        ];
        let (tx, rx) = channel();
        listen(std::sync::Arc::new(move |v: Levels| drop(tx.send(v))), sources.clone());
        let until = Instant::now() + Duration::from_secs(12);
        let mut most = [0f32; 5];
        while p.try_wait().unwrap().is_none() && Instant::now() < until {
            for (of, v) in rx.recv_timeout(Duration::from_millis(500)).unwrap_or_default() {
                let i = sources.iter().position(|s| s.of == of).unwrap();
                most[i] = most[i].max(v[2]);
            }
        }
        stop_listening();
        let _ = (silent.kill(), silent.wait(), p.wait());
        println!("a call: {}, a silent one: {}, the same as a player: {}, two others: {} {}", most[0], most[1], most[2], most[3], most[4]);
        assert!(most[0] > 0.1 && most[2] > 0.1 && most[1] == 0.0 && most[3] == 0.0 && most[4] == 0.0);
    }    #[test]
    fn helpers_play_for_their_app() {
        let p = |v: &[(u32, u32, &str)]| v.iter().map(|x| (x.0, (x.1, x.2.to_string()))).collect::<HashMap<_, _>>();
        let run = p(&[(1, 0, "explorer.exe"), (2, 1, "chat.exe"), (3, 2, "msedgewebview2.exe"), (4, 3, "msedgewebview2.exe"), (5, 2, "voice.exe"), (6, 1, "other.exe"), (7, 7, "loop.exe")]);
        let who = |exe: &str, pid| Who { id: "x".into(), exes: vec![exe.into()], pids: vec![pid] };
        let (chat, web) = (who(r"C:\Chat\Chat.exe", 2), r"C:\Edge\msedgewebview2.exe");
        assert!(belongs(&chat, r"c:\chat\chat.exe", 99, &run));
        assert!(belongs(&chat, web, 4, &run) && belongs(&chat, r"C:\Chat\voice.exe", 5, &run));
        assert!(!belongs(&chat, r"C:\Else\voice.exe", 5, &run) && !belongs(&chat, r"C:\Chat\other.exe", 6, &run) && !belongs(&chat, "", 2, &run));
        // Explorer starts nearly everything, yet none of that is its own sound.
        let files = who(r"C:\Windows\explorer.exe", 1);
        assert!(!belongs(&files, web, 4, &run) && !belongs(&files, r"C:\Chat\Chat.exe", 2, &run));
        assert_eq!(master(7, &run), None);
    }
    /// `STYLED_APP`: the id of a store app that has a sound open. Only looks for it and leaves the volume as it is.
    #[test]
    #[ignore]
    fn a_store_app_is_found_by_its_id() {
        let _ = unsafe { windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED) };
        let id = std::env::var("STYLED_APP").unwrap();
        let e = enumerator().unwrap();
        // What the bar knew when it had looked too early: the frame.
        let frame = |id: &str| Who { id: id.into(), exes: vec![r"C:\Windows\System32\ApplicationFrameHost.exe".into()], pids: vec![1] };
        assert!(change_app(&e, &frame(&id), false, |v, m| { println!("{v} {m}"); None }).is_some());
        assert!(change_app(&e, &frame("Nobody!App"), false, |_, _| None).is_none());
    }
    #[test]
    fn steps_stay_in_range_and_wake_the_muted() {
        assert_eq!(stepped(0.5, false, 5), Some(0.55));
        assert_eq!((stepped(0.98, false, 5), stepped(0.02, false, -5)), (Some(1.0), Some(0.0)));
        assert_eq!((stepped(0.5, true, 5), stepped(0.5, true, -5)), (Some(0.55), None));
    }
}
