//! WIC decoding is confined to background COM apartments. The window receives
//! plain owned bytes, uploads them once, then drops the CPU buffer.
use super::animation;
use crate::{
    catalog::{Item, extension},
    common::wide,
    geometry::{Rect, Size, rect},
};
use std::{io::Read, path::Path, ptr};
use windows::{
    Win32::{
        Foundation::*,
        Graphics::{Gdi::*, Imaging::*},
        System::Com::{StructuredStorage::*, *},
        UI::Shell::*,
    },
    core::{Error, Interface, PCWSTR, Result, w},
};

pub const THUMB_EDGE: u32 = 288;
pub const SCREEN_PIXELS: u64 = 10_000_000;
pub const DETAIL_PIXELS: u64 = 14_000_000;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Region {
    pub x: u32,
    pub y: u32,
    pub size: Size,
}

impl Region {
    pub fn valid(self, image: Size) -> bool {
        self.size.area() != 0
            && self.x <= image.w
            && self.y <= image.h
            && self.size.w <= image.w - self.x
            && self.size.h <= image.h - self.y
    }
    pub fn wic(self) -> WICRect {
        WICRect {
            X: self.x as i32,
            Y: self.y as i32,
            Width: self.size.w as i32,
            Height: self.size.h as i32,
        }
    }
    pub fn fraction(r: Rect, size: Size) -> Self {
        // Avoid adding a whole pixel when a round trip through DIPs puts an
        // integer edge one ULP beyond the intended boundary.
        let exact = |x: f32, limit: u32| {
            let px = x.clamp(0., 1.) * limit as f32;
            if (px - px.round()).abs() <= f32::EPSILON * limit as f32 {
                px.round()
            } else {
                px
            }
        };
        let start = |x: f32, limit: u32| (exact(x, limit).floor() as u32).min(limit - 1);
        let end = |x: f32, limit: u32| exact(x, limit).ceil() as u32;
        let (x, y) = (start(r.x, size.w), start(r.y, size.h));
        Self {
            x,
            y,
            size: Size::new(
                end(r.right(), size.w).saturating_sub(x).max(1),
                end(r.bottom(), size.h).saturating_sub(y).max(1),
            ),
        }
    }
    pub fn relative(self, image: Size) -> Rect {
        rect(
            self.x as f32 / image.w as f32,
            self.y as f32 / image.h as f32,
            self.size.w as f32 / image.w as f32,
            self.size.h as f32 / image.h as f32,
        )
    }
    pub fn rotate(self, size: Size, turns: u8) -> Self {
        match turns % 4 {
            1 => Self {
                x: size.h - self.y - self.size.h,
                y: self.x,
                size: self.size.turned(1),
            },
            2 => Self {
                x: size.w - self.x - self.size.w,
                y: size.h - self.y - self.size.h,
                size: self.size,
            },
            3 => Self {
                x: self.y,
                y: size.w - self.x - self.size.w,
                size: self.size.turned(1),
            },
            _ => self,
        }
    }
    pub fn on_screen(self, image: Size, turns: u8, dest: Rect) -> Rect {
        let r = self.rotate(image, turns).relative(image.turned(turns));
        rect(
            dest.x + r.x * dest.w,
            dest.y + r.y * dest.h,
            r.w * dest.w,
            r.h * dest.h,
        )
    }
    // Map an EXIF-corrected viewport back to the encoded coordinate system.
    // Crop before applying the orientation so a 90° turn doesn't force WIC
    // to repeatedly decompress the whole image for a small detail tile.
    fn encoded(self, oriented: Size, tag: u32) -> Result<Self> {
        if !self.valid(oriented) {
            return Err(E_INVALIDARG.into());
        }
        let transpose = |r: Region| Self {
            x: r.y,
            y: r.x,
            size: r.size.turned(1),
        };
        Ok(match tag {
            2 => Self {
                x: oriented.w - self.x - self.size.w,
                ..self
            },
            3 => self.rotate(oriented, 2),
            4 => Self {
                y: oriented.h - self.y - self.size.h,
                ..self
            },
            5 => transpose(self),
            6 => self.rotate(oriented, 3),
            7 => transpose(self.rotate(oriented, 2)),
            8 => self.rotate(oriented, 1),
            _ => self,
        })
    }
    /// Request a little beyond the visible rectangle so short pans stay sharp.
    pub fn visible(area: Rect, dest: Rect, size: Size, turns: u8) -> Self {
        let r = area.inset(-96.).intersect(dest);
        let src = rect(
            (r.x - dest.x) / dest.w,
            (r.y - dest.y) / dest.h,
            r.w / dest.w,
            r.h / dest.h,
        );
        let s = size.turned(turns);
        Self::fraction(src, s).rotate(s, 4 - turns % 4)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Quality {
    Screen(u32),
    Detail(Region, u32),
    Thumb(u32),
}

#[derive(Clone, Eq, PartialEq)]
pub struct Request {
    pub item: Item,
    pub quality: Quality,
}

pub enum Content {
    Pixels(Vec<u8>),
    Svg(Vec<u8>),
}

pub struct Picture {
    pub original: Size,
    pub size: Size,
    pub content: Content,
    pub animated: bool,
}

impl Picture {
    pub fn pixels(size: Size, bytes: Vec<u8>) -> Self {
        Self {
            original: size,
            size,
            content: Content::Pixels(bytes),
            animated: false,
        }
    }
}

pub fn factory() -> Result<IWICImagingFactory> {
    unsafe { CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER) }
}

pub fn open(wic: &IWICImagingFactory, path: &Path) -> Result<IWICBitmapDecoder> {
    unsafe {
        wic.CreateDecoderFromFilename(
            PCWSTR(wide(path).as_ptr()),
            None,
            GENERIC_READ,
            WICDecodeMetadataCacheOnDemand,
        )
    }
}

pub fn orientation(frame: &IWICBitmapFrameDecode) -> u32 {
    unsafe {
        if let Ok(meta) = frame.GetMetadataQueryReader() {
            for key in [
                w!("System.Photo.Orientation"),
                w!("/app1/ifd/{ushort=274}"),
                w!("/ifd/{ushort=274}"),
            ] {
                let mut value = PROPVARIANT::default();
                let result = meta
                    .GetMetadataByName(key, &mut value)
                    .and_then(|_| PropVariantToUInt32(&value));
                let _ = PropVariantClear(&mut value);
                if let Ok(v @ 1..=8) = result {
                    return v;
                }
            }
        }
        1
    }
}

fn transform(o: u32) -> WICBitmapTransformOptions {
    match o {
        2 => WICBitmapTransformFlipHorizontal,
        3 => WICBitmapTransformRotate180,
        4 => WICBitmapTransformFlipVertical,
        5 => WICBitmapTransformOptions(
            WICBitmapTransformFlipHorizontal.0 | WICBitmapTransformRotate270.0,
        ),
        6 => WICBitmapTransformRotate90,
        7 => WICBitmapTransformOptions(
            WICBitmapTransformFlipHorizontal.0 | WICBitmapTransformRotate90.0,
        ),
        8 => WICBitmapTransformRotate270,
        _ => WICBitmapTransformRotate0,
    }
}

fn rotate(
    wic: &IWICImagingFactory,
    source: IWICBitmapSource,
    how: WICBitmapTransformOptions,
) -> Result<IWICBitmapSource> {
    if how == WICBitmapTransformRotate0 {
        return Ok(source);
    }
    unsafe {
        let rot = wic.CreateBitmapFlipRotator()?;
        rot.Initialize(&source, how)?;
        rot.cast()
    }
}

/// Use a single transform and crop in source coordinates. Sequential codecs
/// otherwise restart at row zero for every scanline of a rotated export.
pub fn edited(
    wic: &IWICImagingFactory,
    mut source: IWICBitmapSource,
    tag: u32,
    turns: u8,
    crop: Option<Rect>,
    from_file: bool,
) -> Result<IWICBitmapSource> {
    let turns = turns % 4;
    if let Some(r) = crop {
        let oriented = dimensions(&source)?.turned((tag >= 5) as u8);
        let output = oriented.turned(turns);
        let region = Region::fraction(r, output).rotate(output, 4 - turns);
        source = clip(wic, source, region.encoded(oriented, tag)?)?;
    }
    let base = transform(tag).0;
    let how = WICBitmapTransformOptions((base & !3) | ((base + turns as i32) & 3));
    if how != WICBitmapTransformRotate0 && from_file {
        let size = dimensions(&source)?;
        let info: IWICPixelFormatInfo =
            unsafe { wic.CreateComponentInfo(&source.GetPixelFormat()?)?.cast()? };
        let bytes = size.area() * unsafe { info.GetBitsPerPixel()? }.div_ceil(8) as u64;
        if bytes > 512 * 1024 * 1024 {
            return Err(E_OUTOFMEMORY.into());
        }
        source = unsafe {
            wic.CreateBitmapFromSource(&source, WICBitmapCacheOnLoad)?
                .cast()?
        };
    }
    rotate(wic, source, how)
}

fn clip(wic: &IWICImagingFactory, source: IWICBitmapSource, r: Region) -> Result<IWICBitmapSource> {
    let size = dimensions(&source)?;
    if !r.valid(size) {
        return Err(E_INVALIDARG.into());
    }
    if r.size == size {
        return Ok(source);
    }
    unsafe {
        let clip = wic.CreateBitmapClipper()?;
        clip.Initialize(&source, &r.wic())?;
        clip.cast()
    }
}

pub fn dimensions(source: &IWICBitmapSource) -> Result<Size> {
    let mut s = Size::default();
    unsafe {
        source.GetSize(&mut s.w, &mut s.h)?;
    }
    if s.area() == 0 || s.edge() > 1_000_000 {
        return Err(E_INVALIDARG.into());
    }
    Ok(s)
}

/// Ask the JPEG decoder to perform the reduction during IDCT. A codec may
/// round up to a supported factor, in which case the scaler finishes the job.
fn quick_scale(
    wic: &IWICImagingFactory,
    source: &IWICBitmapSource,
    raw: Size,
    mut target: Size,
) -> Result<IWICBitmapSource> {
    let tr: IWICBitmapSourceTransform = source.cast()?;
    unsafe {
        tr.GetClosestSize(&mut target.w, &mut target.h)?;
        if target.area() == 0 || target.area() >= raw.area() || target.area() > 16_000_000 {
            return Err(E_FAIL.into());
        }
        let mut format = GUID_WICPixelFormat32bppPBGRA;
        tr.GetClosestPixelFormat(&mut format)?;
        let info: IWICPixelFormatInfo = wic.CreateComponentInfo(&format)?.cast()?;
        let bits = info.GetBitsPerPixel()?;
        if bits == 0 || bits > 32 {
            return Err(E_FAIL.into());
        }
        // Decode into the scaler's own source. CreateBitmapFromMemory would
        // keep a second copy of this intermediate image during every decode.
        let bitmap = wic.CreateBitmap(target.w, target.h, &format, WICBitmapCacheOnLoad)?;
        let lock = bitmap.Lock(ptr::null(), WICBitmapLockWrite.0 as u32)?;
        let stride = lock.GetStride()?;
        let mut bytes = 0;
        let mut data = ptr::null_mut();
        lock.GetDataPointer(&mut bytes, &mut data)?;
        let row = (target.w * bits).div_ceil(8);
        if data.is_null()
            || stride < row
            || u64::from(stride) * u64::from(target.h - 1) + u64::from(row) > u64::from(bytes)
        {
            return Err(E_FAIL.into());
        }
        // WIC owns the write-only buffer until the lock is dropped. Use the
        // raw output parameter so Rust never reads uninitialized pixels.
        (tr.vtable().CopyPixels)(
            tr.as_raw(),
            ptr::null(),
            target.w,
            target.h,
            &format,
            WICBitmapTransformRotate0,
            stride,
            bytes,
            data,
        )
        .ok()?;
        drop(lock);
        bitmap.cast()
    }
}

pub fn scaled(
    wic: &IWICImagingFactory,
    source: IWICBitmapSource,
    size: Size,
) -> Result<IWICBitmapSource> {
    if dimensions(&source)? == size {
        return Ok(source);
    }
    unsafe {
        let scaler = wic.CreateBitmapScaler()?;
        scaler.Initialize(&source, size.w, size.h, WICBitmapInterpolationModeFant)?;
        scaler.cast()
    }
}

fn pixels(
    wic: &IWICImagingFactory,
    mut source: IWICBitmapSource,
    edge: u32,
    limit: u64,
    orient: u32,
    jpeg: bool,
) -> Result<Picture> {
    let raw = dimensions(&source)?;
    let target = raw.bounded(edge.min(16384), limit);
    if jpeg
        && raw != target
        && let Ok(smaller) = quick_scale(wic, &source, raw, target)
    {
        source = smaller;
    }
    let source = scaled(wic, source, target)?;
    unsafe {
        let converted = WICConvertBitmapSource(&GUID_WICPixelFormat32bppPBGRA, &source)?;
        let oriented = if orient == 1 {
            converted
        } else {
            // Rotators request non-sequential rows. Cache only the scaled buffer.
            let cached = wic.CreateBitmapFromSource(&converted, WICBitmapCacheOnLoad)?;
            rotate(wic, cached.cast()?, transform(orient))?
        };
        let size = dimensions(&oriented)?;
        if size.area() > limit + 32768 || size.edge() > 16384 {
            return Err(E_INVALIDARG.into());
        }
        let mut data = vec![0; size.area() as usize * 4];
        oriented.CopyPixels(ptr::null(), size.w * 4, &mut data)?;
        Ok(Picture {
            original: raw.turned((orient >= 5) as u8),
            size,
            content: Content::Pixels(data),
            animated: false,
        })
    }
}

pub fn memory(bytes: &[u8]) -> Result<Picture> {
    if bytes.is_empty() || bytes.len() > 512 * 1024 * 1024 {
        return Err(E_INVALIDARG.into());
    }
    let wic = factory()?;
    unsafe {
        let stream = SHCreateMemStream(Some(bytes)).ok_or_else(|| Error::from(E_FAIL))?;
        let d =
            wic.CreateDecoderFromStream(&stream, ptr::null(), WICDecodeMetadataCacheOnDemand)?;
        let frame = d.GetFrame(0)?;
        pixels(
            &wic,
            frame.cast()?,
            16384,
            48_000_000,
            orientation(&frame),
            false,
        )
    }
}

pub fn from_handle(
    wic: &IWICImagingFactory,
    h: HBITMAP,
    thumbnail: Option<u32>,
) -> Result<Picture> {
    let alpha = if thumbnail.is_some() {
        WICBitmapUsePremultipliedAlpha
    } else {
        WICBitmapIgnoreAlpha
    };
    let source = unsafe { wic.CreateBitmapFromHBITMAP(h, HPALETTE::default(), alpha)? };
    let mut picture = pixels(
        wic,
        source.cast()?,
        thumbnail.unwrap_or(16384),
        48_000_000,
        1,
        false,
    )?;
    if thumbnail.is_some()
        && let Content::Pixels(data) = &mut picture.content
        && data.chunks_exact(4).all(|p| p[3] == 0)
    {
        for p in data.chunks_exact_mut(4) {
            p[3] = 255;
        }
    }
    Ok(picture)
}

fn shell_thumbnail(wic: &IWICImagingFactory, path: &Path, edge: u32) -> Result<Picture> {
    unsafe {
        let shell: IShellItemImageFactory =
            SHCreateItemFromParsingName(PCWSTR(wide(path).as_ptr()), None)?;
        let handle = shell.GetImage(
            SIZE {
                cx: edge as i32,
                cy: edge as i32,
            },
            SIIGBF_THUMBNAILONLY,
        )?;
        let result = from_handle(wic, handle, Some(edge));
        let _ = DeleteObject(handle.into());
        result
    }
}

fn read_wic(
    wic: &IWICImagingFactory,
    req: &Request,
    preview: Option<impl FnOnce(Picture)>,
) -> Result<Picture> {
    let decoder = open(wic, &req.item.path)?;
    unsafe {
        let container = decoder.GetContainerFormat()?;
        let frames = decoder.GetFrameCount()?;
        let mut frame = decoder.GetFrame(0)?;
        if container == GUID_ContainerFormatIco {
            let mut largest = dimensions(&frame)?.area();
            for index in 1..frames.min(256) {
                if let Ok(other) = decoder.GetFrame(index)
                    && let Ok(s) = dimensions(&other)
                    && s.area() > largest
                {
                    largest = s.area();
                    frame = other;
                }
            }
        }
        let orient = orientation(&frame);
        let original = dimensions(&frame)?.turned((orient >= 5) as u8);
        let jpeg = container == GUID_ContainerFormatJpeg;
        let mut result = match req.quality {
            Quality::Detail(region, edge) => {
                let src = clip(wic, frame.cast()?, region.encoded(original, orient)?)?;
                pixels(wic, src, edge, DETAIL_PIXELS, orient, false)?
            }
            Quality::Thumb(edge) => pixels(wic, frame.cast()?, edge, 100_000, orient, jpeg)?,
            Quality::Screen(edge) => {
                if let Some(preview) = preview
                    && (original.area() > 10_000_000 || req.item.bytes > 3_000_000)
                    && let Ok(src) = frame.GetThumbnail().or_else(|_| decoder.GetPreview())
                    && let Ok(mut p) = pixels(wic, src, 1024, 1_000_000, orient, false)
                {
                    p.original = original;
                    preview(p);
                }
                pixels(wic, frame.cast()?, edge, SCREEN_PIXELS, orient, jpeg)?
            }
        };
        result.animated = frames > 1 && container == GUID_ContainerFormatGif;
        result.original = original;
        Ok(result)
    }
}

pub fn load(req: &Request, preview: impl FnOnce(Picture)) -> Result<Picture> {
    decode(req, Some(preview))
}

/// Only a selected photo can display an embedded preview. Neighbors and
/// thumbnails can skip both the codec query and any intermediate pixels.
pub fn background(req: &Request) -> Result<Picture> {
    decode(req, None::<fn(Picture)>)
}

fn decode(req: &Request, preview: Option<impl FnOnce(Picture)>) -> Result<Picture> {
    let path = &req.item.path;
    let wic = factory()?;
    let ext = extension(path);
    if let Quality::Thumb(edge) = req.quality
        && ext != "svg"
    {
        let thumb = shell_thumbnail(&wic, path, edge);
        if thumb.is_ok() || req.item.video {
            return thumb;
        }
    }
    if ext == "svg" {
        return svg(path);
    }
    if ext != "webp" {
        return read_wic(&wic, req, preview);
    }
    if !animation::animated_webp(path)
        && let Ok(p) = read_wic(&wic, req, preview)
    {
        return Ok(p);
    }
    let picture = animation::webp_still(path)?;
    let size = picture.size;
    if let Quality::Thumb(edge) = req.quality
        && size.edge() > edge
        && let Content::Pixels(data) = &picture.content
    {
        let source = unsafe {
            wic.CreateBitmapFromMemory(
                size.w,
                size.h,
                &GUID_WICPixelFormat32bppPBGRA,
                size.w * 4,
                data,
            )?
        };
        return pixels(&wic, source.cast()?, edge, 100_000, 1, false);
    }
    if matches!(req.quality, Quality::Detail(..)) {
        return Err(E_FAIL.into());
    }
    Ok(picture)
}

fn svg(path: &Path) -> Result<Picture> {
    const MAX: u64 = 32 * 1024 * 1024;
    let mut xml = Vec::new();
    let mut file = std::fs::File::open(path)
        .map_err(|_| Error::from(E_FAIL))?
        .take(MAX + 1);
    file.read_to_end(&mut xml)
        .map_err(|_| Error::from(E_FAIL))?;
    if xml.len() as u64 > MAX || xml.is_empty() {
        return Err(E_INVALIDARG.into());
    }
    let size = svg_size(&String::from_utf8_lossy(&xml[..xml.len().min(65536)]));
    Ok(Picture {
        original: size,
        size,
        content: Content::Svg(xml),
        animated: false,
    })
}

fn svg_size(xml: &str) -> Size {
    let tag = xml
        .split_once("<svg")
        .map_or("", |(_, s)| s.split('>').next().unwrap_or(""));
    let attr = |name: &str| {
        let mut rest = tag;
        while let Some((before, after)) = rest.split_once(name) {
            rest = after;
            if !before.ends_with(char::is_whitespace) {
                continue;
            }
            if let Some(value) = after.trim_start().strip_prefix('=') {
                let value = value.trim_start();
                let q = value.chars().next()?;
                if matches!(q, '\'' | '"') {
                    return value[1..].split(q).next();
                }
            }
        }
        None
    };
    let num = |s: &str| {
        s.trim_end_matches("px")
            .parse::<f32>()
            .ok()
            .filter(|v| v.is_finite() && *v > 0.)
    };
    let vb: Vec<f32> = attr("viewBox")
        .unwrap_or("")
        .split(|c: char| c.is_whitespace() || c == ',')
        .filter_map(|s| s.parse().ok())
        .collect();
    let dim = |key, index| {
        attr(key)
            .and_then(num)
            .or_else(|| vb.get(index).copied())
            .unwrap_or(512.)
            .clamp(1., 1_000_000.)
            .round() as u32
    };
    Size::new(dim("width", 2), dim("height", 3))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn svg_dimensions() {
        assert_eq!(
            svg_size("<svg width='100%' viewBox='0 0 640 360'>"),
            Size::new(640, 360)
        );
        assert_eq!(
            svg_size("<svg width = '40px' height=\"26\">"),
            Size::new(40, 26)
        );
    }
    #[test]
    fn crop_round_trip_for_every_rotation() {
        let s = Size::new(2000, 1100);
        let r = Region {
            x: 99,
            y: 305,
            size: Size::new(710, 400),
        };
        for rot in 0..4 {
            let rotated = r.rotate(s, rot);
            assert!(rotated.valid(s.turned(rot)));
            assert_eq!(rotated.rotate(s.turned(rot), 4 - rot), r);
        }
    }
}
