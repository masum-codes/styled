//! How many frames a second a program brings to the screen. Windows counts them anyway, for every program; this only reads
//! the count. Nothing is put into the program and nothing about it is changed.
use std::ffi::c_void;
use std::time::Instant;
use windows::core::Owned;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dxgi::*;
use windows::Win32::System::Threading::*;

/// What a program did on one output of one card.
const PROCESS_ON_OUTPUT: i32 = 8;
/// More outputs than any card has are not asked about.
const OUTPUTS: u32 = 8;

/// `D3DKMT_QUERYSTATISTICS`, with only the part of the answer that is needed.
#[repr(C)]
struct Query {
    kind: i32,
    card: LUID,
    process: HANDLE,
    /// Frames, frames taken back, frames waiting, and much else.
    answer: [u32; 194],
    output: u32,
    rest: u32,
}
const _: () = assert!(size_of::<Query>() == 808 && std::mem::offset_of!(Query, answer) == 24 && std::mem::offset_of!(Query, output) == 800);

#[link(name = "gdi32")]
extern "system" {
    fn D3DKMTQueryStatistics(q: *const c_void) -> NTSTATUS;
}

pub struct Frames {
    pub pid: u32,
    process: Owned<HANDLE>,
    cards: Vec<LUID>,
    last: Option<(Vec<u32>, Instant)>,
}
impl Frames {
    /// Nothing if Windows does not let this look, as with programs that run as administrator.
    pub fn of(pid: u32) -> Option<Self> {
        unsafe {
            let process = Owned::new(OpenProcess(PROCESS_QUERY_INFORMATION, false, pid).ok()?);
            let f = CreateDXGIFactory1::<IDXGIFactory1>().ok()?;
            let cards = (0..).map_while(|i| f.EnumAdapters1(i).ok()).filter_map(|a| a.GetDesc1().ok()).map(|d| d.AdapterLuid).collect();
            Some(Self { pid, process, cards, last: None })
        }
    }
    pub fn alive(&self) -> bool {
        let mut code = 0;
        unsafe { GetExitCodeProcess(*self.process, &mut code).is_ok() && code == STILL_ACTIVE.0 as u32 }
    }
    fn counts(&self) -> Vec<u32> {
        let outputs = self.cards.iter().flat_map(|c| (0..OUTPUTS).map(move |o| (*c, o)));
        outputs
            .map(|(card, output)| {
                let mut q = Query { kind: PROCESS_ON_OUTPUT, card, process: *self.process, answer: [0; 194], output, rest: 0 };
                let ok = unsafe { D3DKMTQueryStatistics(&mut q as *mut Query as *const c_void) }.is_ok();
                if ok { q.answer[0] } else { 0 }
            })
            .collect()
    }
    /// Frames a second since the last time this was asked.
    pub fn read(&mut self) -> Option<f32> {
        let (now, at) = (self.counts(), Instant::now());
        let (old, then) = self.last.replace((now.clone(), at))?;
        rate(&old, &now, (at - then).as_secs_f32())
    }
}
/// The output that got most of them: a game shown on two is not twice as fast.
fn rate(old: &[u32], new: &[u32], seconds: f32) -> Option<f32> {
    let most = old.iter().zip(new).filter(|(a, b)| b >= a).map(|(a, b)| b - a).max()?;
    (seconds > 0.05).then(|| most as f32 / seconds)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn frames_are_counted_by_the_second() {
        assert_eq!(rate(&[100, 7], &[220, 7], 1.0), Some(120.0));
        assert_eq!(rate(&[100, 50], &[220, 170], 2.0), Some(60.0));
        // The count began anew.
        assert_eq!(rate(&[100], &[3], 1.0), None);
        assert_eq!(rate(&[1], &[2], 0.0), None);
    }
    #[test]
    fn a_program_that_shows_nothing_has_none() {
        let mut f = Frames::of(std::process::id()).unwrap();
        assert!(f.alive());
        assert_eq!(f.read(), None);
        std::thread::sleep(std::time::Duration::from_millis(100));
        assert_eq!(f.read(), Some(0.0));
        assert!(Frames::of(0).is_none());
    }
    /// `FPS_PID` says of which program.
    #[test]
    #[ignore = "looks at a running game"]
    fn live() {
        let mut f = Frames::of(std::env::var("FPS_PID").unwrap().parse().unwrap()).unwrap();
        for _ in 0..6 {
            let t = Instant::now();
            println!("{:?} in {:?}", f.read(), t.elapsed());
            std::thread::sleep(std::time::Duration::from_secs(1));
        }
    }
}
