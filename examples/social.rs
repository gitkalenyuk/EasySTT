//! Render the page sharing card with the app icon and sound indicator.
use easystt::{draw::*, icons::*, motion::*};
fn main() {
    let mut g = Canvas::new(1200., 630., 1.);
    g.clear(0xfafaff);
    for i in 0..1200 {
        g.rect(
            i as f32,
            0.,
            1.,
            630.,
            0.,
            mix(0xfafaff, 0xeeeaff, (i as f32 / 1200.).powi(2)),
        )
    }
    for i in 0..128 {
        let f = i as f32 / 127.;
        let u = f * std::f32::consts::PI;
        let h = u.sin().max(0.).powf(0.7)
            * (u * 35.)
                .sin()
                .mul_add(0.16, 0.64 + 0.18 * (u * 16.).cos() + 0.16 * (u * 9.).sin())
            * 159.;
        g.line(
            650. + f * 560.,
            307. - h,
            650. + f * 560.,
            307. + h,
            2.5,
            mix(0xece9ff, 0xa38afe, u.sin() * 0.72),
        );
    }
    logo(&mut g, 68., 67., 60.);
    g.text(146., 95., "EasySTT", 40., Bold, 0x191a32);
    g.text(63., 243., "Ви говорите.", 76., Bold, 0x191a32);
    g.text(63., 335., "EasySTT друкує.", 76., Bold, 0x6042dc);
    g.text(
        69.,
        436.,
        "Голосове введення для Windows",
        32.,
        Regular,
        0x565b75,
    );
    g.text(
        69.,
        543.,
        "gitkalenyuk.github.io/EasySTT",
        23.,
        Medium,
        0x6042dc,
    );
    keys(&mut g, 688., 70., 461.);
    g.scale = 1.35;
    Indicator {
        style: Style::Pulse,
        meter: &Meter::demo(3.2),
        phase: Phase::Live,
        elapsed: 4.,
    }
    .paint(&mut g, 710., 380.);
    g.image.save_png("docs/assets/social.png").unwrap();
}
