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

    #[inline]
    fn clamp_bounds(&self, min_x: f32, max_x: f32, min_y: f32, max_y: f32) -> (i32, i32, i32, i32) {
        let w = self.w as i32;
        let h = self.h as i32;
        (
            (min_x.floor() as i32).clamp(0, w),
            (max_x.ceil() as i32).clamp(-1, w - 1),
            (min_y.floor() as i32).clamp(0, h),
            (max_y.ceil() as i32).clamp(-1, h - 1),
        )
    }

    pub fn fill_circle(&mut self, cx: f32, cy: f32, r: f32, c: Color) {
        if r <= 0.05 {
            return;
        }
        let (min_x, max_x, min_y, max_y) =
            self.clamp_bounds(cx - r - 1.5, cx + r + 1.5, cy - r - 1.5, cy + r + 1.5);
        for y in min_y..=max_y {
            let dy = y as f32 + 0.5 - cy;
            let dy2 = dy * dy;
            for x in min_x..=max_x {
                let dx = x as f32 + 0.5 - cx;
                let d = (dx * dx + dy2).sqrt() - r;
                let cov = (0.5 - d).clamp(0.0, 1.0);
                if cov > 0.0 {
                    self.blend_px(x, y, c, cov);
                }
            }
        }
    }

    /// Soft 3D shaded ellipse (top-left key light + smooth falloff + subtle bottom-right bounce rim)
    /// for a warm vinyl-toy / Pixar figurine feel using zero external crates.
    #[allow(clippy::too_many_arguments)] // Drawing primitive with explicit coordinates.
    pub fn fill_ellipse_3d(
        &mut self,
        cx: f32,
        cy: f32,
        rx: f32,
        ry: f32,
        base: Color,
        highlight: Color,
        shadow: Color,
    ) {
        if rx <= 0.1 || ry <= 0.1 {
            return;
        }
        let (min_x, max_x, min_y, max_y) =
            self.clamp_bounds(cx - rx - 1.5, cx + rx + 1.5, cy - ry - 1.5, cy + ry + 1.5);
        let avg_r = rx.min(ry);
        let inv_rx = 1.0 / rx;
        let inv_ry = 1.0 / ry;
        let lerp_u8 = |a: u8, b: u8, t: f32| -> u8 {
            (a as f32 + (b as f32 - a as f32) * t)
                .round()
                .clamp(0.0, 255.0) as u8
        };
        for y in min_y..=max_y {
            let ny = (y as f32 + 0.5 - cy) * inv_ry;
            let ny2 = ny * ny;
            for x in min_x..=max_x {
                let nx = (x as f32 + 0.5 - cx) * inv_rx;
                let r2 = nx * nx + ny2;
                let dist = r2.sqrt();
                let d = (dist - 1.0) * avg_r;
                let cov = (0.5 - d).clamp(0.0, 1.0);
                if cov <= 0.0 {
                    continue;
                }
                let nz = (1.0 - r2).max(0.0).sqrt();
                // Key light from top-left (-0.42, -0.55, 0.72)
                let ndotl = (nx * -0.42 + ny * -0.55 + nz * 0.72).clamp(-1.0, 1.0);
                let col = if ndotl > 0.0 {
                    let t = (ndotl * 0.85).powf(1.35);
                    Color::rgba(
                        lerp_u8(base.r, highlight.r, t),
                        lerp_u8(base.g, highlight.g, t),
                        lerp_u8(base.b, highlight.b, t),
                        base.a,
                    )
                } else {
                    let t = (-ndotl * 0.82).clamp(0.0, 1.0);
                    Color::rgba(
                        lerp_u8(base.r, shadow.r, t),
                        lerp_u8(base.g, shadow.g, t),
                        lerp_u8(base.b, shadow.b, t),
                        base.a,
                    )
                };
                self.blend_px(x, y, col, cov);
            }
        }
    }

    pub fn fill_ellipse(&mut self, cx: f32, cy: f32, rx: f32, ry: f32, c: Color) {
        if rx <= 0.1 || ry <= 0.1 {
            return;
        }
        let (min_x, max_x, min_y, max_y) =
            self.clamp_bounds(cx - rx - 1.5, cx + rx + 1.5, cy - ry - 1.5, cy + ry + 1.5);
        let avg_r = rx.min(ry);
        let inv_rx = 1.0 / rx;
        let inv_ry = 1.0 / ry;
        for y in min_y..=max_y {
            let ny = (y as f32 + 0.5 - cy) * inv_ry;
            let ny2 = ny * ny;
            for x in min_x..=max_x {
                let nx = (x as f32 + 0.5 - cx) * inv_rx;
                let dist = (nx * nx + ny2).sqrt();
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
        let (min_x, max_x, min_y, max_y) =
            self.clamp_bounds(x - 1.5, x + w + 1.5, y - 1.5, y + h + 1.5);
        for py in min_y..=max_y {
            let dy = (py as f32 + 0.5 - cy).abs() - hy;
            let dy_out = dy.max(0.0);
            let dy_out2 = dy_out * dy_out;
            for px in min_x..=max_x {
                let dx = (px as f32 + 0.5 - cx).abs() - hx;
                let dx_out = dx.max(0.0);
                let d = (dx_out * dx_out + dy_out2).sqrt() + dx.max(dy).min(0.0) - rr;
                let cov = (0.5 - d).clamp(0.0, 1.0);
                if cov > 0.0 {
                    self.blend_px(px, py, c, cov);
                }
            }
        }
    }

    #[allow(clippy::too_many_arguments)] // Drawing primitive with explicit coordinates.
    pub fn stroke_rounded_rect(
        &mut self,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        r: f32,
        thickness: f32,
        c: Color,
    ) {
        let rr = r.min(w * 0.5).min(h * 0.5).max(0.0);
        let hx = w * 0.5 - rr;
        let hy = h * 0.5 - rr;
        let cx = x + w * 0.5;
        let cy = y + h * 0.5;
        let ht = thickness * 0.5;
        let pad = thickness + 1.5;
        let (min_x, max_x, min_y, max_y) =
            self.clamp_bounds(x - pad, x + w + pad, y - pad, y + h + pad);
        for py in min_y..=max_y {
            let dy = (py as f32 + 0.5 - cy).abs() - hy;
            let dy_out = dy.max(0.0);
            let dy_out2 = dy_out * dy_out;
            for px in min_x..=max_x {
                let dx = (px as f32 + 0.5 - cx).abs() - hx;
                let dx_out = dx.max(0.0);
                let d = ((dx_out * dx_out + dy_out2).sqrt() + dx.max(dy).min(0.0) - rr).abs() - ht;
                let cov = (0.5 - d).clamp(0.0, 1.0);
                if cov > 0.0 {
                    self.blend_px(px, py, c, cov);
                }
            }
        }
    }

    #[allow(clippy::too_many_arguments)] // Drawing primitive with explicit coordinates.
    pub fn fill_triangle(
        &mut self,
        ax: f32,
        ay: f32,
        bx: f32,
        by: f32,
        cx: f32,
        cy: f32,
        col: Color,
    ) {
        let (min_x, max_x, min_y, max_y) = self.clamp_bounds(
            ax.min(bx).min(cx) - 1.0,
            ax.max(bx).max(cx) + 1.0,
            ay.min(by).min(cy) - 1.0,
            ay.max(by).max(cy) + 1.0,
        );
        let edge = |x0: f32, y0: f32, x1: f32, y1: f32, px: f32, py: f32| -> f32 {
            (px - x0) * (y1 - y0) - (py - y0) * (x1 - x0)
        };
        let area = edge(ax, ay, bx, by, cx, cy);
        if area.abs() < 0.001 {
            return;
        }
        let sgn = area.signum();
        let inv_l0 = sgn / (bx - ax).hypot(by - ay).max(0.001);
        let inv_l1 = sgn / (cx - bx).hypot(cy - by).max(0.001);
        let inv_l2 = sgn / (ax - cx).hypot(ay - cy).max(0.001);
        for y in min_y..=max_y {
            let py = y as f32 + 0.5;
            for x in min_x..=max_x {
                let px = x as f32 + 0.5;
                let d0 = edge(ax, ay, bx, by, px, py) * inv_l0;
                let d1 = edge(bx, by, cx, cy, px, py) * inv_l1;
                let d2 = edge(cx, cy, ax, ay, px, py) * inv_l2;
                let cov = (d0.min(d1).min(d2) + 0.5).clamp(0.0, 1.0);
                if cov > 0.0 {
                    self.blend_px(x, y, col, cov);
                }
            }
        }
    }

    pub fn draw_capsule(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, radius: f32, c: Color) {
        let pad = radius + 2.0;
        let (min_x, max_x, min_y, max_y) = self.clamp_bounds(
            x0.min(x1) - pad,
            x0.max(x1) + pad,
            y0.min(y1) - pad,
            y0.max(y1) + pad,
        );
        let vx = x1 - x0;
        let vy = y1 - y0;
        let inv_vv = 1.0 / (vx * vx + vy * vy).max(0.0001);
        for y in min_y..=max_y {
            let py = y as f32 + 0.5 - y0;
            for x in min_x..=max_x {
                let px = x as f32 + 0.5 - x0;
                let t = ((px * vx + py * vy) * inv_vv).clamp(0.0, 1.0);
                let ex = px - vx * t;
                let ey = py - vy * t;
                let d = (ex * ex + ey * ey).sqrt() - radius;
                let cov = (0.5 - d).clamp(0.0, 1.0);
                if cov > 0.0 {
                    self.blend_px(x, y, c, cov);
                }
            }
        }
    }

    pub fn blit_alpha_mask(
        &mut self,
        dst_x: i32,
        dst_y: i32,
        mw: u32,
        mh: u32,
        alpha: &[u8],
        c: Color,
    ) {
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
