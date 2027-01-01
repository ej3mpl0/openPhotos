//! Render the real UI into Direct2D buffers for the Store. This runs as a
//! Rust test. The notification sink is a message-only control, never a
//! top-level application window. No desktop capture, Present or user input.
use super::*;
use crate::{
    app::{App, Popup},
    geometry::pt,
    preferences::Preferences,
    render::{Bitmap, ink::Tool},
    ui::{self, Action},
    window::{Event, Keys},
};
use windows::{Win32::UI::WindowsAndMessaging::IsWindowVisible, core::Interface};

pub(super) fn paint(app: &mut App, canvas: &Canvas) {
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

pub(super) fn key(app: &mut App, canvas: &Canvas, key: u8) {
    app.event(canvas, Event::Key(key.into(), Keys::default()));
}

pub(super) fn click(app: &mut App, canvas: &Canvas, action: Action) {
    let b = app
        .frame
        .target(action)
        .unwrap_or_else(|| panic!("Missing {action:?}"));
    let p = b.center();
    assert_eq!(app.frame.at(p).unwrap().action, action);
    app.event(canvas, Event::Down(p));
    app.event(canvas, Event::Up(p));
    paint(app, canvas);
}

pub(super) fn mark(app: &mut App, canvas: &Canvas, points: &[(f32, f32)]) {
    let (image, _) = app.placement(
        app.frame.layout.image,
        app.current_size().unwrap(),
        canvas.dpi,
    );
    let to_screen = |(x, y): (f32, f32)| pt(image.x + x * image.w, image.y + y * image.h);
    app.event(canvas, Event::Down(to_screen(points[0])));
    for &p in points {
        app.event(canvas, Event::Move(to_screen(p)));
    }
    app.event(canvas, Event::Up(to_screen(*points.last().unwrap())));
    paint(app, canvas);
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
    let render = |app: &mut App, canvas: &Canvas, name: &str| {
        assert!(!unsafe { IsWindowVisible(hwnd).as_bool() });
        app.toast = None;
        paint(app, canvas);
        let target: Bitmap = unsafe { canvas.ctx.GetTarget().unwrap().cast().unwrap() };
        let (size, bytes) = canvas.read(&target).unwrap();
        if name.starts_with("layouts/heart-") {
            let b = app.frame.target(Action::Star).unwrap();
            assert_eq!((b.w, b.h), (34., 34.));
            let pixel = |dx: f32, dy: f32| {
                let i = ((b.cy() + dy) as usize * size.w as usize + (b.cx() + dx) as usize) * 4;
                &bytes[i..i + 4]
            };
            // Inside the click target but outside the glyph, the title
            // bar must stay visible even when hovered, held or selected.
            let bar = pixel(0., -21.);
            for (dx, dy) in [(-13., 0.), (13., 0.), (0., -13.), (0., 13.)] {
                assert_eq!(pixel(dx, dy), bar, "{name}");
            }
            assert_eq!(pixel(0., 0.) != bar, app.prefs.stars.contains(&files[0]));
        }
        if !name.starts_with("layouts/") {
            assert_eq!(size, Size::new(1920, 1080));
        }
        Edit {
            source: Source::Pixels(size, bytes),
            target: Target::Copy(output.join(format!("{name}.png"))),
            turns: 0,
            crop: None,
            drawing: Default::default(),
        }
        .run()
        .unwrap();
    };

    let check_layouts = output.join("layouts").is_dir();
    let save = |app: &mut App, canvas: &mut Canvas, name: &str| {
        render(app, canvas, name);
        if !check_layouts
            || (app.mode != crate::app::Mode::View && app.popup != Some(Popup::Settings))
        {
            return;
        }
        // Render both sides of the toolbar breakpoints. A button can be on
        // screen yet unreachable if another hit target is painted on top.
        for (w, h, dpi) in [
            (550, 385, 1.),
            (679, 433, 1.25),
            (680, 445, 1.),
            (734, 501, 1.),
            (735, 520, 1.5),
            (760, 500, 1.),
            (780, 585, 1.),
            (800, 480, 2.),
            (820, 600, 1.25),
            (899, 600, 1.),
            (900, 600, 1.),
            (1019, 640, 1.),
            (1020, 640, 1.),
            (1040, 720, 1.),
            (1099, 720, 1.),
            (1100, 720, 1.),
            (1150, 700, 1.5),
            (1260, 840, 1.),
            (1920, 1080, 1.),
        ] {
            let pixels = Size::new((w as f32 * dpi) as u32, (h as f32 * dpi) as u32);
            canvas.resize(pixels, dpi).unwrap();
            app.resized(canvas);
            paint(app, canvas);
            if app.photo.is_some() {
                let copy = app.frame.target(Action::Copy).unwrap();
                let save = app.frame.target(Action::Export).unwrap();
                assert!(copy.right() < save.x || save.right() < copy.x);
                assert!(copy.w >= 72. && save.w >= 100.);
            }
            for hit in &app.frame.hits {
                let b = hit.rect;
                assert!(
                    b.x >= -0.5
                        && b.y >= -0.5
                        && b.right() <= w as f32 + 0.5
                        && b.bottom() <= h as f32 + 0.5,
                    "{name} at {w}×{h}: {:?} outside window {b:?}",
                    hit.action
                );
                if matches!(hit.action, Action::Seek) && app.trim.is_some() {
                    continue;
                }
                assert_eq!(
                    app.frame.at(b.center()).map(|hit| hit.action),
                    Some(hit.action),
                    "{name} at {w}×{h}: {:?} is covered",
                    hit.action
                );
            }
            if matches!(w, 550 | 1020 | 1260) {
                render(app, canvas, &format!("layouts/{name}-{w}"));
            }
            if w == 550 && app.in_editor() && app.popup.is_none() {
                key(app, canvas, 0x70); // F1
                assert!(matches!(app.popup, Some(Popup::Help)));
                render(app, canvas, &format!("layouts/{name}-help"));
                key(app, canvas, 27);
                assert!(app.popup.is_none());
            }
            if w == 1260 && matches!(name, "01-viewer" | "05-video" | "09-speed") {
                let strip = std::mem::take(&mut app.prefs.strip);
                render(app, canvas, &format!("layouts/{name}-plain"));
                if name == "01-viewer" {
                    let p = app.frame.target(Action::Star).unwrap().center();
                    app.event(canvas, Event::Move(p));
                    render(app, canvas, "layouts/heart-selected");
                    app.event(canvas, Event::Down(p));
                    render(app, canvas, "layouts/heart-pressed");
                    app.event(canvas, Event::Up(p));
                    assert!(!app.prefs.stars.contains(&files[0]));
                    render(app, canvas, "layouts/heart-outline");
                    click(app, canvas, Action::Star);
                    assert!(app.prefs.stars.contains(&files[0]));
                    app.event(canvas, Event::Leave);
                    render(app, canvas, "layouts/heart-resting");
                }
                app.prefs.strip = strip;
            }
        }
        canvas.resize(Size::new(1920, 1080), 1.5).unwrap();
        app.resized(canvas);
        paint(app, canvas);
    };

    app.artwork = ui::artwork(&canvas);
    assert!(app.artwork.is_some());
    save(&mut app, &mut canvas, "06-home");
    app.popup = Some(Popup::Settings);
    save(&mut app, &mut canvas, "07-settings");
    app.popup = Some(Popup::Help);
    save(&mut app, &mut canvas, "08-shortcuts");
    app.popup = None;
    app.open(files[0].clone());
    settle(&mut app, &canvas, 1450);
    assert!(app.current_size().is_some());
    save(&mut app, &mut canvas, "01-viewer");
    click(&mut app, &canvas, Action::PhotoEdit);
    mark(
        &mut app,
        &canvas,
        &[(0.20, 0.42), (0.25, 0.45), (0.27, 0.39), (0.35, 0.42)],
    );
    click(&mut app, &canvas, Action::Brush(Tool::Eraser));
    mark(&mut app, &canvas, &[(0.20, 0.42)]);
    assert!(app.photo.as_ref().unwrap().state.drawing.marks.is_empty());
    click(&mut app, &canvas, Action::UndoEdit);
    assert_eq!(app.photo.as_ref().unwrap().state.drawing.marks.len(), 1);
    click(&mut app, &canvas, Action::RedoEdit);
    click(&mut app, &canvas, Action::Swatch(2));
    click(&mut app, &canvas, Action::Brush(Tool::Oval));
    mark(&mut app, &canvas, &[(0.66, 0.56), (0.916, 0.80)]);
    click(&mut app, &canvas, Action::Brush(Tool::Arrow));
    mark(&mut app, &canvas, &[(0.51, 0.45), (0.667, 0.60)]);
    app.mouse = pt(-100., -100.);
    save(&mut app, &mut canvas, "11-draw");
    click(&mut app, &canvas, Action::CancelEdit);
    save(&mut app, &mut canvas, "12-keep-edits");
    click(&mut app, &canvas, Action::Dismiss);
    assert!(app.photo.as_ref().unwrap().can_undo());
    click(&mut app, &canvas, Action::Turn);
    click(&mut app, &canvas, Action::Crop);
    click(&mut app, &canvas, Action::Ratio(crate::app::Aspect::Square));
    click(&mut app, &canvas, Action::Draw);
    assert_eq!(app.photo.as_ref().unwrap().state.turns, 1);
    assert_eq!(app.photo.as_ref().unwrap().state.drawing.marks.len(), 2);
    click(&mut app, &canvas, Action::CancelEdit);
    click(&mut app, &canvas, Action::Confirm);
    assert_eq!(app.view.turns, 0);
    key(&mut app, &canvas, b'G');
    settle(&mut app, &canvas, 1400);
    save(&mut app, &mut canvas, "02-gallery");
    app.open(files[1].clone());
    settle(&mut app, &canvas, 950);
    key(&mut app, &canvas, b'C');
    settle(&mut app, &canvas, 1100);
    assert!(app.compare.is_some());
    save(&mut app, &mut canvas, "03-compare");
    app.open(files[2].clone());
    settle(&mut app, &canvas, 900);
    key(&mut app, &canvas, b'X');
    key(&mut app, &canvas, b'5');
    settle(&mut app, &canvas, 220);
    assert!(app.cropping());
    save(&mut app, &mut canvas, "04-crop");
    key(&mut app, &canvas, 27);
    paint(&mut app, &canvas);
    click(&mut app, &canvas, Action::Confirm);
    app.open(files[3].clone());
    settle(&mut app, &canvas, 1600);
    let player = app.video.as_mut().unwrap();
    assert!(player.frame().is_some());
    if player.playing() {
        player.toggle().unwrap();
    }
    player.seek(player.duration() * 0.59).unwrap();
    settle(&mut app, &canvas, 720);
    save(&mut app, &mut canvas, "05-video");
    let duration = app.video.as_ref().unwrap().duration();
    let start = app.video.as_ref().unwrap().position();
    click(&mut app, &canvas, Action::Skip(-10));
    assert!((app.video.as_ref().unwrap().position() - (start - 10.).max(0.)).abs() < 0.1);
    click(&mut app, &canvas, Action::Skip(10));
    assert!(
        (app.video.as_ref().unwrap().position() - ((start - 10.).max(0.) + 10.).min(duration))
            .abs()
            < 0.1
    );
    // Show the speed menu on a different frame, with the filmstrip hidden.
    // Seek through the visible timeline, as a customer would.
    key(&mut app, &canvas, b'T');
    paint(&mut app, &canvas);
    assert!(!app.prefs.strip);
    let timeline = app.frame.target(Action::Seek).unwrap();
    let p = pt(timeline.x + timeline.w * 0.12, timeline.cy());
    app.event(&canvas, Event::Down(p));
    app.event(&canvas, Event::Up(p));
    settle(&mut app, &canvas, 720);
    assert!((app.video.as_ref().unwrap().position() / duration - 0.12).abs() < 0.01);
    key(&mut app, &canvas, b'V');
    paint(&mut app, &canvas);
    click(&mut app, &canvas, Action::Rate(150));
    assert_eq!(app.video.as_ref().unwrap().speed(), 1.5);
    click(&mut app, &canvas, Action::Speed);
    app.mouse = pt(-100., -100.);
    save(&mut app, &mut canvas, "09-speed");
    click(&mut app, &canvas, Action::Rate(100));
    assert_eq!(app.video.as_ref().unwrap().speed(), 1.);
    click(&mut app, &canvas, Action::Trim);
    use crate::media::trim::Edge;
    for (edge, fraction) in [(Edge::Start, 0.18), (Edge::End, -0.22)] {
        let b = app.frame.target(Action::TrimEdge(edge)).unwrap();
        let p = pt(
            b.cx() + fraction * ui::trim_track(app.frame.layout.footer).w,
            b.cy(),
        );
        app.event(&canvas, Event::Down(b.center()));
        app.event(&canvas, Event::Move(p));
        app.event(&canvas, Event::Up(p));
        paint(&mut app, &canvas);
    }
    let range = app.trim.as_ref().unwrap().range;
    assert!((range.length() / duration - 0.6).abs() < 0.001);
    let seek = app.frame.target(Action::Seek).unwrap();
    app.event(&canvas, Event::Down(seek.center()));
    app.event(&canvas, Event::Up(seek.center()));
    settle(&mut app, &canvas, 700);
    let deadline = Instant::now() + Duration::from_secs(15);
    while app.trim.as_ref().unwrap().frames.is_empty() && Instant::now() < deadline {
        settle(&mut app, &canvas, 50);
    }
    assert_eq!(
        app.trim.as_ref().unwrap().frames.len(),
        crate::media::trim::SAMPLES
    );
    app.mouse = pt(-100., -100.);
    save(&mut app, &mut canvas, "10-trim");
    click(&mut app, &canvas, Action::CancelEdit);
    assert!(matches!(app.popup, Some(Popup::Confirm(_))));
    click(&mut app, &canvas, Action::Confirm);
    assert!(app.trim.is_none());
    app.shutdown();
    drop(app);
    drop(canvas);
    window::close(hwnd);
}
