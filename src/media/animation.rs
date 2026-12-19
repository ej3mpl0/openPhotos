//! Stream composited frames to a one-slot channel. Memory is independent of
//! animation length, and dropping the receiver also stops a blocked producer.
use super::image::Picture;
use crate::{
    common::Wake,
    geometry::Size,
    render::{Bitmap, Canvas},
};
use gif::{ColorOutput, DecodeOptions, DisposalMethod, MemoryLimit};
use image_webp::WebPDecoder;
use std::{
    fs::File,
    io::{BufReader, Read},
    path::{Path, PathBuf},
    sync::mpsc,
    time::{Duration, Instant},
};
use windows::{
    Win32::Foundation::E_FAIL,
    core::{Error, Result},
};

const MAX_PIXELS: u64 = 12_000_000;
struct Frame {
    size: Size,
    bytes: Vec<u8>,
    delay: Duration,
}

pub struct Animation {
    frames: mpsc::Receiver<Frame>,
    pub image: Option<Bitmap>,
    pub deadline: Option<Instant>,
}

impl Animation {
    pub fn start(path: PathBuf, wake: Wake) -> Option<Self> {
        let (send, frames) = mpsc::sync_channel(1);
        std::thread::Builder::new()
            .name("animation".into())
            .spawn(move || {
                let publish = |f| {
                    send.send(f).ok()?;
                    wake.signal();
                    Some(())
                };
                if crate::catalog::extension(&path) == "webp" {
                    webp_loop(&path, publish);
                } else {
                    gif_loop(&path, publish);
                }
                wake.signal();
            })
            .ok()?;
        Some(Self {
            frames,
            image: None,
            deadline: None,
        })
    }
    pub fn update(&mut self, canvas: &Canvas, now: Instant) -> bool {
        if self.deadline.is_some_and(|t| t > now) {
            return false;
        }
        self.deadline = None;
        if let Ok(frame) = self.frames.try_recv() {
            self.deadline = Some(now + frame.delay);
            self.image = canvas.upload(frame.size, &frame.bytes).ok();
            return true;
        }
        false
    }
}

fn premultiplied(rgba: &[u8]) -> [u8; 4] {
    let a = rgba.get(3).copied().unwrap_or(255);
    let scale = |v: u8| ((v as u16 * a as u16 + 127) / 255) as u8;
    [scale(rgba[2]), scale(rgba[1]), scale(rgba[0]), a]
}

fn gif_loop(path: &Path, publish: impl Fn(Frame) -> Option<()>) -> Option<()> {
    loop {
        let mut options = DecodeOptions::new();
        options.set_color_output(ColorOutput::RGBA);
        options.check_frame_consistency(true);
        options.set_memory_limit(MemoryLimit::Bytes((MAX_PIXELS * 4).try_into().ok()?));
        let mut reader = options
            .read_info(BufReader::new(File::open(path).ok()?))
            .ok()?;
        let size = Size::new(reader.width() as u32, reader.height() as u32);
        if size.area() == 0 || size.area() > MAX_PIXELS || size.edge() > 16384 {
            return None;
        }
        let mut canvas = vec![0; size.area() as usize * 4];
        let mut count = 0;
        while let Some(frame) = reader.read_next_frame().ok()? {
            let previous = (frame.dispose == DisposalMethod::Previous).then(|| canvas.clone());
            let (w, h) = (frame.width as usize, frame.height as usize);
            let start = |row: usize| {
                ((frame.top as usize + row) * size.w as usize + frame.left as usize) * 4
            };
            if w == 0
                || h == 0
                || w + frame.left as usize > size.w as usize
                || h + frame.top as usize > size.h as usize
            {
                return None;
            }
            for y in 0..h {
                let row = &frame.buffer[y * w * 4..(y + 1) * w * 4];
                let out = &mut canvas[start(y)..start(y) + w * 4];
                for (src, dst) in row.chunks_exact(4).zip(out.chunks_exact_mut(4)) {
                    if src[3] != 0 {
                        dst.copy_from_slice(&premultiplied(src));
                    }
                }
            }
            let ms = if frame.delay <= 1 {
                100
            } else {
                frame.delay as u64 * 10
            };
            publish(Frame {
                size,
                bytes: canvas.clone(),
                delay: Duration::from_millis(ms),
            })?;
            match frame.dispose {
                DisposalMethod::Background => {
                    for y in 0..h {
                        canvas[start(y)..start(y) + w * 4].fill(0);
                    }
                }
                DisposalMethod::Previous => canvas = previous?,
                _ => {}
            }
            count += 1;
        }
        if count <= 1 {
            return Some(());
        }
    }
}

pub fn animated_webp(path: &Path) -> bool {
    let mut head = [0; 21];
    File::open(path)
        .and_then(|mut file| file.read_exact(&mut head))
        .is_ok()
        && &head[12..16] == b"VP8X"
        && head[20] & 2 != 0
}

type Decoder = WebPDecoder<BufReader<File>>;
fn webp_open(path: &Path) -> Option<(Decoder, Size)> {
    let mut decoder = WebPDecoder::new(BufReader::new(File::open(path).ok()?)).ok()?;
    decoder.set_memory_limit(MAX_PIXELS as usize * 8);
    let (w, h) = decoder.dimensions();
    let size = Size::new(w, h);
    if size.area() == 0 || size.area() > MAX_PIXELS || size.edge() > 16384 {
        return None;
    }
    Some((decoder, size))
}

fn bgra(data: &[u8], alpha: bool) -> Vec<u8> {
    let mut pixels = Vec::with_capacity(data.len() / if alpha { 4 } else { 3 } * 4);
    for p in data.chunks_exact(if alpha { 4 } else { 3 }) {
        pixels.extend_from_slice(&premultiplied(p));
    }
    pixels
}

pub fn webp_still(path: &Path) -> Result<Picture> {
    fn first(path: &Path) -> Option<Picture> {
        let (mut decoder, size) = webp_open(path)?;
        let mut data = vec![0; decoder.output_buffer_size()?];
        decoder.read_image(&mut data).ok()?;
        let mut picture = Picture::pixels(size, bgra(&data, decoder.has_alpha()));
        picture.animated = decoder.is_animated() && decoder.num_frames() > 1;
        Some(picture)
    }
    first(path).ok_or_else(|| Error::from(E_FAIL))
}

fn webp_loop(path: &Path, publish: impl Fn(Frame) -> Option<()>) -> Option<()> {
    let (mut decoder, size) = webp_open(path)?;
    if !decoder.is_animated() || decoder.num_frames() < 2 {
        return None;
    }
    let mut data = vec![0; decoder.output_buffer_size()?];
    loop {
        for _ in 0..decoder.num_frames() {
            let delay = Duration::from_millis(decoder.read_frame(&mut data).ok()?.max(16) as u64);
            publish(Frame {
                size,
                bytes: bgra(&data, decoder.has_alpha()),
                delay,
            })?;
        }
        decoder.reset_animation();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn alpha_is_premultiplied_once() {
        assert_eq!(premultiplied(&[255, 120, 0, 128]), [0, 60, 128, 128]);
        assert_eq!(premultiplied(&[250, 20, 1, 0]), [0, 0, 0, 0]);
        assert_eq!(premultiplied(&[8, 7, 6]), [6, 7, 8, 255]);
    }
}
