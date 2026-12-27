use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

#[derive(Clone, Copy)]
struct Rgba {
    r: f32,
    g: f32,
    b: f32,
    a: f32,
}

impl Rgba {
    const fn new(r: u8, g: u8, b: u8, a: u8) -> Self {
        Self {
            r: r as f32 / 255.0,
            g: g as f32 / 255.0,
            b: b as f32 / 255.0,
            a: a as f32 / 255.0,
        }
    }
}

struct Img {
    size: u32,
    px: Vec<[f32; 4]>, // non-premultiplied RGBA 0..1
}

impl Img {
    fn new(size: u32) -> Self {
        Self {
            size,
            px: vec![[0.0; 4]; (size * size) as usize],
        }
    }

    fn blend(&mut self, x: i32, y: i32, c: Rgba, cov: f32) {
        if x < 0 || y < 0 || x >= self.size as i32 || y >= self.size as i32 || cov <= 0.001 {
            return;
        }
        let sa = (c.a * cov).clamp(0.0, 1.0);
        if sa <= 0.001 {
            return;
        }
        let idx = (y as u32 * self.size + x as u32) as usize;
        let d = self.px[idx];
        let da = d[3];
        let out_a = sa + da * (1.0 - sa);
        if out_a <= 0.0001 {
            return;
        }
        self.px[idx] = [
            (c.r * sa + d[0] * da * (1.0 - sa)) / out_a,
            (c.g * sa + d[1] * da * (1.0 - sa)) / out_a,
            (c.b * sa + d[2] * da * (1.0 - sa)) / out_a,
            out_a,
        ];
    }

    fn circle(&mut self, cx: f32, cy: f32, r: f32, c: Rgba) {
        let s = self.size as i32;
        for y in 0..s {
            for x in 0..s {
                let d = (x as f32 + 0.5 - cx).hypot(y as f32 + 0.5 - cy) - r;
                let cov = (0.5 - d).clamp(0.0, 1.0);
                if cov > 0.0 {
                    self.blend(x, y, c, cov);
                }
            }
        }
    }

    fn ellipse(&mut self, cx: f32, cy: f32, rx: f32, ry: f32, c: Rgba) {
        let s = self.size as i32;
        let avg = rx.min(ry);
        for y in 0..s {
            for x in 0..s {
                let nx = (x as f32 + 0.5 - cx) / rx;
                let ny = (y as f32 + 0.5 - cy) / ry;
                let d = ((nx * nx + ny * ny).sqrt() - 1.0) * avg;
                let cov = (0.5 - d).clamp(0.0, 1.0);
                if cov > 0.0 {
                    self.blend(x, y, c, cov);
                }
            }
        }
    }

    fn rounded_rect(&mut self, x: f32, y: f32, w: f32, h: f32, r: f32, c: Rgba) {
        let s = self.size as i32;
        let rr = r.min(w * 0.5).min(h * 0.5);
        let hx = w * 0.5 - rr;
        let hy = h * 0.5 - rr;
        let cx = x + w * 0.5;
        let cy = y + h * 0.5;
        for py in 0..s {
            for px in 0..s {
                let dx = (px as f32 + 0.5 - cx).abs() - hx;
                let dy = (py as f32 + 0.5 - cy).abs() - hy;
                let d = dx.max(0.0).hypot(dy.max(0.0)) + dx.max(dy).min(0.0) - rr;
                let cov = (0.5 - d).clamp(0.0, 1.0);
                if cov > 0.0 {
                    self.blend(px, py, c, cov);
                }
            }
        }
    }

    #[allow(clippy::too_many_arguments)] // Drawing primitive with explicit coordinates.
    fn triangle(&mut self, ax: f32, ay: f32, bx: f32, by: f32, cx: f32, cy: f32, c: Rgba) {
        let s = self.size as i32;
        let edge = |x0: f32, y0: f32, x1: f32, y1: f32, px: f32, py: f32| {
            (px - x0) * (y1 - y0) - (py - y0) * (x1 - x0)
        };
        let area = edge(ax, ay, bx, by, cx, cy);
        if area.abs() < 0.001 {
            return;
        }
        let sgn = area.signum();
        let l0 = (bx - ax).hypot(by - ay).max(0.001);
        let l1 = (cx - bx).hypot(cy - by).max(0.001);
        let l2 = (ax - cx).hypot(ay - cy).max(0.001);
        for y in 0..s {
            for x in 0..s {
                let px = x as f32 + 0.5;
                let py = y as f32 + 0.5;
                let d0 = edge(ax, ay, bx, by, px, py) * sgn / l0;
                let d1 = edge(bx, by, cx, cy, px, py) * sgn / l1;
                let d2 = edge(cx, cy, ax, ay, px, py) * sgn / l2;
                let cov = (d0.min(d1).min(d2) + 0.5).clamp(0.0, 1.0);
                if cov > 0.0 {
                    self.blend(x, y, c, cov);
                }
            }
        }
    }

    fn capsule(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, r: f32, c: Rgba) {
        let s = self.size as i32;
        let vx = x1 - x0;
        let vy = y1 - y0;
        let vv = (vx * vx + vy * vy).max(0.0001);
        for y in 0..s {
            for x in 0..s {
                let px = x as f32 + 0.5 - x0;
                let py = y as f32 + 0.5 - y0;
                let t = ((px * vx + py * vy) / vv).clamp(0.0, 1.0);
                let d = (px - vx * t).hypot(py - vy * t) - r;
                let cov = (0.5 - d).clamp(0.0, 1.0);
                if cov > 0.0 {
                    self.blend(x, y, c, cov);
                }
            }
        }
    }

    /// Encodes as bottom-up 32-bit BGRA BMP image data for an ICO directory entry.
    fn to_ico_bmp(&self) -> Vec<u8> {
        let s = self.size;
        let and_row = s.div_ceil(32) * 4;
        let mut out = Vec::with_capacity(40 + (s * s * 4 + and_row * s) as usize);
        // BITMAPINFOHEADER (height is doubled to include AND mask)
        out.extend_from_slice(&40u32.to_le_bytes());
        out.extend_from_slice(&(s as i32).to_le_bytes());
        out.extend_from_slice(&((s * 2) as i32).to_le_bytes());
        out.extend_from_slice(&1u16.to_le_bytes()); // planes
        out.extend_from_slice(&32u16.to_le_bytes()); // bpp
        out.extend_from_slice(&0u32.to_le_bytes()); // BI_RGB
        out.extend_from_slice(&(s * s * 4).to_le_bytes());
        out.extend_from_slice(&0i32.to_le_bytes());
        out.extend_from_slice(&0i32.to_le_bytes());
        out.extend_from_slice(&0u32.to_le_bytes());
        out.extend_from_slice(&0u32.to_le_bytes());
        // Bottom-up BGRA pixels
        for y in (0..s).rev() {
            for x in 0..s {
                let p = self.px[(y * s + x) as usize];
                out.push((p[2] * 255.0).round().clamp(0.0, 255.0) as u8);
                out.push((p[1] * 255.0).round().clamp(0.0, 255.0) as u8);
                out.push((p[0] * 255.0).round().clamp(0.0, 255.0) as u8);
                out.push((p[3] * 255.0).round().clamp(0.0, 255.0) as u8);
            }
        }
        // Empty AND mask (alpha channel handles transparency)
        out.resize(out.len() + (and_row * s) as usize, 0);
        out
    }
}

fn render_laila_icon(size: u32) -> Img {
    let mut img = Img::new(size);
    let u = size as f32 / 64.0;
    let cx = 32.0 * u;

    // Soft rounded violet app badge
    let bg_dark = Rgba::new(88, 72, 178, 255);
    let bg_main = Rgba::new(122, 108, 218, 255);
    let bg_hi = Rgba::new(158, 146, 242, 200);
    let outline = Rgba::new(38, 40, 58, 255);
    let face = Rgba::new(255, 252, 249, 255);
    let ear_inner = Rgba::new(248, 162, 186, 255);
    let cheek = Rgba::new(248, 146, 166, 195);
    let scarf = Rgba::new(82, 186, 202, 255);
    let scarf_hi = Rgba::new(146, 224, 234, 255);
    let eye = Rgba::new(38, 41, 62, 255);
    let white = Rgba::new(255, 255, 255, 255);

    img.rounded_rect(2.0 * u, 2.0 * u, 60.0 * u, 60.0 * u, 16.0 * u, bg_dark);
    img.rounded_rect(3.0 * u, 3.0 * u, 58.0 * u, 56.5 * u, 15.0 * u, bg_main);
    img.ellipse(cx - 10.0 * u, 14.0 * u, 22.0 * u, 10.0 * u, bg_hi);

    // Cute cat ears
    img.triangle(
        13.0 * u,
        30.0 * u,
        19.0 * u,
        9.0 * u,
        29.0 * u,
        21.0 * u,
        outline,
    );
    img.triangle(
        15.8 * u,
        28.0 * u,
        19.5 * u,
        13.5 * u,
        26.8 * u,
        21.5 * u,
        white,
    );
    img.triangle(
        17.8 * u,
        26.0 * u,
        19.8 * u,
        17.5 * u,
        24.4 * u,
        22.0 * u,
        ear_inner,
    );

    img.triangle(
        51.0 * u,
        30.0 * u,
        45.0 * u,
        9.0 * u,
        35.0 * u,
        21.0 * u,
        outline,
    );
    img.triangle(
        48.2 * u,
        28.0 * u,
        44.5 * u,
        13.5 * u,
        37.2 * u,
        21.5 * u,
        white,
    );
    img.triangle(
        46.2 * u,
        26.0 * u,
        44.2 * u,
        17.5 * u,
        39.6 * u,
        22.0 * u,
        ear_inner,
    );

    // Head
    img.ellipse(cx, 35.5 * u, 20.8 * u, 17.6 * u, outline);
    img.ellipse(cx, 35.5 * u, 18.6 * u, 15.4 * u, face);

    // Hair tuft
    img.ellipse(cx, 23.0 * u, 13.5 * u, 5.2 * u, bg_main);
    img.circle(24.5 * u, 25.0 * u, 4.2 * u, bg_main);
    img.circle(39.5 * u, 25.0 * u, 4.2 * u, bg_main);
    img.capsule(24.0 * u, 22.0 * u, 30.0 * u, 21.0 * u, 1.3 * u, bg_hi);

    // Cheeks
    img.ellipse(21.0 * u, 39.8 * u, 3.6 * u, 2.2 * u, cheek);
    img.ellipse(43.0 * u, 39.8 * u, 3.6 * u, 2.2 * u, cheek);

    // Eyes
    for side in [-1.0_f32, 1.0_f32] {
        let ex = cx + side * 7.6 * u;
        let ey = 35.0 * u;
        img.ellipse(ex, ey, 3.3 * u, 4.2 * u, eye);
        img.ellipse(ex, ey + 1.4 * u, 1.9 * u, 1.3 * u, bg_hi);
        img.circle(ex - 1.0 * u, ey - 1.4 * u, 1.25 * u, white);
    }

    // Smile
    img.capsule(29.0 * u, 41.2 * u, cx, 43.2 * u, 1.15 * u, eye);
    img.capsule(cx, 43.2 * u, 35.0 * u, 41.2 * u, 1.15 * u, eye);

    // Teal scarf collar
    img.rounded_rect(17.5 * u, 49.0 * u, 29.0 * u, 8.2 * u, 4.1 * u, outline);
    img.rounded_rect(19.2 * u, 50.6 * u, 25.6 * u, 5.0 * u, 2.5 * u, scarf);
    img.rounded_rect(22.0 * u, 51.3 * u, 13.0 * u, 1.8 * u, 0.9 * u, scarf_hi);

    img
}

fn write_ico(path: &Path, sizes: &[u32]) -> std::io::Result<()> {
    let images: Vec<(u32, Vec<u8>)> = sizes
        .iter()
        .map(|&s| (s, render_laila_icon(s).to_ico_bmp()))
        .collect();

    let count = images.len() as u16;
    let mut data = Vec::new();
    // ICONDIR
    data.extend_from_slice(&0u16.to_le_bytes()); // reserved
    data.extend_from_slice(&1u16.to_le_bytes()); // type = icon
    data.extend_from_slice(&count.to_le_bytes());

    let mut offset = 6u32 + (images.len() as u32) * 16u32;
    for (s, bmp) in &images {
        let dim = if *s >= 256 { 0u8 } else { *s as u8 };
        data.push(dim);
        data.push(dim);
        data.push(0); // color count
        data.push(0); // reserved
        data.extend_from_slice(&1u16.to_le_bytes()); // planes
        data.extend_from_slice(&32u16.to_le_bytes()); // bpp
        data.extend_from_slice(&(bmp.len() as u32).to_le_bytes());
        data.extend_from_slice(&offset.to_le_bytes());
        offset += bmp.len() as u32;
    }
    for (_, bmp) in images {
        data.extend_from_slice(&bmp);
    }
    fs::write(path, data)
}

fn find_rc_exe() -> Option<PathBuf> {
    let kits_root = Path::new(r"C:\Program Files (x86)\Windows Kits\10\bin");
    if !kits_root.is_dir() {
        return None;
    }
    let mut versions: Vec<PathBuf> = fs::read_dir(kits_root)
        .ok()?
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.is_dir())
        .collect();
    versions.sort();
    for ver in versions.into_iter().rev() {
        let candidate = ver.join("x64").join("rc.exe");
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    None
}

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let out_dir = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR missing"));
    let ico_path = out_dir.join("laila.ico");
    write_ico(&ico_path, &[16, 32, 48, 64]).expect("failed to generate laila.ico");

    let rc_path = out_dir.join("laila.rc");
    let ico_escaped = ico_path.display().to_string().replace('\\', "\\\\");
    fs::write(&rc_path, format!("1 ICON \"{}\"\n", ico_escaped)).expect("failed to write laila.rc");

    let res_path = out_dir.join("laila.res");
    let rc_exe = find_rc_exe().unwrap_or_else(|| PathBuf::from("rc.exe"));
    if let Ok(status) = Command::new(rc_exe)
        .arg("/nologo")
        .arg("/fo")
        .arg(&res_path)
        .arg(&rc_path)
        .status()
    {
        if status.success() && res_path.is_file() {
            println!("cargo:rustc-link-arg-bins={}", res_path.display());
        }
    }
}
