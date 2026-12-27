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
    let hi = Rgba::new(255, 255, 255, 255);
    let white = Rgba::new(248, 250, 255, 255);
    let ice = Rgba::new(206, 220, 244, 255);
    let rim = Rgba::new(142, 162, 196, 255);
    let wing = Rgba::new(236, 244, 255, 248);
    let eye_mid = Rgba::new(52, 174, 246, 255);
    let eye_glow = Rgba::new(172, 236, 255, 255);
    let pupil = Rgba::new(14, 22, 34, 255);
    let nose = Rgba::new(222, 178, 202, 235);
    let claw = Rgba::new(138, 154, 182, 255);

    // Subtle soft ground shadow (transparent background — no square badge!)
    img.oval((32., 58.5), (20., 4.0), 0., Rgba::new(24, 34, 58, 66));

    // Arched pure-white / ice-blue dragon wings resting gracefully along flanks
    for side in [-1., 1.] {
        let x = |offset: f32| 32. + side * offset;
        img.oval((x(21.), 45.5), (9.0, 5.8), -side * 0.45, wing);
        img.capsule(x(11.) * u, 44.5 * u, x(18.5) * u, 37.5 * u, 2.1 * u, ice);
        img.capsule(x(18.5) * u, 37.5 * u, x(28.5) * u, 46.2 * u, 1.8 * u, ice);
        img.capsule(x(11.) * u, 44.0 * u, x(18.5) * u, 37.0 * u, 1.4 * u, hi);
        img.capsule(x(18.5) * u, 37.0 * u, x(28.5) * u, 45.7 * u, 1.15 * u, hi);
    }

    // Iconic wide-spaced plump curved pure-white Light Fury top ear-nubs
    for side in [-1., 1.] {
        let x = |offset: f32| 32. + side * offset;
        img.capsule(x(12.2) * u, 16.5 * u, x(12.0) * u, 9.2 * u, 4.7 * u, ice);
        img.capsule(x(12.0) * u, 9.2 * u, x(8.4) * u, 7.6 * u, 4.0 * u, ice);
        img.capsule(x(12.2) * u, 16.0 * u, x(12.0) * u, 8.8 * u, 3.8 * u, white);
        img.capsule(x(12.0) * u, 8.8 * u, x(8.4) * u, 7.2 * u, 3.2 * u, white);
        img.circle(x(10.0) * u, 7.6 * u, 1.8 * u, hi);

        // Cute plump rounded cheek-flap sitting neatly beside upper head
        img.capsule(x(18.5) * u, 22.4 * u, x(23.2) * u, 18.0 * u, 3.1 * u, ice);
        img.capsule(x(18.5) * u, 22.0 * u, x(23.2) * u, 17.6 * u, 2.4 * u, white);
    }

    // Seated plush snow-white torso & front legs with tiny cool silver-slate toe nubs
    img.oval((32., 46.5), (16.5, 13.5), 0., ice);
    img.oval((32., 46.1), (15.0, 12.2), 0., white);
    img.oval((32., 45.2), (10.5, 9.2), 0., hi);
    for side in [-1., 1.] {
        let x = |offset: f32| 32. + side * offset;
        img.oval((x(7.4), 54.5), (5.5, 3.4), 0., ice);
        img.oval((x(7.4), 54.2), (4.6, 2.7), 0., white);
        for k in [-1., 0., 1.] {
            img.circle((x(7.4) + k * 2.2) * u, 56.2 * u, 1.05 * u, claw);
        }
    }

    // Smooth pure snow-white Light Fury head
    img.oval((32., 27.2), (21.6, 16.4), 0., ice);
    img.oval((32., 26.8), (20.4, 15.3), 0., white);
    img.oval((30., 22.5), (13.8, 8.2), 0., Rgba::new(255, 255, 255, 235));

    // Vibrant sky-cyan crystalline Light Fury eyes with deep glossy pupils
    for side in [-1., 1.] {
        let x = |offset: f32| 32. + side * offset;
        img.circle(x(9.4) * u, 27.0 * u, 6.9 * u, ice);
        img.circle(x(9.4) * u, 27.0 * u, 5.9 * u, eye_mid);
        img.oval((x(9.4), 29.2), (4.5, 2.8), 0., eye_glow);
        img.circle(x(9.4) * u, 27.0 * u, 3.8 * u, pupil);
        img.circle((x(9.4) - 1.9) * u, 24.8 * u, 2.0 * u, hi);
        if size >= 24 {
            img.circle((x(9.4) + 1.8) * u, 29.1 * u, 0.9 * u, hi);
        }
    }

    // Tiny lilac-pink nose & sweet gentle smile
    if size >= 24 {
        img.oval((32., 32.4), (2.4, 1.3), 0., nose);
        img.capsule(24.5 * u, 36.2 * u, 32.0 * u, 37.6 * u, 0.72 * u, rim);
        img.capsule(32.0 * u, 37.6 * u, 39.5 * u, 36.2 * u, 0.72 * u, rim);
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
