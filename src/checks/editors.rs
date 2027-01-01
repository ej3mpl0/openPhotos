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

// Exercise the actual export worker and both clipboard formats without
// replacing another application's data on the user's Windows clipboard.
fn receive_copy(app: &mut App, busy: bool) {
    let deadline = Instant::now() + Duration::from_secs(10);
    let mut received = false;
    while !received {
        assert!(Instant::now() < deadline, "No clipboard image");
        app.finish_edit(|_, png, dib| {
            received = true;
            let image = image::memory(png).unwrap();
            assert_eq!(image.size, Size::new(600, 800));
            assert_eq!(pixel(&image, 300, 400), [0x5d, 0x5d, 0xff, 0xff]);
            assert_eq!(pixel(&image, 100, 400), [255; 4]);
            assert_eq!(dib[4..8], 600i32.to_le_bytes());
            assert_eq!(dib[8..12], (-800i32).to_le_bytes());
            let Content::Pixels(pixels) = image.content else {
                panic!()
            };
            assert!(dib[40..] == pixels, "PNG and DIB pixels differ");
            if busy {
                Err(windows::Win32::Foundation::E_ACCESSDENIED.into())
            } else {
                Ok(())
            }
        });
        std::thread::sleep(Duration::from_millis(5));
    }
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
    click(&mut app, &c, Action::Copy);
    assert!(!app.saving());
    receive_copy(&mut app, false);
    assert!(app.photo.as_ref().unwrap().can_undo());
    app.event(&c, Event::Close);
    shortcut(&mut app, &c, b'C', false);
    assert!(app.saving());
    receive_copy(&mut app, true);
    assert!(!app.exiting && !app.saving());
    assert!(app.photo.as_ref().unwrap().can_undo());
    paint(&mut app, &c);
    // Both ways out offer saving and copying. Cancelling or failing must
    // preserve the same edit, including its undo history.
    click(&mut app, &c, Action::CancelEdit);
    assert!(app.leaving_photo());
    for action in [
        Action::Export,
        Action::Copy,
        Action::Confirm,
        Action::Dismiss,
    ] {
        let b = app.frame.target(action).unwrap();
        assert_eq!(app.frame.at(b.center()).unwrap().action, action);
    }
    key(&mut app, &c, 27);
    assert!(app.popup.is_none() && app.photo.as_ref().unwrap().can_undo());
    app.event(&c, Event::Close);
    assert!(app.leaving_photo() && !app.exiting);
    app.export_image(&c, Target::Copy(source.clone()));
    assert!(app.popup.is_none() && !app.exiting);
    app.event(&c, Event::Close);
    app.export_image(&c, Target::Copy(dir.path("missing/subfolder.png")));
    assert!(matches!(
        app.popup,
        Some(Popup::SavingPhoto { close: true, .. })
    ));
    wait_for(&mut app, &c, |a| !a.saving());
    assert!(!app.exiting && app.photo.as_ref().unwrap().can_undo());
    assert_eq!(fs::read(&source).unwrap(), original);
    assert_eq!(fs::read_dir(&dir.0).unwrap().count(), 1);
    click(&mut app, &c, Action::CancelEdit);
    app.export_image(&c, Target::Copy(output.clone()));
    assert!(matches!(
        app.popup,
        Some(Popup::SavingPhoto {
            close: false,
            clipboard: false
        })
    ));
    wait_for(&mut app, &c, |a| {
        !a.in_editor() && a.current_size().is_some()
    });
    assert_eq!(app.catalog.current().unwrap().path, output);
    assert_eq!(fs::read(&source).unwrap(), original);
    let pic = read(&output);
    assert_eq!(pic.size, Size::new(600, 800));
    assert_eq!(pixel(&pic, 300, 400), [0x5d, 0x5d, 0xff, 0xff]);
    assert_eq!(pixel(&pic, 100, 400), [255; 4]);
    shortcut(&mut app, &c, b'E', false);
    mark(&mut app, &c, &[(0.65, 0.6), (0.8, 0.7)]);
    click(&mut app, &c, Action::CancelEdit);
    click(&mut app, &c, Action::Copy);
    assert!(app.in_editor() && app.saving());
    receive_copy(&mut app, false);
    assert!(!app.in_editor() && !app.exiting);
    assert_eq!(app.catalog.current().unwrap().path, output);
    // Closing a window may finish only once the copy is safely on disk.
    shortcut(&mut app, &c, b'E', false);
    click(&mut app, &c, Action::Turn);
    app.event(&c, Event::Close);
    let last = dir.path("last.png");
    app.export_image(&c, Target::Copy(last.clone()));
    assert!(!app.exiting && app.saving());
    wait_for(&mut app, &c, |a| a.exiting);
    assert_eq!(read(&last).size, Size::new(800, 600));
    assert_eq!(fs::read(&source).unwrap(), original);
    drop(app);
    drop(c);
    window::close(hwnd);
}

#[test]
#[ignore = "Requires tools/test-media.ps1, a Windows desktop and Direct3D"]
fn video_keeps_up_inside_the_move_loop_without_outer_ticks() {
    use crate::{Acceleration, Host, LIVE};
    use windows::Win32::UI::WindowsAndMessaging::{
        SendMessageW, WM_ENTERSIZEMOVE, WM_EXITSIZEMOVE,
    };
    let _com = Apartment::init(COINIT_APARTMENTTHREADED).unwrap();
    let hwnd = window::create().unwrap();
    let c = canvas(hwnd);
    let mut app = viewer(hwnd);
    app.open(fixture("02_video.mp4"));
    wait_for(&mut app, &c, |a| {
        a.can_trim() && a.video.as_ref().unwrap().playing()
    });
    LIVE.set(Some(Host {
        app,
        canvas: Some(c),
        acceleration: Acceleration::Ready,
    }));
    // Only the window procedure runs here. Holding the title bar still
    // generates no WM_SIZE events and the main application tick is blocked.
    unsafe {
        SendMessageW(hwnd, WM_ENTERSIZEMOVE, None, None);
    }
    let mut previous = None;
    for _ in 0..3 {
        let until = Instant::now() + Duration::from_millis(230);
        while Instant::now() < until {
            window::messages();
            std::thread::sleep(Duration::from_millis(3));
        }
        let frame = LIVE.with_borrow(|live| {
            let host = live.as_ref().unwrap();
            let v = host.app.video.as_ref().unwrap();
            assert!(v.playing());
            host.canvas
                .as_ref()
                .unwrap()
                .read(v.frame().unwrap())
                .unwrap()
                .1
        });
        assert!(
            previous.as_ref() != Some(&frame),
            "image froze during a drag"
        );
        previous = Some(frame);
    }
    unsafe {
        SendMessageW(hwnd, WM_EXITSIZEMOVE, None, None);
    }
    drop(LIVE.take());
    window::close(hwnd);
}

#[test]
#[ignore = "Requires tools/test-media.ps1, a Windows desktop and Direct3D"]
fn video_refits_after_fullscreen_zoom_resize_and_minimize() {
    let _com = Apartment::init(COINIT_APARTMENTTHREADED).unwrap();
    let hwnd = message_sink();
    let mut c = canvas(hwnd);
    let mut app = viewer(hwnd);
    app.prefs.strip = false;
    app.open(fixture("10_long.mp4"));
    wait_for(&mut app, &c, App::can_trim);
    click(&mut app, &c, Action::Play);
    let fitted = |app: &App, c: &Canvas| {
        let area = app.frame.layout.image;
        let size = app.current_size().unwrap();
        let expected = area.fit(size.turned(app.view.turns));
        let (actual, _) = app.placement(area, size, c.dpi);
        assert!(
            (actual.w - expected.w).abs() < 0.01,
            "{actual:?} / {expected:?}"
        );
        assert!((actual.h - expected.h).abs() < 0.01);
        assert!((actual.cx() - area.cx()).abs() * c.dpi <= 0.51);
        assert!((actual.cy() - area.cy()).abs() * c.dpi <= 0.51);
        assert!(app.view.zoom.is_none());
    };
    assert_eq!(app.current_size(), Some(Size::new(320, 180)));
    click(&mut app, &c, Action::Fullscreen);
    assert!(app.fullscreen);
    fitted(&app, &c);
    let center = c.area().center();
    app.event(&c, Event::Scroll(center, 1., true));
    app.update(&c, Instant::now() + Duration::from_millis(200));
    assert!((app.view.zoom.unwrap() - 900. / 320. * 1.22).abs() < 0.01);
    app.event(&c, Event::Down(center));
    app.event(&c, Event::Up(crate::geometry::pt(375., 290.)));
    assert!(app.view.pan.x.abs() > 0.01);
    // Esc can arrive before the wheel animation has finished.
    app.event(&c, Event::Scroll(center, 1., true));
    key(&mut app, &c, 27);
    app.update(&c, Instant::now() + Duration::from_millis(200));
    paint(&mut app, &c);
    assert!(!app.fullscreen);
    fitted(&app, &c);

    key(&mut app, &c, b'1');
    let (actual, _) = app.placement(app.frame.layout.image, app.current_size().unwrap(), c.dpi);
    assert_eq!(actual.w, 320.);
    key(&mut app, &c, 122); // F11
    paint(&mut app, &c);
    fitted(&app, &c);
    key(&mut app, &c, b'R');
    key(&mut app, &c, 38); // Up to zoom
    app.minimized(&c, true);
    app.minimized(&c, false);
    app.update(&c, Instant::now() + Duration::from_millis(200));
    paint(&mut app, &c);
    assert!(app.fullscreen && app.view.turns == 1);
    fitted(&app, &c);
    app.event(&c, Event::Move(center));
    paint(&mut app, &c);
    click(&mut app, &c, Action::Fullscreen);
    key(&mut app, &c, 38);
    app.update(&c, Instant::now() + Duration::from_millis(200));
    app.resized(&c); // A move with no size change keeps an intentional zoom.
    assert!(app.view.zoom.is_some());
    c.resize(Size::new(780, 510), 1.25).unwrap();
    app.resized(&c);
    paint(&mut app, &c);
    fitted(&app, &c);
    assert!(!app.video.as_ref().unwrap().playing());
    drop(app);
    drop(c);
    window::close(hwnd);
}

#[test]
#[ignore = "Requires tools/test-media.ps1, a Windows desktop and Direct3D"]
fn fullscreen_video_only_shows_floating_controls_on_input() {
    let _com = Apartment::init(COINIT_APARTMENTTHREADED).unwrap();
    let hwnd = message_sink();
    let mut c = canvas(hwnd);
    let mut app = viewer(hwnd);
    app.open(fixture("10_long.mp4"));
    wait_for(&mut app, &c, App::can_trim);
    click(&mut app, &c, Action::Play);
    click(&mut app, &c, Action::Info);
    let idle = |app: &mut App, c: &Canvas| {
        app.update(c, Instant::now() + Duration::from_secs(3));
        paint(app, c);
    };
    let clean = |app: &App, c: &Canvas| {
        let l = app.frame.layout;
        assert!(app.fullscreen && !app.controls);
        assert_eq!(l.image, c.area());
        assert_eq!((l.top.h, l.footer.h, l.strip.h, l.side.w), (0., 0., 0., 0.));
        assert!(app.frame.hits.is_empty());
        assert!(!app.show_tip && app.toast.is_none());
    };
    click(&mut app, &c, Action::Fullscreen);
    clean(&app, &c);
    app.event(&c, Event::Move(app.mouse)); // stationary pointer after changing window style
    paint(&mut app, &c);
    clean(&app, &c);
    for (w, h, dpi) in [(900, 600, 1.), (2560, 1440, 1.), (800, 600, 1.5)] {
        c.resize(Size::new(w, h), dpi).unwrap();
        app.resized(&c);
        let p = c.area().center();
        app.event(&c, Event::Move(p));
        paint(&mut app, &c);
        let l = app.frame.layout;
        let bar = l.footer;
        assert!(bar.x > 0. && bar.bottom() < l.screen.h && bar.h > 0.);
        assert!((bar.cx() - l.screen.cx()).abs() < 1.);
        assert_eq!(l.image, c.area());
        assert_eq!((l.top.h, l.strip.h, l.side.w), (0., 0., 0.));
        for a in [
            Action::Seek,
            Action::Mute,
            Action::Skip(-10),
            Action::Play,
            Action::Skip(10),
            Action::Speed,
            Action::Fullscreen,
        ] {
            assert!(app.frame.target(a).is_some(), "{a:?}");
        }
        if bar.w >= 700. {
            let volume = app.frame.target(Action::Volume).unwrap();
            let halfway = volume.center();
            app.event(&c, Event::Down(halfway));
            app.event(&c, Event::Up(halfway));
            assert_eq!(app.prefs.audio.volume, 50);
            assert!(app.frame.target(Action::Loop).is_some());
        }
        for (i, hit) in app.frame.hits.iter().enumerate() {
            let r = hit.rect;
            assert!(bar.contains(r.center()), "{:?} outside {bar:?}", hit.action);
            assert!(r.x >= bar.x && r.right() <= bar.right());
            for other in &app.frame.hits[..i] {
                let overlap = r.intersect(other.rect);
                assert!(
                    overlap.w == 0. || overlap.h == 0.,
                    "{:?} overlaps {:?}",
                    hit.action,
                    other.action
                );
            }
        }
        idle(&mut app, &c);
        clean(&app, &c);
    }
    key(&mut app, &c, 9); // Tab also reveals the controls for keyboard navigation.
    idle(&mut app, &c);
    assert!(app.focus.is_some() && app.controls);
    click(&mut app, &c, Action::Speed);
    idle(&mut app, &c);
    assert!(app.popup == Some(Popup::Speed));
    let menu = app.frame.popup.unwrap();
    assert!(menu.right() <= app.frame.layout.footer.right());
    click(&mut app, &c, Action::Rate(100));
    let seek = app.frame.target(Action::Seek).unwrap();
    app.event(&c, Event::Down(seek.center()));
    app.event(&c, Event::Move(c.area().center()));
    app.event(&c, Event::Leave);
    idle(&mut app, &c);
    assert_eq!(app.mouse, c.area().center());
    assert_eq!(app.frame.target(Action::Seek), Some(seek));
    app.event(&c, Event::Up(c.area().center()));
    idle(&mut app, &c);
    clean(&app, &c);
    key(&mut app, &c, 27);
    paint(&mut app, &c);
    assert!(!app.fullscreen && app.controls && app.frame.layout.top.h > 0.);
    assert!(app.frame.layout.side.w > 0.);
    drop(app);
    drop(c);
    window::close(hwnd);
}

#[test]
#[ignore = "Requires tools/test-media.ps1, a Windows desktop and Direct3D"]
fn minimize_respects_manual_pause_background_playback_and_trim() {
    let _com = Apartment::init(COINIT_APARTMENTTHREADED).unwrap();
    let hwnd = message_sink();
    let c = canvas(hwnd);
    let mut app = viewer(hwnd);
    paint(&mut app, &c);
    click(&mut app, &c, Action::Settings);
    assert!(app.prefs.pause_on_minimize);
    click(&mut app, &c, Action::PauseOnMinimize);
    assert!(!app.prefs.pause_on_minimize);
    click(&mut app, &c, Action::Dismiss);
    app.open(fixture("02_video.mp4"));
    wait_for(&mut app, &c, |a| {
        a.can_trim() && a.video.as_ref().unwrap().playing()
    });
    let player = |a: &App| a.video.as_ref().unwrap().playing();
    let time = |a: &App| a.video.as_ref().unwrap().position();
    let at = time(&app);
    app.minimized(&c, true);
    wait_for(&mut app, &c, |a| time(a) > at + 0.3);
    app.minimized(&c, false);
    assert!(player(&app));
    app.prefs.pause_on_minimize = true;
    app.minimized(&c, true);
    wait_for(&mut app, &c, |a| !player(a));
    app.video.as_ref().unwrap().set_speed(1.5).unwrap();
    app.minimized(&c, false);
    wait_for(&mut app, &c, player);
    assert_eq!(app.video.as_ref().unwrap().speed(), 1.5);
    click(&mut app, &c, Action::Play);
    app.minimized(&c, true);
    app.update(&c, Instant::now());
    app.minimized(&c, false);
    assert!(!player(&app));
    app.prefs.pause_on_minimize = false;
    paint(&mut app, &c);
    click(&mut app, &c, Action::Trim);
    click(&mut app, &c, Action::KeepAudio);
    click(&mut app, &c, Action::Play);
    wait_for(&mut app, &c, player);
    app.minimized(&c, true);
    wait_for(&mut app, &c, |a| !player(a));
    app.minimized(&c, false);
    wait_for(&mut app, &c, player);
    assert!(!app.trim.as_ref().unwrap().audio && app.prefs.audio.muted);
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
    assert!(matches!(app.popup, Some(Popup::SavingClip)));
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
