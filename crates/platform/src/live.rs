//! The microphone, sent piece by piece to the live translation of Gemini while somebody speaks. Nothing is kept: neither
//! the sound nor the words are written anywhere.
use crate::util::thread;
use styled_core::live::*;
use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::SeqCst};
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::sync::Arc;
use std::time::{Duration, Instant};
use windows::core::{w, HSTRING};
use windows::Win32::Media::Audio::*;
use windows::Win32::Media::MMSYSERR_NOERROR;
use windows::Win32::Networking::WinHttp::*;

type Post = Arc<dyn Fn(Told) + Send + Sync>;

/// It listens for as long as this is there.
pub struct Live {
    /// The microphone is to be closed; what was said until then is still translated.
    done: Arc<AtomicBool>,
    /// Nobody wants to know any more.
    gone: Arc<AtomicBool>,
}
impl Live {
    pub fn start(key: String, language: String, post: impl Fn(Told) + Send + Sync + 'static) -> Live {
        let l = Live { done: Default::default(), gone: Default::default() };
        let (done, gone) = (l.done.clone(), l.gone.clone());
        let post: Post = Arc::new(move |t| {
            if !gone.load(SeqCst) {
                post(t)
            }
        });
        let gone = l.gone.clone();
        thread("live", move || {
            let (to, sound) = channel();
            // It listens at once. What is said before there is a connection waits for it.
            let (d, p) = (done.clone(), post.clone());
            let ear = std::thread::spawn(move || record(&d, &to, &p));
            let mut end = talk(&key, &language, sound, &gone, &post);
            done.store(true, SeqCst);
            if let Ok(Err(t)) = ear.join() {
                end = Some(t);
            }
            post(Told::Over(end));
        });
        l
    }
    pub fn finish(&self) {
        self.done.store(true, SeqCst);
    }
}
impl Drop for Live {
    fn drop(&mut self) {
        self.gone.store(true, SeqCst);
        self.done.store(true, SeqCst);
    }
}

// The microphone.

const HEAD: u32 = size_of::<WAVEHDR>() as u32;
const PIECES: usize = 12;
/// Windows has finished with this piece. It says so from elsewhere, so it is looked at anew each time.
fn over(h: &WAVEHDR) -> bool {
    std::sync::atomic::fence(SeqCst);
    unsafe { (&raw const h.dwFlags).read_unaligned() & WHDR_DONE != 0 }
}
/// 0–1, as it is heard and not as it is measured.
fn level(v: &[i16]) -> f32 {
    let r = (v.iter().map(|x| (*x as f32 / 32768.0).powi(2)).sum::<f32>() / v.len().max(1) as f32).sqrt();
    ((20.0 * r.max(1e-6).log10() + 52.0) / 40.0).clamp(0.0, 1.0)
}
fn record(done: &AtomicBool, to: &Sender<Vec<i16>>, post: &Post) -> Result<(), Trouble> {
    let form = WAVEFORMATEX { wFormatTag: WAVE_FORMAT_PCM as u16, nChannels: 1, nSamplesPerSec: RATE as u32, nAvgBytesPerSec: RATE as u32 * 2, nBlockAlign: 2, wBitsPerSample: 16, cbSize: 0 };
    let mut h = HWAVEIN::default();
    if unsafe { waveInOpen(Some(&mut h), WAVE_MAPPER, &form, None, None, CALLBACK_NULL) } != MMSYSERR_NOERROR {
        return Err(Trouble::NoMicrophone);
    }
    let mut all: Vec<Box<(WAVEHDR, Vec<i16>)>> = (0..PIECES)
        .map(|_| {
            let mut b = Box::new((WAVEHDR::default(), vec![0i16; PIECE]));
            b.0.lpData = windows::core::PSTR(b.1.as_mut_ptr() as _);
            b.0.dwBufferLength = b.1.len() as u32 * 2;
            unsafe {
                waveInPrepareHeader(h, &mut b.0, HEAD);
                waveInAddBuffer(h, &mut b.0, HEAD);
            }
            b
        })
        .collect();
    unsafe { waveInStart(h) };
    let (mut most, mut heard, mut n) = (0i16, 0usize, 0);
    let mut last = Instant::now();
    let mut end = Ok(());
    while !done.load(SeqCst) {
        let b = &mut all[n];
        if !over(&b.0) {
            // It was unplugged.
            if last.elapsed() > Duration::from_secs(3) {
                end = Err(Trouble::NoMicrophone);
                break;
            }
            std::thread::sleep(Duration::from_millis(10));
            continue;
        }
        last = Instant::now();
        n = (n + 1) % PIECES;
        most = b.1.iter().fold(most, |m, x| m.max(x.saturating_abs()));
        heard += PIECE;
        if most < 2 && heard > RATE * 3 {
            end = Err(Trouble::Silent);
            break;
        }
        for v in b.1.chunks(PIECE / 2) {
            post(Told::Level(level(v)));
        }
        if to.send(b.1.clone()).is_err() {
            break;
        }
        unsafe { waveInAddBuffer(h, &mut b.0, HEAD) };
    }
    unsafe {
        waveInReset(h);
        for b in &mut all {
            waveInUnprepareHeader(h, &mut b.0, HEAD);
        }
        waveInClose(h);
    }
    end
}

// The connection.

struct Handle(*mut c_void);
unsafe impl Send for Handle {}
unsafe impl Sync for Handle {}
impl Handle {
    fn new(p: *mut c_void) -> Option<Handle> {
        (!p.is_null()).then_some(Handle(p))
    }
}
impl Drop for Handle {
    fn drop(&mut self) {
        unsafe {
            let _ = WinHttpCloseHandle(self.0);
        }
    }
}
/// The socket, and what has to outlive it.
struct Socket {
    ws: Handle,
    _c: Handle,
    _s: Handle,
}
fn connect(key: &str) -> Result<Socket, Trouble> {
    let no = || Trouble::NoNetwork;
    unsafe {
        let agent = HSTRING::from(concat!("Styled/", env!("CARGO_PKG_VERSION")));
        let s = Handle::new(WinHttpOpen(&agent, WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, None, None, 0)).ok_or_else(no)?;
        WinHttpSetTimeouts(s.0, 5000, 5000, 10_000, 10_000).map_err(|_| no())?;
        let c = Handle::new(WinHttpConnect(s.0, &HSTRING::from(HOST), 443, 0)).ok_or_else(no)?;
        let path = HSTRING::from(format!("{PATH}?key={}", styled_core::search::encode(key)));
        let r = Handle::new(WinHttpOpenRequest(c.0, w!("GET"), &path, None, None, std::ptr::null(), WINHTTP_FLAG_SECURE)).ok_or_else(no)?;
        WinHttpSetOption(Some(r.0), WINHTTP_OPTION_UPGRADE_TO_WEB_SOCKET, None).map_err(|_| no())?;
        WinHttpSendRequest(r.0, None, None, 0, 0, 0).map_err(|_| no())?;
        WinHttpReceiveResponse(r.0, std::ptr::null_mut()).map_err(|_| no())?;
        let (mut code, mut n) = (0u32, 4u32);
        let _ = WinHttpQueryHeaders(r.0, WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER, None, Some(&mut code as *mut _ as _), &mut n, std::ptr::null_mut());
        if code != 101 {
            return Err(why(code, &format!("HTTP {code}")));
        }
        let ws = Handle::new(WinHttpWebSocketCompleteUpgrade(r.0, None)).ok_or_else(no)?;
        // Nobody has to speak all the time.
        let _ = WinHttpSetOption(Some(ws.0), WINHTTP_OPTION_RECEIVE_TIMEOUT, Some(&0u32.to_le_bytes()));
        Ok(Socket { ws, _c: c, _s: s })
    }
}
impl Socket {
    fn send(&self, t: &str) -> bool {
        unsafe { WinHttpWebSocketSend(self.ws.0, WINHTTP_WEB_SOCKET_UTF8_MESSAGE_BUFFER_TYPE, Some(t.as_bytes())) == 0 }
    }
    /// The next whole message, or why there is none any more.
    fn next(&self) -> Result<String, Trouble> {
        const MOST: usize = 8 << 20;
        let mut all: Vec<u8> = vec![];
        let mut b = vec![0u8; 1 << 16];
        loop {
            let (mut n, mut kind) = (0u32, WINHTTP_WEB_SOCKET_BUFFER_TYPE::default());
            if unsafe { WinHttpWebSocketReceive(self.ws.0, b.as_mut_ptr() as _, b.len() as u32, &mut n, &mut kind) } != 0 || all.len() > MOST {
                return Err(Trouble::NoNetwork);
            }
            if kind == WINHTTP_WEB_SOCKET_CLOSE_BUFFER_TYPE {
                let (mut code, mut r, mut n) = (0u16, [0u8; 123], 0u32);
                unsafe { WinHttpWebSocketQueryCloseStatus(self.ws.0, &mut code, Some(r.as_mut_ptr() as _), r.len() as u32, &mut n) };
                return Err(why(code as u32, &String::from_utf8_lossy(&r[..(n as usize).min(123)])));
            }
            all.extend_from_slice(&b[..n as usize]);
            if kind == WINHTTP_WEB_SOCKET_UTF8_MESSAGE_BUFFER_TYPE || kind == WINHTTP_WEB_SOCKET_BINARY_MESSAGE_BUFFER_TYPE {
                return Ok(String::from_utf8_lossy(&all).into_owned());
            }
        }
    }
}

/// Send what the microphone hears until it is closed, then wait for the last words. Nothing comes back when all is well.
fn talk(key: &str, language: &str, sound: Receiver<Vec<i16>>, gone: &AtomicBool, post: &Post) -> Option<Trouble> {
    let s = match connect(key) {
        Ok(s) => Arc::new(s),
        Err(t) => return Some(t),
    };
    if !s.send(&setup(language)) {
        return Some(Trouble::NoNetwork);
    }
    let began = Instant::now();
    // When something came last, in milliseconds since then, and whether it has said all.
    let (last, all) = (Arc::new(AtomicU64::new(0)), Arc::new(AtomicBool::new(false)));
    let (tx, news) = channel::<Result<(), Trouble>>();
    let (from, p, l, a) = (s.clone(), post.clone(), last.clone(), all.clone());
    let hear = std::thread::spawn(move || {
        loop {
            let m = match from.next() {
                Ok(m) => m,
                Err(t) => return drop(tx.send(Err(t))),
            };
            for t in read(&m) {
                match t {
                    Told::Over(t) => return drop(tx.send(Err(t.unwrap_or(Trouble::Long)))),
                    Told::Ready => {
                        let _ = tx.send(Ok(()));
                    }
                    Told::Turn => a.store(true, SeqCst),
                    _ => {
                        l.store(began.elapsed().as_millis() as u64, SeqCst);
                        a.store(false, SeqCst);
                    }
                }
                p(t);
            }
        }
    });
    let mut end = match news.recv_timeout(Duration::from_secs(12)) {
        Ok(Ok(())) => None,
        Ok(Err(t)) => Some(t),
        Err(_) => Some(Trouble::NoNetwork),
    };
    while end.is_none() && !gone.load(SeqCst) {
        if let Ok(Err(t)) = news.try_recv() {
            end = Some(t);
            break;
        }
        match sound.recv_timeout(Duration::from_millis(200)) {
            Ok(v) if !s.send(&audio(&v)) => {
                // Why, it may have said itself.
                end = news.recv_timeout(Duration::from_secs(1)).ok().and_then(Result::err).or(Some(Trouble::NoNetwork));
            }
            Ok(_) | Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => {
                // The microphone is closed. A little silence makes clear that the sentence is over.
                all.store(false, SeqCst);
                let quiet = audio(&[0; PIECE]);
                let _ = (0..8).all(|_| s.send(&quiet)) && s.send(END);
                let closed = Instant::now();
                loop {
                    let idle = began.elapsed().saturating_sub(Duration::from_millis(last.load(SeqCst)));
                    let since = closed.elapsed();
                    let said = all.load(SeqCst) && since > Duration::from_millis(400);
                    if gone.load(SeqCst) || said || since > Duration::from_millis(2500) && idle > Duration::from_millis(1500) || since > Duration::from_secs(8) {
                        break;
                    }
                    // It may hang up now, for there is nothing left to do.
                    if matches!(news.recv_timeout(Duration::from_millis(50)), Ok(Err(_)) | Err(RecvTimeoutError::Disconnected)) {
                        break;
                    }
                }
                break;
            }
        }
    }
    unsafe { WinHttpWebSocketShutdown(s.ws.0, 1000, None, 0) };
    // It answers that, and then there is nothing more to hear. If it does not, the wait is ended from here.
    let since = Instant::now();
    while !hear.is_finished() && since.elapsed() < Duration::from_secs(1) {
        std::thread::sleep(Duration::from_millis(10));
    }
    if !hear.is_finished() {
        unsafe { WinHttpWebSocketClose(s.ws.0, 1000, None, 0) };
    }
    let _ = hear.join();
    end
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn loudness_is_between_nothing_and_all() {
        assert_eq!((level(&[0; 100]), level(&[])), (0.0, 0.0));
        assert!(level(&[300; 100]) < level(&[6000; 100]) && level(&[i16::MAX; 100]) == 1.0);
    }
    /// Opens the microphone for a moment. Only how much came is looked at.
    #[test]
    #[ignore]
    fn the_microphone_gives_pieces() {
        let done = Arc::new(AtomicBool::new(false));
        let (to, sound) = channel();
        let d = done.clone();
        let t = std::thread::spawn(move || record(&d, &to, &(Arc::new(|_| {}) as Post)));
        std::thread::sleep(Duration::from_millis(1500));
        done.store(true, SeqCst);
        assert_eq!(t.join().unwrap(), Ok(()));
        let v: Vec<Vec<i16>> = sound.iter().collect();
        eprintln!("{} pieces, loudest {} of 32767", v.len(), v.iter().flatten().map(|x| x.saturating_abs()).max().unwrap_or(0));
        assert!((10..=16).contains(&v.len()) && v.iter().all(|p| p.len() == PIECE));
    }
    /// Asks the real service with a key that is none. No sound is sent, for it refuses before.
    #[test]
    #[ignore]
    fn a_wrong_key_is_told() {
        let (_to, sound) = channel();
        let post: Post = Arc::new(|t| eprintln!("{t:?}"));
        assert_eq!(talk("practice-key-that-is-none", "bn", sound, &AtomicBool::new(false), &post), Some(Trouble::Key));
    }
}
