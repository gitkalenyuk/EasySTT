//! Small, device-independent drawing primitives shared by the Windows surfaces and previews.
use ab_glyph::{Font, FontArc, PxScale, ScaleFont, point};
use std::sync::OnceLock;
use tiny_skia::{
    Color, FillRule, LineCap, LineJoin, Paint, Path, PathBuilder, Pixmap, Stroke, Transform,
};

pub type Ink = u32;
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Face {
    Regular,
    Medium,
    Bold,
    Mono,
}
pub use Face::*;

fn font(face: Face) -> &'static FontArc {
    static FONTS: OnceLock<[FontArc; 4]> = OnceLock::new();
    let fonts = FONTS.get_or_init(|| {
        let home = std::env::var_os("WINDIR")
            .map(std::path::PathBuf::from)
            .unwrap_or_default()
            .join("Fonts");
        ["segoeui.ttf", "seguisb.ttf", "segoeuib.ttf", "consola.ttf"].map(|file| {
            let (liberation, deja, apple) = match file {
                "consola.ttf" => (
                    "LiberationMono-Regular.ttf",
                    "DejaVuSansMono.ttf",
                    "Courier New.ttf",
                ),
                "seguisb.ttf" | "segoeuib.ttf" => (
                    "LiberationSans-Bold.ttf",
                    "DejaVuSans-Bold.ttf",
                    "Arial Bold.ttf",
                ),
                _ => ("LiberationSans-Regular.ttf", "DejaVuSans.ttf", "Arial.ttf"),
            };
            let paths = [
                home.join(file),
                home.join("segoeui.ttf"),
                format!("/usr/share/fonts/truetype/liberation2/{liberation}").into(),
                format!("/usr/share/fonts/truetype/liberation/{liberation}").into(),
                format!("/usr/share/fonts/truetype/dejavu/{deja}").into(),
                format!("/usr/share/fonts/dejavu-sans-fonts/{deja}").into(),
                format!("/usr/share/fonts/TTF/{deja}").into(),
                format!("/System/Library/Fonts/Supplemental/{apple}").into(),
                "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf".into(),
                "/System/Library/Fonts/Supplemental/Arial.ttf".into(),
                "/System/Library/Fonts/SFNS.ttf".into(),
            ];
            paths
                .iter()
                .find_map(|p| FontArc::try_from_vec(std::fs::read(p).ok()?).ok())
                .expect("system UI typeface")
        })
    });
    &fonts[face as usize]
}
fn em(font: &FontArc, size: f32) -> PxScale {
    let factor = font.height_unscaled() / font.units_per_em().unwrap_or(2048.);
    PxScale::from(factor * size)
}
pub fn width(text: &str, size: f32, face: Face) -> f32 {
    let f = font(face);
    let scaled = f.as_scaled(em(f, size));
    text.chars()
        .map(|ch| scaled.h_advance(scaled.glyph_id(ch)))
        .sum()
}
pub fn fit(text: &str, limit: f32, size: f32, face: Face) -> String {
    if width(text, size, face) <= limit {
        return text.to_owned();
    }
    let mut left = limit - width("…", size, face);
    let mut out = String::new();
    for ch in text.chars() {
        left -= width(&ch.to_string(), size, face);
        if left < 0. {
            break;
        }
        out.push(ch);
    }
    out.push('…');
    out
}
pub fn mix(a: Ink, b: Ink, p: f32) -> Ink {
    let p = p.clamp(0., 1.);
    let c =
        |s: u32| (((a >> s) & 255) as f32 * (1. - p) + ((b >> s) & 255) as f32 * p + 0.5) as Ink;
    c(16) << 16 | c(8) << 8 | c(0)
}
fn rgba(c: Ink, alpha: u8) -> Color {
    Color::from_rgba8((c >> 16) as u8, (c >> 8) as u8, c as u8, alpha)
}
fn paint(c: Ink, alpha: u8) -> Paint<'static> {
    let mut p = Paint::default();
    p.set_color(rgba(c, alpha));
    p.anti_alias = true;
    p
}
pub struct Canvas {
    pub image: Pixmap,
    pub scale: f32,
    pub ox: f32,
    pub oy: f32,
}
impl Canvas {
    pub fn new(w: f32, h: f32, scale: f32) -> Self {
        Self {
            image: Pixmap::new(
                (w * scale).round().max(1.) as u32,
                (h * scale).round().max(1.) as u32,
            )
            .unwrap(),
            scale,
            ox: 0.,
            oy: 0.,
        }
    }
    pub fn clear(&mut self, c: Ink) {
        self.image.fill(rgba(c, 255))
    }
    pub fn tx(&self) -> Transform {
        Transform::from_row(
            self.scale,
            0.,
            0.,
            self.scale,
            self.ox * self.scale,
            self.oy * self.scale,
        )
    }
    pub fn fill(&mut self, path: &Path, c: Ink, a: u8) {
        self.image
            .fill_path(path, &paint(c, a), FillRule::Winding, self.tx(), None);
    }
    pub fn stroke(&mut self, path: &Path, thick: f32, c: Ink, a: u8) {
        let s = Stroke {
            width: thick,
            line_cap: LineCap::Round,
            line_join: LineJoin::Round,
            ..Stroke::default()
        };
        self.image
            .stroke_path(path, &paint(c, a), &s, self.tx(), None);
    }
    pub fn path(&mut self, pts: &[(f32, f32)], thick: f32, c: Ink, a: u8) {
        let mut pb = PathBuilder::new();
        pb.move_to(pts[0].0, pts[0].1);
        for &(x, y) in &pts[1..] {
            pb.line_to(x, y);
        }
        if let Some(path) = pb.finish() {
            self.stroke(&path, thick, c, a);
        }
    }
    pub fn line(&mut self, x: f32, y: f32, x2: f32, y2: f32, thick: f32, c: Ink) {
        self.path(&[(x, y), (x2, y2)], thick, c, 255)
    }
    pub fn dot(&mut self, x: f32, y: f32, r: f32, c: Ink, a: u8) {
        if let Some(path) = PathBuilder::from_circle(x, y, r) {
            self.fill(&path, c, a);
        }
    }
    pub fn rect(&mut self, x: f32, y: f32, w: f32, h: f32, r: f32, c: Ink) {
        self.panel(x, y, w, h, r, c, 255)
    }
    #[allow(clippy::too_many_arguments)]
    pub fn panel(&mut self, x: f32, y: f32, w: f32, h: f32, r: f32, c: Ink, a: u8) {
        if w > 0. && h > 0. {
            self.fill(&rounded(x, y, w, h, r), c, a)
        }
    }
    pub fn text(&mut self, x: f32, cy: f32, s: &str, size: f32, f: Face, c: Ink) {
        let font = font(f);
        let s2 = self.scale;
        let scaled = font.as_scaled(em(font, size * s2));
        let base = ((cy + self.oy) * s2 + (scaled.ascent() + scaled.descent()) * 0.5).round();
        let mut pen = (x + self.ox) * s2;
        let w = self.image.width() as i32;
        let h = self.image.height() as i32;
        let dst = self.image.data_mut();
        let src = [(c >> 16) as u8, (c >> 8) as u8, c as u8, 255];
        for ch in s.chars() {
            let mut glyph = scaled.scaled_glyph(ch);
            glyph.position = point(pen, base);
            pen += scaled.h_advance(glyph.id);
            let Some(outline) = font.outline_glyph(glyph) else {
                continue;
            };
            let min = outline.px_bounds().min;
            outline.draw(|i, j, v| {
                let px = min.x as i32 + i as i32;
                let py = min.y as i32 + j as i32;
                if px < 0 || py < 0 || px >= w || py >= h {
                    return;
                }
                let at = ((py * w + px) * 4) as usize;
                let a = (255. * v.clamp(0., 1.) + 0.5) as u32;
                for k in 0..4 {
                    dst[at + k] =
                        ((dst[at + k] as u32 * (255 - a) + src[k] as u32 * a + 127) / 255) as u8
                }
            });
        }
    }
    pub fn center(&mut self, x: f32, cy: f32, s: &str, size: f32, f: Face, c: Ink) {
        self.text(x - width(s, size, f) * 0.5, cy, s, size, f, c)
    }
    pub fn right(&mut self, x: f32, cy: f32, s: &str, size: f32, f: Face, c: Ink) {
        self.text(x - width(s, size, f), cy, s, size, f, c)
    }
}
pub fn rounded(x: f32, y: f32, w: f32, h: f32, r: f32) -> Path {
    let r = r.min(w / 2.).min(h / 2.).max(0.);
    let k = 0.5522848 * r;
    let (b, d) = (x + w, y + h);
    let mut p = PathBuilder::new();
    p.move_to(x + r, y);
    p.line_to(b - r, y);
    p.cubic_to(b - r + k, y, b, y + r - k, b, y + r);
    p.line_to(b, d - r);
    p.cubic_to(b, d - r + k, b - r + k, d, b - r, d);
    p.line_to(x + r, d);
    p.cubic_to(x + r - k, d, x, d - r + k, x, d - r);
    p.line_to(x, y + r);
    p.cubic_to(x, y + r - k, x + r - k, y, x + r, y);
    p.close();
    p.finish().unwrap()
}
