//! The swap chain, video decoder and Direct2D share a single D3D11 device.
//! All GPU resources are owned and dropped by the window thread.
pub mod ink;
use crate::{
    common::trace,
    geometry::{Point, Rect, Size, rect},
};
use std::cell::RefCell;
use std::collections::{HashMap, VecDeque};
use windows::{
    Win32::{
        Foundation::*,
        Graphics::{
            Direct2D::{Common::*, *},
            Direct3D::*,
            Direct3D11::*,
            DirectWrite::*,
            Dxgi::{Common::*, *},
        },
        System::Threading::WaitForSingleObject,
        UI::Shell::SHCreateMemStream,
    },
    core::{Interface, Result, w},
};
use windows_numerics::{Matrix3x2, Vector2};

pub type Bitmap = ID2D1Bitmap1;
pub type Color = u32;

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub enum Align {
    Left,
    Center,
    Right,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub enum Face {
    Regular,
    Medium,
    Bold,
    Display,
    Mono,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct Font(u16, Face, Align);

struct Label {
    font: Font,
    text: Box<str>,
    width: f32,
    height: f32,
    layout: IDWriteTextLayout,
}

pub struct Canvas {
    pub device: ID3D11Device,
    pub logo: Bitmap,
    factory: ID2D1Factory1,
    swap: IDXGISwapChain1,
    flags: DXGI_SWAP_CHAIN_FLAG,
    wait: HANDLE,
    pub ctx: ID2D1DeviceContext,
    brush: ID2D1SolidColorBrush,
    round: ID2D1StrokeStyle,
    write: IDWriteFactory,
    fonts: RefCell<HashMap<Font, IDWriteTextFormat>>,
    labels: RefCell<VecDeque<Label>>,
    pixels: Size,
    pub dpi: f32,
}

impl Drop for Canvas {
    fn drop(&mut self) {
        if !self.wait.is_invalid() {
            unsafe {
                let _ = CloseHandle(self.wait);
            }
        }
    }
}

fn color(c: Color) -> D2D1_COLOR_F {
    let a = c >> 24;
    D2D1_COLOR_F {
        r: ((c >> 16) & 255) as f32 / 255.,
        g: ((c >> 8) & 255) as f32 / 255.,
        b: (c & 255) as f32 / 255.,
        a: if a == 0 { 1. } else { a as f32 / 255. },
    }
}

fn v(p: Point) -> Vector2 {
    Vector2 { X: p.x, Y: p.y }
}
fn bounds(r: Rect) -> D2D_RECT_F {
    D2D_RECT_F {
        left: r.x,
        top: r.y,
        right: r.right(),
        bottom: r.bottom(),
    }
}
fn rounded(r: Rect, radius: f32) -> D2D1_ROUNDED_RECT {
    D2D1_ROUNDED_RECT {
        rect: bounds(r),
        radiusX: radius,
        radiusY: radius,
    }
}

fn round_stroke(factory: &ID2D1Factory) -> Result<ID2D1StrokeStyle> {
    unsafe {
        factory.CreateStrokeStyle(
            &D2D1_STROKE_STYLE_PROPERTIES {
                startCap: D2D1_CAP_STYLE_ROUND,
                endCap: D2D1_CAP_STYLE_ROUND,
                lineJoin: D2D1_LINE_JOIN_ROUND,
                miterLimit: 10.,
                ..Default::default()
            },
            None,
        )
    }
}

fn image_transform(dest: Rect, size: Size, turns: u8) -> Matrix3x2 {
    let s = size.turned(turns);
    let (sx, sy) = (dest.w / s.w as f32, dest.h / s.h as f32);
    let (a, b, c, d, tx, ty) = match turns % 4 {
        1 => (0., sy, -sx, 0., dest.right(), dest.y),
        2 => (-sx, 0., 0., -sy, dest.right(), dest.bottom()),
        3 => (0., -sy, sx, 0., dest.x, dest.bottom()),
        _ => (sx, 0., 0., sy, dest.x, dest.y),
    };
    Matrix3x2 {
        M11: a,
        M12: b,
        M21: c,
        M22: d,
        M31: tx,
        M32: ty,
    }
}

fn bitmap_props(alpha: D2D1_ALPHA_MODE, options: D2D1_BITMAP_OPTIONS) -> D2D1_BITMAP_PROPERTIES1 {
    D2D1_BITMAP_PROPERTIES1 {
        pixelFormat: D2D1_PIXEL_FORMAT {
            format: DXGI_FORMAT_B8G8R8A8_UNORM,
            alphaMode: alpha,
        },
        dpiX: 96.,
        dpiY: 96.,
        bitmapOptions: options,
        ..Default::default()
    }
}

pub fn hardware() -> Result<ID3D11Device> {
    create_device(D3D_DRIVER_TYPE_HARDWARE)
}

fn create_device(driver: D3D_DRIVER_TYPE) -> Result<ID3D11Device> {
    let mut last = E_FAIL;
    for flags in [
        D3D11_CREATE_DEVICE_BGRA_SUPPORT | D3D11_CREATE_DEVICE_VIDEO_SUPPORT,
        D3D11_CREATE_DEVICE_BGRA_SUPPORT,
    ] {
        if driver == D3D_DRIVER_TYPE_WARP && flags.contains(D3D11_CREATE_DEVICE_VIDEO_SUPPORT) {
            continue;
        }
        let mut device = None;
        let result = unsafe {
            D3D11CreateDevice(
                None,
                driver,
                HMODULE::default(),
                flags,
                None,
                D3D11_SDK_VERSION,
                Some(&mut device),
                None,
                None,
            )
        };
        match result {
            Ok(()) => {
                if let Some(device) = device {
                    trace(format_args!("d3d driver={} flags={}", driver.0, flags.0));
                    return Ok(device);
                }
            }
            Err(e) => last = e.code(),
        }
    }
    Err(last.into())
}

impl Canvas {
    pub fn new(hwnd: HWND, dpi: f32) -> Result<Self> {
        let device = create_device(D3D_DRIVER_TYPE_WARP).or_else(|_| hardware())?;
        Self::with_device(hwnd, dpi, device)
    }
    pub fn with_device(hwnd: HWND, dpi: f32, device: ID3D11Device) -> Result<Self> {
        unsafe {
            let factory: ID2D1Factory1 =
                D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
            let dx: IDXGIDevice = device.cast()?;
            let ctx = factory
                .CreateDevice(&dx)?
                .CreateDeviceContext(D2D1_DEVICE_CONTEXT_OPTIONS_NONE)?;
            let logo = ctx.CreateBitmap(
                D2D_SIZE_U {
                    width: 64,
                    height: 64,
                },
                Some(
                    include_bytes!(concat!(env!("OUT_DIR"), "/openphotos.bgra"))
                        .as_ptr()
                        .cast(),
                ),
                256,
                &bitmap_props(D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_BITMAP_OPTIONS_NONE),
            )?;
            trace("direct2d context");
            ctx.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
            let dxf: IDXGIFactory2 = dx.GetAdapter()?.GetParent()?;
            let mut desc = DXGI_SWAP_CHAIN_DESC1 {
                Format: DXGI_FORMAT_B8G8R8A8_UNORM,
                SampleDesc: DXGI_SAMPLE_DESC {
                    Count: 1,
                    Quality: 0,
                },
                BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT,
                BufferCount: 2,
                SwapEffect: DXGI_SWAP_EFFECT_FLIP_DISCARD,
                AlphaMode: DXGI_ALPHA_MODE_IGNORE,
                Scaling: DXGI_SCALING_NONE,
                Flags: DXGI_SWAP_CHAIN_FLAG_FRAME_LATENCY_WAITABLE_OBJECT.0 as u32,
                ..Default::default()
            };
            let swap = dxf
                .CreateSwapChainForHwnd(&device, hwnd, &desc, None, None)
                .or_else(|_| {
                    desc.Flags = 0;
                    dxf.CreateSwapChainForHwnd(&device, hwnd, &desc, None, None)
                })?;
            let _ = dxf.MakeWindowAssociation(hwnd, DXGI_MWA_NO_ALT_ENTER);
            trace("swap chain");
            let write: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
            let brush = ctx.CreateSolidColorBrush(&color(0xffffff), None)?;
            let round = round_stroke(&factory)?;
            let mut wait = HANDLE::default();
            if desc.Flags != 0 {
                let s: IDXGISwapChain2 = swap.cast()?;
                s.SetMaximumFrameLatency(1)?;
                wait = s.GetFrameLatencyWaitableObject();
            }
            let mut this = Self {
                device,
                logo,
                factory,
                swap,
                flags: DXGI_SWAP_CHAIN_FLAG(desc.Flags as i32),
                wait,
                ctx,
                brush,
                round,
                write,
                fonts: RefCell::default(),
                labels: RefCell::default(),
                pixels: Size::default(),
                dpi,
            };
            this.bind()?;
            Ok(this)
        }
    }
    fn bind(&mut self) -> Result<()> {
        unsafe {
            let surface: IDXGISurface = self.swap.GetBuffer(0)?;
            let props = bitmap_props(
                D2D1_ALPHA_MODE_IGNORE,
                D2D1_BITMAP_OPTIONS_TARGET | D2D1_BITMAP_OPTIONS_CANNOT_DRAW,
            );
            let target = self
                .ctx
                .CreateBitmapFromDxgiSurface(&surface, Some(&props))?;
            let size = target.GetPixelSize();
            self.pixels = Size::new(size.width, size.height);
            self.ctx.SetTarget(&target);
            self.ctx.SetDpi(96. * self.dpi, 96. * self.dpi);
            Ok(())
        }
    }
    pub fn resize(&mut self, pixels: Size, dpi: f32) -> Result<()> {
        if pixels.area() == 0 {
            return Ok(());
        }
        unsafe {
            self.dpi = dpi;
            self.ctx.SetDpi(96. * dpi, 96. * dpi);
            if self.pixels != pixels {
                self.ctx.SetTarget(None);
                self.swap
                    .ResizeBuffers(0, pixels.w, pixels.h, DXGI_FORMAT_UNKNOWN, self.flags)?;
                self.bind()?;
            }
        }
        Ok(())
    }
    pub fn area(&self) -> Rect {
        rect(
            0.,
            0.,
            self.pixels.w as f32 / self.dpi,
            self.pixels.h as f32 / self.dpi,
        )
    }
    pub fn begin(&self, background: Color) {
        unsafe {
            if !self.wait.is_invalid() {
                WaitForSingleObject(self.wait, 80);
            }
            self.ctx.BeginDraw();
            self.ctx.Clear(Some(&color(background)));
        }
    }
    pub fn finish(&self) -> Result<()> {
        unsafe {
            self.ctx.EndDraw(None, None)?;
            self.swap.Present(1, DXGI_PRESENT(0)).ok()
        }
    }
    pub fn trim(&self) {
        self.labels.borrow_mut().clear();
        unsafe {
            if let Ok(d) = self.ctx.GetDevice() {
                d.ClearResources(0);
            }
            if let Ok(ctx) = self.device.GetImmediateContext() {
                ctx.Flush();
            }
            if let Ok(dx) = self.device.cast::<IDXGIDevice3>() {
                dx.Trim();
            }
        }
    }
    pub fn rotated(&self, center: Point, degrees: f32, draw: impl FnOnce()) {
        let (s, c) = degrees.to_radians().sin_cos();
        let t = Matrix3x2 {
            M11: c,
            M12: s,
            M21: -s,
            M22: c,
            M31: center.x * (1. - c) + s * center.y,
            M32: center.y * (1. - c) - s * center.x,
        };
        unsafe {
            let mut original = Matrix3x2::default();
            self.ctx.GetTransform(&mut original);
            self.ctx.SetTransform(&t);
            draw();
            self.ctx.SetTransform(&original);
        }
    }
    pub fn upload(&self, size: Size, bytes: &[u8]) -> Result<Bitmap> {
        if size.area() == 0 || size.area() > bytes.len() as u64 / 4 || size.w > u32::MAX / 4 {
            return Err(E_INVALIDARG.into());
        }
        let props = bitmap_props(D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_BITMAP_OPTIONS_NONE);
        unsafe {
            self.ctx.CreateBitmap(
                D2D_SIZE_U {
                    width: size.w,
                    height: size.h,
                },
                Some(bytes.as_ptr().cast()),
                size.w * 4,
                &props,
            )
        }
    }
    pub fn wrap_texture(&self, tex: &ID3D11Texture2D) -> Result<Bitmap> {
        let surface: IDXGISurface = tex.cast()?;
        let props = bitmap_props(D2D1_ALPHA_MODE_IGNORE, D2D1_BITMAP_OPTIONS_NONE);
        unsafe { self.ctx.CreateBitmapFromDxgiSurface(&surface, Some(&props)) }
    }
    pub fn read(&self, bitmap: &Bitmap) -> Result<(Size, Vec<u8>)> {
        unsafe {
            let size = bitmap.GetPixelSize();
            let props = bitmap_props(
                bitmap.GetPixelFormat().alphaMode,
                D2D1_BITMAP_OPTIONS_CPU_READ | D2D1_BITMAP_OPTIONS_CANNOT_DRAW,
            );
            let staging = self.ctx.CreateBitmap(size, None, 0, &props)?;
            staging.CopyFromBitmap(None, bitmap, None)?;
            let data = staging.Map(D2D1_MAP_OPTIONS_READ)?;
            let stride = size.width as usize * 4;
            let mut bytes = Vec::with_capacity(stride * size.height as usize);
            for y in 0..size.height as usize {
                bytes.extend_from_slice(std::slice::from_raw_parts(
                    data.bits.add(y * data.pitch as usize),
                    stride,
                ));
            }
            staging.Unmap()?;
            if props.pixelFormat.alphaMode == D2D1_ALPHA_MODE_IGNORE {
                for pixel in bytes.chunks_exact_mut(4) {
                    pixel[3] = 255;
                }
            }
            Ok((Size::new(size.width, size.height), bytes))
        }
    }
    pub fn svg(&self, xml: &[u8], size: Size) -> Result<ID2D1SvgDocument> {
        let ctx: ID2D1DeviceContext5 = self.ctx.cast()?;
        unsafe {
            let stream =
                SHCreateMemStream(Some(xml)).ok_or_else(|| windows::core::Error::from(E_FAIL))?;
            ctx.CreateSvgDocument(
                &stream,
                D2D_SIZE_F {
                    width: size.w as f32,
                    height: size.h as f32,
                },
            )
        }
    }
    pub fn draw_svg(&self, document: &ID2D1SvgDocument, size: Size, r: Rect, turns: u8) {
        if let Ok(ctx) = self.ctx.cast::<ID2D1DeviceContext5>() {
            self.with_transform(r, size, turns, || unsafe { ctx.DrawSvgDocument(document) });
        }
    }
    pub fn rasterize(&self, document: &ID2D1SvgDocument, size: Size) -> Result<Bitmap> {
        self.render_svg(document, size, size.bounded(16384, 24_000_000))
    }
    pub fn render_svg(&self, document: &ID2D1SvgDocument, size: Size, out: Size) -> Result<Bitmap> {
        unsafe {
            let target = self.ctx.GetTarget()?;
            let props = bitmap_props(D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_BITMAP_OPTIONS_TARGET);
            let bitmap = self.ctx.CreateBitmap(
                D2D_SIZE_U {
                    width: out.w,
                    height: out.h,
                },
                None,
                0,
                &props,
            )?;
            self.ctx.SetTarget(&bitmap);
            self.ctx.SetDpi(96., 96.);
            self.ctx.BeginDraw();
            self.ctx.Clear(None);
            self.draw_svg(document, size, rect(0., 0., out.w as f32, out.h as f32), 0);
            let result = self.ctx.EndDraw(None, None);
            self.ctx.SetTarget(&target);
            self.ctx.SetDpi(self.dpi * 96., self.dpi * 96.);
            result?;
            Ok(bitmap)
        }
    }
    fn with_transform(&self, dest: Rect, size: Size, turns: u8, draw: impl FnOnce()) {
        unsafe {
            self.ctx.SetTransform(&image_transform(dest, size, turns));
            draw();
            self.ctx.SetTransform(&Matrix3x2 {
                M11: 1.,
                M22: 1.,
                ..Default::default()
            });
        }
    }
    pub fn bitmap(&self, bmp: &Bitmap, dest: Rect, turns: u8, sharp: bool) {
        let raw = unsafe { bmp.GetPixelSize() };
        let size = Size::new(raw.width, raw.height);
        let mode = if sharp {
            D2D1_INTERPOLATION_MODE_NEAREST_NEIGHBOR
        } else if dest.w * self.dpi < size.turned(turns).w as f32 * 0.6 {
            D2D1_INTERPOLATION_MODE_MULTI_SAMPLE_LINEAR
        } else {
            D2D1_INTERPOLATION_MODE_LINEAR
        };
        self.with_transform(dest, size, turns, || unsafe {
            self.ctx.DrawBitmap(bmp, None, 1., mode, None, None);
        });
    }
    pub fn thumb(&self, bmp: &Bitmap, r: Rect) {
        unsafe {
            let sz = bmp.GetSize();
            let s = (sz.width / r.w).min(sz.height / r.h);
            let source = rect(
                (sz.width - r.w * s) * 0.5,
                (sz.height - r.h * s) * 0.5,
                r.w * s,
                r.h * s,
            );
            self.ctx.DrawBitmap(
                bmp,
                Some(&bounds(r)),
                1.,
                D2D1_INTERPOLATION_MODE_MULTI_SAMPLE_LINEAR,
                Some(&bounds(source)),
                None,
            );
        }
    }
    fn paint(&self, c: Color) -> &ID2D1SolidColorBrush {
        unsafe {
            self.brush.SetColor(&color(c));
        }
        &self.brush
    }
    pub fn fill(&self, r: Rect, c: Color) {
        if r.w > 0. && r.h > 0. {
            unsafe {
                self.ctx.FillRectangle(&bounds(r), self.paint(c));
            }
        }
    }
    pub fn block(&self, r: Rect, radius: f32, c: Color) {
        unsafe {
            self.ctx
                .FillRoundedRectangle(&rounded(r, radius), self.paint(c));
        }
    }
    pub fn gradient(&self, r: Rect, from: Point, to: Point, stops: &[(f32, Color)]) {
        let values: Vec<_> = stops
            .iter()
            .map(|(position, c)| D2D1_GRADIENT_STOP {
                position: *position,
                color: color(*c),
            })
            .collect();
        unsafe {
            let Ok(rt) = self.ctx.cast::<ID2D1RenderTarget>() else {
                return;
            };
            let Ok(stops) =
                rt.CreateGradientStopCollection(&values, D2D1_GAMMA_2_2, D2D1_EXTEND_MODE_CLAMP)
            else {
                return;
            };
            let params = D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES {
                startPoint: v(from),
                endPoint: v(to),
            };
            if let Ok(brush) = self.ctx.CreateLinearGradientBrush(&params, None, &stops) {
                self.ctx.FillRectangle(&bounds(r), &brush);
            }
        }
    }
    pub fn glow(&self, at: Point, rx: f32, ry: f32, c: Color) {
        let mut fade = color(c);
        fade.a = 0.;
        let values = [
            D2D1_GRADIENT_STOP {
                position: 0.,
                color: color(c),
            },
            D2D1_GRADIENT_STOP {
                position: 1.,
                color: fade,
            },
        ];
        unsafe {
            let Ok(rt) = self.ctx.cast::<ID2D1RenderTarget>() else {
                return;
            };
            let Ok(stops) =
                rt.CreateGradientStopCollection(&values, D2D1_GAMMA_2_2, D2D1_EXTEND_MODE_CLAMP)
            else {
                return;
            };
            let params = D2D1_RADIAL_GRADIENT_BRUSH_PROPERTIES {
                center: v(at),
                radiusX: rx,
                radiusY: ry,
                ..Default::default()
            };
            if let Ok(brush) = self.ctx.CreateRadialGradientBrush(&params, None, &stops) {
                self.ctx.FillRectangle(
                    &bounds(rect(at.x - rx, at.y - ry, rx * 2., ry * 2.)),
                    &brush,
                );
            }
        }
    }
    pub fn with_round_clip(&self, r: Rect, radius: f32, draw: impl FnOnce()) {
        let geom = self.factory_round_rect(r, radius);
        let Ok(mask) = geom else {
            draw();
            return;
        };
        let mut params = D2D1_LAYER_PARAMETERS1 {
            contentBounds: bounds(r.inset(-1.)),
            geometricMask: std::mem::ManuallyDrop::new(Some(mask)),
            maskTransform: Matrix3x2 {
                M11: 1.,
                M22: 1.,
                ..Default::default()
            },
            opacity: 1.,
            ..Default::default()
        };
        unsafe {
            self.ctx.PushLayer(&params, None);
            std::mem::ManuallyDrop::drop(&mut params.geometricMask);
        }
        draw();
        unsafe {
            self.ctx.PopLayer();
        }
    }
    fn factory_round_rect(&self, r: Rect, radius: f32) -> Result<ID2D1Geometry> {
        unsafe {
            self.factory
                .CreateRoundedRectangleGeometry(&rounded(r, radius))?
                .cast()
        }
    }
    pub fn stroke(&self, r: Rect, radius: f32, width: f32, c: Color) {
        unsafe {
            self.ctx
                .DrawRoundedRectangle(&rounded(r, radius), self.paint(c), width, None);
        }
    }
    pub fn line(&self, a: Point, b: Point, width: f32, c: Color) {
        unsafe {
            self.ctx
                .DrawLine(v(a), v(b), self.paint(c), width, &self.round);
        }
    }
    pub fn dot(&self, center: Point, radius: f32, c: Color) {
        unsafe {
            self.ctx.FillEllipse(
                &D2D1_ELLIPSE {
                    point: v(center),
                    radiusX: radius,
                    radiusY: radius,
                },
                self.paint(c),
            );
        }
    }
    pub fn ring(&self, center: Point, radius: f32, width: f32, c: Color) {
        unsafe {
            self.ctx.DrawEllipse(
                &D2D1_ELLIPSE {
                    point: v(center),
                    radiusX: radius,
                    radiusY: radius,
                },
                self.paint(c),
                width,
                None,
            );
        }
    }
    pub fn polygon(&self, points: &[Point], c: Color) {
        if points.len() < 3 {
            return;
        }
        unsafe {
            let Ok(path) = self.factory.CreatePathGeometry() else {
                return;
            };
            let Ok(sink) = path.Open() else { return };
            sink.BeginFigure(v(points[0]), D2D1_FIGURE_BEGIN_FILLED);
            for p in &points[1..] {
                sink.AddLine(v(*p));
            }
            sink.EndFigure(D2D1_FIGURE_END_CLOSED);
            if sink.Close().is_ok() {
                self.ctx.FillGeometry(&path, self.paint(c), None);
            }
        }
    }
    pub fn clip(&self, r: Rect) {
        unsafe {
            self.ctx
                .PushAxisAlignedClip(&bounds(r), D2D1_ANTIALIAS_MODE_ALIASED);
        }
    }
    pub fn unclip(&self) {
        unsafe {
            self.ctx.PopAxisAlignedClip();
        }
    }
    fn font(&self, key: Font, size: f32) -> Result<IDWriteTextFormat> {
        let Font(_, face, align) = key;
        let mut cache = self.fonts.borrow_mut();
        if let Some(format) = cache.get(&key) {
            return Ok(format.clone());
        }
        let (family, weight) = match face {
            Face::Regular => (w!("Segoe UI Variable Text"), DWRITE_FONT_WEIGHT_NORMAL),
            Face::Medium => (w!("Segoe UI Variable Text"), DWRITE_FONT_WEIGHT_SEMI_BOLD),
            Face::Bold => (w!("Segoe UI Variable Display"), DWRITE_FONT_WEIGHT_BOLD),
            Face::Display => (
                w!("Segoe UI Variable Display"),
                DWRITE_FONT_WEIGHT_SEMI_BOLD,
            ),
            Face::Mono => (w!("Consolas"), DWRITE_FONT_WEIGHT_NORMAL),
        };
        unsafe {
            let f = self.write.CreateTextFormat(
                family,
                None,
                weight,
                DWRITE_FONT_STYLE_NORMAL,
                DWRITE_FONT_STRETCH_NORMAL,
                size,
                w!("en-US"),
            )?;
            f.SetTextAlignment(match align {
                Align::Left => DWRITE_TEXT_ALIGNMENT_LEADING,
                Align::Center => DWRITE_TEXT_ALIGNMENT_CENTER,
                Align::Right => DWRITE_TEXT_ALIGNMENT_TRAILING,
            })?;
            f.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER)?;
            f.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP)?;
            let ellipsis = self.write.CreateEllipsisTrimmingSign(&f)?;
            f.SetTrimming(
                &DWRITE_TRIMMING {
                    granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER,
                    ..Default::default()
                },
                &ellipsis,
            )?;
            cache.insert(key, f.clone());
            Ok(f)
        }
    }
    // Video frames and pointer drags redraw the same labels many times.
    // DirectWrite layouts depend on the box size, not its position or color.
    fn layout(
        &self,
        text: &str,
        size: f32,
        face: Face,
        align: Align,
        width: f32,
        height: f32,
    ) -> Result<IDWriteTextLayout> {
        let key = Font((size * 4.).round() as u16, face, align);
        let cacheable = text.len() <= 256;
        if cacheable
            && let Some(label) = self.labels.borrow().iter().rev().find(|label| {
                label.font == key
                    && label.width == width
                    && label.height == height
                    && &*label.text == text
            })
        {
            return Ok(label.layout.clone());
        }
        let font = self.font(key, size)?;
        let wide: Vec<u16> = text.encode_utf16().collect();
        let layout = unsafe { self.write.CreateTextLayout(&wide, &font, width, height)? };
        if cacheable {
            let mut labels = self.labels.borrow_mut();
            if labels.len() == 32 {
                labels.pop_front();
            }
            labels.push_back(Label {
                font: key,
                text: text.into(),
                width,
                height,
                layout: layout.clone(),
            });
        }
        Ok(layout)
    }
    pub fn text(&self, r: Rect, text: &str, size: f32, face: Face, align: Align, c: Color) {
        if r.w < 1. || r.h < 1. || text.is_empty() {
            return;
        }
        if let Ok(layout) = self.layout(text, size, face, align, r.w, r.h) {
            unsafe {
                self.ctx.DrawTextLayout(
                    Vector2 { X: r.x, Y: r.y },
                    &layout,
                    self.paint(c),
                    D2D1_DRAW_TEXT_OPTIONS_CLIP | D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT,
                );
            }
        }
    }
    pub fn width(&self, text: &str, size: f32, face: Face) -> f32 {
        if text.is_empty() {
            return 0.;
        }
        if let Ok(layout) = self.layout(text, size, face, Align::Left, 1e5, 1000.) {
            let mut m = DWRITE_TEXT_METRICS::default();
            if unsafe { layout.GetMetrics(&mut m) }.is_ok() {
                return m.widthIncludingTrailingWhitespace;
            }
        }
        0.
    }
}
