//! Live pictures of other windows, drawn by the window manager on top of everything else in ours.
use styled_shapes::{rect, Rect};
use std::ffi::c_void;
use std::time::Duration;
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::DirectComposition::*;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::System::LibraryLoader::*;
use windows::Win32::UI::HiDpi::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows_numerics::Matrix3x2;

type Shared = unsafe extern "system" fn(HWND, HWND, u32, *const DWM_THUMBNAIL_PROPERTIES, *mut c_void, *mut *mut c_void, *mut isize) -> HRESULT;

/// Not in the documentation, but what the system's own window switcher is made of. Without it
/// the pictures still work, only their corners are square.
fn shared() -> Option<Shared> {
    unsafe {
        let f = GetProcAddress(GetModuleHandleW(w!("dwmapi.dll")).ok()?, PCSTR(147 as _))?;
        Some(std::mem::transmute::<unsafe extern "system" fn() -> isize, Shared>(f))
    }
}

/// How far what is to be seen of a window starts from its corner. Windows gives them unseen borders to be grabbed at,
/// and counts from there in its pictures, but leaves them out of the size it tells: `w`.
fn unseen(h: HWND, w: i32) -> (i32, i32) {
    unsafe {
        if !IsIconic(h).as_bool() {
            let (mut all, mut seen) = (RECT::default(), RECT::default());
            let ok = GetWindowRect(h, &mut all).is_ok() && DwmGetWindowAttribute(h, DWMWA_EXTENDED_FRAME_BOUNDS, &mut seen as *mut _ as _, size_of::<RECT>() as u32).is_ok();
            return if ok { sane(seen.left - all.left, seen.top - all.top) } else { (0, 0) };
        }
        // One that is put away has no place now, only one to come back to.
        let mut p = WINDOWPLACEMENT { length: size_of::<WINDOWPLACEMENT>() as u32, ..Default::default() };
        if GetWindowPlacement(h, &mut p).is_err() {
            return (0, 0);
        }
        if p.flags.contains(WPF_RESTORETOMAXIMIZED) {
            if GetWindowLongW(h, GWL_STYLE) as u32 & WS_THICKFRAME.0 == 0 {
                return (0, 0);
            }
            let dpi = GetDpiForWindow(h).max(96);
            let b = GetSystemMetricsForDpi(SM_CXSIZEFRAME, dpi) + GetSystemMetricsForDpi(SM_CXPADDEDBORDER, dpi);
            return sane(b, b);
        }
        let q = p.rcNormalPosition;
        sane((q.right - q.left - w) / 2, 0)
    }
}
/// What Windows remembers of a window that was put away counts its unseen borders: left, right and below. `w` and `h` are
/// what is to be seen of it.
fn fit(win: Rect, w: f32, h: f32) -> Rect {
    let border = win.w - w;
    if border > 0.5 && border < 40.0 { rect(win.x + (border / 2.0).round(), win.y, w, h) } else { win }
}
fn sane(x: i32, y: i32) -> (i32, i32) {
    let ok = |v: i32| if (0..40).contains(&v) { v } else { 0 };
    (ok(x), ok(y))
}

const ENABLE_3D: u32 = 0x400_0000;

/// A number that follows `f` from 0 to 1 within `time` seconds and stays there.
fn curve(dev: &IDCompositionDesktopDevice, time: f32, f: &dyn Fn(f32) -> f32) -> Result<IDCompositionAnimation> {
    const PIECES: usize = 24;
    unsafe {
        let a = dev.CreateAnimation()?;
        let step = time / PIECES as f32;
        for i in 0..PIECES {
            let s = i as f32 / PIECES as f32;
            let (from, to) = (f(s), f(s + 1.0 / PIECES as f32));
            a.AddCubic((step * i as f32) as f64, from, (to - from) / step, 0.0, 0.0)?;
        }
        a.End(time as f64, f(1.0))?;
        Ok(a)
    }
}

struct Tree {
    dev: IDCompositionDesktopDevice,
    host: IDCompositionVisual2,
    _target: IDCompositionTarget,
}

impl Tree {
    fn new(win: HWND) -> Result<Tree> {
        unsafe {
            let dev: IDCompositionDesktopDevice = DCompositionCreateDevice2(None)?;
            let _target = dev.CreateTargetForHwnd(win, true)?;
            let host = dev.CreateVisual()?;
            _target.SetRoot(&host)?;
            Ok(Tree { dev, host, _target })
        }
    }
}

pub struct Thumbs {
    win: HWND,
    /// Windows on their way have a window of their own below the other one, so that they pass under our bars.
    under: HWND,
    tree: Option<Tree>,
    way: Option<Tree>,
    shown: Vec<Pic>,
    flights: Vec<Flight>,
}

/// Where a window is after each part of its time, how round its corners are, and how clearly it is seen.
struct Way {
    place: Box<dyn Fn(f32) -> Rect>,
    round: Box<dyn Fn(f32) -> f32>,
    opacity: Box<dyn Fn(f32) -> f32>,
}

/// A window on its way into its icon, out of it, or to another size.
struct Flight {
    source: isize,
    id: isize,
    page: Option<IDCompositionVisual2>,
}
/// How far it has got after this part of its time: first it gets small where it is, then it sets off, sideways
/// before down, so that its way is a curve.
fn small(u: f32) -> f32 {
    1.0 - (1.0 - u * u * (3.0 - 2.0 * u)).powf(1.35)
}
fn aside(u: f32) -> f32 {
    u * u * (3.0 - 2.0 * u)
}
fn down(u: f32) -> f32 {
    u * u * (1.5 - 0.5 * u)
}
fn clear(u: f32) -> f32 {
    ((1.0 - u) / 0.2).clamp(0.0, 1.0)
}

/// The same for a window that grows over the screen: it gets wide first, and as tall a little later.
fn wide(u: f32) -> f32 {
    1.0 - (1.0 - u).powi(3)
}
fn tall(u: f32) -> f32 {
    0.5 * wide(u) + 0.5 * aside(u)
}
fn mix(a: f32, b: f32, k: f32) -> f32 {
    a + (b - a) * k
}

struct Pic {
    source: isize,
    /// The place it was given, and the part of it that it fills.
    at: Rect,
    fills: Rect,
    k: f32,
    id: isize,
    /// Only with rounded corners.
    page: Option<IDCompositionVisual2>,
}

impl Thumbs {
    pub fn new(win: isize, under: isize) -> Thumbs {
        Thumbs { win: HWND(win as _), under: HWND(under as _), tree: None, way: None, shown: vec![], flights: vec![] }
    }
    fn tree(&mut self) -> Option<&Tree> {
        if self.tree.is_none() {
            self.tree = Tree::new(self.win).ok();
        }
        self.tree.as_ref()
    }
    /// Show exactly these windows at these places, in pixels of our window. Each is fitted inside its place.
    pub fn show(&mut self, list: &[(isize, Rect)], radius: f32) {
        if self.shown.len() == list.len() && self.shown.iter().zip(list).all(|(a, b)| a.source == b.0 && a.at == b.1) {
            return;
        }
        let mut old = std::mem::take(&mut self.shown);
        for (source, at) in list {
            // Starting over makes it blink, so one that has only moved is moved. Rounding to whole
            // pixels may have changed its size by one.
            let same = |p: &Pic| p.source == *source && (p.at.w - at.w).abs() < 1.5 && (p.at.h - at.h).abs() < 1.5;
            let pic = match old.iter().position(same) {
                Some(i) => Some(old.remove(i).moved(*at)),
                None => self.add(*source, *at, radius),
            };
            self.shown.extend(pic);
        }
        for p in old {
            self.drop_pic(p);
        }
        if let Some(t) = &self.tree {
            unsafe {
                let _ = t.dev.Commit();
            }
        }
    }
    pub fn clear(&mut self) {
        if self.shown.is_empty() {
            return;
        }
        for p in std::mem::take(&mut self.shown) {
            self.drop_pic(p);
        }
        if let Some(t) = &self.tree {
            unsafe {
                let _ = t.dev.Commit();
            }
        }
    }
    /// The window at `win` gets as small as a card and glides into `icon` in one piece, or the other way
    /// round with `back`. It stays as it ends until `land`. `false` if there is no picture of it.
    pub fn tuck(&mut self, src: isize, win: Rect, icon: Rect, back: bool, radius: f32, time: Duration) -> bool {
        // One that lies there already stays until this one can be seen.
        let was = self.taken(src);
        let made = self.glide(src, win, icon, back, radius, time.as_secs_f32());
        self.drop_flights(was);
        made.inspect_err(|_| self.land(src)).is_ok()
    }
    /// A picture of the window lies over it and does not move, until `tuck` or `land`. Where it lies.
    pub fn hold(&mut self, src: isize, win: Rect, radius: f32) -> Option<Rect> {
        self.land(src);
        let mut lies = win;
        let made = self.fly(src, 0.05, |w, h| {
            let at = fit(win, w, h);
            let at = rect(at.x, at.y, w, h);
            lies = at;
            Way { place: Box::new(move |_| at), round: Box::new(move |_| radius), opacity: Box::new(|_| 1.0) }
        });
        made.inspect_err(|_| self.land(src)).ok().map(|_| lies)
    }
    /// The window that was at `from` gets to `to`, where it is by now. It stays there until `land`.
    pub fn grow(&mut self, src: isize, (from, r0): (Rect, f32), (to, r1): (Rect, f32), time: Duration) -> bool {
        self.land(src);
        let made = self.fly(src, time.as_secs_f32(), |w, h| {
            let place = move |s: f32| {
                let (a, b) = (wide(s), tall(s));
                let (l, r) = (mix(from.x, to.x, a), mix(from.right(), to.right(), a));
                let (t, b) = (mix(from.y, to.y, b), mix(from.bottom(), to.bottom(), b));
                rect(l, t, r - l, b - t)
            };
            Way { place: Box::new(place), round: Box::new(move |s| mix(r0, r1, s) * (w / place(s).w).min(h / place(s).h)), opacity: Box::new(|_| 1.0) }
        });
        made.inspect_err(|_| self.land(src)).is_ok()
    }
    fn glide(&mut self, src: isize, win: Rect, icon: Rect, back: bool, radius: f32, time: f32) -> Result<()> {
        self.fly(src, time, |w, h| {
            let win = fit(win, w, h);
            let u = move |s: f32| if back { 1.0 - s } else { s };
            // It keeps its proportions, and ends inside the icon.
            let end = (icon.w / win.w).min(icon.h / win.h);
            let place = move |s: f32| {
                let k = mix(1.0, end, small(u(s)));
                let (x, y) = (mix(win.cx(), icon.cx(), aside(u(s))), mix(win.cy(), icon.cy(), down(u(s))));
                rect(x - win.w / 2.0 * k, y - win.h / 2.0 * k, win.w * k, win.h * k)
            };
            // Its corners get round like those of an icon while it gets small.
            let round = move |s: f32| mix(radius * w / win.w, w.min(h) * 0.24, small(u(s)));
            Way { place: Box::new(place), round: Box::new(round), opacity: Box::new(move |s| clear(u(s))) }
        })
    }
    /// Send a picture of the window on its way, which depends on how large the picture is.
    fn fly(&mut self, src: isize, time: f32, way: impl FnOnce(f32, f32) -> Way) -> Result<()> {
        let (ours, source) = (self.under, HWND(src as _));
        let none = || Error::from(E_FAIL);
        let f = shared().ok_or_else(none)?;
        if self.way.is_none() {
            self.way = Some(Tree::new(ours)?);
        }
        unsafe {
            // Right below our bars.
            let _ = SetWindowPos(ours, Some(self.win), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOOWNERZORDER | SWP_SHOWWINDOW);
            let plain = DwmRegisterThumbnail(ours, source)?;
            let size = DwmQueryThumbnailSourceSize(plain).unwrap_or_default();
            let _ = DwmUnregisterThumbnail(plain);
            if size.cx < 40 || size.cy < 40 {
                return Err(none());
            }
            let (w, h) = (size.cx as f32, size.cy as f32);
            let (ox, oy) = unseen(source, size.cx);
            let whole = RECT { left: 0, top: 0, right: size.cx + ox, bottom: size.cy + oy };
            let look = DWM_THUMBNAIL_PROPERTIES {
                dwFlags: DWM_TNP_VISIBLE | DWM_TNP_RECTDESTINATION | DWM_TNP_RECTSOURCE | DWM_TNP_OPACITY | ENABLE_3D,
                rcDestination: whole,
                rcSource: whole,
                opacity: 255,
                fVisible: true.into(),
                ..Default::default()
            };
            let t = self.way.as_ref().ok_or_else(none)?;
            let (mut v, mut id) = (std::ptr::null_mut(), 0isize);
            f(ours, source, 2, &look, t.dev.as_raw(), &mut v, &mut id).ok()?;
            self.flights.push(Flight { source: src, id, page: None });
            if v.is_null() {
                return Err(none());
            }
            let v: IDCompositionVisual2 = IUnknown::from_raw(v).cast()?;
            v.SetOffsetX2(-ox as f32)?;
            v.SetOffsetY2(-oy as f32)?;
            let page = t.dev.CreateVisual()?;
            self.flights.last_mut().unwrap().page = Some(page.clone());
            let way = way(w, h);
            let clip = t.dev.CreateRectangleClip()?;
            clip.SetLeft2(0.0)?;
            clip.SetTop2(0.0)?;
            clip.SetRight2(w)?;
            clip.SetBottom2(h)?;
            let round = curve(&t.dev, time, &way.round)?;
            clip.SetTopLeftRadiusX(&round)?;
            clip.SetTopLeftRadiusY(&round)?;
            clip.SetTopRightRadiusX(&round)?;
            clip.SetTopRightRadiusY(&round)?;
            clip.SetBottomLeftRadiusX(&round)?;
            clip.SetBottomLeftRadiusY(&round)?;
            clip.SetBottomRightRadiusX(&round)?;
            clip.SetBottomRightRadiusY(&round)?;
            page.SetClip(&clip)?;
            page.AddVisual(&v, false, None)?;
            let m = t.dev.CreateMatrixTransform()?;
            m.SetMatrixElement(0, 0, &curve(&t.dev, time, &|s| (way.place)(s).w / w)?)?;
            m.SetMatrixElement(1, 1, &curve(&t.dev, time, &|s| (way.place)(s).h / h)?)?;
            m.SetMatrixElement(2, 0, &curve(&t.dev, time, &|s| (way.place)(s).x)?)?;
            m.SetMatrixElement(2, 1, &curve(&t.dev, time, &|s| (way.place)(s).y)?)?;
            page.SetTransform(&m)?;
            page.cast::<IDCompositionVisual3>()?.SetOpacity(&curve(&t.dev, time, &way.opacity)?)?;
            t.host.AddVisual(&page, false, None)?;
            t.dev.Commit()?;
            // Only when it can be seen the window itself may go.
            let _ = t.dev.WaitForCommitCompletion();
            Ok(())
        }
    }
    /// The way of this window is over.
    pub fn land(&mut self, src: isize) {
        let all = self.taken(src);
        self.drop_flights(all);
        if self.flights.is_empty() {
            unsafe {
                let _ = ShowWindow(self.under, SW_HIDE);
            }
        }
    }
    fn taken(&mut self, src: isize) -> Vec<Flight> {
        let (of, others) = std::mem::take(&mut self.flights).into_iter().partition(|f| f.source == src);
        self.flights = others;
        of
    }
    fn drop_flights(&self, all: Vec<Flight>) {
        for f in all {
            unsafe {
                let _ = DwmUnregisterThumbnail(f.id);
                if let Some(t) = &self.way {
                    if let Some(v) = &f.page {
                        let _ = t.host.RemoveVisual(v);
                    }
                    let _ = t.dev.Commit();
                }
            }
        }
    }
    fn drop_pic(&self, p: Pic) {
        unsafe {
            let _ = DwmUnregisterThumbnail(p.id);
            if let (Some(v), Some(t)) = (p.page, &self.tree) {
                let _ = t.host.RemoveVisual(&v);
            }
        }
    }
    fn add(&mut self, src: isize, at: Rect, radius: f32) -> Option<Pic> {
        let win = self.win;
        let source = HWND(src as _);
        unsafe {
            let plain = DwmRegisterThumbnail(win, source).ok()?;
            let size = DwmQueryThumbnailSourceSize(plain).unwrap_or_default();
            if size.cx <= 0 || size.cy <= 0 {
                let _ = DwmUnregisterThumbnail(plain);
                return None;
            }
            let (w, h) = (size.cx as f32, size.cy as f32);
            let k = (at.w / w).min(at.h / h).min(1.0);
            let q = at.center((w * k).round(), (h * k).round());
            let q = rect(q.x.round(), q.y.round(), q.w, q.h);
            let (ox, oy) = unseen(source, size.cx);
            let whole = RECT { left: 0, top: 0, right: size.cx + ox, bottom: size.cy + oy };
            if let (Some(f), Some(t)) = (shared(), self.tree()) {
                let p = DWM_THUMBNAIL_PROPERTIES {
                    dwFlags: DWM_TNP_VISIBLE | DWM_TNP_RECTDESTINATION | DWM_TNP_RECTSOURCE | DWM_TNP_OPACITY | ENABLE_3D,
                    rcDestination: whole,
                    rcSource: whole,
                    opacity: 255,
                    fVisible: true.into(),
                    ..Default::default()
                };
                let (mut v, mut id) = (std::ptr::null_mut(), 0isize);
                if f(win, source, 2, &p, t.dev.as_raw(), &mut v, &mut id).is_ok() && !v.is_null() {
                    let v = IUnknown::from_raw(v);
                    if let Ok(page) = place(t, &v, (ox, oy), q, k, (w, h), radius) {
                        let _ = DwmUnregisterThumbnail(plain);
                        return Some(Pic { source: src, at, fills: q, k, id, page: Some(page) });
                    }
                    let _ = DwmUnregisterThumbnail(id);
                }
            }
            let p = Pic { source: src, at, fills: q, k, id: plain, page: None };
            p.put();
            Some(p)
        }
    }
}

impl Pic {
    fn moved(mut self, at: Rect) -> Pic {
        self.fills = self.fills.offset(at.x - self.at.x, at.y - self.at.y);
        self.at = at;
        self.put();
        self
    }
    fn put(&self) {
        let q = self.fills;
        unsafe {
            let _ = match &self.page {
                Some(v) => v.SetTransform2(&Matrix3x2 { M11: self.k, M12: 0.0, M21: 0.0, M22: self.k, M31: q.x, M32: q.y }),
                None => {
                    let to = RECT { left: q.x as i32, top: q.y as i32, right: q.right() as i32, bottom: q.bottom() as i32 };
                    let p = DWM_THUMBNAIL_PROPERTIES { dwFlags: DWM_TNP_VISIBLE | DWM_TNP_RECTDESTINATION, rcDestination: to, fVisible: true.into(), ..Default::default() };
                    DwmUpdateThumbnailProperties(self.id, &p)
                }
            };
        }
    }
}

fn place(t: &Tree, v: &IUnknown, unseen: (i32, i32), at: Rect, k: f32, size: (f32, f32), radius: f32) -> Result<IDCompositionVisual2> {
    unsafe {
        let v: IDCompositionVisual2 = v.cast()?;
        v.SetOffsetX2(-unseen.0 as f32)?;
        v.SetOffsetY2(-unseen.1 as f32)?;
        let clip = t.dev.CreateRectangleClip()?;
        clip.SetLeft2(0.0)?;
        clip.SetTop2(0.0)?;
        clip.SetRight2(size.0)?;
        clip.SetBottom2(size.1)?;
        let q = radius / k;
        clip.SetTopLeftRadiusX2(q)?;
        clip.SetTopLeftRadiusY2(q)?;
        clip.SetTopRightRadiusX2(q)?;
        clip.SetTopRightRadiusY2(q)?;
        clip.SetBottomLeftRadiusX2(q)?;
        clip.SetBottomLeftRadiusY2(q)?;
        clip.SetBottomRightRadiusX2(q)?;
        clip.SetBottomRightRadiusY2(q)?;
        let page = t.dev.CreateVisual()?;
        page.SetTransform2(&Matrix3x2 { M11: k, M12: 0.0, M21: 0.0, M22: k, M31: at.x, M32: at.y })?;
        page.SetClip(&clip)?;
        page.AddVisual(&v, false, None)?;
        t.host.AddVisual(&page, false, None)?;
        Ok(page)
    }
}

impl Drop for Thumbs {
    fn drop(&mut self) {
        self.clear();
        while let Some(s) = self.flights.first().map(|f| f.source) {
            self.land(s);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn odd_borders_are_left_alone() {
        assert_eq!((sane(7, 0), sane(8, 8), sane(-3, 200)), ((7, 0), (8, 8), (0, 0)));
    }
    #[test]
    fn a_window_ends_in_its_icon() {
        for f in [small, aside, down, wide, tall] {
            assert!(f(0.0) == 0.0 && (f(1.0) - 1.0).abs() < 1e-5);
            assert!((0..50).all(|i| f(i as f32 / 50.0) < f((i + 1) as f32 / 50.0)));
        }
        // It is small before it is on its way, and to be seen until it is nearly there.
        assert!(small(0.5) > aside(0.5) + 0.05 && aside(0.5) > down(0.5) + 0.1 && clear(0.75) == 1.0 && clear(1.0) == 0.0);
    }
}
