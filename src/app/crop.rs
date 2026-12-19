use crate::geometry::{Point, Rect, Size, pt, rect};

#[derive(Clone, Copy, Debug, Eq, PartialEq, Default)]
pub enum Aspect {
    #[default]
    Free,
    Square,
    Classic,
    Print,
    Wide,
}

impl Aspect {
    pub const ALL: [Self; 5] = [
        Self::Free,
        Self::Square,
        Self::Classic,
        Self::Print,
        Self::Wide,
    ];

    pub fn next(self) -> Self {
        match self {
            Self::Free => Self::Square,
            Self::Square => Self::Classic,
            Self::Classic => Self::Print,
            Self::Print => Self::Wide,
            Self::Wide => Self::Free,
        }
    }

    pub fn label(self, vertical: bool) -> &'static str {
        match self {
            Self::Free => "Libre",
            Self::Square => "1:1",
            Self::Classic => {
                if vertical {
                    "3:4"
                } else {
                    "4:3"
                }
            }
            Self::Print => {
                if vertical {
                    "2:3"
                } else {
                    "3:2"
                }
            }
            Self::Wide => {
                if vertical {
                    "9:16"
                } else {
                    "16:9"
                }
            }
        }
    }

    fn unit(self, vertical: bool) -> Option<Size> {
        Some(
            match self {
                Self::Free => return None,
                Self::Square => Size::new(1, 1),
                Self::Classic => Size::new(4, 3),
                Self::Print => Size::new(3, 2),
                Self::Wide => Size::new(16, 9),
            }
            .turned(vertical as u8),
        )
    }

    pub fn available(self, size: Size, vertical: bool) -> bool {
        self.unit(vertical)
            .is_none_or(|u| size.w >= u.w && size.h >= u.h)
    }

    pub fn centered(self, size: Size, vertical: bool) -> Rect {
        self.constrain(rect(0.05, 0.05, 0.90, 0.90), pt(0.5, 0.5), size, vertical)
    }

    /// Keep the opposite handle fixed. Snap to whole multiples of the ratio
    /// so the displayed dimensions and the exported pixels agree exactly.
    pub fn constrain(self, r: Rect, pivot: Point, size: Size, vertical: bool) -> Rect {
        let Some(unit) = self.unit(vertical) else {
            return r;
        };
        let (w, h) = (size.w as f32, size.h as f32);
        let (a, b) = (unit.w as f32, unit.h as f32);
        let (x, y) = ((r.x + r.w * pivot.x) * w, (r.y + r.h * pivot.y) * h);
        let space = |v: f32, p: f32, limit: f32| {
            if p == 0. {
                limit - v
            } else if p == 1. {
                v
            } else {
                2. * v.min(limit - v)
            }
        };
        let limit = (space(x, pivot.x, w) / a).min(space(y, pivot.y, h) / b);
        let (rw, rh) = (r.w * w, r.h * h);
        let target = match (pivot.x == 0.5, pivot.y == 0.5) {
            (true, true) => (rw / a).min(rh / b),
            (false, true) => rw / a,
            (true, false) => rh / b,
            (false, false) => (rw * a + rh * b) / (a * a + b * b),
        };
        let count = target.round().min((limit + 0.001).floor()).max(1.);
        let (cw, ch) = (count * a, count * b);
        let left = (x - cw * pivot.x).round().clamp(0., (w - cw).max(0.));
        let top = (y - ch * pivot.y).round().clamp(0., (h - ch).max(0.));
        rect(left / w, top / h, cw / w, ch / h)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::media::image::Region;
    #[test]
    fn exact_pixel_ratios_even_on_odd_sized_originals() {
        for size in [
            Size::new(4033, 3023),
            Size::new(720, 1280),
            Size::new(12000, 9000),
        ] {
            for aspect in Aspect::ALL {
                for vertical in [true, false] {
                    let Some(u) = aspect.unit(vertical) else {
                        continue;
                    };
                    for x in [0., 0.5, 1.] {
                        for y in [0., 0.5, 1.] {
                            let crop = aspect.constrain(
                                rect(0.11, 0.33, 0.85, 0.39),
                                pt(x, y),
                                size,
                                vertical,
                            );
                            let r = Region::fraction(crop, size);
                            assert!(r.valid(size));
                            assert_eq!(
                                r.size.w * u.h,
                                r.size.h * u.w,
                                "{r:?} {aspect:?} {vertical}"
                            );
                        }
                    }
                }
            }
        }
    }
}
