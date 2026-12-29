//! Draws smooth shapes into a picture in memory, much like one draws on the canvas of a web page.
use crate::coat::{Coat, Col};
use std::collections::HashMap;
use std::f32::consts::{PI, TAU};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Direct2D::Common::*;
use windows::Win32::Graphics::Direct2D::*;
use windows::Win32::Graphics::DirectWrite::*;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::Win32::Graphics::Imaging::*;
use windows::Win32::System::Com::*;
use windows_numerics::{Matrix3x2, Vector2};

pub type P = (f32, f32);

#[derive(Clone, Copy)]
enum Seg {
    M(P),
    L(P),
    C(P, P, P),
    Z,
}
#[derive(Default, Clone)]
pub struct Path(Vec<Seg>, P);
impl Path {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn m(mut self, x: f32, y: f32) -> Self {
        self.0.push(Seg::M((x, y)));
        self.1 = (x, y);
        self
    }
    pub fn l(mut self, x: f32, y: f32) -> Self {
        self.0.push(if self.0.is_empty() { Seg::M((x, y)) } else { Seg::L((x, y)) });
        self.1 = (x, y);
        self
    }
    pub fn c(mut self, a: f32, b: f32, c: f32, d: f32, x: f32, y: f32) -> Self {
        self.0.push(Seg::C((a, b), (c, d), (x, y)));
        self.1 = (x, y);
        self
    }
    pub fn q(self, a: f32, b: f32, x: f32, y: f32) -> Self {
        let (u, v) = self.1;
        self.c(u + (a - u) * 2.0 / 3.0, v + (b - v) * 2.0 / 3.0, x + (a - x) * 2.0 / 3.0, y + (b - y) * 2.0 / 3.0, x, y)
    }
    pub fn z(mut self) -> Self {
        self.0.push(Seg::Z);
        self
    }
    /// From the angle `a` to `b`, whichever way that is; joined to what is there by a straight line.
    pub fn arc(mut self, x: f32, y: f32, r: f32, a: f32, b: f32) -> Self {
        let n = ((b - a).abs() / (PI / 2.0)).ceil().max(1.0);
        let step = (b - a) / n;
        let k = 4.0 / 3.0 * (step / 4.0).tan() * r;
        self = self.l(x + a.cos() * r, y + a.sin() * r);
        for i in 0..n as usize {
            let (u, v) = (a + step * i as f32, a + step * (i + 1) as f32);
            self = self.c(x + u.cos() * r - u.sin() * k, y + u.sin() * r + u.cos() * k, x + v.cos() * r + v.sin() * k, y + v.sin() * r - v.cos() * k, x + v.cos() * r, y + v.sin() * r);
        }
        self
    }
    pub fn ring(x: f32, y: f32, r: f32) -> Self {
        Self::new().arc(x, y, r, 0.0, TAU).z()
    }
    pub fn rr(x: f32, y: f32, w: f32, h: f32, r: f32) -> Self {
        let r = r.min(w / 2.0).min(h / 2.0).max(0.0);
        Self::new().arc(x + r, y + r, r, PI, PI * 1.5).arc(x + w - r, y + r, r, -PI / 2.0, 0.0).arc(x + w - r, y + h - r, r, 0.0, PI / 2.0).arc(x + r, y + h - r, r, PI / 2.0, PI).z()
    }
    pub fn of(points: &[P]) -> Self {
        points.iter().fold(Self::new(), |p, a| p.l(a.0, a.1))
    }
}
/// What to fill with: one colour, a run of them from one point to another, or around `at` with the light at `from`.
pub enum Fill<'a> {
    Flat(Col),
    Line(P, P, &'a [(f32, Col)]),
    Round { from: P, at: P, r: f32, to: &'a [(f32, Col)] },
}
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub enum Side {
    Left,
    Middle,
}

type M = [f32; 6];
fn mul(a: M, b: M) -> M {
    // First `a`, then `b`.
    [a[0] * b[0] + a[1] * b[2], a[0] * b[1] + a[1] * b[3], a[2] * b[0] + a[3] * b[2], a[2] * b[1] + a[3] * b[3], a[4] * b[0] + a[5] * b[2] + b[4], a[4] * b[1] + a[5] * b[3] + b[5]]
}
struct Paper {
    size: (u32, u32),
    bmp: IWICBitmap,
    rt: ID2D1RenderTarget,
    ink: ID2D1SolidColorBrush,
}
pub struct Pen {
    f: ID2D1Factory,
    wic: IWICImagingFactory,
    write: IDWriteFactory,
    paper: Option<Paper>,
    fonts: HashMap<(u32, i32, Side), IDWriteTextFormat>,
    round: ID2D1StrokeStyle,
    flat: ID2D1StrokeStyle,
    m: M,
    kept: Vec<(M, f32)>,
    /// How much of everything is seen.
    pub a: f32,
    pub p: Coat,
}
fn at(p: P) -> Vector2 {
    Vector2 { X: p.0, Y: p.1 }
}
fn ink(c: Col, a: f32) -> D2D1_COLOR_F {
    D2D1_COLOR_F { r: c[0], g: c[1], b: c[2], a: c[3] * a }
}
const FORMAT: D2D1_PIXEL_FORMAT = D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED };
impl Pen {
    pub fn new(p: Coat) -> Result<Self> {
        unsafe {
            // Does nothing where it was done already.
            let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
            let f: ID2D1Factory = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
            let style = |cap| f.CreateStrokeStyle(&D2D1_STROKE_STYLE_PROPERTIES { startCap: cap, endCap: cap, dashCap: cap, lineJoin: D2D1_LINE_JOIN_ROUND, miterLimit: 10.0, ..Default::default() }, None);
            let (round, flat) = (style(D2D1_CAP_STYLE_ROUND)?, style(D2D1_CAP_STYLE_FLAT)?);
            Ok(Self {
                wic: CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?,
                write: DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?,
                f, paper: None, fonts: HashMap::new(), round, flat, m: [1.0, 0.0, 0.0, 1.0, 0.0, 0.0], kept: vec![], a: 1.0, p,
            })
        }
    }
    /// A clean sheet of this size. `origin` is where the point 0, 0 is on it, and `k` how large one unit.
    pub fn begin(&mut self, size: (u32, u32), origin: P, k: f32) -> Result<()> {
        unsafe {
            if self.paper.as_ref().is_none_or(|p| p.size != size) {
                self.paper = None;
                let bmp = self.wic.CreateBitmap(size.0, size.1, &GUID_WICPixelFormat32bppPBGRA, WICBitmapCacheOnLoad)?;
                let rt = self.f.CreateWicBitmapRenderTarget(&bmp, &D2D1_RENDER_TARGET_PROPERTIES { r#type: D2D1_RENDER_TARGET_TYPE_SOFTWARE, pixelFormat: FORMAT, dpiX: 96.0, dpiY: 96.0, ..Default::default() })?;
                rt.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
                let ink = rt.CreateSolidColorBrush(&D2D1_COLOR_F::default(), None)?;
                self.paper = Some(Paper { size, bmp, rt, ink });
            }
            (self.m, self.a) = ([k, 0.0, 0.0, k, origin.0, origin.1], 1.0);
            self.kept.clear();
            let rt = self.rt();
            rt.BeginDraw();
            rt.SetTransform(&Matrix3x2::identity());
            rt.Clear(Some(&D2D1_COLOR_F::default()));
        }
        Ok(())
    }
    /// The finished picture, as BGRA multiplied with its alpha.
    pub fn end(&mut self, px: &mut Vec<u8>) -> Result<()> {
        let Some(p) = &self.paper else { return Err(E_FAIL.into()) };
        unsafe {
            if let Err(e) = p.rt.EndDraw(None, None) {
                self.paper = None;
                return Err(e);
            }
            px.resize((p.size.0 * p.size.1 * 4) as usize, 0);
            p.bmp.CopyPixels(std::ptr::null(), p.size.0 * 4, px)
        }
    }
    fn rt(&self) -> &ID2D1RenderTarget {
        &self.paper.as_ref().expect("between begin and end").rt
    }
    fn set(&self) {
        let m = self.m;
        unsafe { self.rt().SetTransform(&Matrix3x2 { M11: m[0], M12: m[1], M21: m[2], M22: m[3], M31: m[4], M32: m[5] }) };
    }
    pub fn save(&mut self) {
        self.kept.push((self.m, self.a));
    }
    pub fn restore(&mut self) {
        if let Some(k) = self.kept.pop() {
            (self.m, self.a) = k;
        }
    }
    pub fn mv(&mut self, x: f32, y: f32) {
        self.m = mul([1.0, 0.0, 0.0, 1.0, x, y], self.m);
    }
    pub fn turn(&mut self, a: f32) {
        self.m = mul([a.cos(), a.sin(), -a.sin(), a.cos(), 0.0, 0.0], self.m);
    }
    pub fn size(&mut self, x: f32, y: f32) {
        // Nothing has no width, and cannot be drawn.
        let some = |v: f32| if v.abs() < 1e-3 { 1e-3 } else { v };
        self.m = mul([some(x), 0.0, 0.0, some(y), 0.0, 0.0], self.m);
    }
    /// Where a point is on the sheet.
    pub fn spot(&self, x: f32, y: f32) -> P {
        let m = self.m;
        (x * m[0] + y * m[2] + m[4], x * m[1] + y * m[3] + m[5])
    }
    fn shape(&self, p: &Path, filled: bool) -> Result<ID2D1PathGeometry> {
        unsafe {
            let g = self.f.CreatePathGeometry()?;
            let s = g.Open()?;
            s.SetFillMode(D2D1_FILL_MODE_WINDING);
            let begin = if filled { D2D1_FIGURE_BEGIN_FILLED } else { D2D1_FIGURE_BEGIN_HOLLOW };
            let mut open = false;
            for q in &p.0 {
                match *q {
                    Seg::M(a) => {
                        if open {
                            s.EndFigure(D2D1_FIGURE_END_OPEN);
                        }
                        s.BeginFigure(at(a), begin);
                        open = true;
                    }
                    Seg::L(a) if open => s.AddLine(at(a)),
                    Seg::C(a, b, c) if open => s.AddBezier(&D2D1_BEZIER_SEGMENT { point1: at(a), point2: at(b), point3: at(c) }),
                    Seg::Z if open => {
                        s.EndFigure(D2D1_FIGURE_END_CLOSED);
                        open = false;
                    }
                    _ => (),
                }
            }
            if open {
                s.EndFigure(D2D1_FIGURE_END_OPEN);
            }
            s.Close()?;
            Ok(g)
        }
    }
    fn brush(&self, f: &Fill) -> Result<ID2D1Brush> {
        let rt = self.rt();
        unsafe {
            let stops = |to: &[(f32, Col)]| {
                let s: Vec<_> = to.iter().map(|(p, c)| D2D1_GRADIENT_STOP { position: *p, color: ink(*c, self.a) }).collect();
                rt.CreateGradientStopCollection(&s, D2D1_GAMMA_2_2, D2D1_EXTEND_MODE_CLAMP)
            };
            match f {
                Fill::Flat(c) => {
                    let b = &self.paper.as_ref().expect("between begin and end").ink;
                    b.SetColor(&ink(*c, self.a));
                    b.cast()
                }
                Fill::Line(a, b, to) => rt.CreateLinearGradientBrush(&D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES { startPoint: at(*a), endPoint: at(*b) }, None, &stops(to)?)?.cast(),
                Fill::Round { from, at: c, r, to } => rt.CreateRadialGradientBrush(&D2D1_RADIAL_GRADIENT_BRUSH_PROPERTIES { center: at(*c), gradientOriginOffset: Vector2 { X: from.0 - c.0, Y: from.1 - c.1 }, radiusX: *r, radiusY: *r }, None, &stops(to)?)?.cast(),
            }
        }
    }
    pub fn fill(&mut self, p: &Path, f: Fill) {
        if let (Ok(g), Ok(b)) = (self.shape(p, true), self.brush(&f)) {
            self.set();
            unsafe { self.rt().FillGeometry(&g, &b, None) };
        }
    }
    pub fn flat(&mut self, p: &Path, c: Col) {
        self.fill(p, Fill::Flat(c));
    }
    fn trace(&mut self, p: &Path, w: f32, c: Col, round: bool) {
        if let (Ok(g), Ok(b)) = (self.shape(p, false), self.brush(&Fill::Flat(c))) {
            self.set();
            unsafe { self.rt().DrawGeometry(&g, &b, w, if round { &self.round } else { &self.flat }) };
        }
    }
    pub fn stroke(&mut self, p: &Path, w: f32, c: Col) {
        self.trace(p, w, c, true);
    }
    /// With ends that are cut off straight.
    pub fn cut(&mut self, p: &Path, w: f32, c: Col) {
        self.trace(p, w, c, false);
    }
    pub fn el(&mut self, x: f32, y: f32, a: f32, b: f32, c: Col) {
        self.elt(x, y, a, b, 0.0, c);
    }
    /// An ellipse, turned.
    pub fn elt(&mut self, x: f32, y: f32, a: f32, b: f32, r: f32, c: Col) {
        self.save();
        self.mv(x, y);
        self.turn(r);
        self.set();
        if let Ok(k) = self.brush(&Fill::Flat(c)) {
            unsafe { self.rt().FillEllipse(&D2D1_ELLIPSE { point: at((0.0, 0.0)), radiusX: a.abs(), radiusY: b.abs() }, &k) };
        }
        self.restore();
    }
    pub fn line(&mut self, points: &[P], w: f32, c: Col) {
        self.stroke(&Path::of(points), w, c);
    }
    pub fn poly(&mut self, points: &[P], c: Col) {
        let p = Path::of(points).z();
        self.flat(&p, c);
        // Two that touch leave no gap between them.
        self.stroke(&p, 0.6, c);
    }
    /// What follows is drawn only inside of this, until `unclip`.
    pub fn clip(&mut self, p: &Path) {
        self.layer(self.shape(p, true).ok(), 1.0);
    }
    /// What follows is seen only so much, as one picture, until `unclip`.
    pub fn veil(&mut self, a: f32) {
        self.layer(None, a);
    }
    fn layer(&self, g: Option<ID2D1PathGeometry>, a: f32) {
        self.set();
        const FAR: f32 = 1e6;
        let mut l = D2D1_LAYER_PARAMETERS {
            contentBounds: D2D_RECT_F { left: -FAR, top: -FAR, right: FAR, bottom: FAR }, geometricMask: std::mem::ManuallyDrop::new(g.and_then(|g| g.cast().ok())), maskAntialiasMode: D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,
            maskTransform: Matrix3x2::identity(), opacity: a, opacityBrush: std::mem::ManuallyDrop::new(None), layerOptions: D2D1_LAYER_OPTIONS_NONE,
        };
        unsafe {
            self.rt().PushLayer(&l, None);
            std::mem::ManuallyDrop::drop(&mut l.geometricMask);
        }
    }
    pub fn unclip(&mut self) {
        unsafe { self.rt().PopLayer() };
    }
    /// Empties a part of the sheet; in its own pixels.
    pub fn wipe(&mut self, [l, t, r, b]: [f32; 4]) {
        let rt = self.rt();
        unsafe {
            rt.SetTransform(&Matrix3x2::identity());
            rt.PushAxisAlignedClip(&D2D_RECT_F { left: l, top: t, right: r, bottom: b }, D2D1_ANTIALIAS_MODE_ALIASED);
            rt.Clear(Some(&D2D1_COLOR_F::default()));
            rt.PopAxisAlignedClip();
        }
    }
    /// A picture of `w` pixels in a row, each `k` pixels of the sheet large, with its corner at `x`, `y` on the sheet.
    pub fn blocks(&mut self, px: &[u32], w: u32, x: f32, y: f32, k: f32, flip: bool) {
        let h = px.len() as u32 / w;
        let rt = self.rt();
        unsafe {
            let Ok(b) = rt.CreateBitmap(D2D_SIZE_U { width: w, height: h }, Some(px.as_ptr().cast()), w * 4, &D2D1_BITMAP_PROPERTIES { pixelFormat: FORMAT, dpiX: 96.0, dpiY: 96.0 }) else { return };
            let far = w as f32 * k;
            rt.SetTransform(&if flip { Matrix3x2 { M11: -1.0, M12: 0.0, M21: 0.0, M22: 1.0, M31: 2.0 * x + far, M32: 0.0 } } else { Matrix3x2::identity() });
            rt.DrawBitmap(&b, Some(&D2D_RECT_F { left: x, top: y, right: x + far, bottom: y + h as f32 * k }), self.a, D2D1_BITMAP_INTERPOLATION_MODE_NEAREST_NEIGHBOR, None);
        }
    }
    fn font(&mut self, size: f32, weight: i32, side: Side) -> Option<IDWriteTextFormat> {
        let key = ((size * 8.0) as u32, weight, side);
        if !self.fonts.contains_key(&key) {
            unsafe {
                let f = self.write.CreateTextFormat(w!("Segoe UI Variable Display"), None, DWRITE_FONT_WEIGHT(weight), DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_STRETCH_NORMAL, size.max(1.0), w!("en-us")).ok()?;
                let _ = f.SetTextAlignment(if side == Side::Left { DWRITE_TEXT_ALIGNMENT_LEADING } else { DWRITE_TEXT_ALIGNMENT_CENTER });
                let _ = f.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP);
                if let Ok(dots) = self.write.CreateEllipsisTrimmingSign(&f) {
                    let _ = f.SetTrimming(&DWRITE_TRIMMING { granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER, ..Default::default() }, &dots);
                }
                self.fonts.insert(key, f);
            }
        }
        self.fonts.get(&key).cloned()
    }
    /// Words whose middle is at the height `y`: from `x` on, or around it. What is wider than `wide` ends in dots.
    pub fn text(&mut self, s: &str, x: f32, y: f32, size: f32, c: Col, side: Side, weight: i32, wide: f32) {
        let (Some(f), Ok(b)) = (self.font(size, weight, side), self.brush(&Fill::Flat(c))) else { return };
        let w: Vec<u16> = s.encode_utf16().collect();
        self.set();
        unsafe {
            let Ok(l) = self.write.CreateTextLayout(&w, &f, wide, size * 2.0) else { return };
            let mut m = DWRITE_TEXT_METRICS::default();
            let _ = l.GetMetrics(&mut m);
            let left = if side == Side::Left { x } else { x - wide / 2.0 };
            self.rt().DrawTextLayout(Vector2 { X: left, Y: y - m.height / 2.0 }, &l, &b, D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT);
        }
    }
    pub fn wide(&mut self, s: &str, size: f32, weight: i32) -> f32 {
        let Some(f) = self.font(size, weight, Side::Left) else { return 0.0 };
        let w: Vec<u16> = s.encode_utf16().collect();
        let mut m = DWRITE_TEXT_METRICS::default();
        unsafe {
            if let Ok(l) = self.write.CreateTextLayout(&w, &f, 4000.0, size * 2.0) {
                let _ = l.GetMetrics(&mut m);
            }
        }
        m.width
    }
}
