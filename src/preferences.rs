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
            Self::Dark => "Fondo oscuro",
            Self::White => "Fondo blanco",
            Self::Checks => "Transparencia",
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
    pub audio: Audio,
    pub interval: u32,
    pub backdrop: Backdrop,
    pub place: Option<WINDOWPLACEMENT>,
    pub tile: u32,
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
            audio: Audio::default(),
            interval: 5,
            backdrop: Backdrop::Dark,
            place: None,
            tile: 210,
        }
    }
}

fn base() -> Option<PathBuf> {
    env::var_os("OPENPHOTOS_HOME")
        .map(PathBuf::from)
        .or_else(|| env::var_os("LOCALAPPDATA").map(|p| PathBuf::from(p).join("OpenPhotos")))
}

impl Preferences {
    pub fn load() -> Self {
        let Some(text) = base().and_then(|b| fs::read_to_string(b.join("openphotos.ini")).ok())
        else {
            return Self::default();
        };
        Self::parse(&text)
    }
    fn parse(text: &str) -> Self {
        let mut p = Self::default();
        for line in text.lines() {
            let Some((key, value)) = line.split_once('=') else {
                continue;
            };
            let on = value == "1";
            match key {
                "star" if Path::new(value).is_absolute() => {
                    p.stars.insert(value.into());
                }
                "recent" if Path::new(value).is_absolute() && p.recent.len() < 8 => {
                    p.recent.push(value.into())
                }
                "history" => p.history = on,
                "strip" => p.strip = on,
                "wheel" => p.wheel_navigation = on,
                "loop" => p.looping = on,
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
        if !p.history {
            p.recent.clear();
        }
        p
    }
    fn encode(&self) -> String {
        use std::fmt::Write;
        let mut text = String::new();
        for (k, v) in [
            ("history", self.history),
            ("strip", self.strip),
            ("wheel", self.wheel_navigation),
            ("loop", self.looping),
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
        if self.history {
            for path in &self.recent {
                let _ = writeln!(text, "recent={}", path.display());
            }
        }
        let mut stars: Vec<_> = self.stars.iter().collect();
        stars.sort();
        for path in stars {
            let _ = writeln!(text, "star={}", path.display());
        }
        text
    }
    pub fn save(&self) -> io::Result<()> {
        let Some(dir) = base() else {
            return Ok(());
        };
        fs::create_dir_all(&dir)?;
        let tmp = dir.join(format!("openphotos.{}.tmp", std::process::id()));
        fs::write(&tmp, self.encode())?;
        fs::rename(tmp, dir.join("openphotos.ini"))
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
    #[test]
    fn bounded_settings_and_unicode_round_trip() {
        let mut p = Preferences::parse("volume=214\ninterval=0\ntile=9999");
        assert_eq!((p.audio.volume, p.interval, p.tile), (100, 1, 330));
        let path = Path::new(r"C:\Fotos\Niño = 夏.jpg");
        p.stars.insert(path.into());
        p.remember(path);
        p.remember(path);
        let b = Preferences::parse(&p.encode());
        assert_eq!(b.recent, vec![path]);
        assert!(b.stars.contains(path));
        p.history = false;
        assert!(Preferences::parse(&p.encode()).recent.is_empty());
    }
}
