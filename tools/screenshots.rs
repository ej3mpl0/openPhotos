//! Render the real UI into Direct2D buffers for the Store. This runs as a
//! Rust test. The notification sink is a message-only control, never a
//! top-level application window. No desktop capture, Present or user input.
use super::*;
use crate::{
    app::{App, Popup},
    preferences::Preferences,
    render::Bitmap,
    ui,
    window::{Event, Keys},
};
use windows::{Win32::UI::WindowsAndMessaging::IsWindowVisible, core::Interface};

fn paint(app: &mut App, canvas: &Canvas) {
    app.dirty = false;
    unsafe {
        canvas.ctx.BeginDraw();
        canvas.fill(canvas.area(), ui::BG);
        app.frame = ui::paint(canvas, app);
        canvas.ctx.EndDraw(None, None).unwrap();
    }
    app.depot
        .request_thumbs(std::mem::take(&mut app.frame.thumbs));
}

fn settle(app: &mut App, canvas: &Canvas, ms: u64) {
    let end = Instant::now() + Duration::from_millis(ms);
    while Instant::now() < end {
        window::messages();
        app.update(canvas, Instant::now());
        if app.needs_player() {
            app.start_player(canvas);
        }
        if app.dirty {
            paint(app, canvas);
        }
        assert!(app.error.is_none(), "Media error {:?}", app.error);
        std::thread::sleep(Duration::from_millis(12));
    }
    assert!(!app.scanning);
}

fn key(app: &mut App, canvas: &Canvas, key: u8) {
    app.event(canvas, Event::Key(key.into(), Keys::default()));
}

#[test]
#[ignore = "Use tools/screenshots.ps1 to supply a local media selection"]
fn render_store_screens() {
    let output = PathBuf::from(std::env::var_os("OPENPHOTOS_SHOTS").unwrap());
    assert_eq!(
        std::env::var_os("OPENPHOTOS_HOME").map(PathBuf::from),
        Some(output.join("profile"))
    );
    let files: Vec<_> = fs::read_to_string(output.join("files.txt"))
        .unwrap()
        .lines()
        .map(PathBuf::from)
        .collect();
    assert!(files.len() >= 4 && files.iter().all(|f| f.is_file()));
    let _com = Apartment::init(COINIT_APARTMENTTHREADED).unwrap();
    let hwnd = message_sink();
    let mut canvas = Canvas::with_device(hwnd, 1.5, crate::render::hardware().unwrap()).unwrap();
    canvas.resize(Size::new(1920, 1080), 1.5).unwrap();
    let mut prefs = Preferences::default();
    prefs.audio.muted = true;
    prefs.history = false;
    prefs.stars.extend(files.iter().take(3).cloned());
    let mut app = App::new(hwnd, prefs);
    let save = |app: &mut App, name: &str| {
        assert!(!unsafe { IsWindowVisible(hwnd).as_bool() });
        app.toast = None;
        paint(app, &canvas);
        let target: Bitmap = unsafe { canvas.ctx.GetTarget().unwrap().cast().unwrap() };
        let (size, bytes) = canvas.read(&target).unwrap();
        assert_eq!(size, Size::new(1920, 1080));
        Edit {
            source: Source::Pixels(size, bytes),
            target: Target::Copy(output.join(format!("{name}.png"))),
            turns: 0,
            crop: None,
        }
        .run()
        .unwrap();
    };

    app.artwork = ui::artwork(&canvas);
    assert!(app.artwork.is_some());
    save(&mut app, "06-home");
    app.popup = Some(Popup::Settings);
    save(&mut app, "07-settings");
    app.popup = Some(Popup::Help);
    save(&mut app, "08-shortcuts");
    app.popup = None;
    app.open(&canvas, files[0].clone());
    settle(&mut app, &canvas, 1450);
    assert!(app.current_size().is_some());
    save(&mut app, "01-viewer");
    key(&mut app, &canvas, b'G');
    settle(&mut app, &canvas, 1400);
    save(&mut app, "02-gallery");
    app.open(&canvas, files[1].clone());
    settle(&mut app, &canvas, 950);
    key(&mut app, &canvas, b'C');
    settle(&mut app, &canvas, 1100);
    assert!(app.compare.is_some());
    save(&mut app, "03-compare");
    app.open(&canvas, files[2].clone());
    settle(&mut app, &canvas, 900);
    key(&mut app, &canvas, b'X');
    key(&mut app, &canvas, b'5');
    settle(&mut app, &canvas, 220);
    assert!(app.crop.is_some());
    save(&mut app, "04-crop");
    app.open(&canvas, files[3].clone());
    settle(&mut app, &canvas, 1600);
    let player = app.video.as_mut().unwrap();
    assert!(player.frame().is_some());
    if player.playing() {
        player.toggle().unwrap();
    }
    player.seek(player.duration() * 0.59).unwrap();
    settle(&mut app, &canvas, 720);
    save(&mut app, "05-video");
    app.shutdown();
    drop(app);
    drop(canvas);
    window::close(hwnd);
}
