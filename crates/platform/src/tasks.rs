//! What runs, what it needs of the computer, what starts with Windows, and its services. Read only while a window shows it.
use crate::ask;
use crate::stats;
use crate::util::{reg_bytes, reg_keys, reg_names, reg_raw, reg_set_u32, reg_text, reg_u32, text};
use crate::wins;
use styled_core::i18n::tr;
use std::collections::{HashMap, HashSet};
use std::ffi::c_void;
use std::time::Instant;
use windows::core::*;
use windows::Wdk::System::SystemInformation::{NtQuerySystemInformation, SYSTEM_INFORMATION_CLASS};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dxgi::*;
use windows::Win32::NetworkManagement::IpHelper::*;
use windows::Win32::NetworkManagement::Ndis::IfOperStatusUp;
use windows::Win32::Networking::WinSock::{AF_INET, AF_INET6};
use windows::Win32::Security::*;
use windows::Win32::Storage::FileSystem::QueryDosDeviceW;
use windows::Win32::System::Environment::ExpandEnvironmentStringsW;
use windows::Win32::System::Performance::*;
use windows::Win32::System::ProcessStatus::{GetPerformanceInfo, PERFORMANCE_INFORMATION};
use windows::Win32::System::Registry::{RegSetKeyValueW, HKEY, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, REG_BINARY};
use windows::Win32::System::RemoteDesktop::*;
use windows::Win32::System::Services::*;
use windows::Win32::System::SystemInformation::GetTickCount64;
use windows::Win32::System::Threading::*;

pub type Done = std::result::Result<(), String>;

/// Where a program belongs in the list.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Kind {
    /// It has windows.
    App,
    #[default]
    Back,
    /// Part of Windows.
    Windows,
}
/// Whether it may be ended.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum Guard {
    #[default]
    Free,
    /// Something of Windows would stop working.
    Ask,
    /// The computer would stop at once.
    Never,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Proc {
    pub pid: u32,
    pub parent: u32,
    /// When it began, in the units of Windows.
    pub born: i64,
    /// As people know it.
    pub name: String,
    /// The name of its file.
    pub file: String,
    /// Empty where Windows does not say.
    pub path: String,
    pub user: String,
    pub kind: Kind,
    pub guard: Guard,
    /// Of all processors together, 0–1.
    pub cpu: f32,
    /// Memory only it uses.
    pub mem: u64,
    /// Bytes a second it reads and writes.
    pub disk: f64,
    pub gpu: f32,
    /// How many connections it holds.
    pub links: u32,
    pub threads: u32,
    pub handles: u32,
    pub asleep: bool,
    pub saves: bool,
    pub hung: bool,
    /// Windows and their titles.
    pub windows: Vec<(isize, String)>,
    /// What it does for Windows.
    pub services: Vec<String>,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Mem {
    pub used: u64,
    pub total: u64,
    pub promised: u64,
    pub limit: u64,
    pub cached: u64,
    pub paged: u64,
    pub fixed: u64,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Drive {
    pub number: u32,
    /// `C: E:`
    pub letters: String,
    pub busy: f32,
    pub read: f64,
    pub write: f64,
    pub used: u64,
    pub total: u64,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Net {
    pub id: u64,
    pub name: String,
    pub device: String,
    pub down: f64,
    pub up: f64,
    /// Bits a second it could do.
    pub speed: u64,
    pub got: u64,
    pub sent: u64,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Gpu {
    pub name: String,
    pub load: f32,
    pub used: u64,
    pub total: u64,
    pub shared: u64,
}
/// Everything at one moment.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Shot {
    pub procs: Vec<Proc>,
    pub cpu: f32,
    pub cores: Vec<f32>,
    /// How fast it runs now, in GHz.
    pub pace: f32,
    pub threads: u32,
    pub handles: u32,
    /// Seconds since Windows began.
    pub up: u64,
    pub mem: Mem,
    pub drives: Vec<Drive>,
    pub nets: Vec<Net>,
    pub gpus: Vec<Gpu>,
}
/// What does not change while the computer runs.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Machine {
    pub cpu: String,
    pub base: f32,
    pub cores: u32,
    pub sticks: String,
    /// The name of each drive, by its number.
    pub drives: HashMap<u32, String>,
}

// What the kernel says about processes. `windows` leaves most of this out.
#[repr(C)]
struct Info {
    next: u32,
    threads: u32,
    private: i64,
    _faults: u32,
    _most_threads: u32,
    _cycles: u64,
    born: i64,
    user: i64,
    kernel: i64,
    name: UNICODE_STRING,
    _priority: i32,
    pid: usize,
    parent: usize,
    handles: u32,
    session: u32,
    _key: usize,
    _virtual: [usize; 2],
    _page_faults: u32,
    _sizes: [usize; 8],
    _private_pages: usize,
    _counts: [i64; 3],
    read: i64,
    written: i64,
    _other: i64,
}
#[repr(C)]
struct Thread {
    _times: [i64; 3],
    _wait: u32,
    _start: usize,
    _id: [usize; 2],
    _priority: [i32; 2],
    _switches: u32,
    state: u32,
    reason: u32,
}
#[repr(C)]
#[derive(Clone, Copy, Default)]
struct Core {
    idle: i64,
    kernel: i64,
    user: i64,
    _rest: [i64; 2],
    _count: u32,
}
#[repr(C)]
struct Asked {
    pid: usize,
    name: UNICODE_STRING,
}

fn kernel(class: i32) -> Vec<u64> {
    let mut b = vec![0u64; 64 * 1024];
    for _ in 0..6 {
        let mut need = 0u32;
        let r = unsafe { NtQuerySystemInformation(SYSTEM_INFORMATION_CLASS(class), b.as_mut_ptr() as _, b.len() as u32 * 8, &mut need) };
        if r.is_ok() {
            b.truncate((need as usize).div_ceil(8));
            return b;
        }
        // There may be more of them the next moment.
        let more = (need as usize / 8 + 8192).max(b.len() * 2);
        b.resize(more, 0);
    }
    vec![]
}
fn word(s: &UNICODE_STRING) -> String {
    if s.Buffer.is_null() {
        return String::new();
    }
    unsafe { String::from_utf16_lossy(std::slice::from_raw_parts(s.Buffer.0, s.Length as usize / 2)) }
}
/// The path of a process, also of those that do not let us near them.
fn path_of(pid: u32, letters: &[(String, String)]) -> String {
    let mut b = [0u16; 1024];
    let mut a = Asked { pid: pid as usize, name: UNICODE_STRING { Length: 0, MaximumLength: 2046, Buffer: PWSTR(b.as_mut_ptr()) } };
    let r = unsafe { NtQuerySystemInformation(SYSTEM_INFORMATION_CLASS(88), &mut a as *mut _ as *mut c_void, size_of::<Asked>() as u32, std::ptr::null_mut()) };
    if r.is_err() {
        return String::new();
    }
    let p = word(&a.name);
    letters.iter().find(|(d, _)| p.len() > d.len() && p.is_char_boundary(d.len()) && p[..d.len()].eq_ignore_ascii_case(d) && p[d.len()..].starts_with('\\')).map_or(String::new(), |(d, l)| format!("{l}{}", &p[d.len()..]))
}
/// `\Device\HarddiskVolume3` and the letter for it.
fn letters() -> Vec<(String, String)> {
    ('A'..='Z')
        .filter_map(|l| {
            let mut b = [0u16; 512];
            let l = format!("{l}:");
            let n = unsafe { QueryDosDeviceW(&HSTRING::from(&l), Some(&mut b)) };
            (n > 0).then(|| (text(&b), l))
        })
        .collect()
}
fn account(sid: PSID) -> String {
    unsafe {
        let (mut n, mut d, mut nl, mut dl, mut u) = ([0u16; 256], [0u16; 256], 256, 256, SID_NAME_USE::default());
        let _ = LookupAccountSidW(None, sid, Some(PWSTR(n.as_mut_ptr())), &mut nl, Some(PWSTR(d.as_mut_ptr())), &mut dl, &mut u);
        text(&n)
    }
}
fn owners() -> HashMap<u32, Vec<u8>> {
    let mut out = HashMap::new();
    unsafe {
        let (mut p, mut n) = (std::ptr::null_mut::<WTS_PROCESS_INFOW>(), 0u32);
        if WTSEnumerateProcessesW(None, 0, 1, &mut p, &mut n).is_err() {
            return out;
        }
        for i in std::slice::from_raw_parts(p, n as usize) {
            if !i.pUserSid.is_invalid() {
                let len = GetLengthSid(i.pUserSid) as usize;
                out.insert(i.ProcessId, std::slice::from_raw_parts(i.pUserSid.0 as *const u8, len).to_vec());
            }
        }
        WTSFreeMemory(p as _);
    }
    out
}

/// What is asked only once about a process.
#[derive(Clone, Default)]
struct Known {
    born: i64,
    path: String,
    name: String,
    user: String,
    never: bool,
    // What was used until the last look.
    time: u64,
    moved: u64,
}
/// Nothing runs without these.
const VITAL: [&str; 11] = ["system", "registry", "secure system", "memory compression", "memcompression", "smss.exe", "csrss.exe", "wininit.exe", "services.exe", "lsass.exe", "winlogon.exe"];
/// And without these one is left with less than one had.
const NEEDED: [&str; 9] = ["svchost.exe", "dwm.exe", "explorer.exe", "sihost.exe", "fontdrvhost.exe", "lsaiso.exe", "logonui.exe", "spoolsv.exe", "msmpeng.exe"];

fn guard(file: &str, never: bool, user: bool) -> Guard {
    let f = file.to_lowercase();
    if never || VITAL.contains(&f.as_str()) {
        Guard::Never
    } else if !user || NEEDED.contains(&f.as_str()) {
        Guard::Ask
    } else {
        Guard::Free
    }
}

#[derive(Default)]
pub struct Watcher {
    lister: wins::Lister,
    known: HashMap<u32, Known>,
    names: HashMap<String, String>,
    accounts: HashMap<Vec<u8>, String>,
    letters: Vec<(String, String)>,
    cpu: (u64, u64),
    cores: Vec<Core>,
    at: Option<Instant>,
    drives: HashMap<u32, [i64; 4]>,
    nets: HashMap<u64, (u64, u64)>,
    meter: Option<Meter>,
    base: f32,
    root: String,
    turn: u32,
    hosted: HashMap<u32, Vec<String>>,
}
impl Watcher {
    pub fn new() -> Watcher {
        let root = std::env::var("SystemRoot").unwrap_or(r"C:\Windows".into()).to_lowercase() + "\\";
        Watcher { letters: letters(), meter: Meter::new(), base: base(), root, ..Default::default() }
    }
    pub fn look(&mut self) -> Shot {
        let mut s = Shot::default();
        let now = Instant::now();
        let secs = self.at.replace(now).map_or(0.0, |t| (now - t).as_secs_f64());
        let (idle, total) = stats::cpu_times();
        let (di, dt) = (idle.saturating_sub(self.cpu.0), total.saturating_sub(self.cpu.1));
        let first = secs == 0.0;
        self.cpu = (idle, total);
        s.cpu = if first || dt == 0 { 0.0 } else { (1.0 - di as f32 / dt as f32).clamp(0.0, 1.0) };
        s.cores = self.cores(first);
        let (loads, gpus, pace) = self.meter.as_mut().map(|m| m.read()).unwrap_or_default();
        s.gpus = gpus;
        s.pace = if pace > 0.0 { self.base * pace } else { self.base };
        s.up = unsafe { GetTickCount64() } / 1000;
        self.memory(&mut s);
        s.drives = self.drives(secs);
        s.nets = self.nets(secs);
        // Services come and go seldom, and asking takes a moment.
        if self.turn % 5 == 0 {
            self.hosted.clear();
            for v in services().into_iter().filter(|v| v.pid > 0) {
                self.hosted.entry(v.pid).or_default().push(v.title);
            }
        }
        self.turn += 1;
        s.procs = self.procs(if first { 0 } else { dt }, secs, &loads);
        s
    }
    fn cores(&mut self, first: bool) -> Vec<f32> {
        let mut now = vec![Core::default(); 256];
        let mut n = 0u32;
        let r = unsafe { NtQuerySystemInformation(SYSTEM_INFORMATION_CLASS(8), now.as_mut_ptr() as _, (now.len() * size_of::<Core>()) as u32, &mut n) };
        now.truncate(if r.is_ok() { n as usize / size_of::<Core>() } else { 0 });
        let was = std::mem::replace(&mut self.cores, now);
        let load = |(a, b): (&Core, &Core)| {
            // Kernel time includes idle time.
            let all = (b.kernel - a.kernel) + (b.user - a.user);
            if all <= 0 { 0.0 } else { (1.0 - (b.idle - a.idle) as f32 / all as f32).clamp(0.0, 1.0) }
        };
        if first || was.len() != self.cores.len() { vec![0.0; self.cores.len()] } else { was.iter().zip(&self.cores).map(load).collect() }
    }
    fn memory(&self, s: &mut Shot) {
        let mut p = PERFORMANCE_INFORMATION { cb: size_of::<PERFORMANCE_INFORMATION>() as u32, ..Default::default() };
        if unsafe { GetPerformanceInfo(&mut p, p.cb) }.is_err() {
            return;
        }
        let of = |pages: usize| (pages * p.PageSize) as u64;
        s.mem = Mem { used: of(p.PhysicalTotal.saturating_sub(p.PhysicalAvailable)), total: of(p.PhysicalTotal), promised: of(p.CommitTotal), limit: of(p.CommitLimit), cached: of(p.SystemCache), paged: of(p.KernelPaged), fixed: of(p.KernelNonpaged) };
        (s.threads, s.handles) = (p.ThreadCount, p.HandleCount);
    }
    fn drives(&mut self, secs: f64) -> Vec<Drive> {
        let mut out: Vec<Drive> = vec![];
        for d in stats::disks() {
            let Some(n) = stats::drive(d.letter) else { continue };
            match out.iter_mut().find(|o| o.number == n) {
                Some(o) => {
                    o.letters += &format!(" {}:", d.letter);
                    o.used += d.total - d.free;
                    o.total += d.total;
                }
                None => out.push(Drive { number: n, letters: format!("{}:", d.letter), used: d.total - d.free, total: d.total, ..Default::default() }),
            }
        }
        let was = std::mem::take(&mut self.drives);
        for d in &mut out {
            let Some(now) = stats::drive_work(d.number) else { continue };
            if let Some(w) = was.get(&d.number).filter(|_| secs > 0.0) {
                d.busy = stats::busy((w[0], w[1]), (now[0], now[1]));
                let per = |i: usize| (now[i] - w[i]).max(0) as f64 / secs;
                (d.read, d.write) = (per(2), per(3));
            }
            self.drives.insert(d.number, now);
        }
        out.sort_by_key(|d| d.number);
        out
    }
    fn nets(&mut self, secs: f64) -> Vec<Net> {
        let mut out = vec![];
        unsafe {
            let mut t: *mut MIB_IF_TABLE2 = std::ptr::null_mut();
            if GetIfTable2(&mut t).is_err() {
                return out;
            }
            let all = std::slice::from_raw_parts((*t).Table.as_ptr(), (*t).NumEntries as usize);
            for r in all {
                // Only real ones; the many layers above them would count everything again.
                let real = r.InterfaceAndOperStatusFlags._bitfield & 1 != 0;
                if !real || r.OperStatus != IfOperStatusUp || r.InOctets + r.OutOctets == 0 {
                    continue;
                }
                let id = r.InterfaceLuid.Value;
                let mut n = Net { id, name: text(&r.Alias), device: text(&r.Description), speed: r.ReceiveLinkSpeed, got: r.InOctets, sent: r.OutOctets, ..Default::default() };
                if let Some((a, b)) = self.nets.insert(id, (r.InOctets, r.OutOctets)).filter(|_| secs > 0.0) {
                    (n.down, n.up) = (r.InOctets.saturating_sub(a) as f64 / secs, r.OutOctets.saturating_sub(b) as f64 / secs);
                }
                out.push(n);
            }
            FreeMibTable(t as _);
        }
        out
    }
    fn procs(&mut self, dt: u64, secs: f64, loads: &HashMap<u32, f32>) -> Vec<Proc> {
        let b = kernel(5);
        let mut out: Vec<Proc> = vec![];
        let mut windows: HashMap<u32, Vec<(isize, String)>> = HashMap::new();
        for w in self.lister.list() {
            windows.entry(w.pid).or_default().push((w.hwnd, w.title));
        }
        let links = links();
        let mut sids: Option<HashMap<u32, Vec<u8>>> = None;
        let mut alive = HashSet::new();
        let mut at = 0usize;
        let end = b.len() * 8;
        while at + size_of::<Info>() <= end {
            let i = unsafe { &*((b.as_ptr() as *const u8).add(at) as *const Info) };
            let pid = i.pid as u32;
            let count = (i.threads as usize).min((end - at - size_of::<Info>()) / size_of::<Thread>());
            // Waiting, and for being woken up again.
            let asleep = count > 0 && unsafe { std::slice::from_raw_parts((i as *const Info).add(1) as *const Thread, count) }.iter().all(|t| t.state == 5 && t.reason == 5);
            if pid != 0 {
                alive.insert(pid);
                let (time, moved) = ((i.user + i.kernel) as u64, (i.read + i.written) as u64);
                let fresh = self.known.get(&pid).is_none_or(|k| k.born != i.born);
                if fresh {
                    let sid = sids.get_or_insert_with(owners).get(&pid).cloned();
                    let k = self.meet(pid, i, sid);
                    self.known.insert(pid, Known { time, moved, ..k });
                }
                let k = self.known.get_mut(&pid).unwrap();
                let cpu = if dt == 0 || fresh { 0.0 } else { (time.saturating_sub(k.time) as f32 / dt as f32).min(1.0) };
                let disk = if secs == 0.0 || fresh { 0.0 } else { moved.saturating_sub(k.moved) as f64 / secs };
                (k.time, k.moved) = (time, moved);
                let file = if pid == 4 { "System".into() } else { word(&i.name) };
                let mine = windows.remove(&pid).unwrap_or_default();
                let part = k.path.is_empty() || k.path.to_lowercase().starts_with(&self.root);
                let kind = if !mine.is_empty() { Kind::App } else if part { Kind::Windows } else { Kind::Back };
                out.push(Proc {
                    pid,
                    parent: i.parent as u32,
                    born: i.born,
                    name: k.name.clone(),
                    guard: guard(&file, k.never, i.session != 0),
                    path: k.path.clone(),
                    user: k.user.clone(),
                    kind,
                    cpu,
                    mem: i.private.max(0) as u64,
                    disk,
                    gpu: loads.get(&pid).copied().unwrap_or(0.0),
                    links: links.get(&pid).copied().unwrap_or(0),
                    threads: i.threads,
                    handles: i.handles,
                    asleep,
                    saves: kind != Kind::Windows && saves(pid),
                    hung: mine.iter().any(|w| wins::hung(w.0)),
                    windows: mine,
                    services: self.hosted.get(&pid).cloned().unwrap_or_default(),
                    file,
                });
            }
            if i.next == 0 {
                break;
            }
            at += i.next as usize;
        }
        self.known.retain(|p, _| alive.contains(p));
        out
    }
    /// Somebody new.
    fn meet(&mut self, pid: u32, i: &Info, sid: Option<Vec<u8>>) -> Known {
        let path = if pid == 4 { String::new() } else { path_of(pid, &self.letters) };
        let file = word(&i.name);
        let name = if path.is_empty() {
            if pid == 4 { "System".into() } else { file.clone() }
        } else {
            self.names.entry(path.to_lowercase()).or_insert_with(|| wins::describe(&path)).clone()
        };
        let user = sid.map_or(String::new(), |s| self.accounts.entry(s).or_insert_with_key(|s| account(PSID(s.as_ptr() as _))).clone());
        let mut never = BOOL(0);
        unsafe {
            if let Ok(h) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) {
                let _ = IsProcessCritical(h, &mut never);
                let _ = CloseHandle(h);
            }
        }
        // Windows' own do not tell whose they are.
        let user = if user.is_empty() && i.session == 0 { "SYSTEM".into() } else { user };
        Known { born: i.born, path, name, user, never: never.as_bool(), time: 0, moved: 0 }
    }
}

/// How many connections each process holds.
fn links() -> HashMap<u32, u32> {
    let mut out = HashMap::new();
    const ESTABLISHED: u32 = 5;
    for v6 in [false, true] {
        let family = if v6 { AF_INET6.0 } else { AF_INET.0 } as u32;
        unsafe {
            let mut n = 0u32;
            GetExtendedTcpTable(None, &mut n, false, family, TCP_TABLE_OWNER_PID_CONNECTIONS, 0);
            let mut b = vec![0u32; n as usize / 4 + 512];
            n = b.len() as u32 * 4;
            if GetExtendedTcpTable(Some(b.as_mut_ptr() as _), &mut n, false, family, TCP_TABLE_OWNER_PID_CONNECTIONS, 0) != 0 {
                continue;
            }
            if v6 {
                let t = &*(b.as_ptr() as *const MIB_TCP6TABLE_OWNER_PID);
                for r in std::slice::from_raw_parts(t.table.as_ptr(), t.dwNumEntries as usize).iter().filter(|r| r.dwState == ESTABLISHED) {
                    *out.entry(r.dwOwningPid).or_insert(0) += 1;
                }
            } else {
                let t = &*(b.as_ptr() as *const MIB_TCPTABLE_OWNER_PID);
                for r in std::slice::from_raw_parts(t.table.as_ptr(), t.dwNumEntries as usize).iter().filter(|r| r.dwState == ESTABLISHED) {
                    *out.entry(r.dwOwningPid).or_insert(0) += 1;
                }
            }
        }
    }
    out
}

/// The counters of Windows, for what nothing else tells.
struct Meter {
    query: PDH_HQUERY,
    engines: PDH_HCOUNTER,
    own: PDH_HCOUNTER,
    shared: PDH_HCOUNTER,
    pace: PDH_HCOUNTER,
    cards: Vec<(String, Gpu)>,
}
unsafe impl Send for Meter {}
impl Drop for Meter {
    fn drop(&mut self) {
        unsafe {
            PdhCloseQuery(self.query);
        }
    }
}
type Read = (HashMap<u32, f32>, Vec<Gpu>, f32);
impl Meter {
    fn new() -> Option<Meter> {
        unsafe {
            let mut query = PDH_HQUERY::default();
            if PdhOpenQueryW(None, 0, &mut query) != 0 {
                return None;
            }
            let add = |p: &str| {
                let mut c = PDH_HCOUNTER::default();
                PdhAddEnglishCounterW(query, &HSTRING::from(p), 0, &mut c);
                c
            };
            let mut m = Meter { query, engines: add(r"\GPU Engine(*)\Utilization Percentage"), own: add(r"\GPU Adapter Memory(*)\Dedicated Usage"), shared: add(r"\GPU Adapter Memory(*)\Shared Usage"), pace: add(r"\Processor Information(_Total)\% Processor Performance"), cards: vec![] };
            if let Ok(f) = CreateDXGIFactory1::<IDXGIFactory1>() {
                let mut i = 0;
                while let Ok(a) = f.EnumAdapters1(i) {
                    i += 1;
                    let Ok(d) = a.GetDesc1() else { continue };
                    let id = format!("luid_0x{:08x}_0x{:08x}", d.AdapterLuid.HighPart, d.AdapterLuid.LowPart);
                    if d.Flags & DXGI_ADAPTER_FLAG_SOFTWARE.0 as u32 == 0 && !m.cards.iter().any(|c| c.0 == id) {
                        m.cards.push((id, Gpu { name: text(&d.Description), total: d.DedicatedVideoMemory as u64, ..Default::default() }));
                    }
                }
            }
            PdhCollectQueryData(query);
            Some(m)
        }
    }
    fn all(c: PDH_HCOUNTER) -> Vec<(String, f64)> {
        unsafe {
            let (mut size, mut n) = (0u32, 0u32);
            PdhGetFormattedCounterArrayW(c, PDH_FMT_DOUBLE, &mut size, &mut n, None);
            if size == 0 {
                return vec![];
            }
            let mut b = vec![0u64; size as usize / 8 + 1];
            if PdhGetFormattedCounterArrayW(c, PDH_FMT_DOUBLE, &mut size, &mut n, Some(b.as_mut_ptr() as _)) != 0 {
                return vec![];
            }
            let v = std::slice::from_raw_parts(b.as_ptr() as *const PDH_FMT_COUNTERVALUE_ITEM_W, n as usize);
            v.iter().filter(|i| i.FmtValue.CStatus == 0).map(|i| (i.szName.to_string().unwrap_or_default().to_lowercase(), i.FmtValue.Anonymous.doubleValue)).collect()
        }
    }
    fn read(&mut self) -> Read {
        unsafe {
            PdhCollectQueryData(self.query);
        }
        let mut each: HashMap<(u32, String), f64> = HashMap::new();
        let mut engines: HashMap<String, f64> = HashMap::new();
        for (name, v) in Self::all(self.engines) {
            if let Some((pid, engine)) = engine(&name) {
                *each.entry((pid, engine.into())).or_default() += v;
                *engines.entry(engine.into()).or_default() += v;
            }
        }
        // As busy as the part of it that is the busiest.
        let mut loads: HashMap<u32, f32> = HashMap::new();
        for ((pid, _), v) in each {
            let l = loads.entry(pid).or_default();
            *l = l.max((v / 100.0).min(1.0) as f32);
        }
        let (own, shared) = (Self::all(self.own), Self::all(self.shared));
        let sum = |v: &[(String, f64)], id: &str| v.iter().filter(|x| x.0.starts_with(id)).map(|x| x.1).sum::<f64>() as u64;
        let gpus = self
            .cards
            .iter()
            .map(|(id, g)| {
                let load = engines.iter().filter(|e| e.0.starts_with(id.as_str())).map(|e| *e.1).fold(0.0, f64::max);
                Gpu { load: (load / 100.0).min(1.0) as f32, used: sum(&own, id), shared: sum(&shared, id), ..g.clone() }
            })
            .collect();
        let pace = Self::all(self.pace).first().map_or(0.0, |v| v.1 as f32 / 100.0);
        (loads, gpus, pace)
    }
}
/// Whose engine of which card this is: `pid_1234_luid_0x00000000_0x0000f7b4_phys_0_eng_0_engtype_3d`.
fn engine(name: &str) -> Option<(u32, &str)> {
    let rest = name.strip_prefix("pid_")?;
    let (pid, engine) = rest.split_once('_')?;
    Some((pid.parse().ok()?, engine))
}

fn base() -> f32 {
    reg_u32(HKEY_LOCAL_MACHINE, r"HARDWARE\DESCRIPTION\System\CentralProcessor\0", "~MHz").unwrap_or(0) as f32 / 1000.0
}
/// Takes a moment.
pub fn machine() -> Machine {
    let one = |q: &str, f: &[&str]| ask::wmi(r"root\cimv2", q, f);
    let cores = one("SELECT NumberOfCores FROM Win32_Processor", &["NumberOfCores"]).iter().filter_map(|r| r[0].parse::<u32>().ok()).sum();
    let sticks = one("SELECT Capacity, ConfiguredClockSpeed FROM Win32_PhysicalMemory", &["Capacity", "ConfiguredClockSpeed"]);
    let speed = sticks.iter().filter_map(|r| r[1].parse::<u32>().ok()).filter(|n| *n > 0).min().map_or(String::new(), |n| format!("  ·  {n} MT/s"));
    let gb = |s: &str| s.parse::<u64>().unwrap_or(0) >> 30;
    let each: Vec<String> = sticks.iter().map(|r| format!("{} GB", gb(&r[0]))).collect();
    let drives = one("SELECT Index, Model FROM Win32_DiskDrive", &["Index", "Model"]).into_iter().filter_map(|r| Some((r[0].parse().ok()?, r[1].trim().to_string()))).collect();
    let cpu = reg_text(HKEY_LOCAL_MACHINE, r"HARDWARE\DESCRIPTION\System\CentralProcessor\0", "ProcessorNameString").unwrap_or_default().trim().to_string();
    Machine { cpu, base: base(), cores, sticks: if each.is_empty() { String::new() } else { each.join(" + ") + &speed }, drives }
}

// Doing something to them.

fn open_for<R>(pid: u32, right: PROCESS_ACCESS_RIGHTS, f: impl FnOnce(HANDLE) -> Result<R>) -> Result<R> {
    unsafe {
        let h = OpenProcess(right, false, pid)?;
        let r = f(h);
        let _ = CloseHandle(h);
        r
    }
}
/// Whether it still is the one that was seen, not another that got its number since.
fn still(pid: u32, born: i64) -> bool {
    open_for(pid, PROCESS_QUERY_LIMITED_INFORMATION, |h| unsafe {
        let (mut a, mut b, mut c, mut d) = Default::default();
        GetProcessTimes(h, &mut a, &mut b, &mut c, &mut d)?;
        Ok(stats::ft(a) as i64)
    })
    // Who does not say cannot be asked, and is not somebody new of ours.
    .map_or(true, |t| t == born)
}
/// End these. Those that are not ours are left to an administrator, with one question.
pub fn end(all: &[Proc]) -> Done {
    let mut left = vec![];
    for p in all.iter().filter(|p| p.guard != Guard::Never && still(p.pid, p.born)) {
        let r = open_for(p.pid, PROCESS_TERMINATE, |h| unsafe { TerminateProcess(h, 1) });
        if r.is_err_and(|e| e.code() == E_ACCESSDENIED) {
            left.push(format!("/PID {}", p.pid));
        }
    }
    if left.is_empty() { Ok(()) } else { ask::admin("taskkill.exe", &format!("/F {}", left.join(" "))) }
}
/// It, and whatever it has started.
pub fn tree(all: &[Proc], pid: u32) -> Vec<Proc> {
    let Some(first) = all.iter().find(|p| p.pid == pid) else { return vec![] };
    let mut out = vec![first.clone()];
    let mut i = 0;
    while i < out.len() {
        let (pid, born) = (out[i].pid, out[i].born);
        // Numbers are used again: nobody is older than whoever started them.
        let more: Vec<Proc> = all.iter().filter(|p| p.parent == pid && p.born >= born && !out.iter().any(|o| o.pid == p.pid)).cloned().collect();
        out.extend(more);
        i += 1;
    }
    out
}
fn power(saves: bool) -> PROCESS_POWER_THROTTLING_STATE {
    let m = PROCESS_POWER_THROTTLING_EXECUTION_SPEED;
    PROCESS_POWER_THROTTLING_STATE { Version: PROCESS_POWER_THROTTLING_CURRENT_VERSION, ControlMask: if saves { m } else { 0 }, StateMask: if saves { m } else { 0 } }
}
fn saves(pid: u32) -> bool {
    open_for(pid, PROCESS_QUERY_LIMITED_INFORMATION, |h| unsafe {
        let mut s = power(false);
        GetProcessInformation(h, ProcessPowerThrottling, &mut s as *mut _ as _, size_of_val(&s) as u32)?;
        Ok(s.StateMask & PROCESS_POWER_THROTTLING_EXECUTION_SPEED != 0 && GetPriorityClass(h) == IDLE_PRIORITY_CLASS.0)
    })
    .unwrap_or(false)
}
/// Let it get by with less, or no longer.
pub fn save(pids: &[u32], on: bool) -> Done {
    for pid in pids {
        open_for(*pid, PROCESS_SET_INFORMATION, |h| unsafe {
            let s = power(on);
            SetProcessInformation(h, ProcessPowerThrottling, &s as *const _ as _, size_of_val(&s) as u32)?;
            SetPriorityClass(h, if on { IDLE_PRIORITY_CLASS } else { NORMAL_PRIORITY_CLASS })
        })
        .map_err(|e| e.message())?;
    }
    Ok(())
}
/// From the most to the least.
pub const RANKS: [PROCESS_CREATION_FLAGS; 5] = [HIGH_PRIORITY_CLASS, ABOVE_NORMAL_PRIORITY_CLASS, NORMAL_PRIORITY_CLASS, BELOW_NORMAL_PRIORITY_CLASS, IDLE_PRIORITY_CLASS];
pub fn rank(pid: u32) -> Option<usize> {
    let c = open_for(pid, PROCESS_QUERY_LIMITED_INFORMATION, |h| unsafe { Ok(GetPriorityClass(h)) }).ok()?;
    RANKS.iter().position(|r| r.0 == c)
}
pub fn set_rank(pids: &[u32], n: usize) -> Done {
    pids.iter().try_for_each(|p| open_for(*p, PROCESS_SET_INFORMATION, |h| unsafe { SetPriorityClass(h, RANKS[n.min(4)]) })).map_err(|e| e.message())
}
/// Start what was written: a program, a folder, a document or an address.
pub fn start(line: &str, admin: bool) -> Done {
    let line = expand(line.trim());
    if line.is_empty() {
        return Ok(());
    }
    let (file, args) = if std::path::Path::new(line.trim_matches('"')).exists() { (line.trim_matches('"').to_string(), String::new()) } else { split(&line) };
    if crate::util::run(&file, &args, admin) { Ok(()) } else { Err(tr("Windows cannot find {}").replace("{}", &file)) }
}

// Services.

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Service {
    pub name: String,
    pub title: String,
    pub pid: u32,
    pub runs: bool,
    /// On its way from one to the other.
    pub turns: bool,
    /// It lets itself be stopped.
    pub stops: bool,
}
pub fn services() -> Vec<Service> {
    unsafe {
        let Ok(m) = OpenSCManagerW(None, None, SC_MANAGER_ENUMERATE_SERVICE) else { return vec![] };
        // Windows takes no more than this at once, and goes on where it was.
        let mut b: Vec<u64> = vec![0; 32 * 1024];
        let mut out: Vec<Service> = vec![];
        let mut from = 0u32;
        loop {
            let (mut need, mut n) = (0, 0);
            let bytes = std::slice::from_raw_parts_mut(b.as_mut_ptr() as *mut u8, b.len() * 8);
            let r = EnumServicesStatusExW(m, SC_ENUM_PROCESS_INFO, SERVICE_WIN32, SERVICE_STATE_ALL, Some(bytes), &mut need, &mut n, Some(&mut from), None);
            let more = r.as_ref().is_err_and(|e| e.code() == ERROR_MORE_DATA.to_hresult());
            if r.is_err() && !more {
                break;
            }
            let v = std::slice::from_raw_parts(b.as_ptr() as *const ENUM_SERVICE_STATUS_PROCESSW, n as usize);
            out.extend(v.iter().map(|s| {
                let p = &s.ServiceStatusProcess;
                Service {
                    name: s.lpServiceName.to_string().unwrap_or_default(),
                    title: s.lpDisplayName.to_string().unwrap_or_default(),
                    pid: p.dwProcessId,
                    runs: p.dwCurrentState == SERVICE_RUNNING,
                    turns: p.dwCurrentState != SERVICE_RUNNING && p.dwCurrentState != SERVICE_STOPPED,
                    stops: p.dwControlsAccepted & SERVICE_ACCEPT_STOP != 0,
                }
            }));
            if !more || n == 0 {
                break;
            }
        }
        let _ = CloseServiceHandle(m);
        out.sort_by_key(|s| s.title.to_lowercase());
        out
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Turn {
    Start,
    Stop,
    Again,
}
/// Only an administrator may, so Windows asks.
pub fn turn(name: &str, how: Turn) -> Done {
    if !ask::plain(name) {
        return Err(tr("That did not work").into());
    }
    match how {
        Turn::Start => ask::admin("net.exe", &format!("start \"{name}\"")),
        Turn::Stop => ask::admin("net.exe", &format!("stop \"{name}\" /y")),
        Turn::Again => ask::admins(&[format!("net stop \"{name}\" /y"), format!("net start \"{name}\"")]),
    }
}

// What starts with Windows.

#[derive(Clone, Debug, PartialEq)]
enum Place {
    /// Whether for everybody, the key with the switches, and the name there.
    Run(bool, &'static str, String),
    /// The state of a task of an app from the Store.
    App(String),
}
#[derive(Clone, Debug, PartialEq)]
pub struct Starter {
    pub name: String,
    /// Whose it is.
    pub by: String,
    /// What it starts.
    pub line: String,
    /// The file it is, where there is one.
    pub path: String,
    /// The app it is, where it is one from the Store.
    pub app: String,
    pub on: bool,
    place: Place,
}
impl Starter {
    pub fn key(&self) -> String {
        format!("{:?}", self.place)
    }
    /// Only an administrator may change it.
    pub fn admin(&self) -> bool {
        matches!(self.place, Place::Run(true, ..))
    }
}
const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const RUN32: &str = r"Software\WOW6432Node\Microsoft\Windows\CurrentVersion\Run";
const SWITCHES: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved";
const STORE: &str = r"Software\Classes\Local Settings\Software\Microsoft\Windows\CurrentVersion\AppModel\SystemAppData";

pub(crate) fn expand(s: &str) -> String {
    let mut b = vec![0u16; 4096];
    let n = unsafe { ExpandEnvironmentStringsW(&HSTRING::from(s), Some(&mut b)) } as usize;
    if n == 0 || n > b.len() { s.into() } else { text(&b) }
}
/// The program in a command, and what it is told.
fn split(line: &str) -> (String, String) {
    let line = line.trim();
    if let Some((exe, rest)) = line.strip_prefix('"').and_then(|l| l.split_once('"')) {
        return (exe.into(), rest.trim().into());
    }
    // Without quotes there may be spaces in the path all the same.
    let low = line.to_ascii_lowercase();
    if let Some(i) = low.match_indices(".exe").map(|m| m.0 + 4).find(|i| low[*i..].is_empty() || low[*i..].starts_with([' ', ','])) {
        return (line[..i].into(), line[i..].trim().into());
    }
    line.split_once(' ').map_or((line.into(), String::new()), |(a, b)| (a.into(), b.trim().into()))
}
/// Windows writes 2 or 6 for on, and an odd number for off.
fn is_on(everybody: bool, list: &str, name: &str) -> bool {
    let root = if everybody { HKEY_LOCAL_MACHINE } else { HKEY_CURRENT_USER };
    reg_bytes(root, &format!("{SWITCHES}\\{list}"), name).and_then(|b| b.first().copied()).is_none_or(|b| b & 1 == 0)
}
pub fn starters() -> Vec<Starter> {
    let mut out: Vec<Starter> = vec![];
    let sources: [(bool, HKEY, &str, &str); 3] = [(false, HKEY_CURRENT_USER, RUN, "Run"), (true, HKEY_LOCAL_MACHINE, RUN, "Run"), (true, HKEY_LOCAL_MACHINE, RUN32, "Run32")];
    for (everybody, root, key, list) in sources {
        for name in reg_names(root, key) {
            let Some((line, _)) = reg_raw(root, key, &name).filter(|l| !l.0.trim().is_empty() && !name.is_empty()) else { continue };
            let line = expand(&line);
            let path = split(&line).0;
            let there = std::path::Path::new(&path).is_file();
            let title = if there { wins::describe(&path) } else { name.clone() };
            // What starts others says only that it does.
            let title = if ["update.exe", "rundll32.exe", "cmd.exe"].iter().any(|e| path.to_lowercase().ends_with(e)) { name.clone() } else { title };
            out.push(Starter { name: title, by: if there { wins::maker(&path) } else { String::new() }, on: is_on(everybody, list, &name), line, path: if there { path } else { String::new() }, app: String::new(), place: Place::Run(everybody, list, name) });
        }
    }
    use windows::Win32::UI::Shell::{FOLDERID_CommonStartup, FOLDERID_Startup};
    for (everybody, id) in [(false, &FOLDERID_Startup), (true, &FOLDERID_CommonStartup)] {
        let Some(dir) = crate::folder::known_folder(id) else { continue };
        for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
            let file = e.file_name().to_string_lossy().into_owned();
            if file.eq_ignore_ascii_case("desktop.ini") {
                continue;
            }
            let path = e.path().to_string_lossy().into_owned();
            let to = crate::folder::shortcut_to(&path).unwrap_or_default();
            out.push(Starter { name: crate::util::file_stem(&path), by: if to.is_empty() { String::new() } else { wins::maker(&to) }, on: is_on(everybody, "StartupFolder", &file), line: if to.is_empty() { path.clone() } else { to }, path, app: String::new(), place: Place::Run(everybody, "StartupFolder", file) });
        }
    }
    let mut apps = None;
    for family in reg_keys(HKEY_CURRENT_USER, STORE) {
        for task in reg_keys(HKEY_CURRENT_USER, &format!("{STORE}\\{family}")) {
            let key = format!("{STORE}\\{family}\\{task}");
            let Some(state) = reg_u32(HKEY_CURRENT_USER, &key, "State") else { continue };
            // Only tasks that begin at the start have it.
            if reg_u32(HKEY_CURRENT_USER, &key, "UserEnabledStartupOnce").is_none() && reg_bytes(HKEY_CURRENT_USER, &key, "LastDisabledTime").is_none() {
                continue;
            }
            let all = apps.get_or_insert_with(crate::apps::installed);
            let Some(a) = all.iter().find(|a| a.id.split('!').next().is_some_and(|f| f.eq_ignore_ascii_case(&family))) else { continue };
            out.push(Starter { name: a.name.clone(), by: tr("From the Store").into(), line: task.clone(), path: String::new(), app: a.id.clone(), on: state == 2 || state == 4, place: Place::App(key) });
        }
    }
    out.sort_by_key(|s| (!s.on, s.name.to_lowercase()));
    out
}
/// What Windows writes when somebody switches it.
fn mark(on: bool) -> [u8; 12] {
    let mut b = [0u8; 12];
    b[0] = if on { 2 } else { 3 };
    if !on {
        let t = (crate::util::now() + 11_644_473_600) * 10_000_000;
        b[4..].copy_from_slice(&t.to_le_bytes());
    }
    b
}
pub fn set_starter(s: &Starter, on: bool) -> Done {
    match &s.place {
        Place::App(key) => reg_set_u32(HKEY_CURRENT_USER, key, "State", if on { 2 } else { 1 }).map_err(|e| e.message()),
        Place::Run(false, list, name) => {
            let b = mark(on);
            unsafe { RegSetKeyValueW(HKEY_CURRENT_USER, &HSTRING::from(format!("{SWITCHES}\\{list}")), &HSTRING::from(name), REG_BINARY.0, Some(b.as_ptr() as _), 12) }.ok().map_err(|e| e.message())
        }
        Place::Run(true, list, name) if ask::plain(name) => ask::machine(&format!("{SWITCHES}\\{list}"), name, "REG_BINARY", &mark(on).iter().map(|b| format!("{b:02x}")).collect::<String>()),
        _ => Err(tr("That did not work").into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn it_is_laid_out_as_windows_does() {
        assert_eq!((size_of::<Info>(), size_of::<Thread>(), size_of::<Core>()), (256, 80, 48));
    }
    #[test]
    fn commands_are_taken_apart() {
        let s = |l: &str| split(l);
        assert_eq!(s(r#""C:\Program Files\A\a.exe" --quiet"#), (r"C:\Program Files\A\a.exe".into(), "--quiet".into()));
        assert_eq!(s(r"C:\Program Files\A b\a.exe -x y"), (r"C:\Program Files\A b\a.exe".into(), "-x y".into()));
        assert_eq!(s(r"C:\a.exe.old\b.exe"), (r"C:\a.exe.old\b.exe".into(), "".into()));
        assert_eq!(s("notepad file.txt"), ("notepad".into(), "file.txt".into()));
    }
    #[test]
    fn engines_say_whose_they_are() {
        assert_eq!(engine("pid_1234_luid_0x00000000_0x0000f7b4_phys_0_eng_0_engtype_3d"), Some((1234, "luid_0x00000000_0x0000f7b4_phys_0_eng_0_engtype_3d")));
        assert_eq!(engine("_total"), None);
    }
    #[test]
    fn what_windows_lives_on_is_not_ended() {
        assert_eq!((guard("csrss.exe", false, true), guard("anything.exe", true, true)), (Guard::Never, Guard::Never));
        assert_eq!((guard("svchost.exe", false, false), guard("Explorer.EXE", false, true)), (Guard::Ask, Guard::Ask));
        assert_eq!(guard("notepad.exe", false, true), Guard::Free);
    }
    #[test]
    fn a_tree_has_only_those_that_came_after() {
        let p = |pid, parent, born| Proc { pid, parent, born, ..Default::default() };
        // 9 was started by an older 1, whose number is used again.
        let all = [p(1, 0, 10), p(2, 1, 20), p(3, 2, 30), p(9, 1, 5), p(4, 7, 40)];
        assert_eq!(tree(&all, 1).iter().map(|p| p.pid).collect::<Vec<_>>(), [1, 2, 3]);
        assert!(tree(&all, 77).is_empty());
    }
    #[test]
    fn switches_are_written_as_windows_does() {
        assert_eq!(mark(true), [2, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
        let off = mark(false);
        assert!(off[0] == 3 && off[4..].iter().any(|b| *b != 0));
    }
    #[test]
    fn everything_that_runs_is_seen() {
        let mut w = Watcher::new();
        w.look();
        std::thread::sleep(std::time::Duration::from_millis(400));
        let since = Instant::now();
        let s = w.look();
        println!("{:?} for {} processes, cpu {:.2}, pace {:.2}, {} cores, {:?}\n{:?}\n{:?}\n{:?}", since.elapsed(), s.procs.len(), s.cpu, s.pace, s.cores.len(), s.mem, s.drives, s.nets, s.gpus);
        let me = s.procs.iter().find(|p| p.pid == std::process::id()).expect("this test runs");
        assert!(me.path.to_lowercase().ends_with(".exe") && me.mem > 0 && me.threads > 0 && !me.user.is_empty(), "{me:?}");
        let known = s.procs.iter().filter(|p| !p.path.is_empty()).count();
        assert!(known * 10 > s.procs.len() * 9, "{known} of {}", s.procs.len());
        assert!(s.procs.iter().any(|p| p.guard == Guard::Never));
        assert!(s.procs.iter().any(|p| !p.services.is_empty()));
        assert!(s.mem.total > s.mem.used && !s.drives.is_empty() && !s.cores.is_empty());
    }
    #[test]
    fn what_starts_and_serves_is_listed() {
        assert!(services().iter().any(|s| s.runs && s.pid > 0));
        for s in starters() {
            println!("{} | {} | {} | {} | {}", s.on, s.admin(), s.name, s.by, s.line);
        }
    }
    /// Only one that was started for this.
    #[test]
    fn a_program_can_be_slowed_and_ended() {
        use std::os::windows::process::CommandExt;
        let mut c = std::process::Command::new("ping.exe").args(["-n", "60", "127.0.0.1"]).creation_flags(0x0800_0000).stdout(std::process::Stdio::null()).spawn().unwrap();
        let pid = c.id();
        save(&[pid], true).unwrap();
        assert!(saves(pid) && rank(pid) == Some(4));
        save(&[pid], false).unwrap();
        assert!(!saves(pid) && rank(pid) == Some(2));
        set_rank(&[pid], 3).unwrap();
        assert_eq!(rank(pid), Some(3));
        let s = Watcher::new().look();
        let p = s.procs.iter().find(|p| p.pid == pid).unwrap().clone();
        assert_eq!((p.parent, p.guard, p.kind), (std::process::id(), Guard::Free, Kind::Windows));
        // Another one that had its number is left alone.
        end(&[Proc { born: p.born - 1, ..p.clone() }]).unwrap();
        assert!(c.try_wait().unwrap().is_none());
        end(&[p]).unwrap();
        assert!(!c.wait().unwrap().success());
    }
}
