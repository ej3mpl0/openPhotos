//! Read the trim timeline on a worker. For short clips a sequential pass
//! avoids a full media-composition seek for each miniature.
use super::*;
use crate::media::{image::Picture, trim::SAMPLES};
use windows::core::GUID;

const VIDEO: u32 = MF_SOURCE_READER_FIRST_VIDEO_STREAM.0 as u32;
const SECOND: i64 = 10_000_000;

pub(in crate::media) fn preview_frames(path: &Path) -> Result<Vec<Picture>> {
    let runtime = Runtime::start()?;
    let api = runtime.0;
    let attributes = api.attributes(1)?;
    let (reader, duration) = unsafe {
        attributes.SetUINT32(&MF_SOURCE_READER_ENABLE_ADVANCED_VIDEO_PROCESSING, 1)?;
        let factory: IMFReadWriteClassFactory =
            CoCreateInstance(&CLSID_MFReadWriteClassFactory, None, CLSCTX_INPROC_SERVER)?;
        let file = api.open(PCWSTR(wide(path).as_ptr()))?;
        let reader: IMFSourceReader =
            factory.CreateInstanceFromObject(&CLSID_MFSourceReader, &file, &attributes)?;
        reader.SetStreamSelection(MF_SOURCE_READER_ALL_STREAMS.0 as u32, false)?;
        reader.SetStreamSelection(VIDEO, true)?;
        let mut value = reader
            .GetPresentationAttribute(MF_SOURCE_READER_MEDIASOURCE.0 as u32, &MF_PD_DURATION)?;
        let duration = PropVariantToInt64(&value);
        let _ = PropVariantClear(&mut value);
        (reader, duration?)
    };
    if duration <= 0 {
        return Err(E_FAIL.into());
    }
    let size = configure(api, &reader)?;
    let step = duration / (2 * SAMPLES) as i64;
    let mut frames = Vec::with_capacity(SAMPLES);
    let mut current: Option<(i64, IMFSample)> = None;
    for i in 0..SAMPLES {
        let target = step * (2 * i + 1) as i64;
        if current.as_ref().is_none_or(|(time, _)| *time < target) {
            // If high frame rates exhausted the previous read budget, seek
            // again instead of letting the timeline drift behind the video.
            if step > SECOND
                || current
                    .as_ref()
                    .is_some_and(|(time, _)| *time < target - 2 * step)
            {
                unsafe {
                    reader.SetCurrentPosition(&GUID::zeroed(), &PROPVARIANT::from(target))?;
                }
            }
            // Long recordings use the first frame after each seek. On short
            // ones decode up to the requested point, even between keyframes.
            let stop = if duration > 120 * SECOND {
                i64::MIN
            } else {
                target
            };
            if let Some(frame) = read_until(&reader, stop, size)? {
                current = Some(frame);
            }
        }
        // A very short clip can have fewer decoded frames than timeline cells.
        let (_, sample) = current.as_ref().ok_or_else(|| Error::from(E_FAIL))?;
        frames.push(thumbnail(sample, size)?);
    }
    Ok(frames)
}

fn configure(api: &Api, reader: &IMFSourceReader) -> Result<Size> {
    unsafe {
        let native = reader.GetNativeMediaType(VIDEO, 0)?;
        let dims = native.GetUINT64(&MF_MT_FRAME_SIZE)?;
        let turns = (native.GetUINT32(&MF_MT_VIDEO_ROTATION).unwrap_or(0) / 90) as u8;
        let original = Size::new((dims >> 32) as u32, dims as u32);
        let mut size = original.turned(turns).bounded(160, 160 * 90);
        size.w = size.w.next_multiple_of(2);
        size.h = size.h.next_multiple_of(2);
        let mut output = None;
        (api.media_type)(&mut output).ok()?;
        let output = output.ok_or_else(|| Error::from(E_FAIL))?;
        output.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video)?;
        output.SetGUID(&MF_MT_SUBTYPE, &MFVideoFormat_RGB32)?;
        output.SetUINT64(&MF_MT_FRAME_SIZE, ((size.w as u64) << 32) | size.h as u64)?;
        output.SetUINT32(&MF_MT_VIDEO_ROTATION, 0)?;
        reader.SetCurrentMediaType(VIDEO, None, &output)?;
        check_format(reader, size)?;
        Ok(size)
    }
}

fn check_format(reader: &IMFSourceReader, size: Size) -> Result<()> {
    unsafe {
        let ty = reader.GetCurrentMediaType(VIDEO)?;
        let dims = ((size.w as u64) << 32) | size.h as u64;
        if ty.GetGUID(&MF_MT_SUBTYPE)? != MFVideoFormat_RGB32
            || ty.GetUINT64(&MF_MT_FRAME_SIZE)? != dims
            || (ty.GetUINT32(&MF_MT_DEFAULT_STRIDE).unwrap_or(size.w * 4) as i32) < 0
        {
            return Err(E_FAIL.into());
        }
    }
    Ok(())
}

fn read_until(
    reader: &IMFSourceReader,
    target: i64,
    size: Size,
) -> Result<Option<(i64, IMFSample)>> {
    let mut last = None;
    // Bound the preroll even if a decoder supplies invalid timestamps or the
    // distance between successive keyframes is unusually large.
    for _ in 0..90 {
        let (mut flags, mut stamp, mut sample) = (0, 0, None);
        unsafe {
            reader.ReadSample(
                VIDEO,
                0,
                None,
                Some(&mut flags),
                Some(&mut stamp),
                Some(&mut sample),
            )?;
        }
        if flags & MF_SOURCE_READERF_ERROR.0 as u32 != 0 {
            return Err(E_FAIL.into());
        }
        if flags & MF_SOURCE_READERF_CURRENTMEDIATYPECHANGED.0 as u32 != 0 {
            check_format(reader, size)?;
        }
        if let Some(frame) = sample {
            last = Some((stamp, frame));
            if stamp >= target {
                break;
            }
        }
        if flags & MF_SOURCE_READERF_ENDOFSTREAM.0 as u32 != 0 {
            break;
        }
    }
    Ok(last)
}

fn thumbnail(sample: &IMFSample, size: Size) -> Result<Picture> {
    let mut pixels = vec![0; size.area() as usize * 4];
    unsafe {
        let buffer: IMF2DBuffer = sample.GetBufferByIndex(0)?.cast()?;
        if buffer.GetContiguousLength()? as usize != pixels.len() {
            return Err(E_FAIL.into());
        }
        buffer.ContiguousCopyTo(&mut pixels)?;
    }
    // RGB32 has a padding byte where the premultiplied bitmap expects alpha.
    for pixel in pixels.chunks_exact_mut(4) {
        pixel[3] = 255;
    }
    Ok(Picture::pixels(size, pixels))
}
