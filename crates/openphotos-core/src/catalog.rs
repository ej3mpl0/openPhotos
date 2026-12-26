use std::{
    fs,
    path::{Path, PathBuf},
    time::SystemTime,
};

pub const PHOTO: &[&str] = &[
    "jpg", "jpeg", "jpe", "jfif", "png", "apng", "bmp", "dib", "gif", "tif", "tiff", "webp",
    "heic", "heif", "avif", "ico", "svg", "dng", "cr2", "cr3", "arw", "nef", "orf", "raf", "rw2",
    "raw",
];
pub const VIDEO: &[&str] = &[
    "mp4", "m4v", "mov", "avi", "mkv", "webm", "mpg", "mpeg", "m2ts", "mts", "3gp",
];

pub fn extension(path: &Path) -> String {
    path.extension()
        .unwrap_or_default()
        .to_string_lossy()
        .to_ascii_lowercase()
}

pub fn is_video(path: &Path) -> bool {
    VIDEO.contains(&extension(path).as_str())
}

pub fn is_media(path: &Path) -> bool {
    let ext = extension(path);
    is_video(path) || PHOTO.contains(&ext.as_str())
}

#[derive(Clone, Debug)]
pub struct Item {
    pub path: PathBuf,
    pub video: bool,
    pub bytes: u64,
    pub changed: Option<SystemTime>,
}

impl Item {
    pub fn file(path: PathBuf) -> Self {
        let meta = fs::metadata(&path).ok();
        Self {
            video: is_video(&path),
            bytes: meta.as_ref().map_or(0, fs::Metadata::len),
            changed: meta.and_then(|m| m.modified().ok()),
            path,
        }
    }

    pub fn name(&self) -> String {
        self.path
            .file_name()
            .unwrap_or(self.path.as_os_str())
            .to_string_lossy()
            .into_owned()
    }
}

fn natural_key(name: &str) -> Vec<NaturalPart> {
    let mut parts = Vec::new();
    let mut chars = name.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch.is_ascii_digit() {
            let mut digits = ch.to_string();
            while chars.peek().is_some_and(|c| c.is_ascii_digit()) {
                digits.push(chars.next().unwrap());
            }
            let value = digits.parse::<u64>().unwrap_or(0);
            parts.push(NaturalPart::Number(value, digits.len()));
        } else {
            let mut text = ch.to_lowercase().to_string();
            while chars.peek().is_some_and(|c| !c.is_ascii_digit()) {
                text.push(chars.next().unwrap().to_lowercase().next().unwrap_or('\0'));
            }
            parts.push(NaturalPart::Text(text));
        }
    }
    parts
}

#[derive(Eq, PartialEq, Ord, PartialOrd)]
enum NaturalPart {
    Text(String),
    Number(u64, usize),
}

pub fn scan_folder(dir: &Path) -> std::io::Result<Vec<Item>> {
    let mut items = Vec::new();
    for entry in fs::read_dir(dir)?.flatten() {
        let path = entry.path();
        if !is_media(&path) {
            continue;
        }
        let Ok(meta) = entry.metadata() else {
            continue;
        };
        if meta.is_file() {
            items.push(Item::file(path));
        }
    }
    items.sort_by(|a, b| {
        natural_key(&a.name())
            .cmp(&natural_key(&b.name()))
            .then_with(|| a.path.cmp(&b.path))
    });
    Ok(items)
}

pub fn folder_of(path: &Path) -> Option<PathBuf> {
    if path.is_dir() {
        Some(path.to_path_buf())
    } else {
        path.parent().map(Path::to_path_buf)
    }
}
