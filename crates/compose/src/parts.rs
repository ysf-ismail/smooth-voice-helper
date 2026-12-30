//! Small things that move on top of painted content. The compositor runs all of them; once
//! started they cost the program nothing. Sizes are physical pixels.
use crate::gfx::{Gfx, Layer};
use crate::glass::{fade, go, put, scale, span, ui_color};
use crate::painter::TextStyle;
use smooth_motion::Spring;
use smooth_shapes::color::Color;
use smooth_shapes::{rect, rtl, Rect};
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

// For the bigger looks. The compositor does all of it, and it ends when the window it is in is destroyed.

/// Carry something from one place to another, at an even pace, again and again.
pub fn travel(v: &impl Interface, from: (f32, f32), to: (f32, f32), time: Duration) -> Result<()> {
    let v: Visual = v.cast()?;
    let c = v.Compositor()?;
    let (a, even) = (c.CreateVector3KeyFrameAnimation()?, c.CreateLinearEasingFunction()?);
    a.InsertKeyFrameWithEasingFunction(0.0, v3(from.0, from.1), &even)?;
    a.InsertKeyFrameWithEasingFunction(1.0, v3(to.0, to.1), &even)?;
    a.SetDuration(span(time))?;
    a.SetIterationBehavior(AnimationIterationBehavior::Forever)?;
    v.StartAnimation(h!("Offset"), &a)
}
/// Turn about a point, for ever.
pub fn spin(v: &impl Interface, centre: (f32, f32), time: Duration) -> Result<()> {
    let v: Visual = v.cast()?;
    v.SetCenterPoint(v3(centre.0, centre.1))?;
    let c = v.Compositor()?;
    let (a, even) = (c.CreateScalarKeyFrameAnimation()?, c.CreateLinearEasingFunction()?);
    a.InsertKeyFrameWithEasingFunction(0.0, 0.0, &even)?;
    a.InsertKeyFrameWithEasingFunction(1.0, 360.0, &even)?;
    a.SetDuration(span(time))?;
    a.SetIterationBehavior(AnimationIterationBehavior::Forever)?;
    v.StartAnimation(h!("RotationAngleInDegrees"), &a)
}
/// Grow once about a point, slowly, and stay.
pub fn draw_near(v: &impl Interface, centre: (f32, f32), from: f32, to: f32, time: Duration) -> Result<()> {
    let v: Visual = v.cast()?;
    v.SetCenterPoint(v3(centre.0, centre.1))?;
    let c = v.Compositor()?;
    let (a, even) = (c.CreateVector3KeyFrameAnimation()?, c.CreateLinearEasingFunction()?);
    a.InsertKeyFrameWithEasingFunction(0.0, Vector3 { X: from, Y: from, Z: 1.0 }, &even)?;
    a.InsertKeyFrameWithEasingFunction(1.0, Vector3 { X: to, Y: to, Z: 1.0 }, &even)?;
    a.SetDuration(span(time))?;
    v.StartAnimation(h!("Scale"), &a)
}
/// Keep only what lies inside a rounded box.
pub fn round_clip(v: &impl Interface, r: Rect, radius: f32) -> Result<()> {
    let v: Visual = v.cast()?;
    let c = v.Compositor()?;
    let g = c.CreateRoundedRectangleGeometry()?;
    g.SetOffset(v2(r.x, r.y))?;
    g.SetSize(v2(r.w, r.h))?;
    g.SetCornerRadius(v2(radius, radius))?;
    v.SetClip(&c.CreateGeometricClipWithGeometry(&g)?)
}
/// Keep only what lies inside a circle.
pub fn disc_clip(v: &impl Interface, x: f32, y: f32, radius: f32) -> Result<()> {
    let v: Visual = v.cast()?;
    let c = v.Compositor()?;
    let g = c.CreateEllipseGeometry()?;
    g.SetCenter(v2(x, y))?;
    g.SetRadius(v2(radius, radius))?;
    v.SetClip(&c.CreateGeometricClipWithGeometry(&g)?)
}
/// One colour, without a surface to paint: it costs nothing however large it is.
pub fn flat(c: &Compositor, r: Rect, col: Color) -> Result<SpriteVisual> {
    let v = c.CreateSpriteVisual()?;
    v.SetBrush(&c.CreateColorBrushWithColor(ui_color(col))?)?;
    v.SetSize(v2(r.w, r.h))?;
    v.SetOffset(v3(r.x, r.y))?;
    Ok(v)
}
/// What lies behind the window, blurred again on top of the blur of Windows. Only in a window that asked for that.
pub fn frosted(c: &Compositor, r: Rect, sigma: f32) -> Result<SpriteVisual> {
    let behind = c.CreateHostBackdropBrush()?;
    let source = windows::UI::Composition::CompositionEffectSourceParameter::Create(h!("behind"))?;
    let effect = crate::effect::Effect::blur(source.cast::<windows::Graphics::Effects::IGraphicsEffectSource>()?, sigma);
    let brush = c.CreateEffectFactory(&effect)?.CreateBrush()?;
    brush.SetSourceParameter(h!("behind"), &behind)?;
    let v = c.CreateSpriteVisual()?;
    v.SetBrush(&brush)?;
    v.SetSize(v2(r.w, r.h))?;
    v.SetOffset(v3(r.x, r.y))?;
    Ok(v)
}
/// A round light that fades to nothing at its edge.
pub fn soft(c: &Compositor, r: Rect, col: Color) -> Result<SpriteVisual> {
    let v = c.CreateSpriteVisual()?;
    v.SetBrush(&crate::play::light(c, col)?)?;
    v.SetSize(v2(r.w, r.h))?;
    v.SetOffset(v3(r.x, r.y))?;
    Ok(v)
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
    pub fn place(&self, r: Rect) -> Result<()> {
        self.visual.SetOffset(v3(r.x, r.y))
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

/// Pictures that lie beside and below each other in one, shown one after another. The compositor steps from one to the
/// next, so no timer of ours runs; with nothing to play it is one still picture.
pub struct Reel {
    /// Its place, and its size while it travels.
    pub visual: ContainerVisual,
    /// The window onto the sheet. It is what a voice makes larger.
    pane: ContainerVisual,
    _sheet: Layer,
    _clock: Option<CompositionPropertySet>,
}
impl Reel {
    /// `r`: where one picture is shown. `count` pictures, `cols` beside each other. `at`: the one that stands there while
    /// nothing moves. `play`: so many a second, and how often; `None` for the second: for as long as it is there.
    #[allow(clippy::too_many_arguments)]
    pub fn new(gfx: &Rc<Gfx>, r: Rect, sheet: &crate::Bitmap, count: u32, cols: u32, at: u32, play: Option<(u32, Option<u32>)>) -> Result<Reel> {
        let c = &gfx.compositor;
        let (visual, pane) = (c.CreateContainerVisual()?, c.CreateContainerVisual()?);
        for v in [&visual, &pane] {
            v.SetSize(v2(r.w, r.h))?;
            v.SetCenterPoint(v3(r.w / 2.0, r.h / 2.0))?;
        }
        pane.SetClip(&c.CreateInsetClip()?)?;
        visual.Children()?.InsertAtTop(&pane)?;
        let layer = gfx.layer()?;
        let (w, h) = (r.w * cols as f32, r.h * count.div_ceil(cols) as f32);
        layer.paint(w, h, 1.0, |p| p.image(sheet, p.area(), 0.0, 1.0))?;
        pane.Children()?.InsertAtTop(&layer.visual)?;
        let place = |n: u32| v3(-((n % cols) as f32) * r.w, -((n / cols) as f32) * r.h);
        let mut clock = None;
        match play {
            None => layer.visual.SetOffset(place(at))?,
            Some((fps, times)) => {
                // A clock counts the pictures, and the place is worked out from its whole number only: the sheet can
                // never stand between two pictures. Moved by key frames of its own it slid from one to the next, and
                // that looked like a still picture going from side to side.
                let props = c.CreatePropertySet()?;
                props.InsertScalar(h!("n"), 0.0)?;
                let e = c.CreateExpressionAnimationWithExpression(h!("Vector3(-Mod(Min(Floor(p.n), last), cols) * w, -Floor(Min(Floor(p.n), last) / cols) * h, 0)"))?;
                e.SetReferenceParameter(h!("p"), &props)?;
                for (name, v) in [(h!("last"), (count - 1) as f32), (h!("cols"), cols as f32), (h!("w"), r.w), (h!("h"), r.h)] {
                    e.SetScalarParameter(name, v)?;
                }
                layer.visual.StartAnimation(h!("Offset"), &e)?;
                let a = c.CreateScalarKeyFrameAnimation()?;
                let even = c.CreateLinearEasingFunction()?;
                a.InsertKeyFrameWithEasingFunction(0.0, 0.0, &even)?;
                a.InsertKeyFrameWithEasingFunction(1.0, count as f32, &even)?;
                a.SetDuration(span(Duration::from_millis(u64::from(count) * 1000 / u64::from(fps.max(1)))))?;
                match times {
                    Some(n) => a.SetIterationCount(n as i32)?,
                    None => a.SetIterationBehavior(AnimationIterationBehavior::Forever)?,
                }
                props.StartAnimation(h!("n"), &a)?;
                clock = Some(props);
            }
        }
        let reel = Reel { visual, pane, _sheet: layer, _clock: clock };
        reel.place(r)?;
        Ok(reel)
    }
    pub fn place(&self, r: Rect) -> Result<()> {
        glide(&self.visual, r.x, r.y, None)
    }
    /// Go from one place and size to another on a spring. `own`: the place it was made for. Without a spring it stays there.
    pub fn travel(&self, own: Rect, from: Rect, to: Rect, on: Option<Spring>) -> Result<()> {
        if on.is_none() || own.w <= 0.0 {
            return Ok(());
        }
        // It is scaled around its middle.
        let at = |r: Rect| (r.cx() - own.w / 2.0, r.cy() - own.h / 2.0);
        let ((x0, y0), (x1, y1)) = (at(from), at(to));
        go(&self.visual, h!("Offset.X"), Some(x0), x1, on, Duration::ZERO)?;
        go(&self.visual, h!("Offset.Y"), Some(y0), y1, on, Duration::ZERO)?;
        scale(&self.visual, Some(from.w / own.w), to.w / own.w, on, Duration::ZERO)
    }
    /// A voice, from 0 to 1: a little larger and brighter with it, by six in a hundred at most.
    pub fn swell(&self, loud: f32) -> Result<()> {
        let l = loud.clamp(0.0, 1.0);
        self.pane.SetScale(v3(1.0 + 0.06 * l, 1.0 + 0.06 * l))?;
        self.pane.SetOpacity(0.86 + 0.14 * l)
    }
}

/// A round light that breathes: somebody is being listened to.
pub struct Glow {
    pub visual: ContainerVisual,
}
impl Glow {
    pub fn new(gfx: &Gfx, r: Rect, col: Color) -> Result<Glow> {
        let c = &gfx.compositor;
        let visual = c.CreateContainerVisual()?;
        let light = c.CreateSpriteVisual()?;
        light.SetBrush(&crate::play::light(c, col)?)?;
        light.SetSize(v2(r.w, r.h))?;
        light.SetCenterPoint(v3(r.w / 2.0, r.h / 2.0))?;
        visual.Children()?.InsertAtTop(&light)?;
        // In and out, for as long as it is there.
        let ease = c.CreateCubicBezierEasingFunction(v2(0.45, 0.0), v2(0.55, 1.0))?;
        let (size, bright) = (c.CreateVector3KeyFrameAnimation()?, c.CreateScalarKeyFrameAnimation()?);
        for (at, s, b) in [(0.0, 0.8, 0.55), (0.5, 1.0, 1.0), (1.0, 0.8, 0.55)] {
            size.InsertKeyFrameWithEasingFunction(at, Vector3 { X: s, Y: s, Z: 1.0 }, &ease)?;
            bright.InsertKeyFrameWithEasingFunction(at, b, &ease)?;
        }
        size.SetDuration(span(Duration::from_millis(2400)))?;
        size.SetIterationBehavior(AnimationIterationBehavior::Forever)?;
        bright.SetDuration(span(Duration::from_millis(2400)))?;
        bright.SetIterationBehavior(AnimationIterationBehavior::Forever)?;
        light.StartAnimation(h!("Scale"), &size)?;
        light.StartAnimation(h!("Opacity"), &bright)?;
        let g = Glow { visual };
        g.place(r)?;
        Ok(g)
    }
    pub fn place(&self, r: Rect) -> Result<()> {
        self.visual.SetOffset(v3(r.x, r.y))
    }
}

/// A soft light that gets brighter and weaker where it is: something is on its way. The compositor does it, and only while
/// the light is there. `still`: it only shines.
pub struct Pulse {
    pub visual: ContainerVisual,
}
impl Pulse {
    pub fn new(gfx: &Gfx, r: Rect, col: Color, still: bool) -> Result<Pulse> {
        let c = &gfx.compositor;
        let visual = c.CreateContainerVisual()?;
        let light = c.CreateSpriteVisual()?;
        light.SetBrush(&crate::play::light(c, col)?)?;
        light.SetSize(v2(r.w, r.h))?;
        light.SetOpacity(0.5)?;
        visual.Children()?.InsertAtTop(&light)?;
        if !still {
            let ease = c.CreateCubicBezierEasingFunction(v2(0.45, 0.0), v2(0.55, 1.0))?;
            let a = c.CreateScalarKeyFrameAnimation()?;
            for (at, v) in [(0.0, 0.3), (0.5, 0.7), (1.0, 0.3)] {
                a.InsertKeyFrameWithEasingFunction(at, v, &ease)?;
            }
            a.SetDuration(span(Duration::from_millis(1200)))?;
            a.SetIterationBehavior(AnimationIterationBehavior::Forever)?;
            light.StartAnimation(h!("Opacity"), &a)?;
        }
        let p = Pulse { visual };
        p.place(r)?;
        Ok(p)
    }
    pub fn place(&self, r: Rect) -> Result<()> {
        self.visual.SetOffset(v3(r.x, r.y))
    }
}

/// A sign that fills up step by step, over and over: something is being joined. `arrived`: a light that goes outwards once.
pub struct Waves {
    pub visual: ContainerVisual,
    _steps: Vec<Layer>,
}
impl Waves {
    /// `r` in pixels. `steps`: the same sign, each fuller than the one before.
    pub fn new(gfx: &Rc<Gfx>, r: Rect, k: f32, steps: &[char], size: f32, col: Color, still: bool) -> Result<Waves> {
        let c = &gfx.compositor;
        let visual = c.CreateContainerVisual()?;
        let ease = c.CreateCubicBezierEasingFunction(v2(0.23, 1.0), v2(0.32, 1.0))?;
        let mut all = vec![];
        for (n, glyph) in steps.iter().enumerate() {
            let l = gfx.layer()?;
            l.paint(r.w / k, r.h / k, k, |p| p.icon(*glyph, rect(0.0, 0.0, r.w / k, r.h / k), size, col))?;
            if !still {
                let from = 0.06 + 0.66 * n as f32 / steps.len() as f32;
                let a = c.CreateScalarKeyFrameAnimation()?;
                a.InsertKeyFrame(0.0, 0.0)?;
                a.InsertKeyFrame(from, 0.0)?;
                a.InsertKeyFrameWithEasingFunction(from + 0.14, 1.0, &ease)?;
                a.InsertKeyFrame(0.88, 1.0)?;
                a.InsertKeyFrame(1.0, 0.0)?;
                a.SetDuration(span(Duration::from_millis(1300)))?;
                a.SetIterationBehavior(AnimationIterationBehavior::Forever)?;
                l.visual.StartAnimation(h!("Opacity"), &a)?;
            }
            visual.Children()?.InsertAtTop(&l.visual)?;
            all.push(l);
        }
        visual.SetOffset(v3(r.x, r.y))?;
        Ok(Waves { visual, _steps: all })
    }
    pub fn arrived(gfx: &Rc<Gfx>, r: Rect, col: Color, still: bool) -> Result<Waves> {
        let c = &gfx.compositor;
        let visual = c.CreateContainerVisual()?;
        let light = c.CreateSpriteVisual()?;
        light.SetBrush(&crate::play::light(c, col)?)?;
        light.SetSize(v2(r.w, r.h))?;
        light.SetCenterPoint(v3(r.w / 2.0, r.h / 2.0))?;
        light.SetOpacity(0.0)?;
        if !still {
            let ease = c.CreateCubicBezierEasingFunction(v2(0.23, 1.0), v2(0.32, 1.0))?;
            let a = c.CreateScalarKeyFrameAnimation()?;
            a.InsertKeyFrame(0.0, 0.9)?;
            a.InsertKeyFrame(1.0, 0.0)?;
            a.SetDuration(span(Duration::from_millis(900)))?;
            light.StartAnimation(h!("Opacity"), &a)?;
            let s = c.CreateVector3KeyFrameAnimation()?;
            s.InsertKeyFrame(0.0, Vector3 { X: 0.4, Y: 0.4, Z: 1.0 })?;
            s.InsertKeyFrameWithEasingFunction(1.0, Vector3 { X: 1.6, Y: 1.6, Z: 1.0 }, &ease)?;
            s.SetDuration(span(Duration::from_millis(900)))?;
            light.StartAnimation(h!("Scale"), &s)?;
        }
        visual.Children()?.InsertAtTop(&light)?;
        visual.SetOffset(v3(r.x, r.y))?;
        Ok(Waves { visual, _steps: vec![] })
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
        let wide = |t: &str| gfx.shared.measure(t, style.size, style.weight, None).0.ceil() + 36.0;
        // Nothing can be painted that is wider than 16384 pixels, and it is there twice.
        let (most, all) = (5000.0 / scale, wide(text));
        let cut: String;
        let text = if all > most {
            let keep = (text.chars().count() as f32 * most / all * 0.9) as usize;
            cut = text.chars().take(keep).chain(['…']).collect();
            &cut
        } else {
            text
        };
        let one = wide(text).min(most);
        let (w, h) = (r.w / scale, r.h / scale);
        // Arabic begins at its right end and passes by to the right.
        let back = rtl(text);
        let line = gfx.layer()?;
        line.paint(if back { one * 2.0 + w } else { one + w }, h, scale, |p| {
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
        let by = (one * scale).round();
        let from = if back { ((0.9 * w - SOFT - 2.0 * one + 36.0) * scale).round() } else { 0.0 };
        a.InsertKeyFrame(0.0, from)?;
        a.InsertKeyFrame(rest / (rest + go), from)?;
        a.InsertKeyFrameWithEasingFunction(1.0, if back { from + by } else { -by }, &linear)?;
        a.SetDuration(span(Duration::from_secs_f32(rest + go)))?;
        a.SetIterationBehavior(AnimationIterationBehavior::Forever)?;
        line.brush().StartAnimation(h!("Offset.X"), &a)?;
        Ok(Marquee { visual, _text: line, _mask: mask })
    }
}

/// A soft line that passes over a page once. What it has passed can be seen, so everything on the page comes in one
/// after another, from the top or from the bottom.
pub struct Reveal {
    /// `t` runs from 0 to 1.
    props: CompositionPropertySet,
    h: f32,
    soft: f32,
    up: bool,
}
impl Reveal {
    /// For a page `h` high.
    pub fn new(gfx: &Gfx, h: f32, up: bool, time: Duration, after: Duration) -> Result<Reveal> {
        let c = &gfx.compositor;
        let props = c.CreatePropertySet()?;
        props.InsertScalar(h!("t"), 0.0)?;
        let a = c.CreateScalarKeyFrameAnimation()?;
        a.InsertKeyFrame(0.0, 0.0)?;
        a.InsertKeyFrameWithEasingFunction(1.0, 1.0, &c.CreateCubicBezierEasingFunction(v2(0.25, 0.35), v2(0.45, 1.0))?)?;
        a.SetDuration(span(time))?;
        a.SetDelayTime(span(after))?;
        a.SetDelayBehavior(AnimationDelayBehavior::SetInitialValueBeforeDelay)?;
        props.StartAnimation(h!("t"), &a)?;
        Ok(Reveal { props, h, soft: h * 0.5, up })
    }
    pub fn fits(&self, h: f32) -> bool {
        self.h == h
    }
    /// Where nothing can be seen yet, and from where on everything can: heights on the page, as formulas.
    fn line(&self) -> (String, String) {
        let (h, s, all) = (self.h, self.soft, self.h + self.soft);
        if self.up {
            (format!("({h} - r.t * {all})"), format!("({h} - r.t * {all} + {s})"))
        } else {
            (format!("(r.t * {all})"), format!("(r.t * {all} - {s})"))
        }
    }
    /// Put it over a layer as large as the page. `Layer::bare` takes it away again.
    pub fn over(&self, gfx: &Gfx, l: &Layer) -> Result<()> {
        let c = &gfx.compositor;
        let g = c.CreateLinearGradientBrush()?;
        g.SetMappingMode(CompositionMappingMode::Absolute)?;
        // The brush stays where it is and only its stops move, as in `soft_edges`. It is so much larger than the page
        // that the soft part fits on either side.
        let all = self.h + 2.0 * self.soft;
        g.SetStartPoint(v2(0.0, -self.soft))?;
        g.SetEndPoint(v2(0.0, self.h + self.soft))?;
        let (none, full) = self.line();
        for (at, seen) in if self.up { [(none, 0.0), (full, 1.0)] } else { [(full, 1.0), (none, 0.0)] } {
            let first = g.ColorStops()?.Size()? == 0;
            let s = c.CreateColorGradientStopWithOffsetAndColor(if first { 0.0 } else { 1.0 }, ui_color(Color::WHITE.alpha(seen)))?;
            let e = c.CreateExpressionAnimationWithExpression(&HSTRING::from(format!("Clamp(({at} + {}) / {all}, 0, 1)", self.soft)))?;
            e.SetReferenceParameter(h!("r"), &self.props)?;
            s.StartAnimation(h!("Offset"), &e)?;
            g.ColorStops()?.Append(&s)?;
        }
        let b = c.CreateMaskBrush()?;
        b.SetSource(l.brush())?;
        b.SetMask(&g)?;
        l.visual.SetBrush(&b)
    }
}

/// Let a strip of scrolled content fade out at the edges of its view instead of being cut off.
/// `scroller` moves the strips, `y` is the strip's place on it, `view` and `total` are heights.
/// `with`: what is passing over the page, and how far down on it the view begins.
#[allow(clippy::too_many_arguments)]
pub fn soft_edges(gfx: &Gfx, strip: &Layer, scroller: &Visual, y: f32, view: f32, total: f32, soft: f32, with: Option<(&Reveal, f32)>) -> Result<()> {
    let c = &gfx.compositor;
    let g = c.CreateLinearGradientBrush()?;
    g.SetMappingMode(CompositionMappingMode::Absolute)?;
    g.SetStartPoint(v2(0.0, 0.0))?;
    g.SetEndPoint(v2(0.0, view))?;
    let expr = |e: String| -> Result<ExpressionAnimation> {
        let e = c.CreateExpressionAnimationWithExpression(&HSTRING::from(e))?;
        e.SetReferenceParameter(h!("s"), scroller)?;
        if let Some((r, _)) = with {
            e.SetReferenceParameter(h!("r"), &r.props)?;
        }
        Ok(e)
    };
    // Nothing fades at an end that has been reached.
    let top = format!("Clamp(-s.Offset.Y, 0, {soft}) / {view}");
    let bottom = format!("1 - Clamp({total} - {view} + s.Offset.Y, 0, {soft}) / {view}");
    let stops = match with {
        None => [(0.0, None), (1.0, Some(top)), (1.0, Some(bottom)), (0.0, None)],
        Some((r, from)) => {
            let (none, full) = r.line();
            let at = |v: &str| format!("Clamp(({v} - {from}) / {view}, 0, 1)");
            let (none, full) = (at(&none), at(&full));
            if r.up {
                [(0.0, Some(none)), (1.0, Some(format!("Max({top}, {full})"))), (1.0, Some(format!("Max({bottom}, {full})"))), (0.0, None)]
            } else {
                [(0.0, None), (1.0, Some(format!("Min({top}, {full})"))), (1.0, Some(format!("Min({bottom}, {full})"))), (0.0, Some(none))]
            }
        }
    };
    for (a, at) in stops {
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
