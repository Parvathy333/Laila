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

    // Rotated ellipses in a 64-unit design space keep the swept fins legible at tray size.
    fn oval(&mut self, center: (f32, f32), radii: (f32, f32), angle: f32, color: Rgba) {
        let unit = self.size as f32 / 64.;
        let (sin, cos) = angle.sin_cos();
        for y in 0..self.size as i32 {
            for x in 0..self.size as i32 {
                let dx = (x as f32 + 0.5) / unit - center.0;
                let dy = (y as f32 + 0.5) / unit - center.1;
                let d = ((dx * cos + dy * sin) / radii.0).hypot((dy * cos - dx * sin) / radii.1);
                self.blend(
                    x,
                    y,
                    color,
                    (0.5 + (1. - d) * radii.0.min(radii.1) * unit).clamp(0., 1.),
                );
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
    let pearl = Rgba::new(250, 253, 255, 255);
    let frost = Rgba::new(200, 226, 255, 255);
    let shade = Rgba::new(144, 179, 224, 255);
    let ink = Rgba::new(10, 32, 69, 255);
    img.rounded_rect(u, u, 62. * u, 62. * u, 16. * u, ink);
    img.rounded_rect(
        2. * u,
        2. * u,
        60. * u,
        59. * u,
        15. * u,
        Rgba::new(38, 80, 145, 255),
    );
    img.oval((32., 30.), (29., 26.), 0., Rgba::new(69, 144, 202, 255));
    for side in [-1., 1.] {
        let x = |offset: f32| 32. + side * offset;
        // Paired swept crests and smaller lateral fins.
        img.oval((x(17.), 17.), (5.7, 13.7), side * 0.72, frost);
        img.oval((x(17.), 17.), (3.4, 10.7), side * 0.72, shade);
        img.oval((x(22.), 28.), (9.6, 4.4), -side * 0.57, pearl);
        img.oval((x(23.), 38.), (7.5, 3.8), side * 0.18, frost);
    }
    img.oval((32., 35.), (24., 19.8), 0., shade);
    img.oval((32., 33.), (23.8, 18.7), 0., frost);
    img.oval((32., 31.), (22.4, 16.8), 0., pearl);
    img.oval((32., 44.), (13.8, 8.1), 0., pearl);
    for side in [-1., 1.] {
        let x = |offset: f32| 32. + side * offset;
        img.oval((x(12.), 34.), (8.9, 6.9), -side * 0.46, ink);
        img.oval(
            (x(12.), 34.6),
            (7.1, 6.1),
            -side * 0.46,
            Rgba::new(39, 171, 244, 255),
        );
        img.oval(
            (x(12.), 36.8),
            (5.8, 3.7),
            -side * 0.46,
            Rgba::new(119, 239, 255, 255),
        );
        img.oval((x(10.8), 34.), (4.2, 5.8), -side * 0.24, ink);
        img.circle((x(10.8) - 1.3) * u, 31.5 * u, 1.84 * u, pearl);
        if size >= 32 {
            img.oval((x(3.1), 42.), (1.25, 0.8), -side * 0.45, shade);
            img.oval((x(4.2), 21.), (1.5, 2.6), side * 0.54, frost);
            img.capsule(
                32. * u,
                47.7 * u,
                x(6.) * u,
                46.2 * u,
                0.72 * u,
                Rgba::new(73, 107, 155, 255),
            );
        }
    }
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
