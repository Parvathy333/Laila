use std::cell::RefCell;
use std::ffi::c_void;
use std::ptr;

use crate::canvas::{Canvas, Color};
use crate::win32::*;

/// Native GDI grayscale text rasterizer using Segoe UI (zero external crates).
/// Caches the last rasterized bubble mask so animating frames don't churn GDI fonts/DIBs.
pub struct TextRenderer {
    hdc: HDC,
    cache: RefCell<Option<CachedMask>>,
}

struct CachedMask {
    text: String,
    font_px: i32,
    max_w: i32,
    semibold: bool,
    mask: GlyphMask,
}

pub struct GlyphMask {
    pub w: u32,
    pub h: u32,
    pub alpha: Vec<u8>,
}

impl TextRenderer {
    pub fn new() -> Self {
        let hdc = unsafe { CreateCompatibleDC(ptr::null_mut()) };
        Self {
            hdc,
            cache: RefCell::new(None),
        }
    }

    pub fn with_mask<R>(
        &self,
        text: &str,
        font_px: i32,
        max_w: i32,
        semibold: bool,
        f: impl FnOnce(&GlyphMask) -> R,
    ) -> R {
        if let Some(ref c) = *self.cache.borrow() {
            if c.font_px == font_px && c.max_w == max_w && c.semibold == semibold && c.text == text
            {
                return f(&c.mask);
            }
        }
        let mask = self.rasterize(text, font_px, max_w, semibold);
        let result = f(&mask);
        *self.cache.borrow_mut() = Some(CachedMask {
            text: text.to_string(),
            font_px,
            max_w,
            semibold,
            mask,
        });
        result
    }

    pub fn rasterize(&self, text: &str, font_px: i32, max_w: i32, semibold: bool) -> GlyphMask {
        if self.hdc.is_null() || text.is_empty() {
            return GlyphMask {
                w: 1,
                h: 1,
                alpha: vec![0],
            };
        }
        unsafe {
            let face = wide_null("Segoe UI");
            let weight = if semibold { FW_SEMIBOLD } else { FW_NORMAL };
            let font = CreateFontW(
                -font_px.max(10),
                0,
                0,
                0,
                weight,
                0,
                0,
                0,
                DEFAULT_CHARSET,
                OUT_DEFAULT_PRECIS,
                CLIP_DEFAULT_PRECIS,
                ANTIALIASED_QUALITY,
                DEFAULT_PITCH | FF_SWISS,
                face.as_ptr(),
            );
            let old_font = SelectObject(self.hdc, font);

            let wide: Vec<u16> = text.encode_utf16().collect();
            let mut rect = RECT {
                left: 0,
                top: 0,
                right: max_w.max(40),
                bottom: 0,
            };
            DrawTextW(
                self.hdc,
                wide.as_ptr(),
                wide.len() as i32,
                &mut rect,
                DT_CALCRECT | DT_WORDBREAK | DT_NOPREFIX | DT_LEFT,
            );

            let w = (rect.right - rect.left + 4).clamp(1, max_w.max(40) + 4) as u32;
            let h = (rect.bottom - rect.top + 4).clamp(1, 4096) as u32;

            let bmi = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: std::mem::size_of::<BITMAPINFOHEADER>() as DWORD,
                    biWidth: w as LONG,
                    biHeight: -(h as LONG), // top-down DIB
                    biPlanes: 1,
                    biBitCount: 32,
                    biCompression: BI_RGB,
                    biSizeImage: 0,
                    biXPelsPerMeter: 0,
                    biYPelsPerMeter: 0,
                    biClrUsed: 0,
                    biClrImportant: 0,
                },
                bmiColors: [0],
            };
            let mut bits: *mut c_void = ptr::null_mut();
            let bmp = CreateDIBSection(
                self.hdc,
                &bmi,
                DIB_RGB_COLORS,
                &mut bits,
                ptr::null_mut(),
                0,
            );
            if bmp.is_null() || bits.is_null() {
                SelectObject(self.hdc, old_font);
                DeleteObject(font);
                return GlyphMask {
                    w: 1,
                    h: 1,
                    alpha: vec![0],
                };
            }

            let old_bmp = SelectObject(self.hdc, bmp);
            let slice = std::slice::from_raw_parts_mut(bits as *mut u8, (w * h * 4) as usize);
            slice.fill(0);

            SetBkMode(self.hdc, TRANSPARENT);
            SetTextColor(self.hdc, 0x00FF_FFFF); // pure white text on black background
            let mut draw_rc = RECT {
                left: 2,
                top: 1,
                right: w as i32 - 2,
                bottom: h as i32,
            };
            DrawTextW(
                self.hdc,
                wide.as_ptr(),
                wide.len() as i32,
                &mut draw_rc,
                DT_WORDBREAK | DT_NOPREFIX | DT_LEFT,
            );

            // Use green channel as grayscale coverage alpha (0..255).
            let mut alpha = Vec::with_capacity((w * h) as usize);
            for i in 0..(w * h) as usize {
                alpha.push(slice[i * 4 + 1]);
            }

            SelectObject(self.hdc, old_bmp);
            DeleteObject(bmp);
            SelectObject(self.hdc, old_font);
            DeleteObject(font);

            GlyphMask { w, h, alpha }
        }
    }
}

impl Drop for TextRenderer {
    fn drop(&mut self) {
        if !self.hdc.is_null() {
            unsafe {
                DeleteDC(self.hdc);
            }
        }
    }
}

/// Computes the exact height needed for a speech bubble (including padding and tail)
/// using the cached glyph mask so callers can expand the layered overlay upward cleanly.
pub fn measure_bubble_height(tr: &TextRenderer, text: &str, scale: f32) -> f32 {
    let font_px = (13.8 * scale).round() as i32;
    let max_text_w = (248.0 * scale).round() as i32;
    let pad_y = 10.0 * scale;
    let tail_h = 8.0 * scale;
    tr.with_mask(text, font_px, max_text_w, false, |mask| {
        mask.h as f32 + pad_y * 2.0 + tail_h + 6.0 * scale
    })
}

/// Draws a modern, frosted Windows 11-style floating speech card strictly above or below `(anchor_x, anchor_y)`.
pub fn draw_speech_bubble(
    canvas: &mut Canvas,
    tr: &TextRenderer,
    text: &str,
    anchor_x: f32,
    anchor_y: f32,
    scale: f32,
    below: bool,
) {
    let font_px = (13.8 * scale).round() as i32;
    let max_text_w = (248.0 * scale).round() as i32;

    tr.with_mask(text, font_px, max_text_w, false, |mask| {
        let pad_x = 14.0 * scale;
        let pad_y = 10.0 * scale;
        let radius = 14.0 * scale;
        let tail_h = 8.0 * scale;

        let bw = mask.w as f32 + pad_x * 2.0;
        let bh = mask.h as f32 + pad_y * 2.0;

        let bx = (anchor_x - bw * 0.5).clamp(
            4.0 * scale,
            (canvas.w as f32 - bw - 4.0 * scale).max(4.0 * scale),
        );
        // When above Laila, anchor strictly above `anchor_y - tail_h` so the bubble
        // never drops down over her face or into the taskbar.
        let by = if below {
            (anchor_y + tail_h).clamp(
                4.0 * scale,
                (canvas.h as f32 - bh - 4.0 * scale).max(4.0 * scale),
            )
        } else {
            let max_bottom = anchor_y - tail_h;
            (max_bottom - bh).max(4.0 * scale)
        };
        let draw_bh = if below {
            bh
        } else {
            let max_allowed = (anchor_y - tail_h - by).max(24.0 * scale);
            bh.min(max_allowed)
        };

        // Two-pass ambient + contact drop shadow for crisp modern floating depth.
        canvas.fill_rounded_rect(
            bx + 1.5 * scale,
            by + 4.5 * scale,
            bw,
            draw_bh,
            radius + 1.0 * scale,
            Color::rgba(22, 36, 62, 22),
        );
        canvas.fill_rounded_rect(
            bx + 0.5 * scale,
            by + 2.0 * scale,
            bw,
            draw_bh,
            radius,
            Color::rgba(22, 36, 62, 34),
        );

        // Frosted porcelain-white card with delicate ice-blue border.
        let fill = Color::rgba(255, 255, 255, 248);
        let border = Color::rgba(104, 174, 236, 198);
        canvas.fill_rounded_rect(bx, by, bw, draw_bh, radius, fill);
        // Subtle inner top glossy highlight sheen
        canvas.fill_rounded_rect(
            bx + 4.0 * scale,
            by + 1.5 * scale,
            (bw - 8.0 * scale).max(4.0),
            (draw_bh * 0.28).max(3.0 * scale),
            radius * 0.7,
            Color::rgba(232, 244, 255, 90),
        );
        canvas.stroke_rounded_rect(bx, by, bw, draw_bh, radius, 1.3 * scale, border);

        // Speech tail pointing toward Laila (never panic when bubble is narrower than 2*(radius+6)).
        let tx_min = bx + radius + 6.0 * scale;
        let tx_max = bx + bw - radius - 6.0 * scale;
        let tx = if tx_min <= tx_max {
            anchor_x.clamp(tx_min, tx_max)
        } else {
            bx + bw * 0.5
        };
        if below {
            let ty = by + 1.0 * scale;
            canvas.fill_triangle(
                tx - 6.2 * scale,
                ty,
                tx + 6.2 * scale,
                ty,
                tx + 0.8 * scale,
                ty - tail_h,
                border,
            );
            canvas.fill_triangle(
                tx - 4.8 * scale,
                ty + 0.6 * scale,
                tx + 4.8 * scale,
                ty + 0.6 * scale,
                tx + 0.6 * scale,
                ty - tail_h + 1.8 * scale,
                fill,
            );
        } else {
            let ty = by + draw_bh - 1.0 * scale;
            canvas.fill_triangle(
                tx - 6.2 * scale,
                ty,
                tx + 6.2 * scale,
                ty,
                tx + 1.2 * scale,
                ty + tail_h,
                border,
            );
            canvas.fill_triangle(
                tx - 4.8 * scale,
                ty - 0.6 * scale,
                tx + 4.8 * scale,
                ty - 0.6 * scale,
                tx + 1.0 * scale,
                ty + tail_h - 1.8 * scale,
                fill,
            );
        }

        // Crisp dark slate ink text (clipped vertically to never bleed past the card bottom)
        let ink = Color::rgb(32, 42, 64);
        let max_text_rows = ((draw_bh - pad_y * 2.0).max(1.0).floor() as u32).min(mask.h);
        let max_len = (max_text_rows as usize)
            .saturating_mul(mask.w as usize)
            .min(mask.alpha.len());
        let alpha_slice = &mask.alpha[..max_len];
        canvas.blit_alpha_mask(
            (bx + pad_x).round() as i32,
            (by + pad_y).round() as i32,
            mask.w,
            max_text_rows,
            alpha_slice,
            ink,
        );
    });
}
