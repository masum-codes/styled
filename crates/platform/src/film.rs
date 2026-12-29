//! Pictures, GIFs and videos of the user as a wallpaper: what a file is, how it looks while it stands still, and moving it.
use crate::image::{self, Pixels};
use std::path::Path;
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Foundation::{Size, TimeSpan};
use windows::Media::Core::MediaSource;
use windows::Media::Editing::{MediaClip, MediaComposition, VideoFramePrecision};
use windows::Media::Playback::*;
use windows::Storage::StorageFile;
use windows::Storage::Streams::DataReader;
use windows::Win32::Foundation::{E_FAIL, GENERIC_READ};
use windows::Win32::Graphics::Imaging::*;
use windows::UI::Composition::{Compositor, ICompositionSurface};

pub const PICTURES: [&str; 9] = ["png", "jpg", "jpeg", "bmp", "webp", "tif", "tiff", "heic", "avif"];
pub const FILMS: [&str; 8] = ["mp4", "m4v", "mov", "mkv", "webm", "avi", "wmv", "mpg"];

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    Picture,
    Gif,
    Film,
}
/// By its ending; `None` is nothing that could be a wallpaper.
pub fn kind(path: &str) -> Option<Kind> {
    let e = Path::new(path).extension()?.to_string_lossy().to_lowercase();
    match e.as_str() {
        "gif" => Some(Kind::Gif),
        e if PICTURES.contains(&e) => Some(Kind::Picture),
        e if FILMS.contains(&e) => Some(Kind::Film),
        _ => None,
    }
}

fn opened(path: &str) -> Result<StorageFile> {
    StorageFile::GetFileFromPathAsync(&HSTRING::from(path))?.join()
}
/// A picture from near the beginning, for the very first one is often black.
fn from_film(path: &str) -> Result<Vec<u8>> {
    let clip = MediaClip::CreateFromFileAsync(&opened(path)?)?.join()?;
    let high = clip.GetVideoEncodingProperties()?.Height()?.clamp(1, 2160) as i32;
    let at = TimeSpan { Duration: (clip.OriginalDuration()?.Duration / 4).clamp(0, 10_000_000) };
    let all = MediaComposition::new()?;
    all.Clips()?.Append(&clip)?;
    // Without a width it keeps its shape.
    let s = all.GetThumbnailAsync(at, 0, high, VideoFramePrecision::NearestFrame)?.join()?;
    let n = s.Size()?;
    if n == 0 || n > 128 << 20 {
        return Err(E_FAIL.into());
    }
    let r = DataReader::CreateDataReader(&s.GetInputStreamAt(0)?)?;
    r.LoadAsync(n as u32)?.join()?;
    let mut b = vec![0; n as usize];
    r.ReadBytes(&mut b)?;
    Ok(b)
}
/// How it looks when it does not move, filling `w`×`h`. Fails if Windows cannot show the file. Not for a thread with windows.
pub fn still(path: &str, w: u32, h: u32) -> Result<Pixels> {
    match kind(path).ok_or(Error::from(E_FAIL))? {
        Kind::Film => image::cover_of(&from_film(path)?, w, h),
        _ => image::cover(path, w, h),
    }
}

/// A video that begins again when it is over, without its sound.
pub struct Film {
    player: MediaPlayer,
    item: MediaPlaybackItem,
    ready: bool,
    plays: bool,
}
impl Film {
    pub fn new(path: &str) -> Result<Film> {
        let player = MediaPlayer::new()?;
        // It is no music: neither the keys for music nor our own island are to take it for that.
        player.CommandManager()?.SetIsEnabled(false)?;
        player.SetIsMuted(true)?;
        player.SetIsLoopingEnabled(true)?;
        let item = MediaPlaybackItem::Create(&MediaSource::CreateFromUri(&windows::Foundation::Uri::CreateUri(&HSTRING::from(address(path)))?)?)?;
        player.SetSource(&item)?;
        Ok(Film { player, item, ready: false, plays: false })
    }
    pub fn surface(&self, on: &Compositor) -> Result<ICompositionSurface> {
        self.player.GetSurface(on)?.CompositionSurface()
    }
    pub fn play(&mut self, on: bool) {
        if self.plays != on {
            self.plays = on;
            let _ = if on { self.player.Play() } else { self.player.Pause() };
        }
    }
    /// To be asked now and then: once it is open it gets as many pixels as `w`×`h` needs, and its sound is left out.
    pub fn look(&mut self, w: f32, h: f32) {
        let Some((a, b)) = (!self.ready).then(|| self.size()).flatten() else { return };
        self.ready = true;
        let k = (w / a).max(h / b).min(1.0);
        let _ = self.player.SetSurfaceSize(Size { Width: (a * k).ceil(), Height: (b * k).ceil() });
        let _ = self.item.AudioTracks().and_then(|t| t.SetSelectedIndex(-1));
    }
    fn size(&self) -> Option<(f32, f32)> {
        let s = self.player.PlaybackSession().ok()?;
        let (w, h) = (s.NaturalVideoWidth().ok()?, s.NaturalVideoHeight().ok()?);
        (w > 0 && h > 0).then_some((w as f32, h as f32))
    }
    /// Where it is, in seconds.
    pub fn at(&self) -> f32 {
        self.player.PlaybackSession().and_then(|s| s.Position()).map_or(0.0, |p| p.Duration as f32 / 1e7)
    }
}
impl Drop for Film {
    fn drop(&mut self) {
        let _ = self.player.Pause();
        let _ = self.player.Close();
    }
}
/// The path as the address of a file.
fn address(path: &str) -> String {
    let mut s = String::from(if path.starts_with(r"\\") { "file:" } else { "file:///" });
    for b in path.bytes() {
        match b {
            b'\\' => s.push('/'),
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'/' | b':' | b'-' | b'_' | b'.' | b'~' => s.push(b as char),
            _ => s += &format!("%{b:02X}"),
        }
    }
    s
}

/// The pictures of a GIF one after the other. Each says only what is different from the one before.
pub struct Gif {
    wic: IWICImagingFactory,
    all: IWICBitmapDecoder,
    count: u32,
    next: u32,
    pub now: Pixels,
    /// What has to be done before the next one: clear this part, or go back to that picture.
    after: After,
    due: Instant,
}
enum After {
    Nothing,
    Clear(i32, i32, u32, u32),
    Back(Vec<u8>),
}
fn number(q: &IWICMetadataQueryReader, name: PCWSTR) -> Option<u32> {
    use windows::Win32::System::Variant::*;
    unsafe {
        let mut v = Default::default();
        q.GetMetadataByName(name, &mut v).ok()?;
        let v = &v.Anonymous.Anonymous;
        match v.vt {
            VT_UI1 => Some(v.Anonymous.bVal as u32),
            VT_UI2 => Some(v.Anonymous.uiVal as u32),
            _ => None,
        }
    }
}
impl Gif {
    /// `None` too if there is only one picture in it.
    pub fn new(path: &str) -> Option<Gif> {
        unsafe {
            let wic = image::wic().ok()?;
            let all = wic.CreateDecoderFromFilename(&HSTRING::from(path), None, GENERIC_READ, WICDecodeMetadataCacheOnDemand).ok()?;
            let count = all.GetFrameCount().ok().filter(|n| *n > 1)?;
            let q = all.GetMetadataQueryReader().ok()?;
            let (w, h) = (number(&q, w!("/logscrdesc/Width"))?, number(&q, w!("/logscrdesc/Height"))?);
            if w == 0 || h == 0 {
                return None;
            }
            let now = Pixels { w, h, bgra: vec![0; w as usize * h as usize * 4] };
            let mut g = Gif { wic, all, count, next: 0, now, after: After::Nothing, due: Instant::now() };
            g.advance().ok()?;
            Some(g)
        }
    }
    fn advance(&mut self) -> Result<Duration> {
        unsafe {
            if self.next == 0 {
                self.now.bgra.fill(0);
                self.after = After::Nothing;
            }
            let (cw, ch) = (self.now.w as i32, self.now.h as i32);
            match std::mem::replace(&mut self.after, After::Nothing) {
                After::Nothing => {}
                After::Back(p) => self.now.bgra = p,
                After::Clear(x, y, w, h) => {
                    for r in y.max(0)..(y + h as i32).min(ch) {
                        let (a, b) = (x.clamp(0, cw), (x + w as i32).clamp(0, cw));
                        self.now.bgra[((r * cw + a) * 4) as usize..((r * cw + b) * 4) as usize].fill(0);
                    }
                }
            }
            let f = self.all.GetFrame(self.next)?;
            let q = f.GetMetadataQueryReader()?;
            let n = |name| number(&q, name).unwrap_or(0);
            let (x, y) = (n(w!("/imgdesc/Left")) as i32, n(w!("/imgdesc/Top")) as i32);
            let p = image::copy_out(&self.wic, &f.cast()?, 0)?;
            self.after = match n(w!("/grctlext/Disposal")) {
                2 => After::Clear(x, y, p.w, p.h),
                3 => After::Back(self.now.bgra.clone()),
                _ => After::Nothing,
            };
            for r in 0..p.h as i32 {
                for c in 0..p.w as i32 {
                    let (tx, ty) = (x + c, y + r);
                    if tx < cw && ty < ch {
                        let (from, to) = (((r * p.w as i32 + c) * 4) as usize, ((ty * cw + tx) * 4) as usize);
                        // A dot is there or it is not.
                        if p.bgra[from + 3] > 0 {
                            self.now.bgra[to..to + 4].copy_from_slice(&p.bgra[from..from + 4]);
                        }
                    }
                }
            }
            self.next = (self.next + 1) % self.count;
            // As browsers do it: one that says nothing sensible gets a tenth of a second.
            let wait = match n(w!("/grctlext/Delay")) {
                0 | 1 => 10,
                d => d,
            };
            let wait = Duration::from_millis(wait as u64 * 10);
            self.due = Instant::now() + wait;
            Ok(wait)
        }
    }
    /// Go on if it is time. Says whether it looks different now.
    pub fn step(&mut self) -> bool {
        Instant::now() >= self.due && self.advance().is_ok()
    }
    pub fn wait(&self) -> Duration {
        self.due.saturating_duration_since(Instant::now())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn what_can_be_a_wallpaper() {
        assert_eq!([r"C:\a\Sea.MP4", "a.gif", "b.JPEG", "c.txt", "none"].map(kind), [Some(Kind::Film), Some(Kind::Gif), Some(Kind::Picture), None, None]);
    }
    /// With a folder of files in `STYLED_FILES`: which of them can be shown.
    #[test]
    #[ignore]
    fn what_windows_can_show() {
        let _ = unsafe { windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED) };
        let Some(d) = std::env::var_os("STYLED_FILES") else { return };
        for f in std::fs::read_dir(d).unwrap().flatten().map(|f| f.path()).filter(|f| kind(&f.to_string_lossy()).is_some()) {
            let since = Instant::now();
            let r = still(&f.to_string_lossy(), 640, 360).map(|p| (p.w, p.h, p.bgra.iter().step_by(97).map(|b| *b as u64).sum::<u64>() * 97 / p.bgra.len() as u64));
            println!("{:?}: {r:?} in {:?}", f.file_name().unwrap(), since.elapsed());
        }
    }
    #[test]
    fn any_name_of_a_file_is_an_address() {
        assert_eq!(address(r"C:\My #1\50% é.mp4"), "file:///C:/My%20%231/50%25%20%C3%A9.mp4");
        assert_eq!(address(r"\\nas\v\a.mkv"), "file://nas/v/a.mkv");
    }
}
