use crate::{
    draw::*,
    motion::{check, microphone},
};
use std::f32::consts::TAU;
use std::sync::OnceLock;
use tiny_skia::{FilterQuality, PathBuilder, Pixmap, PixmapPaint, Transform};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Icon {
    Home,
    Languages,
    Mic,
    History,
    Settings,
    Keyboard,
    Mouse,
    Arrow,
    Back,
    Down,
    Check,
    Sun,
    Moon,
    Copy,
    Trash,
    Pause,
    Play,
    Stop,
    Shield,
    Download,
    Close,
    Link,
    Refresh,
    Plus,
    Monitor,
    Speaker,
    Info,
    Eye,
    Chip,
    Power,
    Star,
    File,
}
pub fn logo(g: &mut Canvas, x: f32, y: f32, size: f32) {
    let u = size / 40.;
    g.rect(x, y + u, size, size - u, u * 11., 0x5032c5);
    g.rect(x, y, size, size - u * 2.7, u * 11., 0x7654ed);
    g.rect(
        x + u,
        y + u,
        size - 2. * u,
        size - u * 4.4,
        u * 10.,
        0x6945e9,
    );
    for (i, h) in [7., 18., 11.].into_iter().enumerate() {
        let px = x + (8.5 + i as f32 * 6.) * u;
        g.line(
            px,
            y + (19. - h / 2.) * u,
            px,
            y + (19. + h / 2.) * u,
            3.3 * u,
            0xffffff,
        );
    }
    for j in [8.4, 29.6] {
        g.line(
            x + 25.8 * u,
            y + j * u,
            x + 32.1 * u,
            y + j * u,
            2.4 * u,
            0xffffff,
        )
    }
    g.line(
        x + 29. * u,
        y + 9.6 * u,
        x + 29. * u,
        y + 28.6 * u,
        2.8 * u,
        0xffffff,
    )
}
pub fn keys(g: &mut Canvas, x: f32, y: f32, w: f32) {
    static IMAGE: OnceLock<Pixmap> = OnceLock::new();
    let image = IMAGE.get_or_init(|| {
        Pixmap::decode_png(include_bytes!("../docs/assets/keys.png")).expect("keyboard artwork")
    });
    let s = w * g.scale / image.width() as f32;
    let tr = Transform::from_row(s, 0., 0., s, (x + g.ox) * g.scale, (y + g.oy) * g.scale);
    let paint = PixmapPaint {
        quality: FilterQuality::Bilinear,
        ..Default::default()
    };
    g.image.draw_pixmap(0, 0, image.as_ref(), &paint, tr, None);
}
pub fn icon(g: &mut Canvas, id: Icon, x: f32, y: f32, size: f32, c: Ink) {
    let (ox, oy, scale) = (g.ox, g.oy, g.scale);
    let s = size / 24.;
    g.ox = (ox + x) / s - 12.;
    g.oy = (oy + y) / s - 12.;
    g.scale *= s;
    let path = |g: &mut Canvas, p: &[(f32, f32)]| g.path(p, 1.8, c, 255);
    let rect = |g: &mut Canvas, x, y, w, h, r| g.stroke(&rounded(x, y, w, h, r), 1.75, c, 255);
    let circ = |g: &mut Canvas, x, y, r| {
        g.stroke(&PathBuilder::from_circle(x, y, r).unwrap(), 1.7, c, 255)
    };
    use Icon::*;
    match id {
        Home => {
            for (i, h) in [4., 11., 18., 9., 5.].into_iter().enumerate() {
                g.line(
                    3. + i as f32 * 4.5,
                    12. - h / 2.,
                    3. + i as f32 * 4.5,
                    12. + h / 2.,
                    2.,
                    c,
                )
            }
        }
        Languages => {
            circ(g, 12., 12., 9.5);
            rect(g, 8., 2.5, 8., 19., 4.);
            g.line(3., 12., 21., 12., 1.65, c)
        }
        Mic => microphone(g, 12., 11.5, 1.13, c),
        History | Refresh => {
            let points: Vec<_> = (0..36)
                .map(|i| {
                    let a = 3.71 + i as f32 * 5.48 / 35.;
                    (12.5 + 9. * a.cos(), 12. + 9. * a.sin())
                })
                .collect();
            path(g, &points);
            path(g, &[(3., 2.8), (3., 8.5), (8.2, 8.5)]);
            if id == History {
                path(g, &[(12., 7.), (12., 12.), (15.6, 14.4)])
            }
        }
        Settings => {
            circ(g, 12., 12., 3.1);
            let p: Vec<_> = (0..=32)
                .map(|i| {
                    let a = (i as f32 + 0.5) * TAU / 32.;
                    let r = if i % 4 == 0 || i % 4 == 3 { 10. } else { 8. };
                    (12. + r * a.cos(), 12. + r * a.sin())
                })
                .collect();
            path(g, &p)
        }
        Mouse => {
            rect(g, 5., 1.8, 14., 20.4, 7.);
            g.line(12., 6., 12., 10., 1.8, c);
        }
        Keyboard => {
            rect(g, 1.6, 4.7, 20.8, 14.6, 2.8);
            for k in 0..5 {
                for i in 0..2 {
                    g.dot(5. + k as f32 * 3.5, 8.7 + i as f32 * 3.45, 0.89, c, 255)
                }
            }
            g.line(8., 15.7, 16., 15.7, 1.6, c)
        }
        Arrow => path(g, &[(9., 5.5), (15.5, 12.), (9., 18.5)]),
        Back => path(g, &[(15., 5.5), (8.5, 12.), (15., 18.5)]),
        Down => path(g, &[(5.5, 9.), (12., 15.5), (18.5, 9.)]),
        Check => check(g, 12., 12., 1.5, c),
        Sun => {
            circ(g, 12., 12., 4.4);
            for k in 0..8 {
                let a = k as f32 * TAU / 8.;
                g.line(
                    12. + a.cos() * 8.,
                    12. + a.sin() * 8.,
                    12. + a.cos() * 10.,
                    12. + a.sin() * 10.,
                    1.7,
                    c,
                )
            }
        }
        Moon => {
            let mut p = PathBuilder::new();
            p.move_to(21.3, 14.4);
            p.cubic_to(20., 20.2, 12., 24., 6., 18.6);
            p.cubic_to(0.5, 13.7, 3.4, 4., 10., 2.7);
            p.cubic_to(7.7, 10., 13.3, 16.9, 21.3, 14.4);
            g.stroke(&p.finish().unwrap(), 1.8, c, 255)
        }
        Copy => {
            rect(g, 8., 8., 13., 13., 2.5);
            path(g, &[(5., 16.), (3., 16.), (3., 3.), (16., 3.), (16., 5.)])
        }
        Trash => {
            path(g, &[(5., 6.), (6.6, 21.), (17.4, 21.), (19., 6.)]);
            path(g, &[(3., 6.), (21., 6.)]);
            path(g, &[(9., 5.), (9., 3.), (15., 3.), (15., 5.)]);
            for i in [10., 14.] {
                g.line(i, 10., i, 17., 1.4, c)
            }
        }
        Pause => {
            g.rect(6., 4., 4., 16., 1., c);
            g.rect(14., 4., 4., 16., 1., c)
        }
        Play => {
            let mut p = PathBuilder::new();
            p.move_to(6., 3.);
            p.line_to(20., 12.);
            p.line_to(6., 21.);
            p.close();
            g.fill(&p.finish().unwrap(), c, 255)
        }
        Stop => g.rect(5., 5., 14., 14., 3., c),
        Shield => {
            path(
                g,
                &[
                    (12., 2.),
                    (20., 5.),
                    (20., 12.),
                    (18., 17.),
                    (12., 22.),
                    (6., 17.),
                    (4., 12.),
                    (4., 5.),
                    (12., 2.),
                ],
            );
            check(g, 12., 11.5, 0.86, c)
        }
        Download => {
            path(g, &[(12., 3.), (12., 15.)]);
            path(g, &[(6.7, 10.), (12., 15.), (17.3, 10.)]);
            path(g, &[(3., 16.), (3., 20.), (21., 20.), (21., 16.)])
        }
        Close => {
            path(g, &[(5., 5.), (19., 19.)]);
            path(g, &[(19., 5.), (5., 19.)])
        }
        Plus => {
            path(g, &[(4., 12.), (20., 12.)]);
            path(g, &[(12., 4.), (12., 20.)])
        }
        Link => {
            path(g, &[(10., 5.), (4., 5.), (4., 20.), (19., 20.), (19., 14.)]);
            path(g, &[(13., 3.), (21., 3.), (21., 11.)]);
            path(g, &[(21., 3.), (10., 14.)])
        }
        Monitor => {
            rect(g, 2., 3., 20., 14., 2.);
            path(g, &[(12., 17.), (12., 21.)]);
            path(g, &[(7., 21.), (17., 21.)])
        }
        Info => {
            circ(g, 12., 12., 9.5);
            g.dot(12., 7.4, 1.2, c, 255);
            g.line(12., 11., 12., 16.8, 1.8, c)
        }
        Eye => {
            let mut p = PathBuilder::new();
            p.move_to(2., 12.);
            p.cubic_to(7., 2.5, 17., 2.5, 22., 12.);
            p.cubic_to(17., 21.5, 7., 21.5, 2., 12.);
            g.stroke(&p.finish().unwrap(), 1.7, c, 255);
            circ(g, 12., 12., 3.)
        }
        Chip => {
            rect(g, 5., 5., 14., 14., 2.6);
            rect(g, 9., 9., 6., 6., 1.);
            for t in [8., 12., 16.] {
                for (a, b) in [(2., 5.), (19., 22.)] {
                    g.line(a, t, b, t, 1.5, c);
                    g.line(t, a, t, b, 1.5, c)
                }
            }
        }
        Speaker => {
            path(
                g,
                &[
                    (3., 9.),
                    (7., 9.),
                    (12., 5.),
                    (12., 19.),
                    (7., 15.),
                    (3., 15.),
                    (3., 9.),
                ],
            );
            path(g, &[(16., 8.), (18., 12.), (16., 16.)]);
            path(g, &[(19., 5.), (22., 12.), (19., 19.)])
        }
        Power => {
            let pts = (0..34)
                .map(|i| {
                    let a = -0.96 + i as f32 * 5.05 / 33.;
                    (12. + 9. * a.cos(), 12. + 9. * a.sin())
                })
                .collect::<Vec<_>>();
            path(g, &pts);
            g.line(12., 2., 12., 12., 1.8, c)
        }
        Star => path(
            g,
            &[
                (12., 2.),
                (15., 9.),
                (22., 12.),
                (15., 15.),
                (12., 22.),
                (9., 15.),
                (2., 12.),
                (9., 9.),
                (12., 2.),
            ],
        ),
        File => {
            rect(g, 5., 2.5, 14., 19., 2.5);
            for y in [8., 12., 16.] {
                g.line(8.7, y, 15.3, y, 1.6, c)
            }
        }
    }
    g.ox = ox;
    g.oy = oy;
    g.scale = scale;
}
