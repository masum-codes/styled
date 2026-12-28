//! What makes the bar feel alive: coming out from under the pointer, icons that dive and surface,
//! light spreading from a click. All of it runs in the compositor. Sizes are physical pixels.
use crate::glass::{fade, go, scale, single, span, ui_color, Glass};
use crate::{Bitmap, Gfx, Painter};
use styled_motion::Spring;
use styled_shapes::color::Color;
use styled_shapes::Rect;
use std::cell::Cell;
use std::rc::Rc;
use std::time::{Duration, Instant};
use windows::core::*;
use windows::UI::Composition::*;
use windows_numerics::{Vector2, Vector3};

/// How far something is from its place, and how large.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Away {
    pub x: f32,
    pub y: f32,
    pub scale: f32,
}

/// Takes a piece of glass over the edge of the screen and back. What the glass does by itself
/// happens inside, so neither has to know about the other.
pub struct Carrier {
    pub visual: ContainerVisual,
    /// From when on nothing of it can be seen.
    gone: Cell<Option<Instant>>,
}

impl Carrier {
    pub fn new(gfx: &Gfx, glass: &Glass) -> Result<Carrier> {
        let visual = gfx.compositor.CreateContainerVisual()?;
        visual.Children()?.InsertAtTop(&glass.root)?;
        glass.rest(&visual.cast()?)?;
        Ok(Carrier { visual, gone: Cell::new(None) })
    }
    /// Out of sight, at once.
    pub fn stow(&self) -> Result<()> {
        self.gone.set(Some(Instant::now()));
        fade(&self.visual, None, 0.0, Duration::ZERO, Duration::ZERO)
    }
    /// Come from there to where it belongs. If it has not quite left yet, it just turns around.
    pub fn enter(&self, from: Away, on: Option<Spring>, after: Duration, time: Duration) -> Result<()> {
        let hidden = self.gone.take().is_some_and(|t| Instant::now() >= t);
        let start = |v| hidden.then_some(v);
        let after = if hidden { after } else { Duration::ZERO };
        go(&self.visual, h!("Offset.X"), start(from.x), 0.0, on, after)?;
        go(&self.visual, h!("Offset.Y"), start(from.y), 0.0, on, after)?;
        scale(&self.visual, start(from.scale), 1.0, on, after)?;
        fade(&self.visual, start(0.0), 1.0, time, after)
    }
    /// Go there and disappear.
    pub fn leave(&self, to: Away, on: Option<Spring>, after: Duration, time: Duration) -> Result<()> {
        self.gone.set(Some(Instant::now() + after + time));
        go(&self.visual, h!("Offset.X"), None, to.x, on, after)?;
        go(&self.visual, h!("Offset.Y"), None, to.y, on, after)?;
        scale(&self.visual, None, to.scale, on, after)?;
        fade(&self.visual, None, 0.0, time, after)
    }
}

/// Go under, `down` pixels deep, and surface again a little larger than life.
pub fn dive(v: &Visual, down: f32, time: Duration) -> Result<()> {
    if time.is_zero() {
        return Ok(());
    }
    let c = v.Compositor()?;
    let under = c.CreateCubicBezierEasingFunction(Vector2 { X: 0.4, Y: 0.0 }, Vector2 { X: 0.6, Y: 1.0 })?;
    let up = c.CreateCubicBezierEasingFunction(Vector2 { X: 0.2, Y: 0.8 }, Vector2 { X: 0.3, Y: 1.0 })?;
    // The deeper, the smaller and paler it looks.
    let deep = (down.abs() / 8.0).min(1.0);
    let move_through = |name: &HSTRING, rest: f32, low: f32, high: f32| -> Result<()> {
        let a = c.CreateScalarKeyFrameAnimation()?;
        for (t, x, e) in [(0.24, low, &under), (0.56, high, &up), (1.0, rest, &under)] {
            a.InsertKeyFrameWithEasingFunction(t, x, e)?;
        }
        a.SetDuration(span(time))?;
        v.StartAnimation(name, &a)
    };
    move_through(h!("Offset.Y"), 0.0, down, 0.0)?;
    move_through(h!("Scale.X"), 1.0, 1.0 - 0.3 * deep, 1.0 + 0.1 * deep)?;
    move_through(h!("Scale.Y"), 1.0, 1.0 - 0.3 * deep, 1.0 + 0.1 * deep)?;
    move_through(h!("Opacity"), 1.0, 1.0 - 0.35 * deep, 1.0)
}
/// A ring of light that runs outwards from the middle of something `w`×`h`, as on water. It sets out `after` a while
/// and is gone when `time` is over.
pub fn ring(gfx: &Gfx, (w, h): (f32, f32), reach: f32, col: Color, after: Duration, time: Duration) -> Result<SpriteVisual> {
    let c = &gfx.compositor;
    let b = c.CreateRadialGradientBrush()?;
    for (at, k) in [(0.0, 0.0), (0.6, 0.05), (0.84, 1.0), (0.92, 0.5), (1.0, 0.0)] {
        b.ColorStops()?.Append(&c.CreateColorGradientStopWithOffsetAndColor(at, ui_color(col.alpha(col.a * k)))?)?;
    }
    let v = c.CreateSpriteVisual()?;
    v.SetSize(Vector2 { X: reach * 2.0, Y: reach * 2.0 })?;
    v.SetOffset(Vector3 { X: w / 2.0 - reach, Y: h / 2.0 - reach, Z: 0.0 })?;
    v.SetCenterPoint(Vector3 { X: reach, Y: reach, Z: 0.0 })?;
    v.SetBrush(&b)?;
    v.SetOpacity(0.0)?;
    let total = time.as_secs_f32().max(0.001);
    let start = (after.as_secs_f32() / total).clamp(0.001, 0.9);
    let out = crate::glass::ease(c)?;
    for name in [h!("Scale.X"), h!("Scale.Y")] {
        let a = c.CreateScalarKeyFrameAnimation()?;
        a.InsertKeyFrame(0.0, 0.25)?;
        a.InsertKeyFrame(start, 0.25)?;
        a.InsertKeyFrameWithEasingFunction(1.0, 1.0, &out)?;
        a.SetDuration(span(time))?;
        v.StartAnimation(name, &a)?;
    }
    let rest = 1.0 - start;
    shine(&v, &[(0.0, 0.0), (start, 0.0), (start + rest * 0.12, 1.0), (start + rest * 0.45, 0.6), (1.0, 0.0)], time)?;
    Ok(v)
}
/// A window is about to open: a solid sheet grows out of the icon over the place where it will be, with the icon in its
/// middle. The window opens unseen behind it, and then it clears.
pub struct Cover {
    pub root: ContainerVisual,
    /// The edges of the sheet, and its corners.
    numbers: CompositionPropertySet,
    on: CubicBezierEasingFunction,
}
impl Cover {
    /// `all` is the size of the screen, `size` that of the icon once there is room for it.
    #[allow(clippy::too_many_arguments)]
    pub fn new(gfx: &Rc<Gfx>, icon: Option<&Bitmap>, k: f32, all: (f32, f32), from: Rect, size: f32, (fill, line): (Color, Color)) -> Result<Cover> {
        let c = &gfx.compositor;
        let root = c.CreateContainerVisual()?;
        let numbers = root.Properties()?;
        for (name, v) in [(h!("l"), from.x), (h!("t"), from.y), (h!("r"), from.right()), (h!("b"), from.bottom()), (h!("q"), from.w * 0.24)] {
            numbers.InsertScalar(name, v)?;
        }
        let follow = |o: &CompositionObject, name: &HSTRING, e: &HSTRING| -> Result<()> {
            let x = c.CreateExpressionAnimationWithExpression(e)?;
            x.SetReferenceParameter(h!("g"), &numbers)?;
            o.StartAnimation(name, &x)
        };
        let geo = c.CreateRoundedRectangleGeometry()?;
        for (name, e) in [(h!("Offset"), h!("Vector2(g.l, g.t)")), (h!("Size"), h!("Vector2(Max(g.r - g.l, 1), Max(g.b - g.t, 1))")), (h!("CornerRadius"), h!("Vector2(g.q, g.q)"))] {
            follow(&geo.cast()?, name, e)?;
        }
        let shape = c.CreateSpriteShapeWithGeometry(&geo)?;
        shape.SetFillBrush(&c.CreateColorBrushWithColor(ui_color(fill.alpha(1.0)))?)?;
        shape.SetStrokeBrush(&c.CreateColorBrushWithColor(ui_color(line))?)?;
        shape.SetStrokeThickness(k)?;
        let sheet = c.CreateShapeVisual()?;
        sheet.SetSize(Vector2 { X: all.0, Y: all.1 })?;
        sheet.Shapes()?.Append(&shape)?;
        root.Children()?.InsertAtTop(&sheet)?;
        if let Some(b) = icon {
            let l = gfx.layer()?;
            l.paint(size / k, size / k, k, |p| p.image_fit(b, p.area(), 1.0))?;
            l.visual.SetCenterPoint(Vector3 { X: size / 2.0, Y: size / 2.0, Z: 0.0 })?;
            let half = size / 2.0;
            let v: CompositionObject = l.visual.cast()?;
            follow(&v, h!("Offset"), &HSTRING::from(format!("Vector3((g.l + g.r) / 2 - {half:.1}, (g.t + g.b) / 2 - {half:.1}, 0)")))?;
            // It starts as large as it is on the bar.
            follow(&v, h!("Scale"), &HSTRING::from(format!("Vector3(Min(Min(g.r - g.l, g.b - g.t) / {size:.1}, 1), Min(Min(g.r - g.l, g.b - g.t) / {size:.1}, 1), 1)")))?;
            root.Children()?.InsertAtTop(&l.visual)?;
        }
        let on = c.CreateCubicBezierEasingFunction(Vector2 { X: 0.2, Y: 0.7 }, Vector2 { X: 0.2, Y: 1.0 })?;
        Ok(Cover { root, numbers, on })
    }
    /// Go there from wherever it is.
    pub fn go(&self, to: Rect, radius: f32, time: Duration) -> Result<()> {
        let c = self.root.Compositor()?;
        for (name, z) in [(h!("l"), to.x), (h!("t"), to.y), (h!("r"), to.right()), (h!("b"), to.bottom()), (h!("q"), radius)] {
            let x = c.CreateScalarKeyFrameAnimation()?;
            x.InsertKeyFrameWithEasingFunction(1.0, z, &self.on)?;
            x.SetDuration(span(time.max(Duration::from_millis(1))))?;
            self.numbers.StartAnimation(name, &x)?;
        }
        Ok(())
    }
}
/// Sink by about `down` pixels and come back up: what it stands for went away.
pub fn dip(v: &Visual, down: f32, on: Option<Spring>) -> Result<()> {
    let Some(s) = on else { return Ok(()) };
    let a = v.Compositor()?.CreateSpringScalarAnimation()?;
    a.SetDampingRatio(s.zeta)?;
    a.SetPeriod(span(s.period()))?;
    a.SetFinalValue(&single(0.0)?)?;
    a.SetInitialVelocity(down * s.omega * 1.7)?;
    v.StartAnimation(h!("Offset.Y"), &a)?;
    scale(v, None, 1.0, on, Duration::ZERO)
}

/// Round light, fading towards its rim.
fn light(c: &Compositor, col: Color) -> Result<CompositionRadialGradientBrush> {
    let b = c.CreateRadialGradientBrush()?;
    for (at, k) in [(0.0, 1.0), (0.35, 0.62), (0.7, 0.18), (1.0, 0.0)] {
        b.ColorStops()?.Append(&c.CreateColorGradientStopWithOffsetAndColor(at, ui_color(col.alpha(col.a * k)))?)?;
    }
    Ok(b)
}

/// Something in the air above everything else, with its shadow. `w` and `h` as they are on the screen.
fn afloat(gfx: &Rc<Gfx>, w: f32, h: f32, k: f32, draw: impl Fn(&mut Painter)) -> Result<ContainerVisual> {
    let c = &gfx.compositor;
    let l = gfx.layer()?;
    l.paint(w / k, h / k, k, draw)?;
    let shadow = c.CreateDropShadow()?;
    shadow.SetMask(l.brush())?;
    shadow.SetBlurRadius(26.0 * k)?;
    shadow.SetOffset(Vector3 { X: 0.0, Y: 8.0 * k, Z: 0.0 })?;
    let air = gfx.air.get();
    shadow.SetColor(ui_color(air.alpha(1.0)))?;
    shadow.SetOpacity(0.45 * air.a)?;
    l.visual.SetShadow(&shadow)?;
    let v = c.CreateContainerVisual()?;
    v.Children()?.InsertAtTop(&l.visual)?;
    Ok(v)
}

/// What hangs on the pointer while it is dragged. It leans back from the way it goes.
pub struct Held {
    /// Its origin is the pointer.
    pub root: ContainerVisual,
    body: ContainerVisual,
}
impl Held {
    /// `grip` is the place in the picture the pointer has it by.
    pub fn new(gfx: &Rc<Gfx>, b: &Bitmap, (w, h): (f32, f32), grip: (f32, f32), k: f32, spring: Option<Spring>) -> Result<Held> {
        let body = afloat(gfx, w, h, k, |p| p.image(b, p.area(), 0.0, 1.0))?;
        body.SetCenterPoint(Vector3 { X: grip.0, Y: grip.1, Z: 0.0 })?;
        body.SetOffset(Vector3 { X: -grip.0, Y: -grip.1, Z: 0.0 })?;
        // The place below it can still be made out.
        body.SetOpacity(0.92)?;
        if spring.is_some() {
            scale(&body, Some(1.18), 1.0, spring, Duration::ZERO)?;
        }
        let root = gfx.compositor.CreateContainerVisual()?;
        root.Children()?.InsertAtTop(&body)?;
        Ok(Held { root, body })
    }
    pub fn at(&self, x: f32, y: f32) -> Result<()> {
        self.root.SetOffset(Vector3 { X: x, Y: y, Z: 0.0 })
    }
    pub fn lean(&self, degrees: f32, spring: Option<Spring>) -> Result<()> {
        go(&self.body, h!("RotationAngleInDegrees"), None, degrees, spring, Duration::ZERO)
    }
    /// It goes into what it was dropped on.
    pub fn leave(&self, spring: Option<Spring>, time: Duration) -> Result<()> {
        scale(&self.body, None, 0.35, spring, Duration::ZERO)?;
        fade(&self.body, None, 0.0, time, Duration::ZERO)
    }
}

/// A picture that flies from one place to another and shrinks on the way. `from` and `to` have the
/// same shape. A `fresh` one pops up where it starts. It is gone when `time` is over.
#[allow(clippy::too_many_arguments)]
pub fn fly(gfx: &Rc<Gfx>, b: &Bitmap, k: f32, from: Rect, to: Rect, radius: f32, fresh: bool, time: Duration) -> Result<ContainerVisual> {
    let c = &gfx.compositor;
    // It lands with the corners of the place it lands on.
    let q = radius * from.w / to.w.max(1.0);
    let v = afloat(gfx, from.w, from.h, k, |p| {
        let a = p.area();
        p.image(b, a, q / k, 1.0);
        p.stroke(a, q / k, 1.0, Color::WHITE.alpha(0.28));
    })?;
    // The way starts slowly and ends fast on one axis, the other way round on the other: a curve.
    let ease = |a: (f32, f32), b: (f32, f32)| c.CreateCubicBezierEasingFunction(Vector2 { X: a.0, Y: a.1 }, Vector2 { X: b.0, Y: b.1 });
    let (pop, side, down) = (ease((0.2, 0.9), (0.3, 1.0))?, ease((0.5, 0.0), (0.3, 1.0))?, ease((0.6, -0.12), (0.45, 1.0))?);
    let small = to.w / from.w.max(1.0);
    let keys = |name: &HSTRING, start: f32, there: f32, end: f32, on: &CubicBezierEasingFunction| -> Result<()> {
        let a = c.CreateScalarKeyFrameAnimation()?;
        if fresh {
            a.InsertKeyFrame(0.0, start)?;
            a.InsertKeyFrameWithEasingFunction(0.24, there, &pop)?;
        } else {
            a.InsertKeyFrame(0.0, there)?;
        }
        a.InsertKeyFrameWithEasingFunction(1.0, end, on)?;
        a.SetDuration(span(time))?;
        v.StartAnimation(name, &a)
    };
    let (x, y) = (from.cx() - from.w * 0.35, from.cy() - from.h * 0.35);
    keys(h!("Offset.X"), x, from.x, to.x, &side)?;
    keys(h!("Offset.Y"), y, from.y, to.y, &down)?;
    keys(h!("Scale.X"), 0.7, 1.0, small, &side)?;
    keys(h!("Scale.Y"), 0.7, 1.0, small, &side)?;
    if fresh {
        let a = c.CreateScalarKeyFrameAnimation()?;
        [(0.0, 0.0), (0.12, 1.0), (1.0, 1.0)].iter().try_for_each(|(t, o)| a.InsertKeyFrame(*t, *o))?;
        a.SetDuration(span(time))?;
        v.StartAnimation(h!("Opacity"), &a)?;
    }
    Ok(v)
}

/// Light that spreads from the point of a click inside a rounded place. Stays for `time`.
pub fn bloom(gfx: &Gfx, r: Rect, radius: f32, at: (f32, f32), col: Color, time: Duration) -> Result<ContainerVisual> {
    let c = &gfx.compositor;
    let spot = c.CreateContainerVisual()?;
    spot.SetOffset(Vector3 { X: r.x, Y: r.y, Z: 0.0 })?;
    spot.SetSize(Vector2 { X: r.w, Y: r.h })?;
    let geo = c.CreateRoundedRectangleGeometry()?;
    geo.SetSize(Vector2 { X: r.w, Y: r.h })?;
    let q = radius.min(r.w / 2.0).min(r.h / 2.0);
    geo.SetCornerRadius(Vector2 { X: q, Y: q })?;
    spot.SetClip(&c.CreateGeometricClipWithGeometry(&geo)?)?;
    let (x, y) = (at.0 - r.x, at.1 - r.y);
    // As far as the furthest corner.
    let reach = x.max(r.w - x).hypot(y.max(r.h - y)) * 1.35;
    let v = c.CreateSpriteVisual()?;
    v.SetSize(Vector2 { X: reach * 2.0, Y: reach * 2.0 })?;
    v.SetOffset(Vector3 { X: x - reach, Y: y - reach, Z: 0.0 })?;
    v.SetCenterPoint(Vector3 { X: reach, Y: reach, Z: 0.0 })?;
    v.SetBrush(&light(c, col)?)?;
    spot.Children()?.InsertAtTop(&v)?;
    crate::glass::zoom(&v, Some(0.12), 1.0, time)?;
    shine(&v, &[(0.0, 0.7), (0.15, 1.0), (0.4, 0.75), (1.0, 0.0)], time)?;
    Ok(spot)
}
/// Brightness over time.
fn shine(v: &SpriteVisual, keys: &[(f32, f32)], time: Duration) -> Result<()> {
    let a = v.Compositor()?.CreateScalarKeyFrameAnimation()?;
    keys.iter().try_for_each(|(t, k)| a.InsertKeyFrame(*t, *k))?;
    a.SetDuration(span(time))?;
    v.StartAnimation(h!("Opacity"), &a)
}

/// A glow on the edge of the screen where the pointer touches it.
pub struct Touch {
    pub visual: SpriteVisual,
    size: (f32, f32),
}
impl Touch {
    pub fn new(gfx: &Gfx, size: (f32, f32), col: Color) -> Result<Touch> {
        let c = &gfx.compositor;
        let visual = c.CreateSpriteVisual()?;
        visual.SetSize(Vector2 { X: size.0, Y: size.1 })?;
        visual.SetCenterPoint(Vector3 { X: size.0 / 2.0, Y: size.1 / 2.0, Z: 0.0 })?;
        visual.SetBrush(&light(c, col)?)?;
        visual.SetOpacity(0.0)?;
        Ok(Touch { visual, size })
    }
    /// Light up around a point and go out again.
    pub fn at(&self, x: f32, y: f32, time: Duration) -> Result<()> {
        if time.is_zero() {
            return Ok(());
        }
        self.visual.SetOffset(Vector3 { X: x - self.size.0 / 2.0, Y: y - self.size.1 / 2.0, Z: 0.0 })?;
        shine(&self.visual, &[(0.0, 0.0), (0.16, 1.0), (1.0, 0.0)], time)?;
        crate::glass::zoom(&self.visual, Some(0.35), 1.0, time)
    }
}
