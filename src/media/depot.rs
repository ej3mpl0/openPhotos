use super::image::{self, Content, Picture, Quality, Region, Request};
use crate::{
    catalog::Item,
    common::{Wake, trace},
    geometry::{Rect, Size},
    jobs::Queue,
    render::{Bitmap, Canvas},
};
use std::{cell::Cell, collections::HashMap, sync::mpsc};
use windows::{Win32::Graphics::Direct2D::ID2D1SvgDocument, core::Result};

const MIB: usize = 1024 * 1024;
pub enum Texture {
    Bitmap(Bitmap),
    Svg(ID2D1SvgDocument),
}

pub struct Image {
    pub original: Size,
    pub size: Size,
    pub animated: bool,
    pub texture: Texture,
}

impl Image {
    pub fn upload(canvas: &Canvas, pic: Picture) -> Result<Self> {
        let texture = match pic.content {
            Content::Pixels(data) => Texture::Bitmap(canvas.upload(pic.size, &data)?),
            Content::Svg(xml) => Texture::Svg(canvas.svg(&xml, pic.size)?),
        };
        Ok(Self {
            original: pic.original,
            size: pic.size,
            animated: pic.animated,
            texture,
        })
    }
    pub fn draw(&self, canvas: &Canvas, dest: Rect, turns: u8, sharp: bool) {
        match &self.texture {
            Texture::Bitmap(b) => canvas.bitmap(b, dest, turns, sharp),
            Texture::Svg(doc) => canvas.draw_svg(doc, self.size, dest, turns),
        }
    }
    pub fn thumbnail(&self, canvas: &Canvas, area: Rect) {
        match &self.texture {
            Texture::Bitmap(b) => canvas.thumb(b, area),
            Texture::Svg(_) => self.draw(canvas, area.fit(self.size), 0, false),
        }
    }
}

struct Entry {
    used: Cell<u64>,
    bytes: usize,
    image: Option<Image>,
}

pub struct Cache {
    entries: HashMap<Item, Entry>,
    budget: usize,
    cap: usize,
    bytes: usize,
    clock: Cell<u64>,
}

impl Cache {
    fn new(budget: usize, cap: usize) -> Self {
        Self {
            entries: HashMap::new(),
            budget,
            cap,
            bytes: 0,
            clock: Cell::new(0),
        }
    }
    fn tick(&self) -> u64 {
        let n = self.clock.get() + 1;
        self.clock.set(n);
        n
    }
    pub fn contains(&self, item: &Item) -> bool {
        self.entries.contains_key(item)
    }
    pub fn get(&self, item: &Item) -> Option<&Image> {
        let entry = self.entries.get(item)?;
        entry.used.set(self.tick());
        entry.image.as_ref()
    }
    pub fn remove(&mut self, item: &Item) {
        if let Some(old) = self.entries.remove(item) {
            self.bytes -= old.bytes;
        }
    }
    fn put(&mut self, item: Item, image: Option<Image>, pinned: &[Item]) {
        self.remove(&item);
        let bytes = image.as_ref().map_or(0, |i| match i.texture {
            Texture::Svg(_) => MIB,
            Texture::Bitmap(_) => i.size.area() as usize * 4,
        });
        self.bytes += bytes;
        self.entries.insert(
            item,
            Entry {
                used: Cell::new(self.tick()),
                bytes,
                image,
            },
        );
        while self.bytes > self.budget || self.entries.len() > self.cap {
            let victim = self
                .entries
                .iter()
                .filter(|(k, _)| !pinned.contains(k))
                .min_by_key(|(_, e)| e.used.get())
                .map(|(k, _)| k.clone());
            let Some(victim) = victim else {
                break;
            };
            self.remove(&victim);
        }
    }
    fn clear(&mut self) {
        self.entries.clear();
        self.bytes = 0;
    }
}

type Loader = Queue<Request, Result<Picture>>;

pub struct Depot {
    // Separate lanes keep speculative work and slow shell extensions from
    // occupying the decoder responsible for the selected file.
    main: Loader,
    nearby: Loader,
    thumbnails: Loader,
    preview_rx: mpsc::Receiver<(Item, Picture)>,
    pub photos: Cache,
    pub thumbs: Cache,
    pub preview: Option<(Item, Image)>,
    details: Vec<(Request, Image)>,
    detail_requests: Vec<Request>,
    pub needs_detail: bool,
    focus: Vec<Item>,
    neighbors: Vec<Item>,
    visible: Vec<Item>,
    attempted: Vec<Item>,
    edge: u32,
}

impl Depot {
    pub fn new(wake: Wake) -> Self {
        let (send, preview_rx) = mpsc::sync_channel(1);
        let main = Queue::new("photo", 1, wake, move |job: &Request| {
            image::load(job, |picture| {
                if send.try_send((job.item.clone(), picture)).is_ok() {
                    wake.signal();
                }
            })
        });
        Self {
            main,
            nearby: Queue::new("prefetch", 1, wake, image::background),
            thumbnails: Queue::new("thumbnail", 2, wake, image::background),
            preview_rx,
            photos: Cache::new(56 * MIB, 8),
            thumbs: Cache::new(36 * MIB, 480),
            preview: None,
            details: Vec::new(),
            detail_requests: Vec::new(),
            needs_detail: false,
            focus: Vec::new(),
            neighbors: Vec::new(),
            visible: Vec::new(),
            attempted: Vec::new(),
            edge: 1920,
        }
    }
    pub fn clear(&mut self) {
        self.photos.clear();
        self.thumbs.clear();
        self.visible.clear();
        self.attempted.clear();
        self.preview = None;
        self.details.clear();
        self.detail_requests.clear();
        self.thumbnails.replace([]);
    }
    pub fn suspend(&mut self) {
        self.request_thumbs(Vec::new());
        self.thumbs.clear();
        self.neighbors.clear();
        self.attempted.clear();
        self.photos
            .entries
            .retain(|item, _| self.focus.contains(item));
        self.photos.bytes = self.photos.entries.values().map(|e| e.bytes).sum();
        self.details.clear();
        self.detail_requests.clear();
        self.schedule();
    }
    pub fn select(&mut self, focus: Vec<Item>, neighbors: Vec<Item>, edge: u32) {
        if self.focus != focus {
            self.attempted.clear();
            self.preview = None;
            self.details.retain(|(req, _)| focus.contains(&req.item));
            self.detail_requests.retain(|req| focus.contains(&req.item));
            self.needs_detail = !focus.is_empty();
        }
        self.focus = focus;
        self.neighbors = neighbors;
        self.edge = edge.clamp(1024, 4096);
        self.schedule();
    }
    fn schedule(&self) {
        let missing = |i: &&Item| !i.video && !i.virtual_image() && !self.photos.contains(i);
        let request = |item: &Item| Request {
            item: item.clone(),
            quality: Quality::Screen(self.edge),
        };
        let details = self
            .detail_requests
            .iter()
            .filter(|r| !self.details.iter().any(|(loaded, _)| loaded == *r))
            .cloned();
        self.main.replace(
            self.focus
                .iter()
                .filter(missing)
                .filter(|item| !self.nearby.is_running(|job| &job.item == *item))
                .map(request)
                .chain(details),
        );
        let ready = self
            .focus
            .iter()
            .all(|i| i.video || self.photos.contains(i));
        self.nearby.replace(
            self.neighbors
                .iter()
                .filter(|i| ready && missing(i) && !self.attempted.contains(i))
                // A former selection can become a neighbor mid-decode.
                .filter(|i| !self.main.is_running(|job| &job.item == *i))
                .map(|i| Request {
                    item: i.clone(),
                    quality: Quality::Screen(self.edge.min(1920)),
                }),
        );
    }
    pub fn detail(&self, item: &Item) -> Option<(Region, &Image)> {
        self.details
            .iter()
            .find_map(|(req, image)| match req.quality {
                Quality::Detail(region, _) if req.item == *item => Some((region, image)),
                _ => None,
            })
    }
    pub fn request_details(&mut self, requests: Vec<Request>) {
        if self.detail_requests == requests {
            return;
        }
        self.details
            .retain(|(loaded, _)| requests.iter().any(|job| job.item == loaded.item));
        self.detail_requests = requests;
        self.schedule();
    }
    pub fn request_thumbs(&mut self, visible: Vec<Item>) {
        if self.visible == visible {
            return;
        }
        self.visible = visible;
        // The entire visible page should fit, including a dense grid on a 4K monitor.
        let edge = ((self.thumbs.budget / (4 * self.visible.len().max(1))).isqrt() as u32)
            .clamp(96, image::THUMB_EDGE);
        self.thumbnails.replace(
            self.visible
                .iter()
                .filter(|i| !self.thumbs.contains(i) && !i.virtual_image())
                .map(|item| Request {
                    item: item.clone(),
                    quality: Quality::Thumb(edge),
                }),
        );
    }
    pub fn insert(&mut self, item: Item, image: Image) {
        self.photos.put(item, Some(image), &self.focus);
    }
    pub fn image(&self, item: &Item) -> Option<&Image> {
        self.photos.get(item).or_else(|| {
            self.preview
                .as_ref()
                .filter(|(i, _)| i == item)
                .map(|(_, image)| image)
        })
    }
    pub fn update(&mut self, canvas: &Canvas) -> bool {
        let mut dirty = false;
        let mut reschedule = false;
        for foreground in [true, false] {
            let loader = if foreground { &self.main } else { &self.nearby };
            if let Some((request, result)) = loader.take() {
                reschedule = true;
                let active = self.focus.contains(&request.item);
                if !active && !self.neighbors.contains(&request.item) {
                    continue;
                }
                // A stale detail tile may still belong to the current photo
                // after a pan. Discard its bytes before creating a GPU bitmap.
                let detail = matches!(request.quality, Quality::Detail(..));
                if detail && !self.detail_requests.contains(&request) {
                    continue;
                }
                if !foreground {
                    if self.photos.contains(&request.item) {
                        continue;
                    }
                    self.attempted.push(request.item.clone());
                }
                let uploaded = result.and_then(|p| Image::upload(canvas, p));
                if let Err(e) = &uploaded {
                    trace(format_args!("image error {:?}", e.code()));
                }
                if detail {
                    self.details.retain(|(old, _)| old.item != request.item);
                    if let Ok(image) = uploaded {
                        trace(format_args!("detail {}x{}", image.size.w, image.size.h));
                        self.details.push((request, image));
                        dirty = true;
                    } else {
                        self.detail_requests.retain(|job| job != &request);
                    }
                } else {
                    if active {
                        self.needs_detail = true;
                        if let Ok(image) = &uploaded {
                            trace(format_args!(
                                "photo {}x{} uploaded",
                                image.size.w, image.size.h
                            ));
                        }
                        if self
                            .preview
                            .as_ref()
                            .is_some_and(|(i, _)| i == &request.item)
                        {
                            self.preview = None;
                        }
                        dirty = true;
                    }
                    self.photos.put(request.item, uploaded.ok(), &self.focus);
                }
            }
        }
        // The full decode and its preview can arrive in the same frame.
        if let Ok((item, picture)) = self.preview_rx.try_recv()
            && self.focus.contains(&item)
            && !self.photos.contains(&item)
            && let Ok(image) = Image::upload(canvas, picture)
        {
            self.preview = Some((item, image));
            trace("embedded preview");
            dirty = true;
        }
        if reschedule {
            self.schedule();
        }
        // Bound time spent uploading shell results in any one UI frame.
        for _ in 0..6 {
            let Some((request, result)) = self.thumbnails.take() else {
                break;
            };
            if self.visible.contains(&request.item) {
                let image = result
                    .and_then(|p| Image::upload(canvas, p))
                    .and_then(|mut image| {
                        if let Texture::Svg(doc) = &image.texture
                            && let Quality::Thumb(edge) = request.quality
                        {
                            let size = image.original.bounded(edge, 100_000);
                            image.texture =
                                Texture::Bitmap(canvas.render_svg(doc, image.original, size)?);
                            image.size = size;
                        }
                        Ok(image)
                    })
                    .ok();
                self.thumbs.put(request.item, image, &self.visible);
                dirty = true;
            }
        }
        dirty
    }
}
