//! Small things that move on top of painted content. The compositor runs all of them; once
//! started they cost the program nothing. Sizes are physical pixels.
use crate::gfx::{Gfx, Layer};
use crate::glass::{along, fade, go, put, span, ui_color};
use crate::painter::TextStyle;
use styled_motion::Spring;
use styled_shapes::around::{Around, Shape};
use styled_shapes::color::Color;
use styled_shapes::{rect, Rect};
use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;
use windows::core::*;
use windows::UI::Composition::*;
use windows_numerics::{Vector2, Vector3};

fn v2(x: f32, y: f32) -> Vector2 {
    Vector2 { X: x, Y: y }
}
fn v3(x: f32, y: f32) -> Vector3 {
    Vector3 { X: x, Y: y, Z: 0.0 }
}

/// Move a visual to a place, on a spring or at once.
pub fn glide(v: &impl Interface, x: f32, y: f32, on: Option<Spring>) -> Result<()> {
    let v: Visual = v.cast()?;
    match on {
        Some(s) => {
            go(&v, h!("Offset.X"), None, x, Some(s), Duration::ZERO)?;
            go(&v, h!("Offset.Y"), None, y, Some(s), Duration::ZERO)
        }
        None => {
            v.SetOffset(v3(x, y))?;
            put(&v, h!("Offset.X"), x)?;
            put(&v, h!("Offset.Y"), y)
        }
    }
}

/// A window of four panes under one light. The gaps between the panes can slide over to the other side, so that every
/// pane changes its size; the light stays where it is.
pub struct Panes {
    pub visual: ContainerVisual,
    clips: Vec<RectangleClip>,
    /// How far the gaps are from the top left at rest and when they have slid over, and how wide they are.
    rest: f32,
    slid: f32,
    gap: f32,
}

impl Panes {
    /// `at` is the square they fill, `small` the short side of the small panes.
    pub fn new(gfx: &Gfx, at: Rect, small: f32, gap: f32, radius: f32, stops: &[(f32, Color)]) -> Result<Panes> {
        let c = &gfx.compositor;
        let visual = c.CreateContainerVisual()?;
        visual.SetSize(v2(at.w, at.h))?;
        visual.SetOffset(v3(at.x, at.y))?;
        let light = c.CreateLinearGradientBrush()?;
        light.SetStartPoint(v2(0.0, 0.0))?;
        light.SetEndPoint(v2(1.0, 1.0))?;
        for (o, col) in stops {
            light.ColorStops()?.Append(&c.CreateColorGradientStopWithOffsetAndColor(*o, ui_color(*col))?)?;
        }
        let mut clips = vec![];
        for _ in 0..4 {
            let v = c.CreateSpriteVisual()?;
            v.SetSize(v2(at.w, at.h))?;
            v.SetBrush(&light)?;
            v.SetBorderMode(CompositionBorderMode::Soft)?;
            let clip = c.CreateRectangleClip()?;
            clip.SetRight(at.w)?;
            clip.SetBottom(at.h)?;
            let q = v2(radius, radius);
            clip.SetTopLeftRadius(q)?;
            clip.SetTopRightRadius(q)?;
            clip.SetBottomLeftRadius(q)?;
            clip.SetBottomRightRadius(q)?;
            v.SetClip(&clip)?;
            visual.Children()?.InsertAtTop(&v)?;
            clips.push(clip);
        }
        Ok(Panes { visual, clips, rest: at.w - gap - small, slid: small, gap })
    }
    /// The gap of the upper row goes first, then the one between the rows, then the one of the lower row, which goes the
    /// other way. Both edges of a gap move as one, so it never closes.
    pub fn slide(&self, over: bool, on: Option<Spring>, apart: Duration) -> Result<()> {
        let (near, far) = if over { (self.slid, self.rest) } else { (self.rest, self.slid) };
        let [a, b, c, d] = &self.clips[..] else { return Ok(()) };
        let (first, last) = if over { (Duration::ZERO, apart * 2) } else { (apart * 2, Duration::ZERO) };
        go(a, h!("Right"), None, near, on, first)?;
        go(b, h!("Left"), None, near + self.gap, on, first)?;
        for p in [a, b] {
            go(p, h!("Bottom"), None, near, on, apart)?;
        }
        for p in [c, d] {
            go(p, h!("Top"), None, near + self.gap, on, apart)?;
        }
        go(c, h!("Right"), None, far, on, last)?;
        go(d, h!("Left"), None, far + self.gap, on, last)
    }
}

/// A rounded outline or highlight that glides from place to place.
pub struct Frame {
    pub visual: ShapeVisual,
    geo: CompositionRoundedRectangleGeometry,
    shape: CompositionSpriteShape,
    line: f32,
    at: Cell<Option<Rect>>,
}

impl Frame {
    /// `line`: thickness of the outline; 0 for a filled highlight.
    pub fn new(gfx: &Gfx, area: (f32, f32), line: f32, col: Color) -> Result<Frame> {
        let c = &gfx.compositor;
        let visual = c.CreateShapeVisual()?;
        visual.SetSize(v2(area.0, area.1))?;
        visual.SetOpacity(0.0)?;
        let geo = c.CreateRoundedRectangleGeometry()?;
        let shape = c.CreateSpriteShapeWithGeometry(&geo)?;
        if line > 0.0 {
            shape.SetStrokeThickness(line)?;
        }
        visual.Shapes()?.Append(&shape)?;
        let f = Frame { visual, geo, shape, line, at: Cell::new(None) };
        f.color(gfx, col)?;
        Ok(f)
    }
    pub fn color(&self, gfx: &Gfx, col: Color) -> Result<()> {
        let b = gfx.compositor.CreateColorBrushWithColor(ui_color(col))?;
        if self.line > 0.0 {
            self.shape.SetStrokeBrush(&b)
        } else {
            self.shape.SetFillBrush(&b)
        }
    }
    pub fn at(&self) -> Option<Rect> {
        self.at.get()
    }
    /// Glides when it is already showing, otherwise appears in place.
    pub fn go(&self, r: Rect, radius: f32, on: Option<Spring>, time: Duration) -> Result<()> {
        let was = self.at.replace(Some(r));
        if was == Some(r) {
            return Ok(());
        }
        let i = self.line / 2.0;
        let a = r.inset(i, i);
        let q = (radius - i).max(0.0).min(a.w / 2.0).min(a.h / 2.0);
        self.geo.SetCornerRadius(v2(q, q))?;
        match on.filter(|_| was.is_some()) {
            Some(k) => self.shape_to(a, k)?,
            None => {
                self.geo.SetOffset(v2(a.x, a.y))?;
                self.geo.SetSize(v2(a.w, a.h))?;
                Self::parts(a).into_iter().try_for_each(|(n, v)| put(&self.geo, n, v))?;
            }
        }
        if was.is_none() {
            fade(&self.visual, None, 1.0, time, Duration::ZERO)?;
        }
        Ok(())
    }
    /// There at once, wherever it was.
    pub fn jump(&self, r: Rect, radius: f32) -> Result<()> {
        self.at.set(None);
        self.go(r, radius, None, Duration::ZERO)
    }
    fn shape_to(&self, a: Rect, on: Spring) -> Result<()> {
        Self::parts(a).into_iter().try_for_each(|(n, v)| go(&self.geo, n, None, v, Some(on), Duration::ZERO))
    }
    fn parts(a: Rect) -> [(&'static HSTRING, f32); 4] {
        [(h!("Offset.X"), a.x), (h!("Offset.Y"), a.y), (h!("Size.X"), a.w), (h!("Size.Y"), a.h)]
    }
    /// Draw in by `by` under a finger, and out again with 0.
    pub fn squeeze(&self, by: f32, on: Option<Spring>) -> Result<()> {
        let i = self.line / 2.0 + by;
        match (self.at.get(), on) {
            (Some(r), Some(s)) => self.shape_to(r.inset(i, i), s),
            _ => Ok(()),
        }
    }
    pub fn hide(&self, time: Duration) -> Result<()> {
        if self.at.take().is_some() {
            fade(&self.visual, None, 0.0, time, Duration::ZERO)?;
        }
        Ok(())
    }
}

/// The marks around a picture. When they come to mean something else they slide along the frame.
pub struct Marks {
    pub visual: ContainerVisual,
    /// Below and above, each with a line on both sides.
    ends: [ShapeVisual; 2],
    lines: Vec<(CompositionPathGeometry, CompositionSpriteShape)>,
    shape: Shape,
    scale: f32,
    now: Cell<Option<Around>>,
}
impl Marks {
    /// Room around the frame for thick lines.
    const PAD: f32 = 4.0;
    pub fn new(gfx: &Gfx, shape: Shape, k: f32) -> Result<Marks> {
        let c = &gfx.compositor;
        let visual = c.CreateContainerVisual()?;
        let side = (shape.side + 2.0 * Self::PAD) * k;
        visual.SetSize(v2(side, side))?;
        let half = shape.half();
        let mut lines = vec![];
        let mut end = || -> Result<ShapeVisual> {
            let v = c.CreateShapeVisual()?;
            v.SetSize(v2(side, side))?;
            v.SetOpacity(0.0)?;
            for left in [false, true] {
                let at: Vec<_> = half.iter().map(|p| ((if left { shape.side - p.0 } else { p.0 } + Self::PAD) * k, (p.1 + Self::PAD) * k)).collect();
                let geo = c.CreatePathGeometryWithPath(&along(gfx, &at)?)?;
                let s = c.CreateSpriteShapeWithGeometry(&geo)?;
                s.SetStrokeStartCap(CompositionStrokeCap::Round)?;
                s.SetStrokeEndCap(CompositionStrokeCap::Round)?;
                s.SetStrokeLineJoin(CompositionStrokeLineJoin::Round)?;
                v.Shapes()?.Append(&s)?;
                lines.push((geo, s));
            }
            visual.Children()?.InsertAtTop(&v)?;
            Ok(v)
        };
        let ends = [end()?, end()?];
        Ok(Marks { visual, ends, lines, shape, scale: k, now: Cell::new(None) })
    }
    /// Whether they can become that without being made anew.
    pub fn fits(&self, a: &Around, k: f32) -> bool {
        self.shape == a.shape && self.scale == k
    }
    /// Where the middle of the frame is in `visual`.
    pub fn middle(&self) -> f32 {
        (self.shape.side / 2.0 + Self::PAD) * self.scale
    }
    pub fn go(&self, gfx: &Gfx, a: &Around, on: Option<Spring>, time: Duration) -> Result<()> {
        let was = self.now.replace(Some(*a));
        if was == Some(*a) {
            return Ok(());
        }
        let on = on.filter(|_| was.is_some());
        let brush = gfx.compositor.CreateColorBrushWithColor(ui_color(a.col))?;
        for (i, (geo, s)) in self.lines.iter().enumerate() {
            let above = i >= 2;
            let (to, seen) = if above { (a.high, a.seen.1) } else { (a.low, a.seen.0) };
            if was.is_none_or(|w| w.col != a.col) {
                s.SetStrokeBrush(&brush)?;
            }
            if was.is_none_or(|w| w.thick != a.thick) {
                go(s, h!("StrokeThickness"), None, a.thick * self.scale, on, Duration::ZERO)?;
            }
            // What cannot be seen yet is there at once where it is wanted; what leaves stays where it is.
            let hidden = was.is_none_or(|w| (if above { w.seen.1 } else { w.seen.0 }) == 0.0);
            if seen > 0.0 {
                go(geo, h!("TrimStart"), None, to.0, on.filter(|_| !hidden), Duration::ZERO)?;
                go(geo, h!("TrimEnd"), None, to.1, on.filter(|_| !hidden), Duration::ZERO)?;
            }
        }
        for (v, seen) in self.ends.iter().zip([a.seen.0, a.seen.1]) {
            fade(v, None, seen, time, Duration::ZERO)?;
        }
        Ok(())
    }
}

/// Bars that dance to the music.
pub struct Wave {
    pub visual: ShapeVisual,
    props: CompositionPropertySet,
    shapes: Vec<CompositionSpriteShape>,
}
const BAR: [&HSTRING; 5] = [h!("a"), h!("b"), h!("c"), h!("d"), h!("e")];

impl Wave {
    pub fn new(gfx: &Gfx, r: Rect, col: Color) -> Result<Wave> {
        let c = &gfx.compositor;
        let visual = c.CreateShapeVisual()?;
        visual.SetSize(v2(r.w, r.h))?;
        visual.SetOffset(v3(r.x, r.y))?;
        let props = c.CreatePropertySet()?;
        let step = r.w / BAR.len() as f32;
        let w = (step * 0.62).round().max(2.0);
        let mut shapes = vec![];
        for (i, n) in BAR.iter().enumerate() {
            props.InsertScalar(n, 0.0)?;
            let geo = c.CreateRoundedRectangleGeometry()?;
            geo.SetCornerRadius(v2(w / 2.0, w / 2.0))?;
            let x = (i as f32 * step + (step - w) / 2.0).round();
            let tall = format!("({w} + ({} - {w}) * p.{n})", r.h);
            for (name, e) in [(h!("Size"), format!("Vector2({w}, {tall})")), (h!("Offset"), format!("Vector2({x}, ({} - {tall}) / 2)", r.h))] {
                let e = c.CreateExpressionAnimationWithExpression(&HSTRING::from(e))?;
                e.SetReferenceParameter(h!("p"), &props)?;
                geo.StartAnimation(name, &e)?;
            }
            let s = c.CreateSpriteShapeWithGeometry(&geo)?;
            visual.Shapes()?.Append(&s)?;
            shapes.push(s);
        }
        let w = Wave { visual, props, shapes };
        w.color(gfx, col)?;
        Ok(w)
    }
    pub fn color(&self, gfx: &Gfx, col: Color) -> Result<()> {
        let b = gfx.compositor.CreateColorBrushWithColor(ui_color(col))?;
        self.shapes.iter().try_for_each(|s| s.SetFillBrush(&b))
    }
    /// Loudness of each bar, 0–1; it is reached in `time`.
    pub fn set(&self, levels: &[f32; 5], time: Duration) -> Result<()> {
        let c = self.props.Compositor()?;
        for (n, v) in BAR.iter().zip(levels) {
            let a = c.CreateScalarKeyFrameAnimation()?;
            a.InsertKeyFrameWithEasingFunction(1.0, v.clamp(0.0, 1.0), &c.CreateLinearEasingFunction()?)?;
            a.SetDuration(span(time))?;
            self.props.StartAnimation(n, &a)?;
        }
        Ok(())
    }
}

/// How it looks while something is under way.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Busy {
    /// Three dots that hop one after the other: somebody writes.
    Dots,
    /// A piece of a circle going round.
    Ring,
}
pub struct Loader {
    pub visual: ShapeVisual,
}
impl Loader {
    /// `still`: whoever wants no motion sees it at rest.
    pub fn new(gfx: &Gfx, kind: Busy, r: Rect, col: Color, still: bool) -> Result<Loader> {
        let c = &gfx.compositor;
        let visual = c.CreateShapeVisual()?;
        visual.SetSize(v2(r.w, r.h))?;
        let brush = c.CreateColorBrushWithColor(ui_color(col))?;
        match kind {
            Busy::Dots => {
                let step = r.w / 3.0;
                let q = (step * 0.3).min(r.h * 0.25);
                for i in 0..3 {
                    let geo = c.CreateEllipseGeometry()?;
                    geo.SetRadius(v2(q, q))?;
                    let s = c.CreateSpriteShapeWithGeometry(&geo)?;
                    s.SetFillBrush(&brush)?;
                    let x = step * (i as f32 + 0.5);
                    let (low, high) = (v2(x, r.h * 0.62), v2(x, q));
                    s.SetOffset(low)?;
                    visual.Shapes()?.Append(&s)?;
                    if still {
                        continue;
                    }
                    let a = c.CreateVector2KeyFrameAnimation()?;
                    let at = i as f32 * 0.14;
                    for (t, v) in [(0.0, low), (at, low), (at + 0.17, high), (at + 0.36, low), (1.0, low)] {
                        a.InsertKeyFrame(t, v)?;
                    }
                    a.SetDuration(span(Duration::from_millis(1150)))?;
                    a.SetIterationBehavior(AnimationIterationBehavior::Forever)?;
                    s.StartAnimation(h!("Offset"), &a)?;
                }
            }
            Busy::Ring => {
                let w = (r.w / 14.0).max(1.5);
                let mid = v2(r.w / 2.0, r.h / 2.0);
                let geo = c.CreateEllipseGeometry()?;
                geo.SetCenter(mid)?;
                geo.SetRadius(v2((r.w - w) / 2.0, (r.h - w) / 2.0))?;
                geo.SetTrimEnd(0.3)?;
                let s = c.CreateSpriteShapeWithGeometry(&geo)?;
                s.SetStrokeBrush(&brush)?;
                s.SetStrokeThickness(w)?;
                s.SetStrokeStartCap(CompositionStrokeCap::Round)?;
                s.SetStrokeEndCap(CompositionStrokeCap::Round)?;
                s.SetCenterPoint(mid)?;
                visual.Shapes()?.Append(&s)?;
                if !still {
                    let a = c.CreateScalarKeyFrameAnimation()?;
                    let even = c.CreateLinearEasingFunction()?;
                    a.InsertKeyFrame(0.0, 0.0)?;
                    a.InsertKeyFrameWithEasingFunction(1.0, 360.0, &even)?;
                    a.SetDuration(span(Duration::from_millis(1000)))?;
                    a.SetIterationBehavior(AnimationIterationBehavior::Forever)?;
                    s.StartAnimation(h!("RotationAngleInDegrees"), &a)?;
                }
            }
        }
        let l = Loader { visual };
        l.place(r)?;
        Ok(l)
    }
    pub fn place(&self, r: Rect) -> Result<()> {
        self.visual.SetOffset(v3(r.x, r.y))
    }
}

/// A line of text too long for its place, passing by with soft edges.
pub struct Marquee {
    pub visual: SpriteVisual,
    _text: Layer,
    _mask: Layer,
}
impl Marquee {
    pub fn new(gfx: &Rc<Gfx>, r: Rect, scale: f32, text: &str, style: TextStyle) -> Result<Marquee> {
        let c = &gfx.compositor;
        // The edge on the left lies before the text, so its first letter is whole at rest.
        const SOFT: f32 = 8.0;
        let r = rect(r.x - SOFT * scale, r.y, r.w + SOFT * scale, r.h);
        let one = gfx.shared.measure(text, style.size, style.weight, None).0.ceil() + 36.0;
        let (w, h) = (r.w / scale, r.h / scale);
        let line = gfx.layer()?;
        line.paint(one + w, h, scale, |p| {
            p.text(text, rect(SOFT, 0.0, one, h), style);
            p.text(text, rect(SOFT + one, 0.0, one, h), style);
        })?;
        let mask = gfx.layer()?;
        mask.paint(w, h, scale, |p| {
            let white = Color::WHITE;
            p.fill_gradient(p.area(), 0.0, &[(0.0, white.alpha(0.0)), (SOFT / w, white), (0.9, white), (1.0, white.alpha(0.0))], true)
        })?;
        let b = c.CreateMaskBrush()?;
        b.SetSource(line.brush())?;
        b.SetMask(mask.brush())?;
        let visual = c.CreateSpriteVisual()?;
        visual.SetSize(v2(r.w, r.h))?;
        visual.SetOffset(v3(r.x, r.y))?;
        visual.SetBrush(&b)?;
        // Rest, pass by, rest again.
        let a = c.CreateScalarKeyFrameAnimation()?;
        let linear = c.CreateLinearEasingFunction()?;
        let (rest, go) = (3.0, one / 32.0);
        a.InsertKeyFrame(0.0, 0.0)?;
        a.InsertKeyFrame(rest / (rest + go), 0.0)?;
        a.InsertKeyFrameWithEasingFunction(1.0, -(one * scale).round(), &linear)?;
        a.SetDuration(span(Duration::from_secs_f32(rest + go)))?;
        a.SetIterationBehavior(AnimationIterationBehavior::Forever)?;
        line.brush().StartAnimation(h!("Offset.X"), &a)?;
        Ok(Marquee { visual, _text: line, _mask: mask })
    }
}

/// Let a strip of scrolled content fade out at the edges of its view instead of being cut off.
/// `scroller` moves the strips, `y` is the strip's place on it, `view` and `total` are heights.
pub fn soft_edges(gfx: &Gfx, strip: &Layer, scroller: &Visual, y: f32, view: f32, total: f32, soft: f32) -> Result<()> {
    let c = &gfx.compositor;
    let g = c.CreateLinearGradientBrush()?;
    g.SetMappingMode(CompositionMappingMode::Absolute)?;
    g.SetStartPoint(v2(0.0, 0.0))?;
    g.SetEndPoint(v2(0.0, view))?;
    let expr = |e: String| -> Result<ExpressionAnimation> {
        let e = c.CreateExpressionAnimationWithExpression(&HSTRING::from(e))?;
        e.SetReferenceParameter(h!("s"), scroller)?;
        Ok(e)
    };
    // Nothing fades at an end that has been reached.
    let top = format!("Clamp(-s.Offset.Y, 0, {soft}) / {view}");
    let bottom = format!("1 - Clamp({total} - {view} + s.Offset.Y, 0, {soft}) / {view}");
    for (a, at) in [(0.0, None), (1.0, Some(top)), (1.0, Some(bottom)), (0.0, None)] {
        let last = g.ColorStops()?.Size()? == 3;
        let s = c.CreateColorGradientStopWithOffsetAndColor(last as u8 as f32, ui_color(Color::WHITE.alpha(a)))?;
        if let Some(e) = at {
            s.StartAnimation(h!("Offset"), &expr(e)?)?;
        }
        g.ColorStops()?.Append(&s)?;
    }
    g.StartAnimation(h!("Offset"), &expr(format!("Vector2(0, -s.Offset.Y - {y})"))?)?;
    let b = c.CreateMaskBrush()?;
    b.SetSource(strip.brush())?;
    b.SetMask(&g)?;
    strip.visual.SetBrush(&b)
}

/// The blinking line in a text field.
pub struct Caret {
    pub visual: SpriteVisual,
}
impl Caret {
    pub fn new(gfx: &Gfx, col: Color) -> Result<Caret> {
        let visual = gfx.compositor.CreateSpriteVisual()?;
        visual.SetBrush(&gfx.compositor.CreateColorBrushWithColor(ui_color(col))?)?;
        Ok(Caret { visual })
    }
    /// Every move starts the blink over, so it is always visible while typing.
    pub fn place(&self, r: Rect) -> Result<()> {
        self.visual.SetOffset(v3(r.x.round(), r.y.round()))?;
        self.visual.SetSize(v2(r.w.max(1.0).round(), r.h.round()))?;
        let c = self.visual.Compositor()?;
        let a = c.CreateScalarKeyFrameAnimation()?;
        let step = c.CreateStepEasingFunctionWithStepCount(1)?;
        a.InsertKeyFrame(0.0, 1.0)?;
        a.InsertKeyFrameWithEasingFunction(0.5, 0.0, &step)?;
        a.InsertKeyFrameWithEasingFunction(1.0, 1.0, &step)?;
        a.SetDuration(span(Duration::from_millis(1060)))?;
        a.SetIterationBehavior(AnimationIterationBehavior::Forever)?;
        self.visual.StartAnimation(h!("Opacity"), &a)
    }
}

/// How far the pointer reaches: icons near it grow. One per bar.
pub struct Lens {
    pub props: CompositionPropertySet,
}
impl Lens {
    pub fn new(gfx: &Gfx) -> Result<Lens> {
        let props = gfx.compositor.CreatePropertySet()?;
        props.InsertScalar(h!("x"), 0.0)?;
        props.InsertScalar(h!("k"), 0.0)?;
        Ok(Lens { props })
    }
    /// Let a visual centred at `x` (in the lens' coordinates) grow up to `max` times.
    pub fn attach(&self, v: &Visual, reach: f32, max: f32) -> Result<()> {
        let c = v.Compositor()?;
        let near = "Max(0, 1 - Abs(this.Target.Offset.X + this.Target.Size.X / 2 - l.x) / r)";
        let e = c.CreateExpressionAnimationWithExpression(&HSTRING::from(format!("Vector3(1 + l.k * m * {near} * {near} * (3 - 2 * {near}), 1 + l.k * m * {near} * {near} * (3 - 2 * {near}), 1)")))?;
        e.SetReferenceParameter(h!("l"), &self.props)?;
        e.SetScalarParameter(h!("r"), reach)?;
        e.SetScalarParameter(h!("m"), max - 1.0)?;
        v.StartAnimation(h!("Scale"), &e)
    }
    pub fn follow(&self, x: f32) -> Result<()> {
        self.props.InsertScalar(h!("x"), x)
    }
    /// 1 while the pointer is over the bar, 0 otherwise.
    pub fn strength(&self, k: f32, time: Duration) -> Result<()> {
        let c = self.props.Compositor()?;
        let a = c.CreateScalarKeyFrameAnimation()?;
        a.InsertKeyFrame(1.0, k)?;
        a.SetDuration(span(time.max(Duration::from_millis(1))))?;
        self.props.StartAnimation(h!("k"), &a)
    }
}
