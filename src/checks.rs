//! Native end-to-end checks. All file mutations are limited to unique
//! temporary directories. Desktop checks and Store rendering are opt-in.
use crate::{
    catalog::{Item, Scan, scan},
    common::{Apartment, Wake},
    files,
    geometry::{Size, rect},
    media::{
        export::{Edit, Output, Source, Target},
        image::{self, Content, Quality, Request},
        video::{Audio, Player},
    },
    render::Canvas,
    window,
};
use std::{
    fs,
    path::{Path, PathBuf},
    time::{Duration, Instant},
};
use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, COINIT_MULTITHREADED};

mod editors;
#[path = "../tools/screenshots.rs"]
mod screenshots;

// Shell callbacks and DXGI need a handle. A message-only child has no screen
// surface, taskbar entry, focus or interaction with the user's desktop.
fn message_sink() -> windows::Win32::Foundation::HWND {
    use windows::{Win32::UI::WindowsAndMessaging::*, core::w};
    let hwnd = unsafe {
        CreateWindowExW(
            WINDOW_EX_STYLE::default(),
            w!("STATIC"),
            None,
            WS_CHILD,
            0,
            0,
            1920,
            1080,
            Some(HWND_MESSAGE),
            None,
            None,
            None,
        )
        .unwrap()
    };
    assert!(!unsafe { IsWindowVisible(hwnd).as_bool() });
    hwnd
}

pub(crate) struct Scratch(PathBuf);
impl Scratch {
    pub(crate) fn new() -> Self {
        let path = std::env::temp_dir().join(format!(
            "openphotos-test-{}-{:?}-{}",
            std::process::id(),
            std::thread::current().id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir(&path).unwrap();
        Self(path)
    }
    pub(crate) fn path(&self, name: &str) -> PathBuf {
        self.0.join(name)
    }
}
impl Drop for Scratch {
    fn drop(&mut self) {
        for entry in fs::read_dir(&self.0).unwrap().flatten() {
            if entry.path().is_file() {
                let _ = fs::remove_file(entry.path());
            }
        }
        let _ = fs::remove_dir(&self.0);
    }
}
fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("target/test-media")
        .join(name)
}

fn read(path: &Path) -> image::Picture {
    image::load(
        &Request {
            item: Item::file(path.into()),
            quality: Quality::Screen(2048),
        },
        |_| {},
    )
    .unwrap()
}

fn oriented_jpeg(path: &Path, orientation: u8) {
    let data = include_bytes!("../assets/braies.jpg");
    // APP1 with a little-endian TIFF directory and one orientation entry.
    let mut out =
        b"\xff\xd8\xff\xe1\x00\x22Exif\0\0II\x2a\0\x08\0\0\0\x01\0\x12\x01\x03\0\x01\0\0\0"
            .to_vec();
    out.extend_from_slice(&[orientation, 0, 0, 0, 0, 0, 0, 0]);
    out.extend_from_slice(&data[2..]);
    fs::write(path, out).unwrap();
}

fn pixel(pic: &image::Picture, x: u32, y: u32) -> &[u8] {
    let Content::Pixels(data) = &pic.content else {
        panic!()
    };
    let index = ((y * pic.size.w + x) * 4) as usize;
    &data[index..index + 4]
}

#[test]
fn all_exif_orientations_match_at_screen_and_detail_resolution() {
    let _com = Apartment::init(COINIT_MULTITHREADED).unwrap();
    let dir = Scratch::new();
    let file = dir.path("exif.jpg");
    let raw = image::memory(include_bytes!("../assets/braies.jpg")).unwrap();
    let (w, h) = (raw.size.w, raw.size.h);
    for tag in 1..=8 {
        oriented_jpeg(&file, tag);
        let pic = read(&file);
        assert_eq!(
            pic.size,
            raw.size.turned((tag >= 5) as u8),
            "orientation {tag}"
        );
        let region = image::Region {
            x: 23,
            y: 47,
            size: Size::new(209, 117),
        };
        let tile = image::load(
            &Request {
                item: Item::file(file.clone()),
                quality: Quality::Detail(region, 209),
            },
            |_| {},
        )
        .unwrap();
        assert_eq!(tile.size, region.size);
        for (x, y) in [(31, 50), (88, 96), (207, 137)] {
            let (a, b) = match tag {
                1 => (x, y),
                2 => (w - x - 1, y),
                3 => (w - x - 1, h - y - 1),
                4 => (x, h - y - 1),
                5 => (y, x),
                6 => (y, h - x - 1),
                7 => (w - y - 1, h - x - 1),
                _ => (w - y - 1, x),
            };
            assert_eq!(
                pixel(&pic, x, y),
                pixel(&raw, a, b),
                "EXIF {tag} at {x},{y}"
            );
            assert_eq!(
                pixel(&tile, x - region.x, y - region.y),
                pixel(&pic, x, y),
                "detail {tag} at {x},{y}"
            );
        }
    }
}

#[test]
fn cropped_exports_match_the_viewer_for_every_exif_tag_and_turn() {
    let _com = Apartment::init(COINIT_MULTITHREADED).unwrap();
    let dir = Scratch::new();
    let file = dir.path("crop.jpg");
    let crop = rect(0.125, 0.25, 0.125, 0.125);
    for tag in 1..=8 {
        oriented_jpeg(&file, tag);
        let before = read(&file);
        let (w, h) = (before.size.w, before.size.h);
        for turns in 0..4 {
            let target = before.size.turned(turns);
            let output = Edit {
                source: Source::File(Item::file(file.clone())),
                target: Target::Clipboard,
                turns,
                crop: Some(crop),
                drawing: Default::default(),
            }
            .run()
            .unwrap();
            let Output::Clipboard { png, .. } = output else {
                panic!()
            };
            let pic = image::memory(&png).unwrap();
            assert_eq!(pic.size, Size::new(target.w / 8, target.h / 8));
            for (dx, dy) in [(7, 9), (42, 41), (62, 36)] {
                let (x, y) = (target.w / 8 + dx, target.h / 4 + dy);
                let (a, b) = match turns {
                    0 => (x, y),
                    1 => (y, h - 1 - x),
                    2 => (w - 1 - x, h - 1 - y),
                    _ => (w - 1 - y, x),
                };
                assert_eq!(
                    pixel(&pic, dx, dy),
                    pixel(&before, a, b),
                    "EXIF {tag} turns {turns}"
                );
            }
        }
    }
}

#[test]
fn saving_an_oriented_jpeg_applies_rotation_only_once() {
    let _com = Apartment::init(COINIT_MULTITHREADED).unwrap();
    let dir = Scratch::new();
    let file = dir.path("vertical.jpg");
    oriented_jpeg(&file, 6);
    let item = Item::file(file.clone());
    let before = read(&file);
    Edit {
        source: Source::File(item.clone()),
        target: Target::Replace(item),
        turns: 1,
        crop: None,
        drawing: Default::default(),
    }
    .run()
    .unwrap();
    let pic = read(&file);
    let decoder = image::open(&image::factory().unwrap(), &file).unwrap();
    assert_eq!(
        image::orientation(&unsafe { decoder.GetFrame(0) }.unwrap()),
        1
    );
    assert_eq!(pic.size, before.size.turned(1));
    for (x, y) in [(22, 14), (465, 120), (750, 525)] {
        let expected = pixel(&before, y, before.size.h - 1 - x);
        let actual = pixel(&pic, x, y);
        assert!(
            actual
                .iter()
                .zip(expected)
                .all(|(a, b)| a.abs_diff(*b) < 28)
        );
    }
}

#[test]
fn natural_order_handles_unicode_and_mixed_media() {
    let dir = Scratch::new();
    for file in ["f10.jpg", "f2.mp4", "f1.PNG", "f0.txt", "f3.HEIC", "ñ.avi"] {
        fs::write(dir.path(file), []).unwrap();
    }
    let names: Vec<_> = scan(&Scan {
        dir: dir.0.clone(),
        id: 1,
        collection: None,
    })
    .unwrap()
    .iter()
    .map(Item::name)
    .collect();
    assert_eq!(names, ["f1.PNG", "f2.mp4", "f3.HEIC", "f10.jpg", "ñ.avi"]);
}

#[test]
fn rename_preserves_extension_and_refuses_overwrite() {
    let dir = Scratch::new();
    let first = dir.path("primera.jpg");
    let other = dir.path("segunda.jpg");
    fs::write(&first, b"one").unwrap();
    fs::write(&other, b"two").unwrap();
    assert!(files::rename(&first, "segunda").is_err());
    let renamed = files::rename(&first, "Niño 02").unwrap();
    assert_eq!(renamed, dir.path("Niño 02.jpg"));
    assert_eq!(fs::read(renamed).unwrap(), b"one");
    assert_eq!(fs::read(other).unwrap(), b"two");
}

#[test]
fn export_crop_rotation_and_clipboard_preserve_pixels() {
    let _com = Apartment::init(COINIT_MULTITHREADED).unwrap();
    let dir = Scratch::new();
    let file = dir.path("prueba.png");
    let data: Vec<u8> = (1..=6).flat_map(|x| [x, 0, 0, 255]).collect();
    Edit {
        source: Source::Pixels(Size::new(3, 2), data.clone()),
        target: Target::Copy(file.clone()),
        turns: 1,
        crop: None,
        drawing: Default::default(),
    }
    .run()
    .unwrap();
    let pic = read(&file);
    assert_eq!(pic.size, Size::new(2, 3));
    let Content::Pixels(bytes) = pic.content else {
        panic!()
    };
    assert_eq!(
        bytes.iter().step_by(4).copied().collect::<Vec<_>>(),
        [4, 1, 5, 2, 6, 3]
    );
    let input = Item::file(file.clone());
    let result = Edit {
        source: Source::File(input.clone()),
        target: Target::Clipboard,
        turns: 3,
        crop: Some(rect(0., 0., 2. / 3., 1.)),
        drawing: Default::default(),
    }
    .run()
    .unwrap();
    let Output::Clipboard { png, dib } = result else {
        panic!()
    };
    let copied = image::memory(&png).unwrap();
    assert_eq!(copied.original, Size::new(2, 2));
    assert_eq!(dib.len(), 40 + 4 * 4);
    let Content::Pixels(bytes) = copied.content else {
        panic!()
    };
    assert_eq!(
        bytes.iter().step_by(4).copied().collect::<Vec<_>>(),
        [1, 2, 4, 5]
    );
    Edit {
        source: Source::File(input.clone()),
        target: Target::Replace(input),
        turns: 3,
        crop: None,
        drawing: Default::default(),
    }
    .run()
    .unwrap();
    let Content::Pixels(again) = read(&file).content else {
        panic!()
    };
    assert_eq!(again, data);
    assert_eq!(fs::read_dir(&dir.0).unwrap().count(), 1);
}

#[test]
fn saving_a_photo_copy_rejects_aliases_and_preserves_existing_files_on_failure() {
    let _com = Apartment::init(COINIT_MULTITHREADED).unwrap();
    let dir = Scratch::new();
    let file = dir.path("original.jpg");
    let original = include_bytes!("../assets/braies.jpg");
    fs::write(&file, original).unwrap();
    let link = dir.path("another name.jpg");
    fs::hard_link(&file, &link).unwrap();
    let save = |path| {
        Edit {
            source: Source::File(Item::file(file.clone())),
            target: Target::Copy(path),
            turns: 1,
            crop: None,
            drawing: Default::default(),
        }
        .run()
    };
    for path in [file.clone(), dir.path("ORIGINAL.JPG"), link.clone()] {
        assert!(save(path).is_err());
        assert_eq!(fs::read(&file).unwrap(), original);
        assert_eq!(fs::read(&link).unwrap(), original);
    }
    let other = dir.path("locked.png");
    fs::write(&other, b"existing").unwrap();
    use std::os::windows::fs::OpenOptionsExt;
    let locked = fs::OpenOptions::new()
        .read(true)
        .share_mode(1)
        .open(&other)
        .unwrap();
    assert!(save(other.clone()).is_err());
    drop(locked);
    assert_eq!(fs::read(&other).unwrap(), b"existing");
    assert_eq!(fs::read(&file).unwrap(), original);
    assert_eq!(fs::read_dir(&dir.0).unwrap().count(), 3);
}

#[test]
fn drawn_pixels_match_rotation_crop_and_transparency() {
    use crate::{
        geometry::pt,
        render::ink::{Drawing, Stroke, Tool},
    };
    let _com = Apartment::init(COINIT_MULTITHREADED).unwrap();
    let size = Size::new(120, 80);
    let drawing = Drawing {
        size,
        marks: vec![
            Stroke {
                tool: Tool::Pen,
                color: 0xff5100,
                width: 7.,
                points: vec![pt(30., 20.), pt(90., 20.)],
            }
            .into(),
            Stroke {
                tool: Tool::Marker,
                color: 0xffffff,
                width: 10.,
                points: vec![pt(50., 40.)],
            }
            .into(),
        ],
    };
    for (turns, x, y) in [(0, 60, 20), (1, 59, 60), (2, 59, 59), (3, 20, 59)] {
        let crop = rect(0.125, 0.125, 0.75, 0.75);
        let offset = image::Region::fraction(crop, size.turned(turns));
        let result = Edit {
            source: Source::Pixels(size, [5, 6, 9, 255].repeat(size.area() as usize)),
            target: Target::Clipboard,
            turns,
            crop: Some(crop),
            drawing: drawing.clone(),
        }
        .run()
        .unwrap();
        let Output::Clipboard { png, .. } = result else {
            panic!()
        };
        let image = image::memory(&png).unwrap();
        assert_eq!(image.size, offset.size);
        assert_eq!(
            pixel(&image, x - offset.x, y - offset.y),
            &[0, 81, 255, 255]
        );
        assert_eq!(pixel(&image, 2, 2), &[5, 6, 9, 255]);
    }
    let result = Edit {
        source: Source::Pixels(size, vec![0; size.area() as usize * 4]),
        target: Target::Clipboard,
        turns: 0,
        crop: None,
        drawing,
    }
    .run()
    .unwrap();
    let Output::Clipboard { png, .. } = result else {
        panic!()
    };
    let image = image::memory(&png).unwrap();
    assert_eq!(pixel(&image, 2, 2), &[0, 0, 0, 0]);
    assert_eq!(pixel(&image, 50, 40)[3].abs_diff(107), 0);
}

#[test]
fn replace_jpeg_and_detect_stale_source() {
    let _com = Apartment::init(COINIT_MULTITHREADED).unwrap();
    let dir = Scratch::new();
    let dest = dir.path("giro.jpg");
    fs::write(&dest, include_bytes!("../assets/braies.jpg")).unwrap();
    let item = Item::file(dest.clone());
    let before = read(&dest).original;
    let job = || Edit {
        source: Source::File(item.clone()),
        target: Target::Replace(item.clone()),
        turns: 1,
        crop: None,
        drawing: Default::default(),
    };
    job().run().unwrap();
    assert_eq!(read(&dest).original, before.turned(1));
    let encoded = fs::read(&dest).unwrap();
    assert!(job().run().is_err());
    assert_eq!(fs::read(dest).unwrap(), encoded);
    assert_eq!(fs::read_dir(&dir.0).unwrap().count(), 1);
}

#[test]
#[ignore = "Uses the interactive Windows recycle bin on one uniquely named temporary copy"]
fn recycle_and_restore_exact_file() {
    let _com = Apartment::init(COINIT_APARTMENTTHREADED).unwrap();
    let dir = Scratch::new();
    let dest = dir.path("restaurar.jpg");
    let original = include_bytes!("../assets/braies.jpg").to_vec();
    fs::write(&dest, &original).unwrap();
    let hwnd = message_sink();
    let recycled = files::recycle(hwnd, &dest).unwrap();
    assert!(!dest.exists());
    fs::write(&dest, b"another file").unwrap();
    assert!(recycled.restore(hwnd, &dest).is_err());
    assert_eq!(fs::read(&dest).unwrap(), b"another file");
    fs::remove_file(&dest).unwrap();
    recycled.restore(hwnd, &dest).unwrap();
    let deadline = Instant::now() + Duration::from_secs(3);
    while !dest.exists() && Instant::now() < deadline {
        window::messages();
        std::thread::sleep(Duration::from_millis(15));
    }
    assert_eq!(fs::read(&dest).unwrap(), original);
    window::close(hwnd);
}

#[test]
#[ignore = "Requires Windows Media Foundation and a desktop session"]
fn play_pause_seek_and_reject_corrupt_video() {
    let _com = Apartment::init(COINIT_APARTMENTTHREADED).unwrap();
    let hwnd = message_sink();
    let canvas = Canvas::with_device(hwnd, 1., crate::render::hardware().unwrap()).unwrap();
    let wake = Wake::new(hwnd);
    let advance = |player: &mut Player, ms| {
        let limit = Instant::now() + Duration::from_millis(ms);
        while Instant::now() < limit {
            window::messages();
            player.update(&canvas, Instant::now()).unwrap();
            std::thread::sleep(Duration::from_millis(10));
        }
    };
    let settle_seek = |player: &mut Player| {
        let limit = Instant::now() + Duration::from_secs(4);
        while player.deadline().is_some() {
            assert!(Instant::now() < limit, "paused seek did not settle");
            advance(player, 10);
        }
    };
    let open = |name| {
        Player::open(
            &fixture(name),
            &canvas,
            wake,
            Audio {
                volume: 0,
                muted: true,
            },
            false,
        )
        .unwrap()
    };
    for (name, size, audio) in [
        ("02_video.mp4", Size::new(1280, 720), true),
        ("04_vertical.mp4", Size::new(720, 1280), true),
        ("05_video.wmv", Size::new(960, 540), false),
    ] {
        let mut player = open(name);
        let deadline = Instant::now() + Duration::from_secs(6);
        while player.frame().is_none() || player.position() < 0.08 {
            assert!(Instant::now() < deadline, "no frame for {name}");
            window::messages();
            player.update(&canvas, Instant::now()).unwrap();
            std::thread::sleep(Duration::from_millis(8));
        }
        assert_eq!(player.size(), Some(size));
        assert_eq!(player.has_audio(), audio);
        assert!(player.playing());
        player.toggle().unwrap();
        assert!(!player.playing());
        let before = canvas.read(player.frame().unwrap()).unwrap().1;
        let duration = player.duration();
        let target = duration * 0.55;
        for i in 1..=24 {
            player.seek(target * i as f64 / 24.).unwrap();
            advance(&mut player, 10);
        }
        settle_seek(&mut player);
        let after = canvas.read(player.frame().unwrap()).unwrap().1;
        assert!(before != after, "paused seek did not update {name}");
        assert!((player.position() - target).abs() < 0.35);
        assert!(!player.playing());

        // A paused scrub to 100% should show the last frame. Starting a
        // trimmed preview immediately afterwards must honor its in-point.
        player.seek(duration).unwrap();
        settle_seek(&mut player);
        assert!(player.ended && !player.playing());
        assert_eq!(player.position(), duration);
        assert!(canvas.read(player.frame().unwrap()).unwrap().1 != after);
        player.seek(target).unwrap();
        player.toggle().unwrap();
        advance(&mut player, 450);
        assert!(player.playing() && player.position() > target);

        // At natural EOF the engine may still have its play flag set.
        // Seek back and check the clock remains stopped until a single Play.
        player.seek(duration - 0.2).unwrap();
        let limit = Instant::now() + Duration::from_secs(3);
        while !player.ended {
            assert!(Instant::now() < limit, "no end event for {name}");
            advance(&mut player, 20);
        }
        player.seek(target).unwrap();
        settle_seek(&mut player);
        advance(&mut player, 350);
        assert!(!player.playing() && !player.ended);
        assert!((player.position() - target).abs() < 0.15);
        player.toggle().unwrap();
        assert!(player.playing());
    }
    let mut broken = open("06_corrupto.mp4");
    let deadline = Instant::now() + Duration::from_secs(6);
    while broken.update(&canvas, Instant::now()).is_ok() {
        assert!(Instant::now() < deadline);
        window::messages();
        std::thread::sleep(Duration::from_millis(15));
    }
    drop(broken);
    drop(canvas);
    window::close(hwnd);
}
