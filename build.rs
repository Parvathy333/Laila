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
    let pearl = Rgba::new(252, 254, 255, 255);
    let cream = Rgba::new(236, 244, 255, 255);
    let frost = Rgba::new(204, 224, 248, 255);
    let wing_pink = Rgba::new(232, 220, 248, 242);
    let outline = Rgba::new(88, 114, 152, 255);
    let cheek = Rgba::new(255, 166, 190, 175);
    let eye_dark = Rgba::new(16, 46, 86, 255);
    let iris_mid = Rgba::new(48, 162, 244, 255);
    let iris_glow = Rgba::new(134, 226, 255, 255);
    let pupil = Rgba::new(10, 20, 42, 255);
    let mouth = Rgba::new(72, 92, 126, 255);

    // Subtle ground contact shadow (transparent background — no square badge box!)
    img.oval((32., 58.), (19., 4.2), 0., Rgba::new(15, 28, 52, 68));

    // Cute lifted iridescent wings behind body
    for side in [-1., 1.] {
        let x = |offset: f32| 32. + side * offset;
        img.oval((x(21.), 42.), (10.5, 6.2), -side * 0.42, outline);
        img.oval((x(20.6), 42.2), (9.2, 5.0), -side * 0.42, wing_pink);
        img.oval((x(18.5), 44.5), (7.6, 3.8), -side * 0.18, pearl);
    }

    // Swept-back ear crests & tiny upper nubs matching Laila's desktop avatar
    for side in [-1., 1.] {
        let x = |offset: f32| 32. + side * offset;
        img.oval((x(18.), 12.5), (4.6, 10.5), side * 0.78, outline);
        img.oval((x(17.7), 12.9), (3.4, 9.2), side * 0.78, pearl);
        img.oval((x(11.5), 7.8), (2.7, 5.8), side * 0.36, outline);
        img.oval((x(11.3), 8.2), (1.8, 4.7), side * 0.36, frost);
    }

    // Chubby body with tiny outline so Laila pops on both light and dark taskbars
    img.oval((32., 46.5), (17.5, 13.0), 0., outline);
    img.oval((32., 46.3), (16.0, 11.7), 0., cream);
    img.oval((32., 47.0), (11.5, 8.8), 0., pearl);

    // Cute little paws tucked in front
    for side in [-1., 1.] {
        let x = |offset: f32| 32. + side * offset;
        img.oval((x(9.5), 55.2), (6.0, 4.2), 0., outline);
        img.oval((x(9.5), 55.0), (4.8, 3.1), 0., pearl);
    }

    // Round cute pearlescent head
    img.oval((32., 26.8), (21.8, 17.8), 0., outline);
    img.oval((32., 26.6), (20.2, 16.3), 0., pearl);
    img.oval((32., 22.8), (15.5, 9.5), 0., Rgba::new(255, 255, 255, 210));

    // Big glossy round icy sky-blue eyes
    for side in [-1., 1.] {
        let x = |offset: f32| 32. + side * offset;
        img.circle(x(9.6) * u, 26.8 * u, 7.6 * u, eye_dark);
        img.circle(x(9.6) * u, 27.1 * u, 6.4 * u, iris_mid);
        img.oval((x(9.6), 29.6), (5.0, 3.3), 0., iris_glow);
        img.circle(x(9.6) * u, 27.0 * u, 3.8 * u, pupil);
        img.circle((x(9.6) - 2.3) * u, 24.4 * u, 2.3 * u, pearl);
        if size >= 24 {
            img.circle((x(9.6) + 2.2) * u, 29.2 * u, 1.0 * u, pearl);
        }
    }

    // Soft rosy cheeks
    for side in [-1., 1.] {
        let x = |offset: f32| 32. + side * offset;
        img.oval((x(15.2), 34.4), (4.2, 2.3), 0., cheek);
    }

    // Cute smile & tiny nostrils
    if size >= 24 {
        for side in [-1., 1.] {
            let x = |offset: f32| 32. + side * offset;
            img.circle(x(2.0) * u, 32.4 * u, 0.85 * u, mouth);
        }
        img.capsule(28.0 * u, 36.2 * u, 32.0 * u, 38.6 * u, 0.9 * u, mouth);
        img.capsule(32.0 * u, 38.6 * u, 36.0 * u, 36.2 * u, 0.9 * u, mouth);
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
