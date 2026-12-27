#![allow(non_snake_case)]

use std::ffi::c_void;
use std::ptr;

use crate::win32::{
    CreateCompatibleDC, CreateDIBSection, DeleteDC, DeleteObject, GetWindowTextLengthW,
    GetWindowTextW, SelectObject, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS, DWORD,
    HDC, HWND, LONG,
};

// Zero-dependency, one-shot screen capture (Win32 GDI) + uncompressed PNG + Base64 encoder.
// Never runs continuously; caller always asks explicit user permission first.

const SRCCOPY: DWORD = 0x00CC_0020;
const HALFTONE: i32 = 4;
const SM_CXSCREEN: i32 = 0;
const SM_CYSCREEN: i32 = 1;

#[link(name = "user32")]
extern "system" {
    fn GetDC(hwnd: HWND) -> HDC;
    fn ReleaseDC(hwnd: HWND, hdc: HDC) -> i32;
    fn GetSystemMetrics(nIndex: i32) -> i32;
    fn GetForegroundWindow() -> HWND;
}

#[link(name = "gdi32")]
extern "system" {
    fn SetStretchBltMode(hdc: HDC, mode: i32) -> i32;
    fn StretchBlt(
        hdcDest: HDC,
        xDest: i32,
        yDest: i32,
        wDest: i32,
        hDest: i32,
        hdcSrc: HDC,
        xSrc: i32,
        ySrc: i32,
        wSrc: i32,
        hSrc: i32,
        rop: DWORD,
    ) -> i32;
}

/// Returns the title of the currently active foreground window (best-effort).
pub fn active_window_title() -> String {
    unsafe {
        let hwnd = GetForegroundWindow();
        if hwnd.is_null() {
            return String::new();
        }
        let len = GetWindowTextLengthW(hwnd);
        if len <= 0 {
            return String::new();
        }
        let mut buf = vec![0u16; (len + 1) as usize];
        let copied = GetWindowTextW(hwnd, buf.as_mut_ptr(), buf.len() as i32);
        String::from_utf16_lossy(&buf[..copied.max(0) as usize])
            .trim()
            .to_string()
    }
}

/// Detects natural typed/spoken requests asking Laila to look at the screen.
pub fn is_screen_query(raw: &str) -> bool {
    let l = raw.trim().to_ascii_lowercase();
    const PHRASES: &[&str] = &[
        "look at my screen",
        "check my screen",
        "see my screen",
        "read my screen",
        "scan my screen",
        "what's on my screen",
        "whats on my screen",
        "what is on my screen",
        "on my screen",
        "what am i doing",
        "what am i working on",
        "what's open",
        "whats open",
        "what is open",
        "what i opened",
        "what did i open",
        "read this page",
        "what do you see",
        "look at this",
        "read unread",
        "unread email",
        "unread mail",
        "check my email",
        "check my gmail",
        "read my email",
        "read my gmail",
    ];
    PHRASES.iter().any(|p| l.contains(p))
}

/// Captures the primary display downscaled to fit within `(max_w, max_h)` and returns base64 PNG.
pub fn capture_screen_png_base64(max_w: u32, max_h: u32) -> Result<String, String> {
    unsafe {
        let src_w = GetSystemMetrics(SM_CXSCREEN).max(1) as u32;
        let src_h = GetSystemMetrics(SM_CYSCREEN).max(1) as u32;

        // Preserve aspect ratio within max_w × max_h so text stays legible and upload stays tiny.
        let scale = (max_w as f32 / src_w as f32).min(max_h as f32 / src_h as f32).min(1.0);
        let dst_w = ((src_w as f32 * scale).round() as u32).max(16);
        let dst_h = ((src_h as f32 * scale).round() as u32).max(16);

        let screen_dc = GetDC(ptr::null_mut());
        if screen_dc.is_null() {
            return Err("Could not access screen DC.".to_string());
        }
        let mem_dc = CreateCompatibleDC(screen_dc);
        if mem_dc.is_null() {
            ReleaseDC(ptr::null_mut(), screen_dc);
            return Err("Could not create capture DC.".to_string());
        }

        let bmi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as DWORD,
                biWidth: dst_w as LONG,
                biHeight: -(dst_h as LONG), // top-down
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
        let dib = CreateDIBSection(mem_dc, &bmi, DIB_RGB_COLORS, &mut bits, ptr::null_mut(), 0);
        if dib.is_null() || bits.is_null() {
            DeleteDC(mem_dc);
            ReleaseDC(ptr::null_mut(), screen_dc);
            return Err("Could not allocate capture bitmap.".to_string());
        }

        let old_bmp = SelectObject(mem_dc, dib);
        SetStretchBltMode(mem_dc, HALFTONE);
        let ok = StretchBlt(
            mem_dc,
            0,
            0,
            dst_w as i32,
            dst_h as i32,
            screen_dc,
            0,
            0,
            src_w as i32,
            src_h as i32,
            SRCCOPY,
        );

        let rgb = if ok != 0 {
            let bgra = std::slice::from_raw_parts(bits as *const u8, (dst_w * dst_h * 4) as usize);
            let mut out = Vec::with_capacity((dst_w * dst_h * 3) as usize);
            for px in bgra.chunks_exact(4) {
                out.push(px[2]); // R
                out.push(px[1]); // G
                out.push(px[0]); // B
            }
            Some(out)
        } else {
            None
        };

        SelectObject(mem_dc, old_bmp);
        DeleteObject(dib);
        DeleteDC(mem_dc);
        ReleaseDC(ptr::null_mut(), screen_dc);

        let rgb = rgb.ok_or_else(|| "Screen capture failed.".to_string())?;
        let png = encode_rgb_png(dst_w, dst_h, &rgb);
        Ok(base64_encode(&png))
    }
}

/// Pure-Rust PNG encoder using valid zlib stored DEFLATE blocks (zero external crates).
pub fn encode_rgb_png(w: u32, h: u32, rgb: &[u8]) -> Vec<u8> {
    let row_bytes = (w as usize) * 3;
    let mut raw = Vec::with_capacity((row_bytes + 1) * (h as usize));
    for y in 0..h as usize {
        raw.push(0); // filter byte: None
        let start = y * row_bytes;
        raw.extend_from_slice(&rgb[start..start + row_bytes]);
    }

    // Wrap raw scanlines in zlib header + stored DEFLATE blocks + Adler-32 checksum.
    let mut zlib = Vec::with_capacity(raw.len() + 64);
    zlib.push(0x78); // CMF: deflate, 32K window
    zlib.push(0x01); // FLG: no dict, check bits valid (0x7801 % 31 == 0)

    let max_block = 65_535usize;
    let mut pos = 0usize;
    while pos < raw.len() {
        let len = (raw.len() - pos).min(max_block);
        let is_final = pos + len == raw.len();
        zlib.push(if is_final { 1 } else { 0 });
        let l16 = len as u16;
        zlib.extend_from_slice(&l16.to_le_bytes());
        zlib.extend_from_slice(&(!l16).to_le_bytes());
        zlib.extend_from_slice(&raw[pos..pos + len]);
        pos += len;
    }
    zlib.extend_from_slice(&adler32(&raw).to_be_bytes());

    let mut png = Vec::with_capacity(zlib.len() + 64);
    png.extend_from_slice(b"\x89PNG\r\n\x1a\n");

    let mut ihdr = Vec::with_capacity(13);
    ihdr.extend_from_slice(&w.to_be_bytes());
    ihdr.extend_from_slice(&h.to_be_bytes());
    ihdr.push(8); // bit depth
    ihdr.push(2); // color type: RGB
    ihdr.push(0); // compression
    ihdr.push(0); // filter
    ihdr.push(0); // interlace
    write_png_chunk(&mut png, b"IHDR", &ihdr);
    write_png_chunk(&mut png, b"IDAT", &zlib);
    write_png_chunk(&mut png, b"IEND", &[]);
    png
}

fn write_png_chunk(out: &mut Vec<u8>, chunk_type: &[u8; 4], data: &[u8]) {
    out.extend_from_slice(&(data.len() as u32).to_be_bytes());
    out.extend_from_slice(chunk_type);
    out.extend_from_slice(data);
    let mut crc = 0xFFFF_FFFFu32;
    crc = crc32_update(crc, chunk_type);
    crc = crc32_update(crc, data);
    out.extend_from_slice(&(!crc).to_be_bytes());
}

fn crc32_update(mut crc: u32, bytes: &[u8]) -> u32 {
    for &b in bytes {
        crc ^= b as u32;
        for _ in 0..8 {
            let mask = (crc & 1).wrapping_neg();
            crc = (crc >> 1) ^ (0xEDB8_8320 & mask);
        }
    }
    crc
}

fn adler32(bytes: &[u8]) -> u32 {
    const MOD: u32 = 65_521;
    let mut a: u32 = 1;
    let mut b: u32 = 0;
    for &byte in bytes {
        a = (a + byte as u32) % MOD;
        b = (b + a) % MOD;
    }
    (b << 16) | a
}

pub fn base64_encode(input: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(((input.len() + 2) / 3) * 4);
    for chunk in input.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = if chunk.len() > 1 { chunk[1] as u32 } else { 0 };
        let b2 = if chunk.len() > 2 { chunk[2] as u32 } else { 0 };
        let triple = (b0 << 16) | (b1 << 8) | b2;
        out.push(TABLE[((triple >> 18) & 0x3F) as usize] as char);
        out.push(TABLE[((triple >> 12) & 0x3F) as usize] as char);
        if chunk.len() > 1 {
            out.push(TABLE[((triple >> 6) & 0x3F) as usize] as char);
        } else {
            out.push('=');
        }
        if chunk.len() > 2 {
            out.push(TABLE[(triple & 0x3F) as usize] as char);
        } else {
            out.push('=');
        }
    }
    out
}

/// Zero-dependency Base64 decoder (used for Gemini TTS `audio/wav` responses).
pub fn base64_decode(input: &str) -> Vec<u8> {
    fn val(b: u8) -> Option<u8> {
        match b {
            b'A'..=b'Z' => Some(b - b'A'),
            b'a'..=b'z' => Some(b - b'a' + 26),
            b'0'..=b'9' => Some(b - b'0' + 52),
            b'+' | b'-' => Some(62),
            b'/' | b'_' => Some(63),
            _ => None,
        }
    }
    let mut out = Vec::with_capacity(input.len() * 3 / 4);
    let mut buf: u32 = 0;
    let mut bits: u8 = 0;
    for b in input.bytes() {
        if b == b'=' {
            break;
        }
        if let Some(v) = val(b) {
            buf = (buf << 6) | v as u32;
            bits += 6;
            if bits >= 8 {
                bits -= 8;
                out.push(((buf >> bits) & 0xFF) as u8);
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encodes_base64_and_valid_png_header() {
        assert_eq!(base64_encode(b"Laila"), "TGFpbGE=");
        let rgb = vec![122u8, 108, 218, 255, 255, 255, 0, 0, 0, 82, 186, 202];
        let png = encode_rgb_png(2, 2, &rgb);
        assert_eq!(&png[..8], b"\x89PNG\r\n\x1a\n");
        assert!(png.windows(4).any(|w| w == b"IHDR"));
        assert!(png.windows(4).any(|w| w == b"IDAT"));
        assert!(png.windows(4).any(|w| w == b"IEND"));
    }

    #[test]
    fn detects_screen_vision_queries() {
        assert!(is_screen_query("Look at my screen and tell me what I'm doing"));
        assert!(is_screen_query("what's on my screen?"));
        assert!(!is_screen_query("set a timer for 5 minutes"));
    }
}
