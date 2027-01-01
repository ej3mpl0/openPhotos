//! Layout is in DIPs. Image sizes and the numeric zoom stay in physical pixels.
#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub struct Point {
    pub x: f32,
    pub y: f32,
}

pub const fn pt(x: f32, y: f32) -> Point {
    Point { x, y }
}

#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

pub const fn rect(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect { x, y, w, h }
}

impl Rect {
    pub fn right(self) -> f32 {
        self.x + self.w
    }
    pub fn bottom(self) -> f32 {
        self.y + self.h
    }
    pub fn cx(self) -> f32 {
        self.x + self.w * 0.5
    }
    pub fn cy(self) -> f32 {
        self.y + self.h * 0.5
    }
    pub fn center(self) -> Point {
        pt(self.cx(), self.cy())
    }
    pub fn inset(self, d: f32) -> Self {
        rect(self.x + d, self.y + d, self.w - d * 2., self.h - d * 2.)
    }
    pub fn contains(self, p: Point) -> bool {
        p.x >= self.x && p.x < self.right() && p.y >= self.y && p.y < self.bottom()
    }
    pub fn intersect(self, other: Self) -> Self {
        let x = self.x.max(other.x);
        let y = self.y.max(other.y);
        rect(
            x,
            y,
            (self.right().min(other.right()) - x).max(0.),
            (self.bottom().min(other.bottom()) - y).max(0.),
        )
    }
    pub fn fit(self, size: Size) -> Self {
        let z = (self.w / size.w as f32).min(self.h / size.h as f32);
        let (w, h) = (z * size.w as f32, z * size.h as f32);
        rect(self.cx() - w * 0.5, self.cy() - h * 0.5, w, h)
    }
    pub fn fraction(self, x: f32) -> f32 {
        ((x - self.x) / self.w.max(1.)).clamp(0., 1.)
    }
}

#[derive(Clone, Copy, Default, Debug, PartialEq, Eq, Hash)]
pub struct Size {
    pub w: u32,
    pub h: u32,
}

impl Size {
    pub const fn new(w: u32, h: u32) -> Self {
        Self { w, h }
    }
    pub fn edge(self) -> u32 {
        self.w.max(self.h)
    }
    pub fn area(self) -> u64 {
        self.w as u64 * self.h as u64
    }
    pub fn turned(self, turns: u8) -> Self {
        if turns & 1 == 1 {
            Self::new(self.h, self.w)
        } else {
            self
        }
    }
    pub fn bounded(self, edge: u32, pixels: u64) -> Self {
        let scale = (edge as f64 / self.edge() as f64)
            .min((pixels as f64 / self.area() as f64).sqrt())
            .min(1.);
        let dim = |v| ((v as f64 * scale).round() as u32).max(1);
        Self::new(dim(self.w), dim(self.h))
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct View {
    /// Physical pixels per image pixel. None follows the window.
    pub zoom: Option<f32>,
    /// Videos can fill a larger viewport. Photos fit up to actual size.
    pub upscale: bool,
    // Offset from the centre, as fractions of the drawn image.
    pub pan: Point,
    pub turns: u8,
}

impl View {
    /// Blend offsets in screen space to keep the pixel under the pointer fixed.
    pub fn between(self, to: Self, t: f32) -> Self {
        let (Some(a), Some(b)) = (self.zoom, to.zoom) else {
            return to;
        };
        if t >= 1. {
            return to;
        }
        let z = a * (1. - t) + b * t;
        let offset = |u, v| (u * a * (1. - t) + v * b * t) / z;
        Self {
            zoom: Some(z),
            pan: pt(offset(self.pan.x, to.pan.x), offset(self.pan.y, to.pan.y)),
            ..to
        }
    }
    pub fn fit(&mut self) {
        self.zoom = None;
        self.pan = Point::default();
    }
    pub fn rotate(&mut self, clockwise: bool) {
        self.turns = (self.turns + if clockwise { 1 } else { 3 }) % 4;
        self.fit();
    }
    pub fn scale(&self, area: Rect, size: Size, dpi: f32) -> f32 {
        self.zoom.unwrap_or_else(|| {
            let s = size.turned(self.turns);
            let fit = (area.w / s.w as f32).min(area.h / s.h as f32) * dpi;
            if self.upscale { fit } else { fit.min(1.) }
        })
    }
    pub fn bounds(&self, area: Rect, size: Size, dpi: f32) -> Rect {
        let z = self.scale(area, size, dpi) / dpi;
        let size = size.turned(self.turns);
        let (w, h) = (size.w as f32 * z, size.h as f32 * z);
        let offset = |span: f32, view: f32, pan: f32| {
            let max_px = ((span - view) * 0.5).max(0.);
            (pan * span).clamp(-max_px, max_px)
        };
        let snap = |p: f32| (p * dpi).round() / dpi;
        rect(
            snap(area.cx() - w / 2. + offset(w, area.w, self.pan.x)),
            snap(area.cy() - h / 2. + offset(h, area.h, self.pan.y)),
            w,
            h,
        )
    }
    pub fn zoom_at(&mut self, area: Rect, size: Size, dpi: f32, p: Point, scale: f32) {
        let before = self.bounds(area, size, dpi);
        let fx = (p.x - before.cx()) / before.w;
        let fy = (p.y - before.cy()) / before.h;
        self.zoom = Some(scale.clamp((8. / size.edge() as f32).min(0.01), 64.));
        let after = self.bounds(area, size, dpi);
        self.pan = pt(
            (p.x - area.cx()) / after.w - fx,
            (p.y - area.cy()) / after.h - fy,
        );
        self.clamp(area, after);
    }
    fn clamp(&mut self, area: Rect, image: Rect) {
        let limit = |v: f32, span: f32, canvas: f32| {
            let bound = ((1. - canvas / span) * 0.5).max(0.);
            v.clamp(-bound, bound)
        };
        self.pan.x = limit(self.pan.x, image.w, area.w);
        self.pan.y = limit(self.pan.y, image.h, area.h);
    }
    pub fn drag(&mut self, area: Rect, image: Rect, delta: Point) {
        self.pan.x += delta.x / image.w;
        self.pan.y += delta.y / image.h;
        self.clamp(area, image);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fit_is_physical_and_preserves_aspect() {
        let area = rect(0., 0., 800., 600.);
        let mut v = View::default();
        let size = Size::new(2400, 1600);
        let out = v.bounds(area, size, 1.5);
        assert_eq!(out.w, 800.);
        assert_eq!(v.scale(area, size, 1.5), 0.5);
        v.rotate(true);
        assert_eq!(v.bounds(area, size, 1.5).h, 600.);
        assert_eq!(v.scale(area, Size::new(24, 16), 2.), 1.);
    }

    #[test]
    fn video_fit_uses_the_whole_viewport_without_cropping() {
        let mut v = View {
            upscale: true,
            ..View::default()
        };
        let area = rect(0., 0., 1280., 720.);
        let small = Size::new(640, 360);
        assert_eq!(v.bounds(area, small, 2.), area);
        assert_eq!(v.bounds(area, Size::new(3840, 2160), 1.), area);
        let wide = v.bounds(area, Size::new(888, 476), 2.);
        assert_eq!(wide.w, area.w);
        assert!((wide.h - 1280. * 476. / 888.).abs() < 0.001);
        assert!((wide.cy() - area.cy()).abs() <= 0.25);
        v.rotate(true);
        assert_eq!(v.bounds(area, small, 2.), rect(437.5, 0., 405., 720.));
        v.rotate(false);
        v.zoom_at(area, small, 2., pt(320., 360.), 5.);
        assert_eq!(v.bounds(area, small, 2.).fraction(320.), 0.25);
        v.fit();
        assert_eq!(v.bounds(area, small, 2.), area);
        assert_eq!(v.pan, Point::default());
        assert_eq!(View::default().scale(area, small, 2.), 1.);
    }
    #[test]
    fn zoom_keeps_pointer_and_pan_stops_at_edges() {
        let area = rect(50., 50., 500., 500.);
        let s = Size::new(1000, 1000);
        let mut v = View::default();
        v.zoom_at(area, s, 1., pt(150., 300.), 1.);
        let dest = v.bounds(area, s, 1.);
        assert_eq!(dest.fraction(150.), 0.2);
        v.drag(area, dest, pt(5000., -5000.));
        let dest = v.bounds(area, s, 1.);
        assert_eq!(dest.x, 50.);
        assert_eq!(dest.bottom(), 550.);
    }
    #[test]
    fn zoom_transition_keeps_the_same_anchor() {
        let area = rect(50., 50., 500., 500.);
        let size = Size::new(1000, 1000);
        let from = View {
            zoom: Some(0.5),
            ..View::default()
        };
        let mut to = from;
        to.zoom_at(area, size, 1., pt(150., 300.), 2.);
        for i in 0..=10 {
            let r = from.between(to, i as f32 / 10.).bounds(area, size, 1.);
            assert!((r.fraction(150.) - 0.2).abs() < 0.001);
        }
    }
    #[test]
    fn huge_images_respect_both_limits() {
        assert_eq!(
            Size::new(12000, 9000).bounded(16384, 12_000_000),
            Size::new(4000, 3000)
        );
        assert_eq!(
            Size::new(1, 100_000).bounded(2048, 12_000_000),
            Size::new(1, 2048)
        );
    }
}
