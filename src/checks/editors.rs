//! Exercise the real GPU, pointer and keyboard paths and asynchronous save.
//! Only the native file chooser is skipped. All outputs live in Scratch.
use super::{
    screenshots::{click, key, mark, paint},
    *,
};
use crate::{
    app::{App, Popup},
    media::trim::{Edge, SAMPLES},
    preferences::Preferences,
    ui::Action,
    window::{Event, Keys},
};
use windows::Win32::Foundation::HWND;

fn canvas(hwnd: HWND) -> Canvas {
    let mut c = Canvas::with_device(hwnd, 1., crate::render::hardware().unwrap()).unwrap();
    c.resize(Size::new(900, 600), 1.).unwrap();
    c
}

fn viewer(hwnd: HWND) -> App {
    let mut prefs = Preferences::default();
    prefs.history = false;
    prefs.audio.muted = true;
    App::new(hwnd, prefs)
}

fn wait_for(app: &mut App, c: &Canvas, ready: impl Fn(&App) -> bool) {
    let deadline = Instant::now() + Duration::from_secs(20);
    while Instant::now() < deadline {
        window::messages();
        app.update(c, Instant::now());
        if app.needs_player() {
            app.start_player(c);
        }
        if app.dirty {
            paint(app, c);
        }
        assert!(app.error.is_none(), "Media error {:?}", app.error);
        if !app.scanning && ready(app) {
            return;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    panic!(
        "Timed out on {} at {:?}, toast {:?}",
        app.label(),
        app.video.as_ref().map(Player::position),
        app.toast
    );
}

fn shortcut(app: &mut App, c: &Canvas, k: u8, shift: bool) {
    app.event(
        c,
        Event::Key(
            k.into(),
            Keys {
                ctrl: !shift,
                shift,
                repeat: false,
            },
        ),
    );
    paint(app, c);
}

#[test]
#[ignore = "Requires Direct3D and a desktop session"]
fn photo_editor_recovers_and_saves_at_original_resolution() {
    let _com = Apartment::init(COINIT_APARTMENTTHREADED).unwrap();
    let dir = Scratch::new();
    let source = dir.path("original.png");
    let output = dir.path("dibujo.png");
    let size = Size::new(1600, 1000);
    Edit {
        source: Source::Pixels(size, vec![255; size.area() as usize * 4]),
        target: Target::Copy(source.clone()),
        turns: 0,
        crop: None,
        drawing: Default::default(),
    }
    .run()
    .unwrap();
    let original = fs::read(&source).unwrap();
    let hwnd = message_sink();
    let c = canvas(hwnd);
    let mut app = viewer(hwnd);
    app.open(source.clone());
    wait_for(&mut app, &c, App::can_crop);
    shortcut(&mut app, &c, b'E', false);
    mark(&mut app, &c, &[(0.20, 0.5), (0.50, 0.5), (0.85, 0.5)]);
    shortcut(&mut app, &c, b'Z', false);
    assert!(app.photo.as_ref().unwrap().state.drawing.marks.is_empty());
    shortcut(&mut app, &c, b'Y', false);
    click(&mut app, &c, Action::Crop);
    mark(&mut app, &c, &[(0.25, 0.20), (0.75, 0.80)]);
    click(&mut app, &c, Action::Turn);
    click(&mut app, &c, Action::Draw);
    app.device_lost();
    drop(c);
    let c = canvas(hwnd);
    app.restore();
    wait_for(&mut app, &c, |a| a.current_size() == Some(size));
    let editor = app.photo.as_ref().unwrap();
    assert_eq!(editor.state.drawing.marks.len(), 1);
    assert_eq!(
        editor.view_size().turned(app.view.turns),
        Size::new(600, 800)
    );
    assert!(editor.can_undo());
    app.export_image(&c, Target::Copy(source.clone()));
    assert!(app.popup.is_none());
    app.export_image(&c, Target::Copy(output.clone()));
    assert!(matches!(app.popup, Some(Popup::Saving)));
    wait_for(&mut app, &c, |a| {
        !a.in_editor() && a.current_size().is_some()
    });
    assert_eq!(app.catalog.current().unwrap().path, output);
    assert_eq!(fs::read(&source).unwrap(), original);
    let pic = read(&output);
    assert_eq!(pic.size, Size::new(600, 800));
    assert_eq!(pixel(&pic, 300, 400), [0x5d, 0x5d, 0xff, 0xff]);
    assert_eq!(pixel(&pic, 100, 400), [255; 4]);
    drop(app);
    drop(c);
    window::close(hwnd);
}

#[test]
#[ignore = "Requires tools/test-media.ps1, Direct3D and Windows media codecs"]
fn video_editor_previews_recovers_and_opens_paused_copy() {
    let _com = Apartment::init(COINIT_APARTMENTTHREADED).unwrap();
    let dir = Scratch::new();
    let source = dir.path("original.mp4");
    let output = dir.path("corte.mp4");
    let original = fs::read(fixture("02_video.mp4")).unwrap();
    fs::write(&source, &original).unwrap();
    let hwnd = message_sink();
    let c = canvas(hwnd);
    let mut app = viewer(hwnd);
    app.open(source.clone());
    wait_for(&mut app, &c, |a| {
        a.can_trim() && a.video.as_ref().is_some_and(Player::playing)
    });
    // Win32 sends Double instead of Down on the second click.
    let p = app.frame.layout.image.center();
    app.event(&c, Event::Down(p));
    app.event(&c, Event::Up(p));
    assert!(!app.video.as_ref().unwrap().playing());
    app.event(&c, Event::Double(p));
    app.event(&c, Event::Up(p));
    assert!(!app.fullscreen);
    wait_for(&mut app, &c, |a| {
        a.video.as_ref().is_some_and(Player::playing)
    });
    click(&mut app, &c, Action::Play);
    click(&mut app, &c, Action::Speed);
    key(&mut app, &c, 40); // Down from 1× to 1.25×
    key(&mut app, &c, 13);
    assert_eq!(app.video.as_ref().unwrap().speed(), 1.25);
    shortcut(&mut app, &c, b'V', true);
    assert_eq!(app.video.as_ref().unwrap().speed(), 1.);
    for _ in 0..3 {
        click(&mut app, &c, Action::Trim);
        click(&mut app, &c, Action::CancelEdit);
    }
    shortcut(&mut app, &c, b'E', false);
    click(&mut app, &c, Action::KeepAudio);
    app.video.as_mut().unwrap().seek(0.7).unwrap();
    key(&mut app, &c, b'I');
    app.video.as_mut().unwrap().seek(1.8).unwrap();
    key(&mut app, &c, b'O');
    click(&mut app, &c, Action::Nudge(Edge::End, 1));
    let selection = app.trim.as_ref().unwrap().range;
    assert!((selection.length() - 1.2).abs() < 0.001);
    click(&mut app, &c, Action::Play);
    wait_for(&mut app, &c, |a| {
        a.video
            .as_ref()
            .is_some_and(|v| v.playing() && v.position() < 1.6)
    });
    wait_for(&mut app, &c, |a| {
        a.video
            .as_ref()
            .is_some_and(|v| !v.playing() && (v.position() - 1.9).abs() < 0.07)
    });
    app.device_lost();
    drop(c);
    let c = canvas(hwnd);
    app.restore();
    wait_for(&mut app, &c, |a| {
        a.trim.as_ref().is_some_and(|t| t.frames.len() == SAMPLES)
            && a.video
                .as_ref()
                .is_some_and(|v| !v.playing() && (v.position() - 1.9).abs() < 0.07)
    });
    assert_eq!(app.trim.as_ref().unwrap().range, selection);
    assert!(!app.trim.as_ref().unwrap().audio);
    app.export_clip(source.clone());
    assert!(app.popup.is_none());
    app.export_clip(output.clone());
    assert!(matches!(app.popup, Some(Popup::Saving)));
    wait_for(&mut app, &c, |a| {
        a.can_trim() && a.video.as_ref().is_some_and(|v| !v.playing())
    });
    assert_eq!(app.catalog.current().unwrap().path, output);
    assert_eq!(fs::read(&source).unwrap(), original);
    let video = app.video.as_ref().unwrap();
    assert!((video.duration() - 1.2).abs() < 0.12);
    assert!(!video.has_audio());
    // Media Foundation can release the last reader asynchronously. The user
    // must be able to move the original while the saved clip is still open.
    let renamed = dir.path("original moved.mp4");
    let start = Instant::now();
    loop {
        match fs::rename(&source, &renamed) {
            Ok(()) => break,
            Err(e) if e.raw_os_error() == Some(32) && start.elapsed() < Duration::from_secs(3) => {
                window::messages();
                std::thread::sleep(Duration::from_millis(20));
            }
            Err(e) => panic!("Could not move original after export: {e:?}"),
        }
    }
    assert_eq!(fs::read(&renamed).unwrap(), original);
    drop(app);
    drop(c);
    window::close(hwnd);
}
