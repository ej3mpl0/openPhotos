//! Source-space vector marks. Only plain Rust data crosses to the export
//! apartment. Both renderers use the same path builder and image transform.
use super::*;
use crate::{
    geometry::pt,
    media::image::{self, Region},
};
use std::sync::{Arc, Weak};
use windows::Win32::Graphics::Imaging::*;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tool {
    Pen,
    Marker,
    Arrow,
    Box,
    Oval,
    Eraser,
    Pan,
}

#[derive(Clone, PartialEq)]
pub struct Stroke {
    pub tool: Tool,
    pub color: Color,
    pub width: f32,
    pub points: Vec<Point>,
}

#[derive(Clone, Default, PartialEq)]
pub struct Drawing {
    pub size: Size,
    pub marks: Vec<Arc<Stroke>>,
}

impl Stroke {
    pub fn push(&mut self, p: Point) {
        if self.points.last() == Some(&p) {
            return;
        }
        if !matches!(self.tool, Tool::Pen | Tool::Marker) {
            self.points.truncate(1);
        }
        self.points.push(p);
    }

    fn geometry(&self, factory: &ID2D1Factory) -> Result<ID2D1Geometry> {
        let first = self.points[0];
        let last = *self.points.last().unwrap();
        let delta = pt(last.x - first.x, last.y - first.y);
        let shape = rect(
            first.x.min(last.x),
            first.y.min(last.y),
            delta.x.abs(),
            delta.y.abs(),
        );
        unsafe {
            if self.points.len() == 1 || self.tool == Tool::Arrow && first == last {
                return factory
                    .CreateEllipseGeometry(&D2D1_ELLIPSE {
                        point: v(first),
                        radiusX: self.width / 2.,
                        radiusY: self.width / 2.,
                    })?
                    .cast();
            }
            if shape.w > 0. && shape.h > 0. {
                if self.tool == Tool::Box {
                    return factory.CreateRectangleGeometry(&bounds(shape))?.cast();
                }
                if self.tool == Tool::Oval {
                    return factory
                        .CreateEllipseGeometry(&D2D1_ELLIPSE {
                            point: v(shape.center()),
                            radiusX: shape.w / 2.,
                            radiusY: shape.h / 2.,
                        })?
                        .cast();
                }
            }
            let path = factory.CreatePathGeometry()?;
            let sink = path.Open()?;
            sink.BeginFigure(v(first), D2D1_FIGURE_BEGIN_HOLLOW);
            // Quadratic segments share their tangent at each midpoint. Use a
            // single path so a translucent marker doesn't darken at joins.
            for pair in self.points[1..].windows(2) {
                let (p, q) = (pair[0], pair[1]);
                sink.AddQuadraticBezier(&D2D1_QUADRATIC_BEZIER_SEGMENT {
                    point1: v(p),
                    point2: v(pt((p.x + q.x) * 0.5, (p.y + q.y) * 0.5)),
                });
            }
            sink.AddLine(v(last));
            sink.EndFigure(D2D1_FIGURE_END_OPEN);
            if self.tool == Tool::Arrow {
                let length = delta.x.hypot(delta.y);
                let scale = (self.width * 4.2 / length).min(0.44);
                let wing = |k: f32| {
                    v(pt(
                        last.x - (delta.x + k * delta.y) * scale,
                        last.y - (delta.y - k * delta.x) * scale,
                    ))
                };
                sink.BeginFigure(wing(0.62), D2D1_FIGURE_BEGIN_HOLLOW);
                sink.AddLine(v(last));
                sink.AddLine(wing(-0.62));
                sink.EndFigure(D2D1_FIGURE_END_OPEN);
            }
            sink.Close()?;
            path.cast()
        }
    }

    fn paint(
        &self,
        path: &ID2D1Geometry,
        target: &ID2D1RenderTarget,
        brush: &ID2D1SolidColorBrush,
        style: &ID2D1StrokeStyle,
    ) {
        let mut ink = color(self.color);
        if self.tool == Tool::Marker {
            ink.a = 0.42;
        }
        unsafe {
            brush.SetColor(&ink);
            if self.points.len() == 1
                || self.tool == Tool::Arrow && self.points.first() == self.points.last()
            {
                target.FillGeometry(path, brush, None);
            } else {
                target.DrawGeometry(path, brush, self.width, style);
            }
        }
    }
}

// Geometry belongs to the window's factory. Undo history only retains the
// unscaled points, so changing zoom or DPI doesn't rebuild committed paths.
#[derive(Default)]
pub struct Cache(RefCell<Vec<(Weak<Stroke>, ID2D1Geometry)>>);

impl Cache {
    fn sync(&self, c: &Canvas, drawing: &Drawing) -> Result<()> {
        let mut paths = self.0.borrow_mut();
        let common = paths
            .iter()
            .zip(&drawing.marks)
            .take_while(|((owner, _), stroke)| owner.as_ptr() == Arc::as_ptr(stroke))
            .count();
        paths.truncate(common);
        for stroke in &drawing.marks[common..] {
            paths.push((Arc::downgrade(stroke), stroke.geometry(&c.factory)?));
        }
        Ok(())
    }

    pub fn hit(&self, c: &Canvas, drawing: &Drawing, p: Point, radius: f32) -> Option<usize> {
        self.sync(c, drawing).ok()?;
        self.0
            .borrow()
            .iter()
            .zip(&drawing.marks)
            .rposition(|((_, path), stroke)| unsafe {
                path.StrokeContainsPoint(v(p), stroke.width + 2. * radius, &c.round, None, 0.25)
                    .is_ok_and(|hit| hit.as_bool())
            })
    }

    pub fn draw(
        &self,
        c: &Canvas,
        drawing: &Drawing,
        active: Option<&Stroke>,
        dest: Rect,
        turns: u8,
    ) {
        if drawing.marks.is_empty() && active.is_none() {
            self.0.borrow_mut().clear();
            return;
        }
        if self.sync(c, drawing).is_err() {
            return;
        }
        c.with_transform(dest, drawing.size, turns, || {
            for ((_, path), stroke) in self.0.borrow().iter().zip(&drawing.marks) {
                stroke.paint(path, &c.ctx, &c.brush, &c.round);
            }
            if let Some(stroke) = active
                && let Ok(path) = stroke.geometry(&c.factory)
            {
                stroke.paint(&path, &c.ctx, &c.brush, &c.round);
            }
        });
    }
}

/// Draw onto the oriented, cropped WIC bitmap, never a screenshot of the preview.
pub fn composite(
    wic: &IWICImagingFactory,
    source: IWICBitmapSource,
    drawing: &Drawing,
    full: Size,
    turns: u8,
    crop: Option<Rect>,
) -> Result<IWICBitmapSource> {
    if drawing.marks.is_empty() {
        return Ok(source);
    }
    let size = image::dimensions(&source)?;
    if size.area() > 128 * 1024 * 1024 || drawing.size.area() == 0 {
        return Err(E_OUTOFMEMORY.into());
    }
    let offset = crop.map(|r| Region::fraction(r, full));
    let dest = rect(
        -offset.map_or(0., |r| r.x as f32),
        -offset.map_or(0., |r| r.y as f32),
        full.w as f32,
        full.h as f32,
    );
    unsafe {
        let pixels = WICConvertBitmapSource(&GUID_WICPixelFormat32bppPBGRA, &source)?;
        let bitmap = wic.CreateBitmapFromSource(&pixels, WICBitmapCacheOnLoad)?;
        drop(pixels);
        drop(source);
        let factory: ID2D1Factory = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
        let target = factory.CreateWicBitmapRenderTarget(
            &bitmap,
            &D2D1_RENDER_TARGET_PROPERTIES {
                r#type: D2D1_RENDER_TARGET_TYPE_SOFTWARE,
                pixelFormat: D2D1_PIXEL_FORMAT {
                    format: DXGI_FORMAT_B8G8R8A8_UNORM,
                    alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
                },
                dpiX: 96.,
                dpiY: 96.,
                ..Default::default()
            },
        )?;
        let style = round_stroke(&factory)?;
        let brush = target.CreateSolidColorBrush(&color(0xffffff), None)?;
        target.BeginDraw();
        target.SetTransform(&image_transform(dest, drawing.size, turns));
        for stroke in &drawing.marks {
            stroke.paint(&stroke.geometry(&factory)?, &target, &brush, &style);
        }
        target.EndDraw(None, None)?;
        bitmap.cast()
    }
}
