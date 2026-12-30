//! A piece of glass: backdrop, tint, rim, shadow and content that all follow one shape.
//!
//! The shape is five numbers in one property set. Springs run on those numbers inside the
//! compositor, and everything else is an expression of them, so no part can lag behind another.
use crate::effect::Effect;
use crate::gfx::Gfx;
use styled_motion::{Animated, Spring};
use styled_shapes::color::{Color, Palette};
use styled_shapes::{rect, Rect};
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Foundation::{IReference, PropertyValue, TimeSpan};
use windows::Graphics::Effects::IGraphicsEffectSource;
use windows::Graphics::{IGeometrySource2D, IGeometrySource2D_Impl};
use windows::Win32::Graphics::Direct2D::Common::*;
use windows::Win32::Graphics::Direct2D::*;
use windows::Win32::System::WinRT::Graphics::Direct2D::{IGeometrySource2DInterop, IGeometrySource2DInterop_Impl};
use windows::UI::Composition::*;
use windows_numerics::{Vector2, Vector3};

pub fn ui_color(c: Color) -> windows::UI::Color {
    let q = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
    windows::UI::Color { A: q(c.a), R: q(c.r), G: q(c.g), B: q(c.b) }
}
pub fn single(v: f32) -> Result<IReference<f32>> {
    PropertyValue::CreateSingle(v)?.cast()
}
pub fn span(d: Duration) -> TimeSpan {
    TimeSpan { Duration: (d.as_nanos() / 100) as i64 }
}

/// How the glass is made; shared by all pieces on one screen.
#[derive(Clone)]
pub enum Backdrop {
    /// What is behind the window, blurred live by the compositor.
    Live,
    /// The wallpaper, blurred once. Placed at the origin of the overlay.
    Wallpaper(CompositionBrush),
    Solid,
}

/// The shadow of glass, once for high pieces and once for low ones. A picture of it whose corners do not fit into
/// the height gets squeezed, and its dark middle would come out below the glass.
#[derive(Clone)]
pub struct Shadow {
    high: CompositionNineGridBrush,
    low: CompositionNineGridBrush,
    /// Less high than this is low.
    from: f32,
}

pub struct GlassStyle {
    pub backdrop: Backdrop,
    pub shadow: Shadow,
    pub shadow_reach: f32,
    /// How round corners are, 1 as designed.
    pub round: f32,
}

impl GlassStyle {
    /// The opacity of `shadow` is its strength.
    pub fn new(gfx: &Rc<Gfx>, backdrop: Backdrop, scale: f32, shadow: Color, round: f32) -> Result<GlassStyle> {
        let (reach, corner) = ((34.0 * scale).round(), (22.0 * scale * round).round());
        let picture = |corner: f32, shadow: Color| -> Result<CompositionNineGridBrush> {
            let inset = reach + corner;
            let n = (inset * 2.0) as u32 + 2;
            let px = shadow_pixels(n, reach, corner, shadow);
            let layer = gfx.layer()?;
            layer.paint(n as f32, n as f32, 1.0, |p| p.raw(n, n, &px))?;
            layer.stretch()?;
            let nine = gfx.compositor.CreateNineGridBrush()?;
            nine.SetInsets(inset)?;
            nine.SetSource(layer.brush())?;
            Ok(nine)
        };
        // What is small does not float as high, so its shadow is weaker, too.
        let low = picture((10.0 * scale * round).round(), shadow.alpha(shadow.a * 0.5))?;
        Ok(GlassStyle { backdrop, shadow: Shadow { high: picture(corner, shadow)?, low, from: 2.0 * corner }, shadow_reach: reach, round })
    }
}

fn shadow_pixels(n: u32, reach: f32, corner: f32, shadow: Color) -> Vec<u8> {
    let half = n as f32 / 2.0;
    let edge = half - reach;
    let mut out = Vec::with_capacity((n * n * 4) as usize);
    for y in 0..n {
        for x in 0..n {
            let (px, py) = ((x as f32 + 0.5 - half).abs(), (y as f32 + 0.5 - half).abs());
            let (qx, qy) = (px - edge + corner, py - edge + corner);
            let d = qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - corner;
            // A wide soft fall-off plus a tight contact shadow.
            let soft = (1.0 - (d / reach + 0.12).clamp(0.0, 1.0)).powi(3) * 0.62;
            let tight = (1.0 - (d / (reach * 0.22)).clamp(0.0, 1.0)).powi(2) * 0.30;
            let a = ((soft + tight) * shadow.a).clamp(0.0, 1.0);
            out.extend_from_slice(&[shadow.b, shadow.g, shadow.r, 1.0].map(|v| (v * a * 255.0).round() as u8));
        }
    }
    out
}

/// Where a piece of glass is, in physical pixels of its overlay. `ax`/`ay` say which point of it
/// stays put while it grows: `(0.5, 1.0)` is the middle of the bottom edge.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shape {
    pub rect: Rect,
    pub radius: f32,
}

pub struct Glass {
    gfx: Rc<Gfx>,
    pub root: ContainerVisual,
    props: CompositionPropertySet,
    backdrop: SpriteVisual,
    tint: SpriteVisual,
    shadow: SpriteVisual,
    rim: ShapeVisual,
    /// Clipped to the shape; its origin is the overlay's origin.
    pub content: ContainerVisual,
    /// Not clipped; its origin is the overlay's origin too.
    pub above: ContainerVisual,
    anchor: Cell<(f32, f32)>,
    values: RefCell<[Animated; 5]>,
    visible: Cell<bool>,
    pressed: Cell<bool>,
    lifted: Cell<f32>,
    fade_until: Cell<Option<Instant>>,
    /// The button it came out of.
    mouth: Cell<Option<(f32, f32)>>,
    /// Blurs what other glass of the same window shows underneath.
    frost: RefCell<Option<SpriteVisual>>,
    notch: RefCell<Option<(Notch, CompositionPropertySet, ContainerVisual)>>,
    /// The backdrop is what is behind right now.
    live: Cell<bool>,
    /// How much of its colour that gets.
    life: Cell<f32>,
    /// How far the shadow reaches, and its colour.
    shade: Cell<(f32, Color)>,
    /// The two pictures of it, and whether that for low glass is in use.
    falls: RefCell<Option<(Shadow, Option<bool>)>>,
    opened: RefCell<Option<(Mouth, f32, Vec<Visual>)>>,
}

/// The glass of a bar bulges out of its lower border and around what is in the middle of it: in a curve out of the
/// border, down the side, round below, and the same on the other side.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Notch {
    /// Where that border is, in pixels of the overlay.
    pub edge: f32,
    /// How far it comes out, at least.
    pub tall: f32,
    /// The curve out of the border, as wide and as high as that, and the least one below.
    pub flare: (f32, f32),
    pub least: (f32, f32),
    /// How much wider it is than what is written on it, on each side.
    pub room: f32,
    pub tint: Color,
    pub line: Color,
}
/// Where a bar has no border because the notch of another glass goes on from there.
#[derive(Clone, PartialEq)]
pub struct Mouth {
    of: CompositionPropertySet,
    by: CompositionPropertySet,
    n: Notch,
}
impl Notch {
    /// The part below the border, counted from there. Its upper corners are far above, where it is cut off.
    /// `inset`: that much smaller, `up`: counted from further below.
    fn body(&self, c: &Compositor, (of, by): (&CompositionPropertySet, &CompositionPropertySet), inset: f32, up: f32) -> Result<CompositionRoundedRectangleGeometry> {
        const OVER: f32 = 200.0;
        let g = c.CreateRoundedRectangleGeometry()?;
        let high = format!("Max(g.py + g.h * (1 - g.ay) - {:?} - b.y, {:?})", self.edge, self.tall);
        let text = |s: String| formula(c, (of, by), &s);
        g.StartAnimation(h!("Offset"), &text(format!("Vector2(g.px - g.w * g.ax - {:?}, {:?})", self.room - inset, -OVER - up))?)?;
        g.StartAnimation(h!("Size"), &text(format!("Vector2(g.w + {:?}, {high} + {:?})", 2.0 * (self.room - inset), OVER - inset))?)?;
        g.StartAnimation(h!("CornerRadius"), &text(format!("Vector2(Max(g.r, {:?}), Min(Max(g.r, {:?}), {high} - {:?}))", self.least.0, self.least.1, self.flare.1))?)?;
        Ok(g)
    }
    /// Where the curve on one side begins. `more`: that much wider than it is.
    fn beside(&self, left: bool, more: f32) -> String {
        if left {
            format!("g.px - g.w * g.ax - {:?}", self.room + self.flare.0)
        } else {
            format!("g.px + g.w * (1 - g.ax) + {:?}", self.room - more)
        }
    }
}
/// A formula in which `g` is the shape of a glass, and `b.y` how far the bar is from its place.
fn formula(c: &Compositor, (of, by): (&CompositionPropertySet, &CompositionPropertySet), s: &str) -> Result<ExpressionAnimation> {
    let x = c.CreateExpressionAnimationWithExpression(&HSTRING::from(s))?;
    x.SetReferenceParameter(h!("g"), of)?;
    x.SetReferenceParameter(h!("b"), by)?;
    Ok(x)
}
/// A shape for the compositor.
#[implement(IGeometrySource2D, IGeometrySource2DInterop)]
struct Drawn(ID2D1Geometry);
impl IGeometrySource2D_Impl for Drawn_Impl {}
impl IGeometrySource2DInterop_Impl for Drawn_Impl {
    fn GetGeometry(&self) -> Result<ID2D1Geometry> {
        Ok(self.0.clone())
    }
    fn TryGetGeometryUsingFactory(&self, _: Ref<ID2D1Factory>) -> Result<ID2D1Geometry> {
        Err(windows::Win32::Foundation::E_NOTIMPL.into())
    }
}
/// The curve out of a border: what is left of a box when a quarter of an ellipse is taken out of its lower corner on
/// the outside. `line`: only the curve itself.
fn curve(gfx: &Gfx, (w, h): (f32, f32), left: bool, line: bool) -> Result<CompositionPath> {
    unsafe {
        let p = gfx.factory.CreatePathGeometry()?;
        let s = p.Open()?;
        let x = |v: f32| if left { v } else { w - v };
        s.BeginFigure(Vector2 { X: x(w), Y: h }, if line { D2D1_FIGURE_BEGIN_HOLLOW } else { D2D1_FIGURE_BEGIN_FILLED });
        s.AddArc(&D2D1_ARC_SEGMENT {
            point: Vector2 { X: x(0.0), Y: 0.0 },
            size: D2D_SIZE_F { width: w, height: h },
            rotationAngle: 0.0,
            sweepDirection: if left { D2D1_SWEEP_DIRECTION_COUNTER_CLOCKWISE } else { D2D1_SWEEP_DIRECTION_CLOCKWISE },
            arcSize: D2D1_ARC_SIZE_SMALL,
        });
        if !line {
            s.AddLine(Vector2 { X: x(w), Y: 0.0 });
        }
        s.EndFigure(if line { D2D1_FIGURE_END_OPEN } else { D2D1_FIGURE_END_CLOSED });
        s.Close()?;
        let g: IGeometrySource2D = Drawn(p.cast()?).into();
        CompositionPath::Create(&g)
    }
}

/// A line through all of these.
pub(crate) fn along(gfx: &Gfx, v: &[(f32, f32)]) -> Result<CompositionPath> {
    unsafe {
        let p = gfx.factory.CreatePathGeometry()?;
        let s = p.Open()?;
        let v: Vec<_> = v.iter().map(|p| Vector2 { X: p.0, Y: p.1 }).collect();
        s.BeginFigure(v[0], D2D1_FIGURE_BEGIN_HOLLOW);
        s.AddLines(&v[1..]);
        s.EndFigure(D2D1_FIGURE_END_OPEN);
        s.Close()?;
        let g: IGeometrySource2D = Drawn(p.cast()?).into();
        CompositionPath::Create(&g)
    }
}

const NAMES: [&HSTRING; 5] = [h!("px"), h!("py"), h!("w"), h!("h"), h!("r")];

impl Glass {
    pub fn new(gfx: &Rc<Gfx>, overlay: (f32, f32)) -> Result<Glass> {
        let c = &gfx.compositor;
        let props = c.CreatePropertySet()?;
        for n in NAMES.iter().chain(&[h!("ax"), h!("ay")]) {
            props.InsertScalar(n, 0.0)?;
        }
        let expr = |e: &HSTRING| -> Result<ExpressionAnimation> {
            let x = c.CreateExpressionAnimationWithExpression(e)?;
            x.SetReferenceParameter(h!("g"), &props)?;
            Ok(x)
        };
        const POS: &str = "Vector2(g.px - g.w * g.ax, g.py - g.h * g.ay)";
        let pos2 = expr(&HSTRING::from(POS))?;
        let pos3 = expr(&HSTRING::from("Vector3(g.px - g.w * g.ax, g.py - g.h * g.ay, 0)"))?;
        let size = expr(h!("Vector2(g.w, g.h)"))?;
        let radius = expr(h!("Vector2(Min(g.r, g.h / 2), Min(g.r, g.h / 2))"))?;

        let geo = c.CreateRoundedRectangleGeometry()?;
        geo.StartAnimation(h!("Offset"), &pos2)?;
        geo.StartAnimation(h!("Size"), &size)?;
        geo.StartAnimation(h!("CornerRadius"), &radius)?;

        let root = c.CreateContainerVisual()?;
        let shadow = c.CreateSpriteVisual()?;
        let body = c.CreateContainerVisual()?;
        body.SetSize(Vector2 { X: overlay.0, Y: overlay.1 })?;
        body.SetClip(&c.CreateGeometricClipWithGeometry(&geo)?)?;
        let (backdrop, tint) = (c.CreateSpriteVisual()?, c.CreateSpriteVisual()?);
        for v in [&backdrop, &tint] {
            v.StartAnimation(h!("Offset"), &pos3)?;
            v.StartAnimation(h!("Size"), &size)?;
            body.Children()?.InsertAtTop(v)?;
        }
        let content = c.CreateContainerVisual()?;
        body.Children()?.InsertAtTop(&content)?;
        let above = c.CreateContainerVisual()?;

        let rim = c.CreateShapeVisual()?;
        rim.SetSize(Vector2 { X: overlay.0, Y: overlay.1 })?;
        let line = c.CreateRoundedRectangleGeometry()?;
        line.StartAnimation(h!("Offset"), &expr(h!("Vector2(g.px - g.w * g.ax + 0.5, g.py - g.h * g.ay + 0.5)"))?)?;
        line.StartAnimation(h!("Size"), &expr(h!("Vector2(Max(g.w - 1, 0), Max(g.h - 1, 0))"))?)?;
        line.StartAnimation(h!("CornerRadius"), &expr(h!("Vector2(Max(Min(g.r, g.h / 2) - 0.5, 0), Max(Min(g.r, g.h / 2) - 0.5, 0))"))?)?;
        let shape = c.CreateSpriteShapeWithGeometry(&line)?;
        shape.SetStrokeThickness(1.0)?;
        rim.Shapes()?.Append(&shape)?;

        let kids = root.Children()?;
        kids.InsertAtTop(&shadow)?;
        kids.InsertAtTop(&body)?;
        kids.InsertAtTop(&rim)?;
        kids.InsertAtTop(&above)?;
        root.SetIsVisible(false)?;
        Ok(Glass {
            gfx: gfx.clone(),
            root,
            props,
            backdrop,
            tint,
            shadow,
            rim,
            content,
            above,
            anchor: Cell::new((0.0, 0.0)),
            values: RefCell::new([Animated::new(0.0); 5]),
            visible: Cell::new(false),
            pressed: Cell::new(false),
            lifted: Cell::new(0.0),
            fade_until: Cell::new(None),
            mouth: Cell::new(None),
            frost: RefCell::new(None),
            notch: RefCell::new(None),
            live: Cell::new(false),
            life: Cell::new(1.0),
            shade: Cell::new((0.0, Color::BLACK)),
            falls: RefCell::new(None),
            opened: RefCell::new(None),
        })
    }

    /// For glass that lies on other glass. The live backdrop only knows what is behind the window, so
    /// without this the text underneath would shine through. Call it before `style`.
    pub fn over(&self) -> Result<()> {
        let v = self.gfx.compositor.CreateSpriteVisual()?;
        v.StartAnimation(h!("Offset"), &self.expr(h!("Vector3(g.px - g.w * g.ax, g.py - g.h * g.ay, 0)"))?)?;
        v.StartAnimation(h!("Size"), &self.expr(h!("Vector2(g.w, g.h)"))?)?;
        self.backdrop.Parent()?.Children()?.InsertAbove(&v, &self.backdrop)?;
        self.frost.replace(Some(v));
        Ok(())
    }
    /// A formula in which `g` is the shape.
    fn expr(&self, e: &HSTRING) -> Result<ExpressionAnimation> {
        let x = self.gfx.compositor.CreateExpressionAnimationWithExpression(e)?;
        x.SetReferenceParameter(h!("g"), &self.props)?;
        Ok(x)
    }

    /// Only another shadow.
    pub fn darken(&self, s: &GlassStyle, colour: Color) -> Result<()> {
        self.shade.set((s.shadow_reach, colour));
        self.falls.replace(Some((s.shadow.clone(), None)));
        self.fall()
    }
    /// Take the shadow that fits how high the glass is going to be.
    fn fall(&self) -> Result<()> {
        let h = self.target().rect.h;
        let mut falls = self.falls.borrow_mut();
        let Some((s, now)) = falls.as_mut() else { return Ok(()) };
        let low = h > 0.0 && h < s.from;
        if now.replace(low) == Some(low) {
            return Ok(());
        }
        self.shadow.SetBrush(if low { &s.low } else { &s.high })?;
        let r = self.shade.get().0;
        let down = (r * if low { 0.09 } else { 0.18 }).round();
        self.shadow.StartAnimation(h!("Offset"), &self.expr(&HSTRING::from(format!("Vector3(g.px - g.w * g.ax - {r}, g.py - g.h * g.ay - {r} + {down}, 0)")))?)
    }
    pub fn style(&self, s: &GlassStyle, p: &Palette) -> Result<()> {
        let c = &self.gfx.compositor;
        // They are made of what changes here. Whoever wants them asks again.
        self.notch(None)?;
        self.open(None, 0.0)?;
        match &s.backdrop {
            Backdrop::Live => {
                if let Ok(behind) = c.CreateHostBackdropBrush() {
                    // Raw blur washes colours out; put some life back.
                    let src = CompositionEffectSourceParameter::Create(h!("behind"))?;
                    let fx = Effect::saturation(src.cast::<IGraphicsEffectSource>()?, p.saturation);
                    let brush = c.CreateEffectFactory(&fx)?.CreateBrush()?;
                    brush.SetSourceParameter(h!("behind"), &behind)?;
                    self.backdrop.SetBrush(&brush)?;
                } else {
                    self.backdrop.SetBrush(&c.CreateColorBrushWithColor(ui_color(p.solid))?)?;
                }
            }
            Backdrop::Wallpaper(b) => self.backdrop.SetBrush(b)?,
            Backdrop::Solid => self.backdrop.SetBrush(&c.CreateColorBrushWithColor(ui_color(p.solid))?)?,
        }
        if let Some(f) = &*self.frost.borrow() {
            let live = matches!(s.backdrop, Backdrop::Live);
            if live {
                let src = CompositionEffectSourceParameter::Create(h!("below"))?;
                let brush = c.CreateEffectFactory(&Effect::blur(src.cast::<IGraphicsEffectSource>()?, s.shadow_reach * 0.6))?.CreateBrush()?;
                brush.SetSourceParameter(h!("below"), &c.CreateBackdropBrush()?)?;
                f.SetBrush(&brush)?;
            }
            f.SetIsVisible(live)?;
        }
        // The wallpaper is drawn as if the sprite were the whole screen.
        let expr = |e: &HSTRING| self.expr(e);
        self.live.set(matches!(s.backdrop, Backdrop::Live));
        self.life.set(p.saturation);
        self.shade.set((s.shadow_reach, p.shadow));
        if let Backdrop::Wallpaper(_) = s.backdrop {
            self.backdrop.StopAnimation(h!("Offset"))?;
            self.backdrop.StopAnimation(h!("Size"))?;
            self.backdrop.SetOffset(Vector3::default())?;
            self.backdrop.SetSize(self.rim.Size()?)?;
        } else {
            self.backdrop.StartAnimation(h!("Offset"), &expr(h!("Vector3(g.px - g.w * g.ax, g.py - g.h * g.ay, 0)"))?)?;
            self.backdrop.StartAnimation(h!("Size"), &expr(h!("Vector2(g.w, g.h)"))?)?;
        }
        let tint = c.CreateLinearGradientBrush()?;
        tint.SetStartPoint(Vector2 { X: 0.0, Y: 0.0 })?;
        tint.SetEndPoint(Vector2 { X: 0.0, Y: 1.0 })?;
        for (at, col) in p.stops() {
            tint.ColorStops()?.Append(&c.CreateColorGradientStopWithOffsetAndColor(at, ui_color(col))?)?;
        }
        self.tint.SetBrush(&tint)?;

        let rim = c.CreateLinearGradientBrush()?;
        rim.SetStartPoint(Vector2 { X: 0.0, Y: 0.0 })?;
        let (stops, slant) = p.edge();
        rim.SetEndPoint(Vector2 { X: slant as u8 as f32, Y: 1.0 })?;
        for (at, col) in stops {
            rim.ColorStops()?.Append(&c.CreateColorGradientStopWithOffsetAndColor(at, ui_color(col))?)?;
        }
        self.rim.Shapes()?.GetAt(0)?.cast::<CompositionSpriteShape>()?.SetStrokeBrush(&rim)?;

        self.darken(s, p.shadow)?;
        let r = s.shadow_reach;
        self.shadow.StartAnimation(h!("Size"), &expr(&HSTRING::from(format!("Vector2(g.w + {}, g.h + {})", r * 2.0, r * 2.0)))?)
    }

    /// Only what is written on it, without the glass.
    pub fn bare(&self, on: bool) -> Result<()> {
        for v in [&self.backdrop, &self.tint, &self.shadow] {
            v.SetIsVisible(!on)?;
        }
        self.rim.SetIsVisible(!on)
    }

    /// It follows the shape like the glass does, so it grows along.
    /// `by`: how far the bar is from its place, as `y`. It hangs on that border, wherever it is.
    pub fn notch(&self, n: Option<(Notch, &CompositionPropertySet)>) -> Result<()> {
        if self.notch.borrow().as_ref().map(|x| (x.0, &x.1)) == n {
            return Ok(());
        }
        let kids = self.root.Children()?;
        if let Some((_, _, v)) = self.notch.take() {
            kids.Remove(&v)?;
        }
        let Some((n, by)) = n else { return Ok(()) };
        let c = &self.gfx.compositor;
        let all = self.rim.Size()?;
        let follow = |v: &Visual, up: f32, sign: f32| -> Result<()> { v.StartAnimation(h!("Offset"), &formula(c, (&self.props, by), &format!("Vector3(0, {up:?} + {sign:?} * b.y, 0)"))?) };
        // Everything in here counts from the border, and what is above that is cut off.
        let below = |from: f32| -> Result<ContainerVisual> {
            let v = c.CreateContainerVisual()?;
            follow(&v.cast()?, n.edge + from, 1.0)?;
            v.SetSize(all)?;
            v.SetClip(&c.CreateInsetClip()?)?;
            Ok(v)
        };
        let glass = |clip: &CompositionGeometricClip| -> Result<ContainerVisual> {
            let v = c.CreateContainerVisual()?;
            v.SetSize(all)?;
            v.SetClip(clip)?;
            // As large as the screen, which is what the picture of a wallpaper is made for. What is behind right
            // now would be blurred up to the border only, and that would show. There the bar does it for both.
            let back = if self.live.get() { None } else { Some(self.backdrop.Brush()?) };
            for brush in back.into_iter().chain([c.CreateColorBrushWithColor(ui_color(n.tint))?.cast()?]) {
                let s = c.CreateSpriteVisual()?;
                s.SetBrush(&brush)?;
                follow(&s.cast()?, -n.edge, -1.0)?;
                s.SetSize(all)?;
                v.Children()?.InsertAtTop(&s)?;
            }
            Ok(v)
        };
        let shape = |g: &CompositionGeometry| -> Result<CompositionSpriteShape> {
            let s = c.CreateSpriteShapeWithGeometry(g)?;
            s.SetStrokeBrush(&c.CreateColorBrushWithColor(ui_color(n.line))?)?;
            s.SetStrokeThickness(1.0)?;
            Ok(s)
        };
        let out = c.CreateContainerVisual()?;
        let inner = below(0.0)?;
        inner.Children()?.InsertAtTop(&glass(&c.CreateGeometricClipWithGeometry(&n.body(c, (&self.props, by), 0.0, 0.0)?)?)?)?;
        out.Children()?.InsertAtTop(&inner)?;
        // Its line begins where the curves end.
        let sides = c.CreateShapeVisual()?;
        follow(&sides.cast()?, n.edge + n.flare.1, 1.0)?;
        sides.SetSize(all)?;
        sides.Shapes()?.Append(&shape(&n.body(c, (&self.props, by), 0.5, n.flare.1)?.cast()?)?)?;
        out.Children()?.InsertAtTop(&sides)?;
        // That of the bar is one pixel wide and lies just above its border.
        const ROOM: f32 = 2.0;
        let lines = c.CreateShapeVisual()?;
        follow(&lines.cast()?, n.edge - ROOM, 1.0)?;
        lines.SetSize(Vector2 { X: all.X, Y: n.flare.1 + ROOM })?;
        for left in [true, false] {
            let hole = c.CreateGeometricClipWithGeometry(&c.CreatePathGeometryWithPath(&curve(&self.gfx, n.flare, left, false)?)?)?;
            hole.StartAnimation(h!("Offset"), &self.expr(&HSTRING::from(format!("Vector2({}, 0)", n.beside(left, 0.0))))?)?;
            inner.Children()?.InsertAtTop(&glass(&hole)?)?;
            let l = shape(&c.CreatePathGeometryWithPath(&curve(&self.gfx, (n.flare.0 + 0.5, n.flare.1 + 0.5), left, true)?)?.cast()?)?;
            l.StartAnimation(h!("Offset"), &self.expr(&HSTRING::from(format!("Vector2({}, {:?})", n.beside(left, 0.5), ROOM - 0.5)))?)?;
            lines.Shapes()?.Append(&l)?;
        }
        out.Children()?.InsertAtTop(&lines)?;
        kids.InsertAtBottom(&out)?;
        self.notch.replace(Some((n, by.clone(), out)));
        Ok(())
    }
    /// For the bar it comes out of.
    pub fn mouth(&self) -> Option<Mouth> {
        self.notch.borrow().as_ref().map(|(n, by, _)| Mouth { of: self.props.clone(), by: by.clone(), n: *n })
    }
    /// The bar with the notch, as one shape in one colour.
    fn form(&self, m: &Mouth, colour: Color) -> Result<CompositionVisualSurface> {
        let c = &self.gfx.compositor;
        let all = self.rim.Size()?;
        let paint = c.CreateColorBrushWithColor(ui_color(colour))?;
        let filled = |v: &ShapeVisual, g: &CompositionGeometry| -> Result<CompositionSpriteShape> {
            let s = c.CreateSpriteShapeWithGeometry(g)?;
            s.SetFillBrush(&paint)?;
            v.Shapes()?.Append(&s)?;
            Ok(s)
        };
        let form = c.CreateContainerVisual()?;
        form.SetSize(all)?;
        let bar = c.CreateShapeVisual()?;
        bar.SetSize(all)?;
        let g = c.CreateRoundedRectangleGeometry()?;
        g.StartAnimation(h!("Offset"), &self.expr(h!("Vector2(g.px - g.w * g.ax, g.py - g.h * g.ay)"))?)?;
        g.StartAnimation(h!("Size"), &self.expr(h!("Vector2(g.w, g.h)"))?)?;
        g.StartAnimation(h!("CornerRadius"), &self.expr(h!("Vector2(Min(g.r, g.h / 2), Min(g.r, g.h / 2))"))?)?;
        filled(&bar, &g.cast()?)?;
        let below = c.CreateShapeVisual()?;
        below.SetOffset(Vector3 { X: 0.0, Y: m.n.edge, Z: 0.0 })?;
        below.SetSize(Vector2 { X: all.X, Y: (all.Y - m.n.edge).max(1.0) })?;
        filled(&below, &m.n.body(c, (&m.of, &m.by), 0.0, 0.0)?.cast()?)?;
        for left in [true, false] {
            let s = filled(&below, &c.CreatePathGeometryWithPath(&curve(&self.gfx, m.n.flare, left, false)?)?.cast()?)?;
            s.StartAnimation(h!("Offset"), &formula(c, (&m.of, &m.by), &format!("Vector2({}, 0)", m.n.beside(left, 0.0)))?)?;
        }
        form.Children()?.InsertAtTop(&bar)?;
        form.Children()?.InsertAtTop(&below)?;
        let seen = c.CreateVisualSurface()?;
        seen.SetSourceVisual(&form)?;
        seen.SetSourceSize(all)?;
        Ok(seen)
    }
    /// That as a brush, not stretched.
    fn stamp(&self, m: &Mouth, colour: Color) -> Result<CompositionSurfaceBrush> {
        let b = self.gfx.compositor.CreateSurfaceBrushWithSurface(&self.form(m, colour)?)?;
        b.SetStretch(CompositionStretch::None)?;
        b.SetHorizontalAlignmentRatio(0.0)?;
        b.SetVerticalAlignmentRatio(0.0)?;
        Ok(b)
    }
    /// The shadow of both, as `shadow_pixels` has it for a plain box: a wide soft one, and a tight one at the edge.
    fn cast(&self, m: &Mouth, lower: f32) -> Result<Vec<SpriteVisual>> {
        let c = &self.gfx.compositor;
        let all = self.rim.Size()?;
        let (reach, colour) = self.shade.get();
        let stamp = self.stamp(m, colour.alpha(1.0))?;
        stamp.SetOffset(Vector2 { X: 0.0, Y: (reach * 0.18).round() })?;
        let mut out = vec![];
        for (wide, strong) in [(0.28, 0.84), (0.096, 0.6)] {
            let src = CompositionEffectSourceParameter::Create(h!("form"))?;
            let brush = c.CreateEffectFactory(&Effect::blur(src.cast::<IGraphicsEffectSource>()?, reach * wide))?.CreateBrush()?;
            brush.SetSourceParameter(h!("form"), &stamp)?;
            let v = c.CreateSpriteVisual()?;
            v.SetBrush(&brush)?;
            v.SetOpacity((strong * colour.a).min(1.0))?;
            v.StartAnimation(h!("Size"), &formula(c, (&m.of, &m.by), &format!("Vector2({:?}, Min(Max(g.py + g.h * (1 - g.ay) - b.y, {lower:?}) + {:?}, {:?}))", all.X, reach * 2.0, all.Y))?)?;
            out.push(v);
        }
        Ok(out)
    }
    /// What is behind, blurred, for the bar and for the notch: one picture, cut out along both. As two of them they
    /// would each end at the border, and it would be seen there.
    fn joint(&self, m: &Mouth, lower: f32) -> Result<SpriteVisual> {
        let c = &self.gfx.compositor;
        let all = self.rim.Size()?;
        let mask = self.stamp(m, Color::WHITE)?;
        let source = |n: &HSTRING| CompositionEffectSourceParameter::Create(n)?.cast::<IGraphicsEffectSource>();
        let fx = Effect::saturation(source(h!("behind"))?, self.life.get());
        let brush = c.CreateEffectFactory(&Effect::masked(fx.cast()?, source(h!("form"))?))?.CreateBrush()?;
        brush.SetSourceParameter(h!("behind"), &c.CreateHostBackdropBrush()?)?;
        brush.SetSourceParameter(h!("form"), &mask)?;
        let v = c.CreateSpriteVisual()?;
        v.SetBrush(&brush)?;
        // Not the whole screen, for that is a lot to blur. With some room, so that its own end is not seen.
        v.StartAnimation(h!("Size"), &formula(c, (&m.of, &m.by), &format!("Vector2({:?}, Min(Max(g.py + g.h * (1 - g.ay) - b.y, {lower:?}) + 90, {:?}))", all.X, all.Y))?)?;
        Ok(v)
    }
    /// Let `y` be how far this one is from its place, at every moment.
    pub fn tell(&self, y: &CompositionPropertySet) -> Result<()> {
        let x = self.gfx.compositor.CreateExpressionAnimationWithExpression(h!("v.Offset.Y"))?;
        x.SetReferenceParameter(h!("v"), &self.root)?;
        y.StartAnimation(h!("y"), &x)
    }
    /// Leave the lower border open there: `lower` is where it is.
    pub fn open(&self, m: Option<&Mouth>, lower: f32) -> Result<()> {
        let mut now = self.opened.borrow_mut();
        if now.as_ref().map(|o| (&o.0, o.1)) == m.map(|m| (m, lower)) {
            return Ok(());
        }
        if let Some((_, _, more)) = now.take() {
            self.backdrop.SetOpacity(1.0)?;
            self.shadow.SetOpacity(1.0)?;
            self.rim.SetClip(None)?;
            for v in more {
                self.root.Children()?.Remove(&v)?;
            }
        }
        let Some(m) = m else { return Ok(()) };
        let c = &self.gfx.compositor;
        let all = self.rim.Size()?;
        let from = || formula(c, (&m.of, &m.by), &m.n.beside(true, 0.0));
        let to = || formula(c, (&m.of, &m.by), &m.n.beside(false, -m.n.flare.0));
        let line = self.rim.Shapes()?.GetAt(0)?.cast::<CompositionSpriteShape>()?;
        let again = || -> Result<ShapeVisual> {
            let v = c.CreateShapeVisual()?;
            v.SetSize(all)?;
            let s = c.CreateSpriteShapeWithGeometry(&line.Geometry()?)?;
            s.SetStrokeBrush(&line.StrokeBrush()?)?;
            s.SetStrokeThickness(1.0)?;
            v.Shapes()?.Append(&s)?;
            self.root.Children()?.InsertAbove(&v, &self.rim)?;
            Ok(v)
        };
        // To the left of it, to the right, and what is above it.
        let clip = |v: &ShapeVisual, b: f32| -> Result<RectangleClip> {
            let k = c.CreateRectangleClipWithSides(0.0, 0.0, all.X, b)?;
            v.SetClip(&k)?;
            Ok(k)
        };
        let (right, over) = (again()?, again()?);
        clip(&self.rim, all.Y)?.StartAnimation(h!("Right"), &from()?)?;
        clip(&right, all.Y)?.StartAnimation(h!("Left"), &to()?)?;
        let k = clip(&over, lower - 1.5)?;
        k.StartAnimation(h!("Left"), &from()?)?;
        k.StartAnimation(h!("Right"), &to()?)?;
        let mut more: Vec<Visual> = vec![right.cast()?, over.cast()?];
        for v in self.cast(m, lower)? {
            self.root.Children()?.InsertAbove(&v, &self.shadow)?;
            more.push(v.cast()?);
        }
        self.shadow.SetOpacity(0.0)?;
        if self.live.get() {
            let v = self.joint(m, lower)?;
            // Over the shadow.
            self.root.Children()?.InsertBelow(&v, &self.backdrop.Parent()?)?;
            self.backdrop.SetOpacity(0.0)?;
            more.push(v.cast()?);
        }
        *now = Some((m.clone(), lower, more));
        Ok(())
    }

    pub fn resize_overlay(&self, w: f32, h: f32) -> Result<()> {
        let s = Vector2 { X: w, Y: h };
        self.rim.SetSize(s)?;
        self.content.Parent()?.cast::<Visual>()?.SetSize(s)
    }

    /// Tie content of size `w`×`h` to the resting point: while the glass grows from its bottom
    /// edge the content stays on that edge and is only uncovered.
    pub fn pin(&self, v: &ContainerVisual, w: f32, h: f32) -> Result<()> {
        v.SetSize(Vector2 { X: w, Y: h })?;
        let x = self.gfx.compositor.CreateExpressionAnimationWithExpression(&HSTRING::from(format!("Vector3(g.px - {w} * g.ax, g.py - {h} * g.ay, 0)")))?;
        x.SetReferenceParameter(h!("g"), &self.props)?;
        v.StartAnimation(h!("Offset"), &x)
    }

    /// The same for what belongs to the lower edge: it goes along with that edge while the glass changes its height.
    pub fn pin_low(&self, v: &ContainerVisual, w: f32, h: f32) -> Result<()> {
        v.SetSize(Vector2 { X: w, Y: h })?;
        let x = self.gfx.compositor.CreateExpressionAnimationWithExpression(&HSTRING::from(format!("Vector3(g.px - {w} * g.ax, g.py + g.h * (1 - g.ay) - {h}, 0)")))?;
        x.SetReferenceParameter(h!("g"), &self.props)?;
        v.StartAnimation(h!("Offset"), &x)
    }

    fn numbers(&self, s: Shape) -> [f32; 5] {
        let (ax, ay) = self.anchor.get();
        [s.rect.x + s.rect.w * ax, s.rect.y + s.rect.h * ay, s.rect.w, s.rect.h, s.radius]
    }

    /// Change the resting point without moving anything.
    pub fn set_anchor(&self, ax: f32, ay: f32) -> Result<()> {
        if self.anchor.get() == (ax, ay) {
            return Ok(());
        }
        let now = Instant::now();
        let shape = self.shape(now);
        self.anchor.set((ax, ay));
        self.props.InsertScalar(h!("ax"), ax)?;
        self.props.InsertScalar(h!("ay"), ay)?;
        self.move_to(shape, None)
    }

    /// Head for a shape. `None` jumps there.
    pub fn move_to(&self, s: Shape, spring: Option<Spring>) -> Result<()> {
        let now = Instant::now();
        let target = self.numbers(s);
        let mut vals = self.values.borrow_mut();
        for (i, a) in vals.iter_mut().enumerate() {
            if a.target() == target[i] && (spring.is_some() || a.settled(now)) {
                continue;
            }
            drive(&self.gfx.compositor, &self.props, NAMES[i], a, target[i], spring, now)?;
        }
        drop(vals);
        self.fall()
    }
    /// Where it is on screen right now.
    pub fn shape(&self, now: Instant) -> Shape {
        let v = self.values.borrow();
        let [px, py, w, h, r] = [0, 1, 2, 3, 4].map(|i| v[i].value(now));
        let (ax, ay) = self.anchor.get();
        Shape { rect: rect(px - w * ax, py - h * ay, w, h), radius: r }
    }
    pub fn target(&self) -> Shape {
        let v = self.values.borrow();
        let [px, py, w, h, r] = [0, 1, 2, 3, 4].map(|i| v[i].target());
        let (ax, ay) = self.anchor.get();
        Shape { rect: rect(px - w * ax, py - h * ay, w, h), radius: r }
    }
    pub fn settled(&self, now: Instant) -> bool {
        self.values.borrow().iter().all(|v| v.settled(now))
    }
    pub fn visible(&self) -> bool {
        self.visible.get()
    }
    pub fn show(&self) -> Result<()> {
        self.visible.set(true);
        self.fade_until.set(None);
        self.mouth.set(None);
        self.root.SetIsVisible(true)?;
        fade(&self.root, None, 1.0, Duration::ZERO, Duration::ZERO)?;
        scale(&self.root, None, 1.0, None, Duration::ZERO)
    }
    pub fn hide(&self) -> Result<()> {
        self.visible.set(false);
        self.fade_until.set(None);
        self.root.SetIsVisible(false)
    }
    /// Give way a little under the finger.
    pub fn press(&self, down: bool, on: Option<Spring>) -> Result<()> {
        if self.pressed.replace(down) == down {
            return Ok(());
        }
        let r = self.target().rect;
        self.root.SetCenterPoint(Vector3 { X: r.cx(), Y: r.cy(), Z: 0.0 })?;
        scale(&self.root, None, if down { 0.955 } else { 1.0 }, on, Duration::ZERO)
    }
    /// Rise towards the pointer by `dy` pixels; 0 to lie down again.
    pub fn lift(&self, dy: f32, on: Option<Spring>) -> Result<()> {
        if self.lifted.replace(dy) == dy {
            return Ok(());
        }
        go(&self.root, h!("Offset.Y"), None, dy, on, Duration::ZERO)
    }
    /// The point that stays while the glass grows, for expressions about it.
    pub(crate) fn rest(&self, v: &Visual) -> Result<()> {
        let x = self.gfx.compositor.CreateExpressionAnimationWithExpression(h!("Vector3(g.px, g.py, 0)"))?;
        x.SetReferenceParameter(h!("g"), &self.props)?;
        v.StartAnimation(h!("CenterPoint"), &x)
    }
    pub fn anchor(&self) -> (f32, f32) {
        self.anchor.get()
    }
    /// Fade and scale in from the point nearest its owner.
    pub fn pop_in(&self, from: (f32, f32), time: Duration) -> Result<()> {
        self.show()?;
        if time.is_zero() {
            return Ok(());
        }
        self.root.SetCenterPoint(Vector3 { X: from.0, Y: from.1, Z: 0.0 })?;
        fade(&self.root, Some(0.0), 1.0, time, Duration::ZERO)?;
        zoom(&self.root, Some(0.86), 1.0, time)
    }
    /// Pour out of a point: first a narrow stream, then it fills its place. `down` drives the way out, `wide` the sides.
    pub fn pour_in(&self, from: (f32, f32), down: Option<Spring>, wide: Option<Spring>, time: Duration) -> Result<()> {
        self.show()?;
        if time.is_zero() {
            return Ok(());
        }
        self.root.SetCenterPoint(Vector3 { X: from.0, Y: from.1, Z: 0.0 })?;
        self.mouth.set(Some(from));
        fade(&self.root, Some(0.0), 1.0, time.mul_f32(0.6), Duration::ZERO)?;
        go(&self.root, h!("Scale.Y"), Some(0.12), 1.0, down, Duration::ZERO)?;
        go(&self.root, h!("Scale.X"), Some(0.35), 1.0, wide, Duration::ZERO)
    }
    /// It belongs to another button now.
    pub fn belongs_to(&self, from: (f32, f32)) {
        if self.mouth.get().is_some() {
            self.mouth.set(Some(from));
        }
    }
    /// Go away: back into the button it came out of, if there is one.
    pub fn pop_out(&self, time: Duration) -> Result<()> {
        if time.is_zero() || !self.visible() {
            return self.hide();
        }
        self.visible.set(false);
        self.fade_until.set(Some(Instant::now() + time));
        let Some(from) = self.mouth.get() else {
            fade(&self.root, None, 0.0, time, Duration::ZERO)?;
            return zoom(&self.root, None, 0.92, time);
        };
        self.root.SetCenterPoint(Vector3 { X: from.0, Y: from.1, Z: 0.0 })?;
        fade(&self.root, None, 0.0, time.mul_f32(0.55), time.mul_f32(0.45))?;
        let c = self.root.Compositor()?;
        let on = c.CreateCubicBezierEasingFunction(Vector2 { X: 0.45, Y: 0.0 }, Vector2 { X: 0.4, Y: 1.0 })?;
        for (n, to) in [(h!("Scale.X"), 0.35), (h!("Scale.Y"), 0.1)] {
            let a = c.CreateScalarKeyFrameAnimation()?;
            a.InsertKeyFrameWithEasingFunction(1.0, to, &on)?;
            a.SetDuration(span(time))?;
            self.root.StartAnimation(n, &a)?;
        }
        Ok(())
    }
    /// On its way out, but still to be seen.
    pub fn leaving(&self) -> bool {
        self.fade_until.get().is_some()
    }
    /// Finish a `pop_out`. Returns when to call again.
    pub fn tick(&self, now: Instant) -> Result<Option<Instant>> {
        match self.fade_until.get() {
            Some(t) if now >= t => self.hide().map(|_| None),
            other => Ok(other),
        }
    }
}

/// Run one number on a spring in the compositor, starting from where it is and how fast it moves.
pub fn drive(c: &Compositor, props: &CompositionPropertySet, name: &HSTRING, a: &mut Animated, target: f32, spring: Option<Spring>, now: Instant) -> Result<()> {
    let from = a.value(now);
    let v = a.go(now, target, spring);
    match spring {
        Some(s) if !a.settled(now) => {
            let x = c.CreateSpringScalarAnimation()?;
            x.SetDampingRatio(s.zeta)?;
            x.SetPeriod(span(s.period()))?;
            x.SetInitialValue(&single(from)?)?;
            x.SetInitialVelocity(v)?;
            x.SetFinalValue(&single(target)?)?;
            props.StartAnimation(name, &x)
        }
        _ => {
            props.InsertScalar(name, target)?;
            put(props, name, target)
        }
    }
}

pub fn fade(v: &impl Interface, from: Option<f32>, to: f32, time: Duration, delay: Duration) -> Result<()> {
    let v: Visual = v.cast()?;
    if time.is_zero() {
        v.SetOpacity(to)?;
        return put(&v, h!("Opacity"), to);
    }
    let c = v.Compositor()?;
    let a = c.CreateScalarKeyFrameAnimation()?;
    if let Some(f) = from {
        a.InsertKeyFrame(0.0, f)?;
    }
    a.InsertKeyFrameWithEasingFunction(1.0, to, &ease(&c)?)?;
    a.SetDuration(span(time))?;
    if !delay.is_zero() {
        a.SetDelayTime(span(delay))?;
        a.SetDelayBehavior(AnimationDelayBehavior::SetInitialValueBeforeDelay)?;
    }
    v.StartAnimation(h!("Opacity"), &a)
}

/// Both sides of a visual's size, each animated on its own: other movements touch only one of them.
const SIDES: [&HSTRING; 2] = [h!("Scale.X"), h!("Scale.Y")];

pub fn zoom(v: &impl Interface, from: Option<f32>, to: f32, time: Duration) -> Result<()> {
    let v: Visual = v.cast()?;
    let c = v.Compositor()?;
    let a = c.CreateScalarKeyFrameAnimation()?;
    if let Some(f) = from {
        a.InsertKeyFrame(0.0, f)?;
    }
    a.InsertKeyFrameWithEasingFunction(1.0, to, &ease(&c)?)?;
    a.SetDuration(span(time.max(Duration::from_millis(1))))?;
    SIDES.iter().try_for_each(|n| v.StartAnimation(n, &a))
}

/// Set one number of something that may be moving, at once. An animation surely takes the place of
/// the one before. A value set after stopping that one can get lost, because the compositor skips
/// what it believes to be there already and does not know where the animation has got to.
pub fn put(o: &impl Interface, name: &HSTRING, v: f32) -> Result<()> {
    let o: CompositionObject = o.cast()?;
    let a = o.Compositor()?.CreateScalarKeyFrameAnimation()?;
    a.InsertKeyFrame(0.0, v)?;
    a.InsertKeyFrame(1.0, v)?;
    a.SetDuration(span(Duration::from_millis(1)))?;
    o.StartAnimation(name, &a)
}

/// Send one number of something to a value: on a spring that starts from where it is, as fast as it
/// moves, or from `from`; without a spring at once. It sets out `after` a while.
pub fn go(o: &impl Interface, name: &HSTRING, from: Option<f32>, to: f32, on: Option<Spring>, after: Duration) -> Result<()> {
    let o: CompositionObject = o.cast()?;
    let c = o.Compositor()?;
    // A spring without a way to go would not even start, and leave everything as it is.
    let Some(s) = on.filter(|_| from != Some(to)) else {
        return put(&o, name, to);
    };
    let a = c.CreateSpringScalarAnimation()?;
    a.SetDampingRatio(s.zeta)?;
    a.SetPeriod(span(s.period()))?;
    a.SetFinalValue(&single(to)?)?;
    if let Some(f) = from {
        a.SetInitialValue(&single(f)?)?;
    }
    if !after.is_zero() {
        a.SetDelayTime(span(after))?;
        a.SetDelayBehavior(AnimationDelayBehavior::SetInitialValueBeforeDelay)?;
    }
    o.StartAnimation(name, &a)
}
pub fn scale(v: &impl Interface, from: Option<f32>, to: f32, on: Option<Spring>, after: Duration) -> Result<()> {
    SIDES.iter().try_for_each(|n| go(v, n, from, to, on, after))
}

/// Quick start, long soft landing.
pub fn ease(c: &Compositor) -> Result<CubicBezierEasingFunction> {
    c.CreateCubicBezierEasingFunction(Vector2 { X: 0.16, Y: 1.0 }, Vector2 { X: 0.3, Y: 1.0 })
}
