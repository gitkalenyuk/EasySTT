//! Sound-reactive recording surfaces. Geometry is drawn every frame from the microphone envelope.
use crate::draw::*;
use serde::{Deserialize, Serialize};
use std::f32::consts::{PI, TAU};
use tiny_skia::PathBuilder;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Style {
    #[default]
    Pulse,
    Ribbon,
    Orbit,
    Off,
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Phase {
    Live,
    Processing,
    Success,
    Canceled,
    Error,
}

#[derive(Clone, Debug)]
pub struct Meter {
    pub samples: [f32; 36],
    pub peak: f32,
}
impl Default for Meter {
    fn default() -> Self {
        Self {
            samples: [0.; 36],
            peak: 0.,
        }
    }
}
impl Meter {
    pub fn tick(&mut self, amp: f32) {
        let v = amp.clamp(0., 1.);
        self.peak = if v > self.peak {
            0.26 * self.peak + 0.74 * v
        } else {
            self.peak * 0.8 + v * 0.2
        };
        self.samples.rotate_left(1);
        self.samples[35] = self.peak;
    }
    pub fn demo(t: f32) -> Self {
        let mut m = Self::default();
        for i in 0..36 {
            let time = t - (35 - i) as f32 / 30.;
            let envelope = (time * 2.7).sin() * 0.22 + 0.62 + (time * 7.1).cos() * 0.1;
            let peak = ((time * 17.).sin() * 0.28 + (time * 31.).cos() * 0.22 + 0.5).clamp(0., 1.);
            m.tick((envelope * (0.14 + peak)).min(1.));
        }
        m
    }
}
pub fn microphone(g: &mut Canvas, x: f32, y: f32, s: f32, c: Ink) {
    g.stroke(
        &rounded(x - 3.1 * s, y - 8. * s, 6.2 * s, 10. * s, 3.1 * s),
        1.75 * s,
        c,
        255,
    );
    let mut pb = PathBuilder::new();
    pb.move_to(x - 6. * s, y - 1. * s);
    pb.cubic_to(
        x - 6. * s,
        y + 7.4 * s,
        x + 6. * s,
        y + 7.4 * s,
        x + 6. * s,
        y - s,
    );
    g.stroke(&pb.finish().unwrap(), 1.7 * s, c, 255);
    g.line(x, y + 5.4 * s, x, y + 8.1 * s, 1.7 * s, c);
    g.line(
        x - 2.9 * s,
        y + 8.2 * s,
        x + 2.9 * s,
        y + 8.2 * s,
        1.7 * s,
        c,
    );
}
pub fn check(g: &mut Canvas, x: f32, y: f32, s: f32, c: Ink) {
    g.path(
        &[
            (x - 5. * s, y),
            (x - 1.6 * s, y + 3.4 * s),
            (x + 5. * s, y - 3.4 * s),
        ],
        1.9 * s,
        c,
        255,
    )
}
fn shadow(g: &mut Canvas, x: f32, y: f32, w: f32, h: f32) {
    for i in 1..=12 {
        let d = i as f32 * 0.95;
        g.panel(
            x - w / 2. - d,
            y - h / 2. - d + 3.5,
            w + d * 2.,
            h + d * 2.,
            h,
            0x211c47,
            (8. - d * 0.67).max(1.) as u8,
        )
    }
}
#[derive(Clone, Copy)]
pub struct Indicator<'a> {
    pub style: Style,
    pub meter: &'a Meter,
    pub phase: Phase,
    pub elapsed: f32,
}
impl Indicator<'_> {
    pub fn paint(&self, g: &mut Canvas, x: f32, y: f32) {
        self.paint_motion(g, x, y, false)
    }
    pub fn paint_motion(&self, g: &mut Canvas, x: f32, y: f32, reduced: bool) {
        let t = if reduced { 2.45 } else { self.elapsed };
        let still = reduced.then(|| Meter::demo(t));
        let signal = still.as_ref().unwrap_or(self.meter);
        let state = self.phase;
        let bright = self.style == Style::Ribbon;
        let round = self.style == Style::Orbit;
        if self.style == Style::Off {
            return;
        }
        let (w, h) = if round { (48., 48.) } else { (224., 46.) };
        let (a, b) = (x - w / 2., y - h / 2.);
        let ink = if bright { 0x232045 } else { 0xf6f5ff };
        let rec = 0xff4a43;
        shadow(g, x, y, w, h);
        g.rect(a, b, w, h, h / 2., if bright { 0xb99cf9 } else { 0x3e3f56 });
        g.rect(
            a + 0.9,
            b + 0.9,
            w - 1.8,
            h - 1.8,
            h / 2. - 0.9,
            if bright { 0xfcfbff } else { 0x1b1c2d },
        );
        if state != Phase::Live {
            let clr = match state {
                Phase::Success => {
                    if bright {
                        0x00855b
                    } else {
                        0x65e5b3
                    }
                }
                Phase::Error | Phase::Canceled => rec,
                _ => {
                    if bright {
                        0x6548df
                    } else {
                        0xbda6ff
                    }
                }
            };
            if state == Phase::Processing {
                for i in 0..10 {
                    let u = i as f32 / 10.;
                    let f = t * 5. + u * TAU;
                    g.dot(
                        x + f.cos() * 9.,
                        y + f.sin() * 9.,
                        1.55,
                        clr,
                        (35. + u * 220.) as u8,
                    )
                }
            } else if state == Phase::Success {
                check(g, x, y, 1.8, clr);
            } else {
                g.line(x - 5., y - 5., x + 5., y + 5., 2.2, clr);
                g.line(x - 5., y + 5., x + 5., y - 5., 2.2, clr);
            }
            if !round {
                for side in [-1., 1.] {
                    for j in 0..12 {
                        g.dot(x + side * (24. + 5.3 * j as f32), y, 1.1, clr, 130 - j * 10)
                    }
                }
            }
            return;
        }
        if round {
            for j in 0..52 {
                let fraction = j as f32 / 52.;
                let angle = TAU * fraction - PI / 2.;
                let u = angle - t * 2.;
                let v = ((2. * u).sin() * 0.26 + (u * 5. + t).cos() * 0.16 + 0.55).clamp(0., 1.);
                let level = signal.samples[35 - ((fraction * TAU).cos().abs() * 20.) as usize];
                let r = 28. + v * (signal.peak * 8. + level * 7.);
                let c = mix(0x8252ff, 0xd3bbff, u.cos() * 0.45 + 0.5);
                g.line(
                    x + angle.cos() * 26.7,
                    y + angle.sin() * 26.7,
                    x + angle.cos() * r,
                    y + angle.sin() * r,
                    1.82,
                    c,
                );
            }
            microphone(g, x, y, 1.17, ink);
            g.dot(x + 12., y - 12., 2.85, rec, 255);
        } else {
            let time = self.elapsed as u32;
            g.center(
                x + 78.,
                y + 0.5,
                &format!("{:02}:{:02}", time / 60, time % 60),
                11.9,
                Mono,
                ink,
            );
            if bright {
                microphone(g, x - 90., y, 1.03, 0x352177);
                for i in 0..14 {
                    let z = i as f32 / 13.;
                    let mut pb = PathBuilder::new();
                    for j in 0..=96 {
                        let f = j as f32 / 96.;
                        let at = 17. + f * 17.;
                        let k = at as usize;
                        let amp = signal.samples[k]
                            + (signal.samples[k + 1] - signal.samples[k]) * at.fract();
                        let dy = (PI * f).sin().max(0.).powf(0.85)
                            * (3. + amp * 10. + signal.peak * 7.)
                            * ((f * PI * 3.1 + t * 3.9 + z * 2.8).sin() * 0.52
                                + (f * TAU * 1.25 - t * 2.4).cos() * (z - 0.5) * 1.23);
                        let (px, py) = (x - 73. + f * 122., y + dy);
                        if j == 0 {
                            pb.move_to(px, py)
                        } else {
                            pb.line_to(px, py)
                        }
                    }
                    g.stroke(&pb.finish().unwrap(), 0.55, mix(0x8330ff, 0x4c79fe, z), 165);
                }
            } else {
                g.dot(x - 92., y, 5. + signal.peak * 2., rec, 30);
                g.dot(x - 92., y, 4.2, rec, 255);
                for i in 0..33 {
                    let f = i as f32 / 32.;
                    let edge = (PI * f).sin().max(0.).powf(0.72);
                    let v = signal.samples[i + 3];
                    let dy = 0.15 + edge * (1. + v * (11. + 3. * (i as f32 * 2.3 + t * 4.).sin()));
                    let c = mix(0x6145af, 0xe2bbff, edge * (0.58 + 0.52 * v));
                    let px = x - 72. + f * 121.;
                    g.line(px, y - dy, px, y + dy, 1.96, c);
                }
            }
        }
    }
}
