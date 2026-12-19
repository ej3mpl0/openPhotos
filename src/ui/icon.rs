use crate::{
    geometry::{Point, pt, rect},
    render::{Canvas, Color},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Icon {
    Photo,
    Folder,
    Paste,
    Gallery,
    Film,
    Search,
    Sort,
    Heart,
    HeartFull,
    More,
    Info,
    Close,
    Minimize,
    Maximize,
    Restore,
    Prev,
    Next,
    Plus,
    Minus,
    Zoom,
    Fit,
    Full,
    ExitFull,
    Rotate,
    Compare,
    Play,
    Pause,
    Replay,
    Speaker,
    Muted,
    Loop,
    Movie,
    Delete,
    Copy,
    Edit,
    Crop,
    Check,
    Help,
    Settings,
    Export,
    Back,
    Clear,
    Alert,
    Slide,
    Wallpaper,
    OpenWith,
    Keyboard,
    Down,
    Pin,
    History,
}

pub fn draw(c: &Canvas, icon: Icon, at: Point, size: f32, color: Color) {
    let k = size / 24.;
    let p = |x: f32, y: f32| pt(at.x + (x - 12.) * k, at.y + (y - 12.) * k);
    let r = |x, y, w: f32, h: f32| {
        let q = p(x, y);
        rect(q.x, q.y, w * k, h * k)
    };
    let weight = (1.85 * k).clamp(1.15, 2.4);
    let line = |x, y, a, b| c.line(p(x, y), p(a, b), weight, color);
    let path = |pairs: &[(f32, f32)]| {
        for s in pairs.windows(2) {
            line(s[0].0, s[0].1, s[1].0, s[1].1);
        }
    };
    let fill = |pairs: &[(f32, f32)]| {
        c.polygon(
            &pairs.iter().map(|(x, y)| p(*x, *y)).collect::<Vec<_>>(),
            color,
        );
    };
    let circle = |x, y, r: f32| c.ring(p(x, y), r * k, weight, color);
    let box_ = |x, y, w, h, rad: f32| c.stroke(r(x, y, w, h), rad * k, weight, color);
    let dot = |x, y, rad: f32| c.dot(p(x, y), rad * k, color);
    let arc = |x: f32, y: f32, rad: f32, start: f32, end: f32| {
        let q = |i: f32| {
            let t = (start + (end - start) * i / 16.).to_radians();
            p(x + rad * t.cos(), y + rad * t.sin())
        };
        for i in 0..16 {
            c.line(q(i as f32), q((i + 1) as f32), weight, color);
        }
    };
    use Icon::*;
    match icon {
        Photo => {
            box_(2.5, 3.5, 19., 17., 3.);
            circle(8., 9., 1.8);
            path(&[(3., 17.), (8., 13.5), (11., 16.), (16., 10.8), (21., 16.)]);
        }
        Folder => {
            path(&[
                (2.4, 8.),
                (2.4, 5.6),
                (3.8, 4.1),
                (9.2, 4.1),
                (11.5, 6.6),
                (19.9, 6.6),
                (21.6, 8.2),
                (21.6, 18.3),
                (20., 20.),
                (4., 20.),
                (2.4, 18.3),
                (2.4, 8.),
            ]);
            line(2.4, 9., 21., 9.);
        }
        Paste => {
            box_(8., 2.7, 8., 4.7, 1.7);
            path(&[
                (8., 4.8),
                (5.5, 4.8),
                (4., 6.5),
                (4., 19.5),
                (5.5, 21.),
                (18.5, 21.),
                (20., 19.5),
                (20., 6.5),
                (18.5, 4.8),
                (16., 4.8),
            ]);
            line(9., 12., 15., 12.);
            line(9., 16., 13., 16.);
        }
        Gallery => {
            for y in [3., 13.5] {
                for x in [3., 13.5] {
                    box_(x, y, 7.5, 7.5, 1.6);
                }
            }
        }
        Film => {
            box_(2., 4., 20., 16., 2.);
            line(3., 15., 21., 15.);
            line(8.5, 15., 8.5, 20.);
            line(15.5, 15., 15.5, 20.);
        }
        Search | Zoom => {
            circle(10.4, 10.4, 6.9);
            line(15.6, 15.6, 21., 21.);
            if icon == Zoom {
                line(7.5, 10.4, 13.3, 10.4);
                line(10.4, 7.5, 10.4, 13.3);
            }
        }
        Sort => {
            line(3., 5., 14., 5.);
            line(3., 10., 11., 10.);
            line(3., 15., 8., 15.);
            line(17., 5., 17., 20.);
            path(&[(13., 16.), (17., 20.), (21., 16.)]);
        }
        Heart | HeartFull => {
            let outline = [
                (12., 20.8),
                (4., 13.3),
                (2.6, 11.),
                (2.2, 8.8),
                (2.7, 6.5),
                (4., 4.9),
                (5.9, 3.9),
                (8.2, 3.8),
                (10.2, 4.5),
                (12., 6.2),
                (13.8, 4.5),
                (15.8, 3.8),
                (18.1, 3.9),
                (20., 4.9),
                (21.3, 6.5),
                (21.8, 8.8),
                (21.4, 11.),
                (20., 13.3),
                (12., 20.8),
            ];
            if icon == HeartFull {
                fill(&outline);
            } else {
                path(&outline);
            }
        }
        More => {
            for x in [5., 12., 19.] {
                dot(x, 12., 1.6);
            }
        }
        Info => {
            circle(12., 12., 9.3);
            dot(12., 7.8, 1.15);
            line(12., 11.5, 12., 16.6);
        }
        Close | Clear => {
            if icon == Clear {
                circle(12., 12., 9.);
            }
            let s = if icon == Clear { 3. } else { 6.5 };
            line(12. - s, 12. - s, 12. + s, 12. + s);
            line(12. + s, 12. - s, 12. - s, 12. + s);
        }
        Minimize => line(4., 12., 20., 12.),
        Maximize => box_(4., 4., 16., 16., 0.8),
        Restore => {
            box_(4., 7.5, 12.5, 12.5, 1.);
            path(&[(7.5, 7.5), (7.5, 4.), (20., 4.), (20., 16.5), (16.5, 16.5)]);
        }
        Prev | Back => {
            path(&[(14.8, 5.), (7.8, 12.), (14.8, 19.)]);
            if icon == Back {
                line(8., 12., 21., 12.);
            }
        }
        Next => path(&[(9.2, 5.), (16.2, 12.), (9.2, 19.)]),
        Down => path(&[(5., 9.), (12., 16.), (19., 9.)]),
        Plus | Minus => {
            line(4.5, 12., 19.5, 12.);
            if icon == Plus {
                line(12., 4.5, 12., 19.5);
            }
        }
        Fit | Full | ExitFull => {
            for a in [-1., 1.] {
                for b in [-1., 1.] {
                    let (s, t) = if icon == ExitFull { (4., 9.) } else { (9., 4.) };
                    path(&[
                        (12. + s * a, 12. + t * b),
                        (12. + s * a, 12. + s * b),
                        (12. + t * a, 12. + s * b),
                    ]);
                }
            }
            if icon == Fit {
                box_(6.6, 8.3, 10.8, 7.4, 0.5);
            }
        }
        Rotate => {
            arc(12., 12., 8.5, -133., 144.);
            path(&[(16., 5.8), (20.3, 9.3), (21., 3.7)]);
        }
        Compare => {
            box_(2.8, 4.3, 18.4, 15.4, 2.);
            line(12., 2., 12., 22.);
            c.block(r(5.1, 6.6, 4.8, 10.8), 0.6 * k, color);
        }
        Play => fill(&[(6., 3.3), (21., 12.), (6., 20.7)]),
        Pause => {
            for x in [5., 14.5] {
                c.block(r(x, 4., 4.5, 16.), 1. * k, color);
            }
        }
        Replay => {
            arc(12., 12.3, 8.6, -160., 136.);
            path(&[(3., 3.8), (3., 9.8), (9., 9.8)]);
        }
        Speaker | Muted => {
            path(&[
                (3., 9.),
                (6.7, 9.),
                (12., 4.5),
                (12., 19.5),
                (6.7, 15.),
                (3., 15.),
                (3., 9.),
            ]);
            if icon == Muted {
                line(16., 9.5, 21.5, 15.);
                line(21.5, 9.5, 16., 15.);
            } else {
                arc(12., 12., 5., -43., 43.);
                arc(12., 12., 9., -43., 43.);
            }
        }
        Loop => {
            path(&[(3., 11.), (3., 8.), (5., 6.), (20., 6.), (16.7, 2.7)]);
            path(&[(21., 13.), (21., 16.), (19., 18.), (4., 18.), (7.3, 21.3)]);
            line(20., 6., 16.7, 9.3);
            line(4., 18., 7.3, 14.7);
        }
        Movie => {
            box_(2., 5., 13.5, 14., 2.);
            path(&[(15.5, 10.), (22., 6.), (22., 18.), (15.5, 14.)]);
        }
        Delete => {
            path(&[
                (5., 6.),
                (6.3, 19.),
                (7.8, 21.),
                (16.2, 21.),
                (17.7, 19.),
                (19., 6.),
            ]);
            line(3., 6., 21., 6.);
            path(&[(9., 6.), (9., 3.), (15., 3.), (15., 6.)]);
            line(10., 10., 10., 17.);
            line(14., 10., 14., 17.);
        }
        Copy => {
            box_(8., 8., 13., 13., 2.);
            path(&[
                (5., 16.),
                (3., 14.5),
                (3., 5.),
                (5., 3.),
                (14.5, 3.),
                (16., 5.),
            ]);
        }
        Edit => {
            path(&[
                (3., 21.),
                (4., 16.),
                (17., 3.),
                (21., 7.),
                (8., 20.),
                (3., 21.),
            ]);
            line(14., 6., 18., 10.);
        }
        Crop => {
            path(&[(6., 2.), (6., 18.), (22., 18.)]);
            path(&[(2., 6.), (18., 6.), (18., 22.)]);
        }
        Check => path(&[(3.7, 12.6), (9.2, 18.), (20.3, 6.5)]),
        Help => {
            circle(12., 12., 9.4);
            arc(12., 9., 3., -166., 57.);
            line(13.6, 11.5, 12., 13.);
            line(12., 13., 12., 14.);
            dot(12., 17.5, 1.1);
        }
        Settings => {
            for (y, x) in [(5., 16.), (12., 8.), (19., 14.)] {
                line(3., y, x - 2.5, y);
                line(x + 2.5, y, 21., y);
                circle(x, y, 2.4);
            }
        }
        Export => {
            line(12., 2.7, 12., 15.);
            path(&[(7., 10.), (12., 15.), (17., 10.)]);
            path(&[
                (3., 14.),
                (3., 19.),
                (4.5, 20.5),
                (19.5, 20.5),
                (21., 19.),
                (21., 14.),
            ]);
        }
        OpenWith => {
            path(&[(11., 4.), (20., 4.), (20., 13.)]);
            line(20., 4., 9., 15.);
            path(&[(6., 6.), (3.5, 6.), (3.5, 20.5), (18., 20.5), (18., 18.)]);
        }
        Alert => {
            circle(12., 12., 9.3);
            dot(12., 16.6, 1.15);
            line(12., 7.4, 12., 12.5);
        }
        Slide => {
            box_(2., 4., 20., 14., 2.);
            fill(&[(10., 7.), (16., 11.), (10., 15.)]);
            line(8., 21., 16., 21.);
        }
        Wallpaper => {
            box_(2., 3., 20., 15., 2.);
            line(12., 18., 12., 21.);
            line(8., 21., 16., 21.);
            path(&[(2., 15.), (7., 10.), (10., 13.), (15., 8.), (22., 15.)]);
        }
        Keyboard => {
            box_(1.5, 5., 21., 14., 2.);
            for x in [5., 8.5, 12., 15.5, 19.] {
                dot(x, 9., 0.88);
                dot(x, 12., 0.88);
            }
            line(8., 15.5, 16., 15.5);
        }
        Pin => {
            path(&[
                (5., 13.),
                (8., 10.),
                (8., 4.),
                (16., 4.),
                (16., 10.),
                (19., 13.),
                (19., 14.),
                (5., 14.),
                (5., 13.),
            ]);
            line(12., 14., 12., 21.);
        }
        History => {
            arc(12.3, 12.4, 8.8, -153., 157.);
            path(&[(3., 3.5), (3., 9.), (8.5, 9.)]);
            path(&[(12., 7.), (12., 12.), (15.5, 14.)]);
        }
    }
}
