//! Fetching documents, and new versions of the program.
use std::ffi::c_void;
use windows::core::*;
use windows::Win32::Foundation::E_INVALIDARG;
use windows::Win32::Networking::WinHttp::*;

struct Handle(*mut c_void);
impl Handle {
    fn new(p: *mut c_void) -> Result<Handle> {
        if p.is_null() {
            Err(Error::from_thread())
        } else {
            Ok(Handle(p))
        }
    }
}
impl Drop for Handle {
    fn drop(&mut self) {
        unsafe {
            let _ = WinHttpCloseHandle(self.0);
        }
    }
}

const LIMIT: usize = 8 << 20;

pub fn get(url: &str) -> Result<String> {
    fetch(url, LIMIT, |_| {}).map(|b| String::from_utf8_lossy(&b).into_owned())
}
/// The server has answered that there is no such thing.
pub fn missing(e: &Error) -> bool {
    e.code() == status(404)
}
/// What the server answered instead of a document, such as 401; 0 when there was no answer.
pub fn answer(e: &Error) -> u32 {
    let c = e.code().0 as u32;
    if c >> 16 == 0x8019 { c & 0xffff } else { 0 }
}
fn status(code: u32) -> HRESULT {
    HRESULT(0x8019_0000u32 as i32 | code as i32)
}

/// An answer that has begun.
struct Call {
    code: u32,
    r: Handle,
    // They have to outlive it.
    _c: Handle,
    _s: Handle,
}
impl Call {
    fn begin(post: bool, url: &str, headers: &str, body: &[u8], patience: i32) -> Result<Call> {
        // Windows takes a length of nothing for "look for the end yourself".
        if url.is_empty() {
            return Err(E_INVALIDARG.into());
        }
        unsafe {
            let wide: Vec<u16> = url.encode_utf16().collect();
            let mut u = URL_COMPONENTS { dwStructSize: size_of::<URL_COMPONENTS>() as u32, dwHostNameLength: u32::MAX, dwUrlPathLength: u32::MAX, ..Default::default() };
            WinHttpCrackUrl(&wide, 0, &mut u)?;
            // Nothing the shell fetches has a reason to travel unencrypted.
            if u.nScheme != WINHTTP_INTERNET_SCHEME_HTTPS {
                return Err(E_INVALIDARG.into());
            }
            let host = HSTRING::from_wide(std::slice::from_raw_parts(u.lpszHostName.0, u.dwHostNameLength as usize));
            let path = HSTRING::from_wide(std::slice::from_raw_parts(u.lpszUrlPath.0, wide.as_ptr_range().end.offset_from(u.lpszUrlPath.0) as usize));
            let agent = HSTRING::from(concat!("Styled/", env!("CARGO_PKG_VERSION")));
            let s = Handle::new(WinHttpOpen(&agent, WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, None, None, 0))?;
            WinHttpSetTimeouts(s.0, 5000, 5000, 5000.max(patience / 4), patience)?;
            // No compression: with it, reading fails on some machines, and the documents are small.
            let c = Handle::new(WinHttpConnect(s.0, &host, u.nPort, 0))?;
            let r = Handle::new(WinHttpOpenRequest(c.0, if post { w!("POST") } else { w!("GET") }, &path, None, None, std::ptr::null(), WINHTTP_FLAG_SECURE))?;
            let head: Vec<u16> = headers.encode_utf16().collect();
            let data = (!body.is_empty()).then_some(body.as_ptr() as *const c_void);
            WinHttpSendRequest(r.0, (!head.is_empty()).then_some(&head[..]), data, body.len() as u32, body.len() as u32, 0)?;
            WinHttpReceiveResponse(r.0, std::ptr::null_mut())?;
            let (mut code, mut n) = (0u32, 4u32);
            WinHttpQueryHeaders(r.0, WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER, None, Some(&mut code as *mut _ as _), &mut n, std::ptr::null_mut())?;
            Ok(Call { code, r, _c: c, _s: s })
        }
    }
    /// More of it; nothing at the end.
    fn read<'a>(&self, b: &'a mut [u8]) -> Result<&'a [u8]> {
        let mut n = 0;
        unsafe { WinHttpReadData(self.r.0, b.as_mut_ptr() as _, b.len() as u32, &mut n)? };
        Ok(&b[..n as usize])
    }
    fn failed(&self) -> Error {
        Error::new(status(self.code), format!("HTTP {}", self.code))
    }
}

/// Not more than about `limit` bytes. `so_far` hears how many there are.
pub fn fetch(url: &str, limit: usize, mut so_far: impl FnMut(usize)) -> Result<Vec<u8>> {
    let c = Call::begin(false, url, "", &[], 10_000)?;
    if c.code != 200 {
        return Err(c.failed());
    }
    let mut out = vec![];
    let mut b = [0u8; 16384];
    loop {
        let got = c.read(&mut b)?;
        if got.is_empty() || out.len() > limit {
            return Ok(out);
        }
        out.extend_from_slice(got);
        so_far(out.len());
    }
}
/// What a service answers to somebody with this key, which `header` has: its number, and nothing of what it says.
pub fn allowed(url: &str, header: &str) -> Result<u32> {
    Call::begin(false, url, header, &[], 15_000).map(|c| c.code)
}
/// What a service answers, whatever its number is. With `body` something is sent, without it only asked for.
pub fn ask(url: &str, headers: &str, body: &[u8]) -> Result<(u32, String)> {
    let c = Call::begin(!body.is_empty(), url, headers, body, 150_000)?;
    let (mut out, mut b) = (vec![], [0u8; 16384]);
    loop {
        let got = c.read(&mut b)?;
        if got.is_empty() || out.len() > LIMIT {
            return Ok((c.code, String::from_utf8_lossy(&out).into_owned()));
        }
        out.extend_from_slice(got);
    }
}
