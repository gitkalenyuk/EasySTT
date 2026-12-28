use easystt::{draw::*, motion::*};
use std::{fs::File, io::Write};
fn main() {
    std::fs::create_dir_all("target/checks").unwrap();
    let mut frames =
        std::io::BufWriter::new(File::create("target/checks/indicators.rgba").unwrap());
    for i in 0..165 {
        let t = i as f32 / 30.;
        let mut g = Canvas::new(388., 324., 2.);
        g.clear(0xf3f4fa);
        let meter = Meter::demo(t);
        let state = if i < 127 {
            Phase::Live
        } else if i < 145 {
            Phase::Processing
        } else {
            Phase::Success
        };
        for (k, (style, name)) in [
            (Style::Pulse, "A"),
            (Style::Ribbon, "B"),
            (Style::Orbit, "C"),
        ]
        .into_iter()
        .enumerate()
        {
            let y = 56. + 101. * k as f32;
            g.center(36., y, name, 13., Bold, 0x515670);
            let indicator = Indicator {
                style,
                meter: &meter,
                phase: state,
                elapsed: t,
            };
            indicator.paint(&mut g, 204., y);
        }
        if i == 114 {
            g.image.save_png("target/checks/indicators.png").unwrap();
        }
        frames.write_all(g.image.data()).unwrap();
    }
}
