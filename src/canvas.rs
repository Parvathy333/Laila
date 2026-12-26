/// Tiny premultiplied-BGRA software canvas with anti-aliased SDF primitives.
/// Zero external crates; designed specifically for Win32 UpdateLayeredWindow.

#[derive(Clone, Copy)]
pub struct Color {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

impl Color {
    pub const fn rgba(r: u8, g: u8, b: u8, a: u8) -> Self {
        Self { r, g, b, a }
    }
    pub const fn rgb(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b, a: 255 }
    }
}

pub struct Canvas {
    pub w: u32,
    pub h: u32,
    /// Premultiplied BGRA pixels, top-down.
    pub data: Vec<u8>,
}

impl Canvas {
    pub fn new(w: u32, h: u32) -> Self {
        Self {
            w,
            h,
            data: vec![0u8; (w * h * 4) as usize],
        }
    }

    pub fn clear(&mut self) {
        self.data.fill(0);
    }

    #[inline]
    pub fn blend_px(&mut self, x: i32, y: i32, c: Color, cov: f32) {
        if x < 0 || y < 0 || x >= self.w as i32 || y >= self.h as i32 || cov <= 0.001 {
            return;
        }
        let sa = ((c.a as f32 / 255.0) * cov.clamp(0.0, 1.0)).clamp(0.0, 1.0);
        if sa <= 0.001 {
            return;
        }
        let inv = 1.0 - sa;
        let idx = ((y as u32 * self.w + x as u32) * 4) as usize;
        let db = self.data[idx] as f32 / 255.0;
        let dg = self.data[idx + 1] as f32 / 255.0;
        let dr = self.data[idx + 2] as f32 / 255.0;
        let da = self.data[idx + 3] as f32 / 255.0;

        let sr = (c.r as f32 / 255.0) * sa;
        let sg = (c.g as f32 / 255.0) * sa;
        let sb = (c.b as f32 / 255.0) * sa;

        self.data[idx] = ((sb + db * inv) * 255.0).round().clamp(0.0, 255.0) as u8;
        self.data[idx + 1] = ((sg + dg * inv) * 255.0).round().clamp(0.0, 255.0) as u8;
        self.data[idx + 2] = ((sr + dr * inv) * 255.0).round().clamp(0.0, 255.0) as u8;
        self.data[idx + 3] = ((sa + da * inv) * 255.0).round().clamp(0.0, 255.0) as u8;
    }

    pub fn fill_circle(&mut self, cx: f32, cy: f32, r: f32, c: Color) {
        let min_x = (cx - r - 1.5).floor() as i32;
        let max_x = (cx + r + 1.5).ceil() as i32;
        let min_y = (cy - r - 1.5).floor() as i32;
        let max_y = (cy + r + 1.5).ceil() as i32;
        for y in min_y..=max_y {
            for x in min_x..=max_x {
                let d = ((x as f32 + 0.5 - cx).powi(2) + (y as f32 + 0.5 - cy).powi(2)).sqrt() - r;
                let cov = (0.5 - d).clamp(0.0, 1.0);
                if cov > 0.0 {
                    self.blend_px(x, y, c, cov);
                }
            }
        }
    }

    pub fn fill_ellipse(&mut self, cx: f32, cy: f32, rx: f32, ry: f32, c: Color) {
        if rx <= 0.1 || ry <= 0.1 {
            return;
        }
        let min_x = (cx - rx - 1.5).floor() as i32;
        let max_x = (cx + rx + 1.5).ceil() as i32;
        let min_y = (cy - ry - 1.5).floor() as i32;
        let max_y = (cy + ry + 1.5).ceil() as i32;
        let avg_r = rx.min(ry);
        for y in min_y..=max_y {
            for x in min_x..=max_x {
                let nx = (x as f32 + 0.5 - cx) / rx;
                let ny = (y as f32 + 0.5 - cy) / ry;
                let dist = (nx * nx + ny * ny).sqrt();
                let d = (dist - 1.0) * avg_r;
                let cov = (0.5 - d).clamp(0.0, 1.0);
                if cov > 0.0 {
                    self.blend_px(x, y, c, cov);
                }
            }
        }
    }

    pub fn fill_rounded_rect(&mut self, x: f32, y: f32, w: f32, h: f32, r: f32, c: Color) {
        let rr = r.min(w * 0.5).min(h * 0.5).max(0.0);
        let hx = w * 0.5 - rr;
        let hy = h * 0.5 - rr;
        let cx = x + w * 0.5;
        let cy = y + h * 0.5;
        let min_x = (x - 1.5).floor() as i32;
        let max_x = (x + w + 1.5).ceil() as i32;
        let min_y = (y - 1.5).floor() as i32;
        let max_y = (y + h + 1.5).ceil() as i32;
        for py in min_y..=max_y {
            for px in min_x..=max_x {
                let dx = (px as f32 + 0.5 - cx).abs() - hx;
                let dy = (py as f32 + 0.5 - cy).abs() - hy;
                let outside = (dx.max(0.0).powi(2) + dy.max(0.0).powi(2)).sqrt();
                let inside = dx.max(dy).min(0.0);
                let d = outside + inside - rr;
                let cov = (0.5 - d).clamp(0.0, 1.0);
                if cov > 0.0 {
                    self.blend_px(px, py, c, cov);
                }
            }
        }
    }

    pub fn stroke_rounded_rect(&mut self, x: f32, y: f32, w: f32, h: f32, r: f32, thickness: f32, c: Color) {
        let rr = r.min(w * 0.5).min(h * 0.5).max(0.0);
        let hx = w * 0.5 - rr;
        let hy = h * 0.5 - rr;
        let cx = x + w * 0.5;
        let cy = y + h * 0.5;
        let ht = thickness * 0.5;
        let min_x = (x - thickness - 1.5).floor() as i32;
        let max_x = (x + w + thickness + 1.5).ceil() as i32;
        let min_y = (y - thickness - 1.5).floor() as i32;
        let max_y = (y + h + thickness + 1.5).ceil() as i32;
        for py in min_y..=max_y {
            for px in min_x..=max_x {
                let dx = (px as f32 + 0.5 - cx).abs() - hx;
                let dy = (py as f32 + 0.5 - cy).abs() - hy;
                let outside = (dx.max(0.0).powi(2) + dy.max(0.0).powi(2)).sqrt();
                let inside = dx.max(dy).min(0.0);
                let d = (outside + inside - rr).abs() - ht;
                let cov = (0.5 - d).clamp(0.0, 1.0);
                if cov > 0.0 {
                    self.blend_px(px, py, c, cov);
                }
            }
        }
    }

    pub fn fill_triangle(&mut self, ax: f32, ay: f32, bx: f32, by: f32, cx: f32, cy: f32, col: Color) {
        let min_x = ax.min(bx).min(cx).floor() as i32 - 1;
        let max_x = ax.max(bx).max(cx).ceil() as i32 + 1;
        let min_y = ay.min(by).min(cy).floor() as i32 - 1;
        let max_y = ay.max(by).max(cy).ceil() as i32 + 1;
        let edge = |x0: f32, y0: f32, x1: f32, y1: f32, px: f32, py: f32| -> f32 {
            (px - x0) * (y1 - y0) - (py - y0) * (x1 - x0)
        };
        let area = edge(ax, ay, bx, by, cx, cy);
        if area.abs() < 0.001 {
            return;
        }
        let sgn = area.signum();
        let l0 = ((bx - ax).hypot(by - ay)).max(0.001);
        let l1 = ((cx - bx).hypot(cy - by)).max(0.001);
        let l2 = ((ax - cx).hypot(ay - cy)).max(0.001);
        for y in min_y..=max_y {
            for x in min_x..=max_x {
                let px = x as f32 + 0.5;
                let py = y as f32 + 0.5;
                let d0 = edge(ax, ay, bx, by, px, py) * sgn / l0;
                let d1 = edge(bx, by, cx, cy, px, py) * sgn / l1;
                let d2 = edge(cx, cy, ax, ay, px, py) * sgn / l2;
                let d = d0.min(d1).min(d2);
                let cov = (d + 0.5).clamp(0.0, 1.0);
                if cov > 0.0 {
                    self.blend_px(x, y, col, cov);
                }
            }
        }
    }

    pub fn draw_capsule(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, radius: f32, c: Color) {
        let min_x = x0.min(x1).floor() as i32 - radius.ceil() as i32 - 2;
        let max_x = x0.max(x1).ceil() as i32 + radius.ceil() as i32 + 2;
        let min_y = y0.min(y1).floor() as i32 - radius.ceil() as i32 - 2;
        let max_y = y0.max(y1).ceil() as i32 + radius.ceil() as i32 + 2;
        let vx = x1 - x0;
        let vy = y1 - y0;
        let vv = (vx * vx + vy * vy).max(0.0001);
        for y in min_y..=max_y {
            for x in min_x..=max_x {
                let px = x as f32 + 0.5 - x0;
                let py = y as f32 + 0.5 - y0;
                let t = ((px * vx + py * vy) / vv).clamp(0.0, 1.0);
                let d = (px - vx * t).hypot(py - vy * t) - radius;
                let cov = (0.5 - d).clamp(0.0, 1.0);
                if cov > 0.0 {
                    self.blend_px(x, y, c, cov);
                }
            }
        }
    }

    pub fn blit_alpha_mask(&mut self, dst_x: i32, dst_y: i32, mw: u32, mh: u32, alpha: &[u8], c: Color) {
        for my in 0..mh {
            let py = dst_y + my as i32;
            for mx in 0..mw {
                let a = alpha[(my * mw + mx) as usize];
                if a > 0 {
                    self.blend_px(dst_x + mx as i32, py, c, a as f32 / 255.0);
                }
            }
        }
    }
}
