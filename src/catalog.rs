use crate::common::wide;
use std::{
    cmp::Ordering,
    collections::HashSet,
    fs, io,
    path::{Path, PathBuf},
    time::SystemTime,
};
use windows::{
    Win32::{Foundation::HANDLE, Storage::FileSystem::*, UI::Shell::StrCmpLogicalW},
    core::PCWSTR,
};

pub const PHOTO: &[&str] = &[
    "jpg", "jpeg", "jpe", "jfif", "png", "apng", "bmp", "dib", "gif", "tif", "tiff", "webp",
    "heic", "heif", "avif", "ico", "wdp", "jxr", "hdp", "wmp", "svg", "dng", "cr2", "cr3", "crw",
    "arw", "nef", "nrw", "orf", "raf", "rw2", "raw", "pef", "srw", "rwl", "sr2", "3fr", "jxl",
    "hif",
];
pub const VIDEO: &[&str] = &[
    "mp4", "m4v", "mov", "avi", "wmv", "mkv", "webm", "mpg", "mpeg", "m2ts", "mts", "ts", "asf",
    "3gp", "3g2", "m2v",
];

pub fn extension(path: &Path) -> String {
    path.extension()
        .unwrap_or_default()
        .to_string_lossy()
        .to_ascii_lowercase()
}
pub fn name(path: &Path) -> String {
    path.file_name()
        .unwrap_or(path.as_os_str())
        .to_string_lossy()
        .into_owned()
}

#[derive(Clone, Debug, Eq, PartialEq, Hash)]
pub struct Item {
    pub path: PathBuf,
    pub video: bool,
    pub bytes: u64,
    pub changed: Option<SystemTime>,
}

impl Item {
    fn with_meta(path: PathBuf, md: Option<fs::Metadata>, video: bool) -> Self {
        Self {
            path,
            video,
            bytes: md.as_ref().map_or(0, fs::Metadata::len),
            changed: md.and_then(|m| m.modified().ok()),
        }
    }
    pub fn file(path: PathBuf) -> Self {
        let video = VIDEO.contains(&extension(&path).as_str());
        let meta = fs::metadata(&path).ok();
        Self::with_meta(path, meta, video)
    }
    pub fn name(&self) -> String {
        name(&self.path)
    }
    pub fn ext(&self) -> String {
        extension(&self.path)
    }
    pub fn virtual_image(&self) -> bool {
        self.path.as_os_str().is_empty()
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub enum Filter {
    #[default]
    All,
    Photos,
    Videos,
    Stars,
}
impl Filter {
    pub fn label(self) -> &'static str {
        match self {
            Self::All => "Todo",
            Self::Photos => "Fotos",
            Self::Videos => "Vídeos",
            Self::Stars => "Favoritos",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub enum Order {
    #[default]
    Name,
    New,
    Size,
    Kind,
}
impl Order {
    pub fn label(self) -> &'static str {
        match self {
            Self::Name => "Nombre",
            Self::New => "Fecha",
            Self::Size => "Tamaño",
            Self::Kind => "Formato",
        }
    }
}

#[derive(Clone, Eq, PartialEq)]
pub struct Scan {
    pub dir: PathBuf,
    pub id: u64,
    pub collection: Option<Vec<PathBuf>>,
}

pub fn scan(job: &Scan) -> io::Result<Vec<Item>> {
    let mut list = Vec::new();
    if let Some(paths) = &job.collection {
        for path in paths {
            if path.is_file() {
                list.push((
                    wide(path.file_name().unwrap_or_default()),
                    Item::file(path.clone()),
                ));
            }
        }
    } else {
        for entry in fs::read_dir(&job.dir)?.flatten() {
            let path = entry.path();
            let ext = extension(&path);
            let video = VIDEO.contains(&ext.as_str());
            if !video && !PHOTO.contains(&ext.as_str()) {
                continue;
            }
            let Ok(meta) = entry.metadata() else {
                continue;
            };
            if !meta.is_file() {
                continue;
            }
            list.push((
                wide(entry.file_name()),
                Item::with_meta(path, Some(meta), video),
            ));
        }
    }
    list.sort_unstable_by(|(a, left), (b, right)| {
        let order = unsafe { StrCmpLogicalW(PCWSTR(a.as_ptr()), PCWSTR(b.as_ptr())) }.cmp(&0);
        order
            .then_with(|| a.cmp(b))
            .then_with(|| left.path.cmp(&right.path))
    });
    Ok(list.into_iter().map(|(_, i)| i).collect())
}

/// Entries always stay in natural Explorer order. Filtering and alternate
/// orders only move indices, so a change of view keeps the selected file.
#[derive(Default)]
pub struct Catalog {
    pub dir: PathBuf,
    pub collection: bool,
    pub items: Vec<Item>,
    visible: Vec<usize>,
    pub index: usize,
    pub order: Order,
    pub reverse: bool,
    pub filter: Filter,
    pub query: String,
}

impl Catalog {
    pub fn title(&self) -> String {
        if self.collection {
            "Favoritos".into()
        } else {
            name(&self.dir)
        }
    }
    pub fn len(&self) -> usize {
        self.visible.len()
    }
    pub fn at(&self, i: usize) -> Option<&Item> {
        self.items.get(*self.visible.get(i)?)
    }
    pub fn current(&self) -> Option<&Item> {
        self.at(self.index)
    }
    pub fn step(&self, delta: isize) -> usize {
        (self.index as isize + delta).rem_euclid(self.len().max(1) as isize) as usize
    }
    pub fn find(&self, path: &Path) -> Option<usize> {
        self.visible
            .iter()
            .position(|i| self.items[*i].path == path)
    }
    pub fn rebuild(&mut self, stars: &HashSet<PathBuf>) {
        let keep = self.current().map(|i| i.path.clone());
        self.reselect(stars, keep.as_deref());
    }
    pub fn reselect(&mut self, stars: &HashSet<PathBuf>, select: Option<&Path>) {
        let query = self.query.trim().to_lowercase();
        self.visible.clear();
        self.visible
            .extend(self.items.iter().enumerate().filter_map(|(i, f)| {
                let matches = match self.filter {
                    Filter::All => true,
                    Filter::Photos => !f.video,
                    Filter::Videos => f.video,
                    Filter::Stars => stars.contains(&f.path),
                };
                (matches && (query.is_empty() || f.name().to_lowercase().contains(&query)))
                    .then_some(i)
            }));
        match self.order {
            Order::Name => (),
            Order::Kind => self.visible.sort_by_cached_key(|i| self.items[*i].ext()),
            _ => self.visible.sort_by(|a, b| {
                let (x, y) = (&self.items[*a], &self.items[*b]);
                match self.order {
                    Order::Size => y.bytes.cmp(&x.bytes),
                    Order::New => y.changed.cmp(&x.changed),
                    _ => Ordering::Equal,
                }
            }),
        }
        if self.reverse {
            self.visible.reverse();
        }
        self.index = select
            .and_then(|p| self.find(p))
            .unwrap_or_else(|| self.index.min(self.len().saturating_sub(1)));
    }
    pub fn clear_filter(&mut self) {
        self.query.clear();
        self.filter = Filter::All;
    }
}

pub struct Watch(pub HANDLE);
impl Watch {
    pub fn open(path: &Path) -> Option<Self> {
        unsafe {
            FindFirstChangeNotificationW(
                PCWSTR(wide(path).as_ptr()),
                false,
                FILE_NOTIFY_CHANGE_FILE_NAME
                    | FILE_NOTIFY_CHANGE_LAST_WRITE
                    | FILE_NOTIFY_CHANGE_SIZE,
            )
            .ok()
            .map(Self)
        }
    }
    pub fn reset(&self) -> bool {
        unsafe { FindNextChangeNotification(self.0).is_ok() }
    }
}
impl Drop for Watch {
    fn drop(&mut self) {
        unsafe {
            let _ = FindCloseChangeNotification(self.0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn filter_and_sort_preserve_identity() {
        let mut c = Catalog::default();
        for file in ["a2.png", "a10.png", "b.MP4", "c.WEBP"] {
            c.items.push(Item::file(file.into()));
        }
        let stars = HashSet::from([PathBuf::from("a10.png")]);
        c.reselect(&stars, Some(Path::new("a10.png")));
        assert_eq!(c.index, 1);
        c.order = Order::Kind;
        c.reverse = true;
        c.rebuild(&stars);
        assert_eq!(c.current().unwrap().name(), "a10.png");
        c.filter = Filter::Stars;
        c.rebuild(&stars);
        assert_eq!(c.len(), 1);
        c.filter = Filter::Videos;
        c.query = "B.mp".into();
        c.rebuild(&stars);
        assert!(c.current().unwrap().video);
        c.query = "no match".into();
        c.rebuild(&stars);
        assert_eq!(c.step(-1), 0);
        assert!(c.current().is_none());
    }
}
