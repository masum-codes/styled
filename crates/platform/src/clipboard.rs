//! Reading and writing the clipboard. Anything a password manager marks as secret is ignored.
use crate::image::Pixels;
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::DataExchange::*;
use windows::Win32::System::Memory::*;
use windows::Win32::System::Ole::*;
use windows::Win32::UI::Shell::*;

#[derive(Clone, Debug, PartialEq)]
pub enum Clip {
    Text(String),
    Files(Vec<String>),
    Image(Pixels),
    /// A picture as a PNG file has it, with whatever is transparent in it.
    Png(Vec<u8>),
}

struct Open;
impl Open {
    fn new(owner: isize) -> Option<Open> {
        // Another program may be holding it for a moment.
        for _ in 0..8 {
            if unsafe { OpenClipboard(Some(crate::util::hwnd(owner))) }.is_ok() {
                return Some(Open);
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        None
    }
}
impl Drop for Open {
    fn drop(&mut self) {
        unsafe {
            let _ = CloseClipboard();
        }
    }
}

/// The window that last put something in.
pub fn owner() -> isize {
    unsafe { GetClipboardOwner() }.map_or(0, crate::util::id)
}
/// The program that window belongs to, if it can be told.
pub fn owner_program() -> Option<String> {
    let h = unsafe { GetClipboardOwner() }.ok()?;
    crate::util::process_path(crate::wins::pid(h))
}
/// Ask to be told, through `WM_CLIPBOARDUPDATE`, when the clipboard changes.
pub fn watch(h: isize) {
    unsafe {
        let _ = AddClipboardFormatListener(crate::util::hwnd(h));
    }
}

/// More than this is not something to keep a note of.
const LONGEST: usize = 1_000_000;
/// The name under which programs leave a picture as a PNG file.
const PNG: PCWSTR = w!("PNG");

/// Text in a block of memory that another program filled, with or without a zero at its end.
/// # Safety
/// `g` must be a live handle.
pub unsafe fn text_in(g: HGLOBAL) -> Option<String> {
    let b = unsafe { copy(g) }?;
    let t = crate::util::text(&b.as_chunks::<2>().0.iter().map(|c| u16::from_le_bytes(*c)).collect::<Vec<_>>());
    (!t.trim().is_empty() && t.len() < LONGEST).then_some(t)
}
fn bytes(format: u32) -> Option<Vec<u8>> {
    unsafe { copy(HGLOBAL(GetClipboardData(format).ok()?.0)) }
}
unsafe fn copy(g: HGLOBAL) -> Option<Vec<u8>> {
    unsafe {
        let p = GlobalLock(g) as *const u8;
        if p.is_null() {
            return None;
        }
        let v = std::slice::from_raw_parts(p, GlobalSize(g)).to_vec();
        let _ = GlobalUnlock(g);
        Some(v)
    }
}

/// What came of a look at the clipboard.
#[derive(Debug, PartialEq)]
pub enum Look {
    Got(Clip),
    /// Nothing for us: a secret, nothing that we know, or what we have seen already.
    Nothing,
    /// Another program holds it, or has not handed over yet what it promised. It may work in a moment.
    Later,
}

pub fn read(owner: isize) -> Option<Clip> {
    match read_changed(owner, &mut 0) {
        Look::Got(c) => Some(c),
        _ => None,
    }
}

/// Several notifications may refer to the same clipboard contents. Check while
/// open, before copying or decoding a potentially large bitmap. Zero is unknown.
pub fn read_changed(owner: isize, last: &mut u32) -> Look {
    unsafe {
        let Some(_open) = Open::new(owner) else { return Look::Later };
        let sequence = GetClipboardSequenceNumber();
        if sequence != 0 && sequence == *last {
            return Look::Nothing;
        }
        let look = read_open();
        if look != Look::Later {
            *last = GetClipboardSequenceNumber();
        }
        look
    }
}

/// Under these names password managers tell everybody to look away.
const SECRET: [PCWSTR; 2] = [w!("ExcludeClipboardContentFromMonitorProcessing"), w!("Clipboard Viewer Ignore")];

fn read_open() -> Look {
    unsafe {
        let has = |f: u32| IsClipboardFormatAvailable(f).is_ok();
        if SECRET.iter().any(|n| has(RegisterClipboardFormatW(*n))) {
            return Look::Nothing;
        }
        let history = RegisterClipboardFormatW(w!("CanIncludeInClipboardHistory"));
        if has(history) && bytes(history).is_some_and(|b| b.first() == Some(&0)) {
            return Look::Nothing;
        }
        // Whatever one format does not give, such as a text of nothing but spaces beside a picture, another one may.
        let mut late = false;
        let mut data = |f: u32| {
            let d = has(f).then(|| GetClipboardData(f).ok()).flatten();
            late |= d.is_none() && has(f);
            d.map(|d| d.0)
        };
        if let Some(f) = data(CF_HDROP.0 as u32).map(|d| dropped(HDROP(d))).filter(|f| !f.is_empty()) {
            return Look::Got(Clip::Files(f));
        }
        if let Some(t) = data(CF_UNICODETEXT.0 as u32).and_then(|d| text_in(HGLOBAL(d))) {
            return Look::Got(Clip::Text(t));
        }
        // The usual bitmap knows nothing of transparency.
        if let Some(b) = data(RegisterClipboardFormatW(PNG)).and_then(|d| copy(HGLOBAL(d))).filter(|b| b.starts_with(b"\x89PNG\r\n\x1a\n")) {
            return Look::Got(Clip::Png(b));
        }
        if let Some(p) = data(CF_DIB.0 as u32).and_then(|d| copy(HGLOBAL(d))).and_then(|b| dib(&b)) {
            return Look::Got(Clip::Image(p));
        }
        // Some pages leave nothing but their code.
        if let Some(t) = data(RegisterClipboardFormatW(w!("HTML Format"))).and_then(|d| copy(HGLOBAL(d))).and_then(|b| words_of(&String::from_utf8_lossy(&b))) {
            return Look::Got(Clip::Text(t));
        }
        if late { Look::Later } else { Look::Nothing }
    }
}

/// The words of a piece of a page, as programs put it on the clipboard: some lines about it, then the code.
fn words_of(html: &str) -> Option<String> {
    let code = html.split_once("<!--StartFragment-->").map_or(html, |h| h.1);
    let code = code.split_once("<!--EndFragment-->").map_or(code, |h| h.0);
    let mut rest = &code[code.find('<').filter(|_| code.starts_with("Version:")).unwrap_or(0)..];
    let mut out = String::new();
    while let Some(at) = rest.find('<') {
        out.push_str(&rest[..at]);
        rest = &rest[at..];
        let name: String = rest[1..].chars().take_while(|c| c.is_ascii_alphanumeric() || *c == '/').collect::<String>().to_ascii_lowercase();
        // What is in there is not for reading.
        let end = match name.as_str() {
            "script" => rest.find("</script"),
            "style" => rest.find("</style"),
            _ => None,
        };
        rest = &rest[end.unwrap_or(0)..];
        if matches!(name.as_str(), "br" | "br/" | "/p" | "/div" | "/li" | "/tr" | "/h1" | "/h2" | "/h3" | "/h4") {
            out.push('\n');
        }
        rest = rest.find('>').map_or("", |i| &rest[i + 1..]);
    }
    out.push_str(rest);
    for (from, to) in [("&nbsp;", " "), ("&lt;", "<"), ("&gt;", ">"), ("&quot;", "\""), ("&#39;", "'"), ("&amp;", "&")] {
        out = out.replace(from, to);
    }
    let t = out.trim();
    (!t.is_empty() && t.len() < LONGEST).then(|| t.to_string())
}

/// Something that Windows keeps in its own history.
#[derive(Debug)]
pub struct Past {
    /// When it was copied, in the time of Windows: 100 ns since 1601, UTC.
    pub time: i64,
    pub clip: Clip,
}
impl Past {
    /// In seconds since 1970.
    pub fn at(&self) -> i64 {
        self.time / 10_000_000 - 11_644_473_600
    }
}
/// What the history of Windows holds that is newer than `after` and not in `seen`, the oldest first. The thread must be
/// an apartment of its own. `None` when Windows does not tell, or keeps none.
pub fn history(after: i64, seen: &mut std::collections::HashSet<String>) -> Option<Vec<Past>> {
    use windows::ApplicationModel::DataTransfer::*;
    if !Clipboard::IsHistoryEnabled().ok()? {
        return None;
    }
    let r = Clipboard::GetHistoryItemsAsync().ok()?.join().ok()?;
    if r.Status().ok()? != ClipboardHistoryItemsResultStatus::Success {
        return None;
    }
    let mut v = vec![];
    for i in r.Items().ok()? {
        let (Ok(id), Ok(t)) = (i.Id(), i.Timestamp()) else { continue };
        if t.UniversalTime <= after || !seen.insert(id.to_string()) {
            continue;
        }
        if let Some(clip) = i.Content().ok().and_then(|c| kept(&c)) {
            v.push(Past { time: t.UniversalTime, clip });
        }
    }
    v.sort_by_key(|p| p.time);
    Some(v)
}
fn kept(c: &windows::ApplicationModel::DataTransfer::DataPackageView) -> Option<Clip> {
    use windows::ApplicationModel::DataTransfer::StandardDataFormats as Of;
    use windows::Storage::Streams::{Buffer, InputStreamOptions};
    use windows::Win32::System::WinRT::IBufferByteAccess;
    if SECRET.iter().any(|n| c.Contains(&HSTRING::from(unsafe { n.to_string() }.unwrap_or_default())).unwrap_or(false)) {
        return None;
    }
    let has = |f: Result<HSTRING>| f.and_then(|f| c.Contains(&f)).unwrap_or(false);
    let good = |t: String| (!t.trim().is_empty() && t.len() < LONGEST).then_some(Clip::Text(t));
    if has(Of::Text()) {
        if let Some(t) = c.GetTextAsync().and_then(|t| t.join()).ok().and_then(|t| good(t.to_string())) {
            return Some(t);
        }
    }
    if has(Of::Bitmap()) {
        let s = c.GetBitmapAsync().ok()?.join().ok()?.OpenReadAsync().ok()?.join().ok()?;
        let n = s.Size().ok().filter(|n| *n > 0 && *n < 200_000_000)? as u32;
        let b = s.ReadAsync(&Buffer::Create(n).ok()?, n, InputStreamOptions::None).ok()?.join().ok()?;
        let b = unsafe { std::slice::from_raw_parts(b.cast::<IBufferByteAccess>().ok()?.Buffer().ok()?, b.Length().ok()? as usize) }.to_vec();
        return if b.starts_with(b"\x89PNG\r\n\x1a\n") { Some(Clip::Png(b)) } else { crate::image::decode(&b, 0).ok().map(Clip::Image) };
    }
    if has(Of::Html()) {
        return words_of(&c.GetHtmlFormatAsync().ok()?.join().ok()?.to_string()).map(Clip::Text);
    }
    None
}

/// Paths carried by a drag or a file copy.
pub fn dropped(d: HDROP) -> Vec<String> {
    unsafe {
        (0..DragQueryFileW(d, u32::MAX, None).min(500))
            .map(|i| {
                let mut b = vec![0u16; DragQueryFileW(d, i, None) as usize + 1];
                DragQueryFileW(d, i, Some(&mut b));
                crate::util::text(&b)
            })
            .collect()
    }
}

/// A device-independent bitmap. GDI converts every variant for us.
fn dib(b: &[u8]) -> Option<Pixels> {
    unsafe {
        if b.len() < size_of::<BITMAPINFOHEADER>() {
            return None;
        }
        let h = std::ptr::read_unaligned(b.as_ptr() as *const BITMAPINFOHEADER);
        let (w, rows) = (h.biWidth, h.biHeight.unsigned_abs());
        if h.biSize < 40 || w <= 0 || rows == 0 || w > 20_000 || rows > 20_000 || !matches!(h.biBitCount, 8 | 16 | 24 | 32) {
            return None;
        }
        let colors = if h.biBitCount <= 8 {
            if h.biClrUsed > 0 {
                h.biClrUsed.min(256)
            } else {
                1 << h.biBitCount
            }
        } else {
            h.biClrUsed.min(256)
        };
        let masks = if h.biCompression == BI_BITFIELDS.0 && h.biSize == 40 { 12 } else { 0 };
        let start = h.biSize as usize + masks + colors as usize * 4;
        let stride = (w as usize * h.biBitCount as usize).div_ceil(32) * 4;
        if b.len() < start + stride * rows as usize {
            return None;
        }
        let dc = GetDC(None);
        let bmp = CreateDIBitmap(dc, Some(&h), CBM_INIT as u32, Some(b.as_ptr().add(start) as _), Some(b.as_ptr() as *const BITMAPINFO), DIB_RGB_COLORS);
        ReleaseDC(None, dc);
        let mut p = crate::image::from_hbitmap(bmp)?;
        let _ = DeleteObject(bmp.into());
        p.bgra.as_chunks_mut::<4>().0.iter_mut().for_each(|q| q[3] = 255);
        Some(p)
    }
}

/// The picture on white paper, from the bottom row up.
fn as_dib(p: &Pixels) -> Vec<u8> {
    let h = BITMAPINFOHEADER { biSize: 40, biWidth: p.w as i32, biHeight: p.h as i32, biPlanes: 1, biBitCount: 32, ..Default::default() };
    let mut b = Vec::with_capacity(40 + p.bgra.len());
    b.extend_from_slice(unsafe { std::slice::from_raw_parts(&h as *const _ as *const u8, 40) });
    for row in p.bgra.chunks_exact(p.w as usize * 4).rev() {
        b.extend(row.as_chunks::<4>().0.iter().flat_map(|q| {
            let rest = 255 - q[3];
            [q[0].saturating_add(rest), q[1].saturating_add(rest), q[2].saturating_add(rest), 255]
        }));
    }
    b
}
fn put(format: u32, data: &[u8]) -> bool {
    unsafe {
        let Ok(g) = GlobalAlloc(GMEM_MOVEABLE, data.len()) else { return false };
        let p = GlobalLock(g) as *mut u8;
        if p.is_null() {
            return false;
        }
        std::ptr::copy_nonoverlapping(data.as_ptr(), p, data.len());
        let _ = GlobalUnlock(g);
        SetClipboardData(format, Some(HANDLE(g.0))).is_ok()
    }
}
/// Empty it, along with the history that Windows keeps. What is pinned there stays. Windows only listens to
/// the program in front, so this belongs to a click. Returns whether all of it is gone.
pub fn clear(owner: isize) -> bool {
    use windows::ApplicationModel::DataTransfer::Clipboard;
    let history = !Clipboard::IsHistoryEnabled().unwrap_or(false) || Clipboard::ClearHistory().unwrap_or(false);
    let now = Open::new(owner).is_some_and(|_open| unsafe { EmptyClipboard() }.is_ok());
    history && now
}
pub fn write(owner: isize, c: &Clip) -> bool {
    unsafe {
        let Some(_open) = Open::new(owner) else { return false };
        let _ = EmptyClipboard();
        match c {
            Clip::Text(t) => put(CF_UNICODETEXT.0 as u32, &t.encode_utf16().chain([0]).flat_map(u16::to_le_bytes).collect::<Vec<_>>()),
            Clip::Files(f) => {
                // DROPFILES: offset 20, unicode names, a double zero at the end.
                let mut b = vec![0u8; 20];
                b[0] = 20;
                b[16] = 1;
                b.extend(f.iter().flat_map(|f| f.encode_utf16().chain([0])).chain([0]).flat_map(u16::to_le_bytes));
                put(CF_HDROP.0 as u32, &b)
            }
            Clip::Image(p) => put(CF_DIB.0 as u32, &as_dib(p)),
            // Both, because half of all programs know only one of them.
            Clip::Png(b) => {
                let plain = crate::image::decode(b, 0).is_ok_and(|p| put(CF_DIB.0 as u32, &as_dib(&p)));
                put(RegisterClipboardFormatW(PNG), b) || plain
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_piece_of_a_page_has_words() {
        let of = |s: &str| words_of(s).unwrap_or_default();
        let page = "Version:0.9\r\nStartHTML:0000000105\r\n<html><style>p > a {}</style><body><!--StartFragment--><p>Bread &amp; <b>butter</b></p><br/>&lt;now&gt;<!--EndFragment--></body></html>";
        assert_eq!(of(page), "Bread & butter\n\n<now>");
        assert_eq!(of("Version:0.9\r\n<html><style>p > a {}</style>one<script>if (a < b) {}</script> two</html>"), "one two");
        assert_eq!((of("Version:0.9\r\n<p> </p>"), of("a < b")), (String::new(), "a".to_string()));
    }
    #[test]
    fn the_time_of_windows() {
        assert_eq!(Past { time: 116_444_736_000_000_000 + 15_000_000, clip: Clip::Text(String::new()) }.at(), 1);
    }
    #[test]
    fn transparent_pictures_lie_on_white() {
        // Clear, half red (premultiplied), solid blue, above a row of black.
        let top = [[0, 0, 0, 0], [0, 0, 128, 128], [255, 0, 0, 255]];
        let p = Pixels { w: 3, h: 2, bgra: top.into_iter().chain([[0, 0, 0, 255]; 3]).flatten().collect() };
        let back = dib(&as_dib(&p)).unwrap();
        let want = [[255, 255, 255, 255], [127, 127, 255, 255], [255, 0, 0, 255]];
        assert_eq!((back.w, back.h), (3, 2));
        assert_eq!(back.bgra, want.into_iter().chain([[0, 0, 0, 255]; 3]).flatten().collect::<Vec<u8>>());
    }
}
