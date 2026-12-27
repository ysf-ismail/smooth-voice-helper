//! What lies behind the bar while a window stands on it: two grounds that fade into each other, and two layers of light
//! that drift past each other for a moment whenever the window changes. At rest nothing moves, so it costs nothing.
//! Sizes are physical pixels.
use crate::glass::{fade, span};
use crate::{Bitmap, Gfx, Layer};
use std::cell::Cell;
use std::rc::Rc;
use std::time::{Duration, Instant};
use windows::core::*;
use windows::UI::Composition::*;
use windows_numerics::{Vector2, Vector3};

/// Where the two layers of light come to rest, one after another, in widths of the screen. Never further than one
/// width, and no two in a row are close to each other.
const RESTS: [(f32, f32); 5] = [(-0.12, -0.62), (-0.48, -0.20), (-0.86, -0.55), (-0.42, -0.90), (-0.70, -0.34)];

pub struct Aurora {
    pub visual: ContainerVisual,
    ground: ContainerVisual,
    floors: [Layer; 2],
    /// Which of them is in front, and until when it is still coming.
    front: Cell<usize>,
    coming: Cell<Option<Instant>>,
    glow: ContainerVisual,
    /// Each layer of light, painted once and shown twice side by side, so that it can go round.
    lights: [(ContainerVisual, Layer, SpriteVisual); 2],
    rest: Cell<usize>,
    size: Cell<(f32, f32)>,
    shown: Cell<bool>,
}

impl Aurora {
    pub fn new(gfx: &Rc<Gfx>) -> Result<Aurora> {
        let c = &gfx.compositor;
        let (visual, ground, glow) = (c.CreateContainerVisual()?, c.CreateContainerVisual()?, c.CreateContainerVisual()?);
        visual.Children()?.InsertAtTop(&ground)?;
        visual.Children()?.InsertAtTop(&glow)?;
        visual.SetClip(&c.CreateInsetClip()?)?;
        visual.SetOpacity(0.0)?;
        let floor = || -> Result<Layer> {
            let l = gfx.layer()?;
            l.visual.SetOpacity(0.0)?;
            ground.Children()?.InsertAtTop(&l.visual)?;
            Ok(l)
        };
        let light = || -> Result<_> {
            let (both, l, again) = (c.CreateContainerVisual()?, gfx.layer()?, c.CreateSpriteVisual()?);
            both.Children()?.InsertAtTop(&l.visual)?;
            both.Children()?.InsertAtTop(&again)?;
            glow.Children()?.InsertAtTop(&both)?;
            Ok((both, l, again))
        };
        let (floors, lights) = ([floor()?, floor()?], [light()?, light()?]);
        Ok(Aurora { visual, ground, floors, front: Cell::new(0), coming: Cell::new(None), glow, lights, rest: Cell::new(0), size: Cell::new((0.0, 0.0)), shown: Cell::new(false) })
    }
    /// Where it is. What was painted for another size has to be painted again.
    pub fn place(&self, y: f32, w: f32, h: f32) -> Result<()> {
        self.size.set((w, h));
        self.visual.SetOffset(Vector3 { X: 0.0, Y: y, Z: 0.0 })?;
        for v in [&self.visual, &self.ground, &self.glow] {
            v.SetSize(Vector2 { X: w, Y: h })?;
        }
        Ok(())
    }
    /// The light, in two layers. Their pictures may be smaller than the screen: there is nothing sharp in them.
    pub fn light(&self, layers: [&Bitmap; 2]) -> Result<()> {
        let (w, h) = self.size.get();
        let at = RESTS[self.rest.get()];
        for ((both, l, again), (b, x)) in self.lights.iter().zip(layers.into_iter().zip([at.0, at.1])) {
            l.paint(b.w as f32, b.h as f32, 1.0, |p| p.image(b, p.area(), 0.0, 1.0))?;
            l.stretch()?;
            again.SetBrush(l.brush())?;
            again.SetOffset(Vector3 { X: w, Y: 0.0, Z: 0.0 })?;
            l.visual.SetSize(Vector2 { X: w, Y: h })?;
            again.SetSize(Vector2 { X: w, Y: h })?;
            both.StopAnimation(h!("Offset.X"))?;
            both.SetOffset(Vector3 { X: x * w, Y: 0.0, Z: 0.0 })?;
        }
        Ok(())
    }
    /// Is the last ground still coming? Another one has to wait for it.
    pub fn busy(&self) -> Option<Instant> {
        self.coming.get().filter(|t| *t > Instant::now())
    }
    /// Other colours have come up from the window. With nothing on show they are simply there.
    pub fn ground(&self, b: &Bitmap, time: Duration) -> Result<()> {
        let (w, h) = self.size.get();
        let next = 1 - self.front.get();
        let l = &self.floors[next];
        l.paint(b.w as f32, b.h as f32, 1.0, |p| p.image(b, p.area(), 0.0, 1.0))?;
        l.stretch()?;
        // The outermost points fade out to the side, so they stand outside.
        let out = w / b.w as f32;
        l.visual.SetOffset(Vector3 { X: -out, Y: 0.0, Z: 0.0 })?;
        l.visual.SetSize(Vector2 { X: w + out * 2.0, Y: h })?;
        self.ground.Children()?.Remove(&l.visual)?;
        self.ground.Children()?.InsertAtTop(&l.visual)?;
        let time = if self.shown.get() { time } else { Duration::ZERO };
        fade(&l.visual, Some(0.0), 1.0, time, Duration::ZERO)?;
        self.front.set(next);
        self.coming.set((!time.is_zero()).then(|| Instant::now() + time + Duration::from_millis(30)));
        Ok(())
    }
    /// How strong the light is.
    pub fn strength(&self, k: f32, time: Duration) -> Result<()> {
        fade(&self.glow, None, k, time, Duration::ZERO)
    }
    /// The light moves on and comes to rest somewhere else.
    pub fn flow(&self, time: Duration) -> Result<()> {
        if time.is_zero() {
            return Ok(());
        }
        let next = (self.rest.get() + 1) % RESTS.len();
        self.rest.set(next);
        let w = self.size.get().0;
        for ((both, ..), x) in self.lights.iter().zip([RESTS[next].0, RESTS[next].1]) {
            let c = both.Compositor()?;
            let a = c.CreateScalarKeyFrameAnimation()?;
            // From wherever it is by now: quick to start, and long in coming to rest.
            a.InsertKeyFrameWithEasingFunction(1.0, x * w, &c.CreateCubicBezierEasingFunction(Vector2 { X: 0.22, Y: 0.8 }, Vector2 { X: 0.28, Y: 1.0 })?)?;
            a.SetDuration(span(time))?;
            both.StartAnimation(h!("Offset.X"), &a)?;
        }
        Ok(())
    }
    pub fn shown(&self) -> bool {
        self.shown.get()
    }
    pub fn show(&self, on: bool, time: Duration) -> Result<()> {
        if self.shown.replace(on) == on {
            return Ok(());
        }
        fade(&self.visual, None, if on { 1.0 } else { 0.0 }, time, Duration::ZERO)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_light_never_leaves_the_screen_and_always_has_a_way_to_go() {
        for (i, r) in RESTS.iter().enumerate() {
            let n = RESTS[(i + 1) % RESTS.len()];
            assert!([r.0, r.1].iter().all(|x| (-1.0..=0.0).contains(x)));
            assert!((r.0 - n.0).abs() > 0.1 && (r.1 - n.1).abs() > 0.1);
        }
    }
}
