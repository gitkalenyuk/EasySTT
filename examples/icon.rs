use easystt::{draw::Canvas, icons::logo};
use std::io::Write;
fn main() {
    if std::env::args_os().any(|a| a == "--macos") {
        let out = std::path::Path::new("target/packages/EasySTT.iconset");
        std::fs::create_dir_all(out).unwrap();
        for size in [16, 32, 128, 256, 512] {
            for factor in [1, 2] {
                let mut g = Canvas::new(48., 48., (size * factor) as f32 / 48.);
                logo(&mut g, 4., 4., 40.);
                let suffix = if factor == 2 { "@2x" } else { "" };
                g.image
                    .save_png(out.join(format!("icon_{size}x{size}{suffix}.png")))
                    .unwrap();
            }
        }
        return;
    }
    let sizes = [16u32, 20, 24, 32, 40, 48, 64, 96, 128, 256];
    let mut out = std::fs::File::create("assets/EasySTT.ico").unwrap();
    out.write_all(&[0, 0, 1, 0, sizes.len() as u8, 0]).unwrap();
    let mut body = vec![];
    for s in sizes {
        let mut g = Canvas::new(40., 40., s as f32 / 40.);
        logo(&mut g, 0., 0., 40.);
        let png = g.image.encode_png().unwrap();
        out.write_all(&[s as u8, s as u8, 0, 0, 1, 0, 32, 0])
            .unwrap();
        out.write_all(&(png.len() as u32).to_le_bytes()).unwrap();
        out.write_all(&(6u32 + sizes.len() as u32 * 16 + body.len() as u32).to_le_bytes())
            .unwrap();
        body.extend_from_slice(&png);
        if s == 256 {
            g.image.save_png("docs/assets/icon.png").unwrap()
        }
    }
    out.write_all(&body).unwrap()
}
