//! Cards that stand in depth: a window's live picture on each, turned and placed by the compositor. A thumbnail of
//! the window manager cannot lean, but the visual it gives here can, like any other. Sizes are physical pixels.
use crate::thumbs::{shared, Thumbs, Tree};
use crate::{Gfx, Painter};
use smooth_shapes::color::Color;
use smooth_shapes::{rect, Rect};
use std::collections::HashMap;
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Direct2D::ID2D1DeviceContext;
use windows::Win32::Graphics::DirectComposition::*;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows_numerics::{Matrix3x2, Matrix4x4};

/// One thing about a card on its way: a cubic of the seconds from now, and where it ends.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Move {
    pub to: f32,
    pub since: f64,
    pub time: f32,
    pub k: [f32; 4],
}

/// The order of the moves of a card: across, down, nearness, degrees turned, how much is seen, shade, rim.
pub const MOVES: usize = 7;

pub struct Scene {
    /// The upper left corner of the stage in our window.
    pub at: (f32, f32),
    /// The point depth runs to, counted from there, and how far the eye is from it.
    pub eye: (f32, f32, f32),
    /// Pixels in a unit of the interface.
    pub scale: f32,
    pub radius: f32,
    pub face: Color,
    pub edge: Color,
    pub rim: Color,
    /// Seconds on the clock the moves count from.
    pub now: f64,
}

pub struct Piece<'a> {
    pub serial: u64,
    /// The window whose picture it carries; 0: none, it only shows its icon.
    pub window: isize,
    pub size: (f32, f32),
    pub moves: [Move; MOVES],
    /// What stands on a card without a picture, painted into a square of this many units. `key` changes with it.
    pub icon: (u64, &'a dyn Fn(&mut Painter, Rect)),
}

/// The room around a card for its shadow, in units of the interface.
const ROOM: f32 = 26.0;
/// The side of the icon on a card without a picture.
const ICON: f32 = 96.0;

struct Card {
    serial: u64,
    root: IDCompositionVisual2,
    fx: IDCompositionEffectGroup,
    turn: IDCompositionRotateTransform3D,
    shift: IDCompositionTranslateTransform3D,
    shade: IDCompositionEffectGroup,
    rim: IDCompositionEffectGroup,
    /// What holds the picture, and the picture.
    live: Option<(IDCompositionVisual2, isize)>,
    face: IDCompositionVisual2,
    key: (u64, bool),
    size: (f32, f32),
    applied: [Option<Move>; MOVES],
}

#[derive(Default)]
pub(crate) struct Cards {
    cards: Vec<Card>,
    /// Painted once for all cards of the same size.
    painted: HashMap<(u32, u32, u8, u64), IDCompositionSurface>,
    order: Vec<u64>,
    /// Where the eye was when the cards were made: another one needs other cards.
    made: Option<(f32, f32, f32, f32, f32)>,
}

fn surface(tree: &Tree, gfx: &Gfx, (w, h): (u32, u32), scale: f32, draw: impl FnOnce(&mut Painter, Rect)) -> Result<IDCompositionSurface> {
    unsafe {
        let s = tree.dev.CreateSurface(w.max(1), h.max(1), DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_ALPHA_MODE_PREMULTIPLIED)?;
        let mut at = POINT::default();
        let dc: ID2D1DeviceContext = s.BeginDraw(None, &mut at)?;
        dc.SetDpi(96.0, 96.0);
        let base = Matrix3x2 { M11: scale, M12: 0.0, M21: 0.0, M22: scale, M31: at.x as f32, M32: at.y as f32 };
        dc.SetTransform(&base);
        dc.Clear(None);
        let area = rect(0.0, 0.0, w as f32 / scale, h as f32 / scale);
        draw(&mut Painter::new(&dc, gfx, base, scale, (area.w, area.h)), area);
        s.EndDraw()?;
        Ok(s)
    }
}

/// The dark ground of a card and its shadow. `r`: the card in the surface, in units.
pub fn paint_face(p: &mut Painter, r: Rect, radius: f32, face: Color) {
    // Many thin steps: a few broad ones show as rings on a light ground.
    for i in (1..=24).rev() {
        let g = i as f32;
        p.fill(rect(r.x - g, r.y - g + 6.0, r.w + 2.0 * g, r.h + 2.0 * g), radius + g, Color::BLACK.alpha(0.0135));
    }
    p.fill(r, radius, face);
}

fn animation(dev: &IDCompositionDesktopDevice, m: &Move, less: f32) -> Result<IDCompositionAnimation> {
    unsafe {
        let a = dev.CreateAnimation()?;
        a.AddCubic(0.0, m.k[0] - less, m.k[1], m.k[2], m.k[3])?;
        a.End(m.time as f64, m.to - less)?;
        Ok(a)
    }
}

impl Card {
    fn follow(&mut self, dev: &IDCompositionDesktopDevice, moves: &[Move; MOVES], eye: (f32, f32), now: f64) -> Result<()> {
        for (i, m) in moves.iter().enumerate() {
            if self.applied[i] == Some(*m) {
                continue;
            }
            let less = match i {
                0 => eye.0,
                1 => eye.1,
                _ => 0.0,
            };
            unsafe {
                // A card that is made again must not move once more.
                if m.time <= 0.0 || now - m.since >= m.time as f64 {
                    let v = m.to - less;
                    match i {
                        0 => self.shift.SetOffsetX2(v)?,
                        1 => self.shift.SetOffsetY2(v)?,
                        2 => self.shift.SetOffsetZ2(v)?,
                        3 => self.turn.SetAngle2(v)?,
                        4 => self.fx.SetOpacity2(v)?,
                        5 => self.shade.SetOpacity2(v)?,
                        _ => self.rim.SetOpacity2(v)?,
                    }
                } else {
                    let a = animation(dev, m, less)?;
                    match i {
                        0 => self.shift.SetOffsetX(&a)?,
                        1 => self.shift.SetOffsetY(&a)?,
                        2 => self.shift.SetOffsetZ(&a)?,
                        3 => self.turn.SetAngle(&a)?,
                        4 => self.fx.SetOpacity(&a)?,
                        5 => self.shade.SetOpacity(&a)?,
                        _ => self.rim.SetOpacity(&a)?,
                    }
                }
            }
            self.applied[i] = Some(*m);
        }
        Ok(())
    }
}

fn add(to: &IDCompositionVisual2, v: &IDCompositionVisual2, above: Option<&IDCompositionVisual2>) -> Result<()> {
    unsafe {
        match above {
            Some(r) => to.AddVisual(v, true, r),
            None => to.AddVisual(v, false, None),
        }
    }
}

impl Cards {
    fn make(&mut self, tree: &Tree, gfx: &Gfx, win: HWND, s: &Scene, p: &Piece) -> Result<Card> {
        let dev = &tree.dev;
        let (w, h) = p.size;
        let k = s.scale;
        let room = (ROOM * k).round();
        unsafe {
            let root = dev.CreateVisual()?;
            let fx = dev.CreateEffectGroup()?;
            let turn = dev.CreateRotateTransform3D()?;
            turn.SetAxisX2(0.0)?;
            turn.SetAxisY2(1.0)?;
            turn.SetAxisZ2(0.0)?;
            let shift = dev.CreateTranslateTransform3D()?;
            let lens = dev.CreateMatrixTransform3D()?;
            let (ex, ey, far) = s.eye;
            // What `smooth_core::stack::lens` is: nearer is larger, seen towards the eye's point. Depth is used up.
            let m = Matrix4x4 { M11: 1.0, M22: 1.0, M33: 0.0, M34: -1.0 / far, M31: -(s.at.0 + ex) / far, M32: -(s.at.1 + ey) / far, M41: s.at.0 + ex, M42: s.at.1 + ey, M44: 1.0, ..Default::default() };
            lens.SetMatrix(&m)?;
            let parts: [Option<IDCompositionTransform3D>; 3] = [Some(turn.cast()?), Some(shift.cast()?), Some(lens.cast()?)];
            fx.SetTransform3D(&dev.CreateTransform3DGroup(&parts)?)?;
            root.SetEffect(&fx)?;

            // The picture first: a window that will not give one gets an icon on its card.
            let live = if p.window != 0 { picture(tree, win, HWND(p.window as _), (w, h), s.radius).ok() } else { None };

            let face = dev.CreateVisual()?;
            face.SetOffsetX2(-w / 2.0 - room)?;
            face.SetOffsetY2(-h / 2.0 - room)?;
            add(&root, &face, None)?;
            let mut top = face.clone();
            if let Some((v, _)) = &live {
                add(&root, v, Some(&top))?;
                top = v.clone();
            }

            // A small black square, stretched over the card and cut round, darkens those behind.
            let dark = self.cached((4, 4, 0, 0), || surface(tree, gfx, (4, 4), 1.0, |p, a| p.fill(a, 0.0, Color::BLACK)))?;
            let shade_v = dev.CreateVisual()?;
            shade_v.SetContent(&dark)?;
            shade_v.SetTransform2(&Matrix3x2 { M11: w / 4.0, M12: 0.0, M21: 0.0, M22: h / 4.0, M31: -w / 2.0, M32: -h / 2.0 })?;
            let clip = dev.CreateRectangleClip()?;
            clip.SetLeft2(0.0)?;
            clip.SetTop2(0.0)?;
            clip.SetRight2(4.0)?;
            clip.SetBottom2(4.0)?;
            let (rx, ry) = (s.radius * 4.0 / w, s.radius * 4.0 / h);
            clip.SetTopLeftRadiusX2(rx)?;
            clip.SetTopLeftRadiusY2(ry)?;
            clip.SetTopRightRadiusX2(rx)?;
            clip.SetTopRightRadiusY2(ry)?;
            clip.SetBottomLeftRadiusX2(rx)?;
            clip.SetBottomLeftRadiusY2(ry)?;
            clip.SetBottomRightRadiusX2(rx)?;
            clip.SetBottomRightRadiusY2(ry)?;
            shade_v.SetClip(&clip)?;
            let shade = dev.CreateEffectGroup()?;
            shade_v.SetEffect(&shade)?;
            add(&root, &shade_v, Some(&top))?;

            // The thin light along the edge, and over it the green one of the chosen card.
            let out = (3.0 * k).round();
            let (sw, sh) = ((w + 2.0 * out).ceil() as u32, (h + 2.0 * out).ceil() as u32);
            let radius = s.radius / k;
            let (edge, green) = (s.edge, s.rim);
            let line = self.cached((sw, sh, 1, 0), || surface(tree, gfx, (sw, sh), k, |p, a| p.stroke(a.inset(out / k + 0.5, out / k + 0.5), radius, 1.0, edge)))?;
            let ring = self.cached((sw, sh, 2, 0), || surface(tree, gfx, (sw, sh), k, |p, a| p.stroke(a.inset(out / k - 1.0, out / k - 1.0), radius + 1.0, 2.0, green)))?;
            let mut last = shade_v;
            let mut rim = None;
            for (content, fade) in [(line, false), (ring, true)] {
                let v = dev.CreateVisual()?;
                v.SetContent(&content)?;
                v.SetOffsetX2((-w / 2.0 - out).round())?;
                v.SetOffsetY2((-h / 2.0 - out).round())?;
                if fade {
                    let g = dev.CreateEffectGroup()?;
                    v.SetEffect(&g)?;
                    rim = Some(g);
                }
                add(&root, &v, Some(&last))?;
                last = v;
            }
            if let Some((v, _)) = &live {
                v.SetOffsetX2(-w / 2.0)?;
                v.SetOffsetY2(-h / 2.0)?;
            }
            let Some(rim) = rim else { return Err(Error::empty()) };
            Ok(Card { serial: p.serial, root, fx, turn, shift, shade, rim, live, face, key: (u64::MAX, false), size: p.size, applied: [None; MOVES] })
        }
    }

    fn cached(&mut self, key: (u32, u32, u8, u64), make: impl FnOnce() -> Result<IDCompositionSurface>) -> Result<IDCompositionSurface> {
        if let Some(s) = self.painted.get(&key) {
            return Ok(s.clone());
        }
        let s = make()?;
        self.painted.insert(key, s.clone());
        Ok(s)
    }

    /// The ground of the card, with the icon where there is no picture.
    fn face(&mut self, tree: &Tree, gfx: &Gfx, s: &Scene, p: &Piece, at: usize) -> Result<()> {
        let bare = self.cards[at].live.is_none();
        let key = (if bare { p.icon.0 } else { 0 }, bare);
        if self.cards[at].key == key {
            return Ok(());
        }
        let (w, h) = p.size;
        let k = s.scale;
        let room = (ROOM * k).round();
        let size = ((w + 2.0 * room).ceil() as u32, (h + 2.0 * room).ceil() as u32);
        let (radius, colour, icon) = (s.radius / k, s.face, p.icon.1);
        let made = self.cached((size.0, size.1, 3 + bare as u8, key.0), || {
            surface(tree, gfx, size, k, |painter, a| {
                let card = a.inset(room / k, room / k);
                paint_face(painter, card, radius, colour);
                if bare {
                    let side = ICON.min(card.h * 0.5).min(card.w * 0.5);
                    icon(painter, card.center(side, side));
                }
            })
        })?;
        unsafe { self.cards[at].face.SetContent(&made)? };
        self.cards[at].key = key;
        Ok(())
    }

    fn drop_card(tree: &Tree, c: &Card) {
        unsafe {
            if let Some((_, id)) = &c.live {
                let _ = DwmUnregisterThumbnail(*id);
            }
            let _ = tree.host.RemoveVisual(&c.root);
        }
    }
}

/// The live picture of a window, `size` large, its corner at (0, 0) of what is returned.
fn picture(tree: &Tree, win: HWND, source: HWND, size: (f32, f32), radius: f32) -> Result<(IDCompositionVisual2, isize)> {
    let f = shared().ok_or_else(Error::empty)?;
    unsafe {
        let plain = DwmRegisterThumbnail(win, source)?;
        let whole = DwmQueryThumbnailSourceSize(plain).unwrap_or_default();
        let _ = DwmUnregisterThumbnail(plain);
        if whole.cx <= 0 || whole.cy <= 0 {
            return Err(Error::empty());
        }
        const ENABLE_3D: u32 = 0x400_0000;
        let all = RECT { left: 0, top: 0, right: whole.cx, bottom: whole.cy };
        let p = DWM_THUMBNAIL_PROPERTIES {
            dwFlags: DWM_TNP_VISIBLE | DWM_TNP_RECTDESTINATION | DWM_TNP_RECTSOURCE | DWM_TNP_OPACITY | ENABLE_3D,
            rcDestination: all,
            rcSource: all,
            opacity: 255,
            fVisible: true.into(),
            ..Default::default()
        };
        let (mut v, mut id) = (std::ptr::null_mut(), 0isize);
        f(win, source, 2, &p, tree.dev.as_raw(), &mut v, &mut id).ok()?;
        if v.is_null() {
            return Err(Error::empty());
        }
        let v: IDCompositionVisual2 = IUnknown::from_raw(v).cast().inspect_err(|_| {
            let _ = DwmUnregisterThumbnail(id);
        })?;
        let made = (|| -> Result<IDCompositionVisual2> {
            let (sx, sy) = (size.0 / whole.cx as f32, size.1 / whole.cy as f32);
            // The holder is moved to its place; the one inside is scaled and cut, in the window's own pixels.
            let holder = tree.dev.CreateVisual()?;
            let page = tree.dev.CreateVisual()?;
            page.SetTransform2(&Matrix3x2 { M11: sx, M12: 0.0, M21: 0.0, M22: sy, M31: 0.0, M32: 0.0 })?;
            let clip = tree.dev.CreateRectangleClip()?;
            clip.SetLeft2(0.0)?;
            clip.SetTop2(0.0)?;
            clip.SetRight2(whole.cx as f32)?;
            clip.SetBottom2(whole.cy as f32)?;
            let (rx, ry) = (radius / sx, radius / sy);
            clip.SetTopLeftRadiusX2(rx)?;
            clip.SetTopLeftRadiusY2(ry)?;
            clip.SetTopRightRadiusX2(rx)?;
            clip.SetTopRightRadiusY2(ry)?;
            clip.SetBottomLeftRadiusX2(rx)?;
            clip.SetBottomLeftRadiusY2(ry)?;
            clip.SetBottomRightRadiusX2(rx)?;
            clip.SetBottomRightRadiusY2(ry)?;
            page.SetClip(&clip)?;
            page.AddVisual(&v, false, None)?;
            holder.AddVisual(&page, false, None)?;
            Ok(holder)
        })();
        match made {
            Ok(holder) => Ok((holder, id)),
            Err(e) => {
                let _ = DwmUnregisterThumbnail(id);
                Err(e)
            }
        }
    }
}

impl Thumbs {
    /// Show these cards, the first one furthest back. Those not in the list are taken away.
    pub fn stage(&mut self, s: &Scene, pieces: &[Piece]) -> Result<()> {
        let gfx = self.gfx.clone();
        // Another device means other surfaces, and nothing that was painted is of use.
        if self.painted_on != gfx.generation() {
            self.clear();
            self.tree = None;
        }
        let win = self.win;
        let Some(tree) = self.tree().cloned() else { return Err(Error::empty()) };
        let mut cards = std::mem::take(&mut self.cards);
        let made = Some((s.at.0, s.at.1, s.eye.0, s.eye.1, s.eye.2));
        if cards.made != made {
            cards.clear(&tree);
            cards.made = made;
        }
        let mut result = Ok(());
        cards.cards.retain(|c| {
            let keep = pieces.iter().any(|p| p.serial == c.serial && p.size == c.size);
            if !keep {
                Cards::drop_card(&tree, c);
            }
            keep
        });
        for p in pieces {
            if !cards.cards.iter().any(|c| c.serial == p.serial) {
                match cards.make(&tree, &gfx, win, s, p) {
                    Ok(c) => {
                        cards.order.clear();
                        cards.cards.push(c);
                    }
                    Err(e) => result = Err(e),
                }
            }
            if let Some(at) = cards.cards.iter().position(|c| c.serial == p.serial) {
                let done = cards.face(&tree, &gfx, s, p, at).and_then(|_| cards.cards[at].follow(&tree.dev, &p.moves, (s.eye.0, s.eye.1), s.now));
                result = result.and(done);
            }
        }
        let order: Vec<u64> = pieces.iter().map(|p| p.serial).filter(|n| cards.cards.iter().any(|c| c.serial == *n)).collect();
        if order != cards.order {
            unsafe {
                let mut last: Option<IDCompositionVisual2> = None;
                for n in &order {
                    let Some(c) = cards.cards.iter().find(|c| c.serial == *n) else { continue };
                    let _ = tree.host.RemoveVisual(&c.root);
                    result = result.and(add(&tree.host, &c.root, last.as_ref()));
                    last = Some(c.root.clone());
                }
            }
            cards.order = order;
        }
        self.cards = cards;
        unsafe { result.and(tree.dev.Commit()) }
    }

    /// Take the cards away, and only them.
    pub fn unstage(&mut self) {
        if let Some(tree) = self.tree.clone() {
            if self.staged() {
                self.cards.clear(&tree);
                unsafe {
                    let _ = tree.dev.Commit();
                }
            }
        }
    }

    /// Whether cards are standing.
    pub fn staged(&self) -> bool {
        !self.cards.cards.is_empty()
    }
}

impl Cards {
    pub(crate) fn clear(&mut self, tree: &Tree) {
        for c in std::mem::take(&mut self.cards) {
            Cards::drop_card(tree, &c);
        }
        self.painted.clear();
        self.order.clear();
    }
}
