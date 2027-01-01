mod paths;

use crate::media::video::Audio;
use std::{
    collections::HashSet,
    env, fs, io,
    path::{Path, PathBuf},
};
use windows::Win32::{
    Foundation::RECT,
    UI::WindowsAndMessaging::{SW_SHOWMAXIMIZED, SW_SHOWNORMAL, WINDOWPLACEMENT},
};

#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub enum Backdrop {
    #[default]
    Dark,
    White,
    Checks,
}
impl Backdrop {
    pub fn next(self) -> Self {
        match self {
            Self::Dark => Self::White,
            Self::White => Self::Checks,
            Self::Checks => Self::Dark,
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::Dark => "Dark",
            Self::White => "White",
            Self::Checks => "Checkerboard",
        }
    }
}

pub struct Preferences {
    pub stars: HashSet<PathBuf>,
    pub recent: Vec<PathBuf>,
    pub history: bool,
    pub strip: bool,
    pub wheel_navigation: bool,
    pub looping: bool,
    pub pause_on_minimize: bool,
    pub audio: Audio,
    pub interval: u32,
    pub backdrop: Backdrop,
    pub place: Option<WINDOWPLACEMENT>,
    pub tile: u32,
    read_only: bool,
}

impl Default for Preferences {
    fn default() -> Self {
        Self {
            stars: HashSet::new(),
            recent: Vec::new(),
            history: true,
            strip: true,
            wheel_navigation: false,
            looping: false,
            pause_on_minimize: true,
            audio: Audio::default(),
            interval: 5,
            backdrop: Backdrop::Dark,
            place: None,
            tile: 210,
            read_only: false,
        }
    }
}

fn base() -> Option<PathBuf> {
    if let Some(home) = env::var_os("OPENPHOTOS_HOME") {
        return Some(home.into());
    }
    // Desktop tests exercise delayed saves. Only write a test profile
    // when the caller supplied one explicitly.
    if cfg!(test) {
        return None;
    }
    env::var_os("LOCALAPPDATA").map(|p| PathBuf::from(p).join("OpenPhotos"))
}

impl Preferences {
    pub fn load() -> Self {
        base().as_deref().map(Self::load_from).unwrap_or_default()
    }
    fn load_from(dir: &Path) -> Self {
        match fs::read_to_string(dir.join("openphotos.ini")) {
            Ok(text) => Self::parse(&text),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Self::default(),
            Err(_) => Self {
                read_only: true,
                history: false,
                ..Self::default()
            },
        }
    }
    pub fn read_only(&self) -> bool {
        self.read_only
    }
    fn restore_path(&mut self, key: &str, value: &str) -> bool {
        if !Path::new(value).is_absolute() {
            return false;
        }
        match key {
            "star" => {
                self.stars.insert(value.into());
            }
            "recent" => {
                if self.recent.len() < 8 {
                    self.recent.push(value.into())
                }
            }
            _ => return false,
        }
        true
    }
    fn parse(text: &str) -> Self {
        let mut p = Self::default();
        let mut protected = None;
        for line in text.lines() {
            let Some((key, value)) = line.split_once('=') else {
                continue;
            };
            let on = value == "1";
            match key {
                // Releases through 1.0.1 used individual plaintext entries.
                "star" | "recent" => {
                    p.restore_path(key, value);
                }
                "paths.dpapi" => protected = Some(value),
                "history" => p.history = on,
                "strip" => p.strip = on,
                "wheel" => p.wheel_navigation = on,
                "loop" => p.looping = on,
                "pause_on_minimize" => p.pause_on_minimize = value != "0",
                "muted" => p.audio.muted = on,
                "volume" => p.audio.volume = value.parse::<u8>().unwrap_or(75).min(100),
                "interval" => p.interval = value.parse::<u32>().unwrap_or(5).clamp(1, 60),
                "tile" => p.tile = value.parse::<u32>().unwrap_or(210).clamp(138, 330),
                "backdrop" => {
                    p.backdrop = match value {
                        "1" => Backdrop::White,
                        "2" => Backdrop::Checks,
                        _ => Backdrop::Dark,
                    }
                }
                "window" => {
                    let n: Vec<i32> = value.split(',').filter_map(|s| s.parse().ok()).collect();
                    if let [left, top, right, bottom, max] = n[..]
                        && (450..=32000).contains(&right.saturating_sub(left))
                        && (300..=32000).contains(&bottom.saturating_sub(top))
                    {
                        p.place = Some(WINDOWPLACEMENT {
                            length: size_of::<WINDOWPLACEMENT>() as u32,
                            showCmd: if max == 1 {
                                SW_SHOWMAXIMIZED.0 as _
                            } else {
                                SW_SHOWNORMAL.0 as _
                            },
                            rcNormalPosition: RECT {
                                left,
                                top,
                                right,
                                bottom,
                            },
                            ..Default::default()
                        });
                    }
                }
                _ => {}
            }
        }
        if let Some(data) = protected {
            p.recent.clear();
            p.stars.clear();
            let valid = paths::unprotect(data).is_ok_and(|list| {
                list.lines().all(|line| {
                    line.split_once('=')
                        .is_some_and(|(key, value)| p.restore_path(key, value))
                })
            });
            if !valid {
                // Another account or a damaged file must never replace a list
                // that the original owner may still be able to recover.
                p.read_only = true;
                p.history = false;
                p.stars.clear();
            }
        }
        if !p.history {
            p.recent.clear();
        }
        p
    }
    fn encode(&self) -> io::Result<String> {
        use std::fmt::Write;
        if self.read_only {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        let mut text = String::new();
        for (k, v) in [
            ("history", self.history),
            ("strip", self.strip),
            ("wheel", self.wheel_navigation),
            ("loop", self.looping),
            ("pause_on_minimize", self.pause_on_minimize),
            ("muted", self.audio.muted),
        ] {
            let _ = writeln!(text, "{k}={}", v as u8);
        }
        let _ = writeln!(
            text,
            "volume={}\ninterval={}\ntile={}\nbackdrop={}",
            self.audio.volume, self.interval, self.tile, self.backdrop as u8
        );
        if let Some(p) = self.place {
            let r = p.rcNormalPosition;
            let _ = writeln!(
                text,
                "window={},{},{},{},{}",
                r.left,
                r.top,
                r.right,
                r.bottom,
                (p.showCmd == SW_SHOWMAXIMIZED.0 as u32) as u8
            );
        }
        let mut paths = String::new();
        if self.history {
            for path in &self.recent {
                let _ = writeln!(paths, "recent={}", path.display());
            }
        }
        let mut stars: Vec<_> = self.stars.iter().collect();
        stars.sort();
        for path in stars {
            let _ = writeln!(paths, "star={}", path.display());
        }
        if !paths.is_empty() {
            let _ = writeln!(text, "paths.dpapi={}", paths::protect(&paths)?);
        }
        Ok(text)
    }
    pub fn save(&self) -> io::Result<()> {
        let Some(dir) = base() else {
            return Ok(());
        };
        self.save_to(&dir)
    }
    fn save_to(&self, dir: &Path) -> io::Result<()> {
        let text = self.encode()?;
        fs::create_dir_all(dir)?;
        let tmp = dir.join(format!("openphotos.{}.tmp", std::process::id()));
        fs::write(&tmp, text)
            .and_then(|()| fs::rename(&tmp, dir.join("openphotos.ini")))
            .inspect_err(|_| {
                let _ = fs::remove_file(&tmp);
            })
    }
    pub fn remember(&mut self, path: &Path) {
        if self.history && path.is_absolute() {
            self.recent.retain(|p| p != path);
            self.recent.insert(0, path.into());
            self.recent.truncate(8);
        }
    }
    pub fn renamed(&mut self, old: &Path, new: &Path) {
        if self.stars.remove(old) {
            self.stars.insert(new.into());
        }
        for f in &mut self.recent {
            if f == old {
                *f = new.into();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::checks::Scratch;

    #[test]
    fn pause_on_minimize_is_opt_out_and_independent_of_mute() {
        let mut p = Preferences::parse("muted=1\nvolume=36\nloop=1");
        assert!(p.pause_on_minimize);
        assert!(Preferences::parse("pause_on_minimize=invalid").pause_on_minimize);
        p.pause_on_minimize = false;
        let restored = Preferences::parse(&p.encode().unwrap());
        assert!(!restored.pause_on_minimize);
        assert!(restored.audio.muted && restored.looping);
        assert_eq!(restored.audio.volume, 36);
    }

    #[test]
    fn bounded_settings_and_unicode_round_trip() {
        let mut p = Preferences::parse("volume=214\ninterval=0\ntile=9999");
        assert_eq!((p.audio.volume, p.interval, p.tile), (100, 1, 330));
        let path = Path::new(r"C:\Fotos\Niño = 夏.jpg");
        p.stars.insert(path.into());
        p.remember(path);
        p.remember(path);
        let b = Preferences::parse(&p.encode().unwrap());
        assert_eq!(b.recent, vec![path]);
        assert!(b.stars.contains(path));
        p.history = false;
        assert!(Preferences::parse(&p.encode().unwrap()).recent.is_empty());
    }

    #[test]
    fn legacy_paths_migrate_on_save_without_plaintext_copies() {
        let scratch = Scratch::new();
        let dir = scratch.path("");
        let file = scratch.path("openphotos.ini");
        let recent = r"C:\Pictures\Renée & Zoe = 海.jpg";
        let star = r"\\server\photos\Holiday 2026.mp4";
        let legacy = format!("muted=1\r\nrecent={recent}\r\nstar={star}\r\n");
        fs::write(&file, &legacy).unwrap();
        let settings = Preferences::load_from(&dir);
        assert_eq!(fs::read_to_string(&file).unwrap(), legacy);
        settings.save_to(&dir).unwrap();
        let text = fs::read_to_string(&file).unwrap();
        assert!(text.contains("paths.dpapi="));
        assert!(!text.contains(recent) && !text.contains(star));
        assert!(
            !text
                .lines()
                .any(|s| s.starts_with("star=") || s.starts_with("recent="))
        );
        assert_eq!(fs::read_dir(&dir).unwrap().count(), 1);
        let restored = Preferences::load_from(&dir);
        assert!(restored.audio.muted && !restored.read_only());
        assert_eq!(restored.recent, vec![Path::new(recent)]);
        assert!(restored.stars.contains(Path::new(star)));
    }

    #[test]
    fn unreadable_settings_are_never_overwritten() {
        let scratch = Scratch::new();
        let dir = scratch.path("");
        let file = scratch.path("openphotos.ini");
        for data in [
            "paths.dpapi=".as_bytes(),
            b"paths.dpapi=bad!",
            b"paths.dpapi=ZGF0YQ==",
            b"history=1\nrecent=C:\\legacy.jpg\npaths.dpapi=broken",
            &[0xff, 0xfe, 0x00],
        ] {
            fs::write(&file, data).unwrap();
            let settings = Preferences::load_from(&dir);
            assert!(settings.read_only() && !settings.history);
            assert!(settings.stars.is_empty() && settings.recent.is_empty());
            assert!(settings.save_to(&dir).is_err());
            assert_eq!(fs::read(&file).unwrap(), data);
            assert_eq!(fs::read_dir(&dir).unwrap().count(), 1);
        }
    }

    #[test]
    fn clearing_history_removes_only_the_recent_paths() {
        let mut settings = Preferences::default();
        for i in 0..10 {
            settings.remember(Path::new(&format!(r"C:\Pictures\{i}.jpg")));
        }
        let star = Path::new(r"C:\Photos\winter.jpg");
        settings.stars.insert(star.into());
        let mut settings = Preferences::parse(&settings.encode().unwrap());
        assert_eq!(settings.recent.len(), 8);
        assert_eq!(settings.recent[0], Path::new(r"C:\Pictures\9.jpg"));
        settings.recent.clear();
        let mut settings = Preferences::parse(&settings.encode().unwrap());
        assert!(settings.recent.is_empty());
        assert!(settings.stars.remove(star));
        assert!(!settings.encode().unwrap().contains("paths.dpapi="));
    }
}
