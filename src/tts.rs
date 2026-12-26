#![allow(non_snake_case)]

use std::ffi::c_void;
use std::ptr;

use crate::win32::wide_null;

// Audio output:
// 1) Primary: Groq Orpheus neural WAV played via WinMM waveOut (parses RIFF chunks properly,
//    handles LIST/metadata chunks and 24 kHz PCM reliably on Bluetooth headsets like CMF Buds 2a).
// 2) Fallback: Lazy Windows SAPI 5 (only if no Groq key is saved yet).

type HWAVEOUT = *mut c_void;
const WAVE_MAPPER: u32 = u32::MAX;
const WAVE_FORMAT_PCM: u16 = 1;
const CALLBACK_NULL: u32 = 0;

#[repr(C)]
struct WAVEFORMATEX {
    wFormatTag: u16,
    nChannels: u16,
    nSamplesPerSec: u32,
    nAvgBytesPerSec: u32,
    nBlockAlign: u16,
    wBitsPerSample: u16,
    cbSize: u16,
}

#[repr(C)]
struct WAVEHDR {
    lpData: *mut u8,
    dwBufferLength: u32,
    dwBytesRecorded: u32,
    dwUser: usize,
    dwFlags: u32,
    dwLoops: u32,
    lpNext: *mut WAVEHDR,
    reserved: usize,
}

#[link(name = "winmm")]
extern "system" {
    fn waveOutOpen(
        phwo: *mut HWAVEOUT,
        uDeviceID: u32,
        pwfx: *const WAVEFORMATEX,
        dwCallback: usize,
        dwInstance: usize,
        fdwOpen: u32,
    ) -> u32;
    fn waveOutPrepareHeader(hwo: HWAVEOUT, pwh: *mut WAVEHDR, cbwh: u32) -> u32;
    fn waveOutWrite(hwo: HWAVEOUT, pwh: *mut WAVEHDR, cbwh: u32) -> u32;
    fn waveOutReset(hwo: HWAVEOUT) -> u32;
    fn waveOutUnprepareHeader(hwo: HWAVEOUT, pwh: *mut WAVEHDR, cbwh: u32) -> u32;
    fn waveOutClose(hwo: HWAVEOUT) -> u32;
}

const WHDR_DONE: u32 = 0x0000_0001;

/// Parses a WAV byte stream by scanning RIFF chunks to find `fmt ` and `data`,
/// returning `(format, data_offset, data_len)` so callers can play in-place without cloning.
fn parse_wav_pcm(wav: &[u8]) -> Option<(WAVEFORMATEX, usize, usize)> {
    if wav.len() < 12 || &wav[0..4] != b"RIFF" || &wav[8..12] != b"WAVE" {
        return None;
    }
    let mut pos = 12usize;
    let mut fmt_out: Option<WAVEFORMATEX> = None;
    let mut pcm_range: Option<(usize, usize)> = None;

    while pos + 8 <= wav.len() {
        let id = &wav[pos..pos + 4];
        let sz = u32::from_le_bytes([wav[pos + 4], wav[pos + 5], wav[pos + 6], wav[pos + 7]]) as usize;
        let payload_start = pos + 8;
        if payload_start > wav.len() {
            break;
        }
        let payload_end = payload_start.saturating_add(sz).min(wav.len());

        if id == b"fmt " && payload_end - payload_start >= 16 {
            let f = &wav[payload_start..payload_end];
            let wFormatTag = u16::from_le_bytes([f[0], f[1]]);
            let nChannels = u16::from_le_bytes([f[2], f[3]]);
            let nSamplesPerSec = u32::from_le_bytes([f[4], f[5], f[6], f[7]]);
            let nAvgBytesPerSec = u32::from_le_bytes([f[8], f[9], f[10], f[11]]);
            let nBlockAlign = u16::from_le_bytes([f[12], f[13]]);
            let wBitsPerSample = u16::from_le_bytes([f[14], f[15]]);
            if wFormatTag == WAVE_FORMAT_PCM && nChannels > 0 && nSamplesPerSec > 0 && wBitsPerSample > 0 {
                fmt_out = Some(WAVEFORMATEX {
                    wFormatTag,
                    nChannels,
                    nSamplesPerSec,
                    nAvgBytesPerSec,
                    nBlockAlign,
                    wBitsPerSample,
                    cbSize: 0,
                });
            }
        } else if id == b"data" {
            // Handle streaming WAVs where chunk size might be 0xFFFFFFFF or truncated.
            let end = if sz == 0xFFFF_FFFF || sz == 0 || payload_end > wav.len() {
                wav.len()
            } else {
                payload_end
            };
            pcm_range = Some((payload_start, end.saturating_sub(payload_start)));
            if fmt_out.is_some() {
                break;
            }
        }

        // Chunks are word-aligned (even byte boundaries).
        let step = 8usize.saturating_add(sz.saturating_add(sz & 1));
        if step == 0 || pos.checked_add(step).is_none() {
            break;
        }
        pos += step;
    }

    match (fmt_out, pcm_range) {
        (Some(fmt), Some((off, len))) if len > 0 => Some((fmt, off, len)),
        _ => None,
    }
}

// --- Minimal SAPI 5 fallback COM bindings ---

#[repr(C)]
#[derive(Clone, Copy)]
struct GUID {
    data1: u32,
    data2: u16,
    data3: u16,
    data4: [u8; 8],
}

const CLSID_SP_VOICE: GUID = GUID {
    data1: 0x96749377,
    data2: 0x3391,
    data3: 0x11D2,
    data4: [0x9E, 0xE3, 0x00, 0xC0, 0x4F, 0x79, 0x73, 0x96],
};
const IID_ISP_VOICE: GUID = GUID {
    data1: 0x6C44DF74,
    data2: 0x72B9,
    data3: 0x4992,
    data4: [0xA1, 0xEC, 0xEF, 0x99, 0x6E, 0x04, 0x22, 0xD4],
};
const COINIT_APARTMENTTHREADED: u32 = 0x2;
const CLSCTX_ALL: u32 = 0x1 | 0x2 | 0x4 | 0x10;
const SPF_ASYNC: u32 = 1;
const SPF_PURGEBEFORESPEAK: u32 = 2;
const SPF_IS_XML: u32 = 8;

#[link(name = "ole32")]
extern "system" {
    fn CoInitializeEx(pvReserved: *mut c_void, dwCoInit: u32) -> i32;
    fn CoUninitialize();
    fn CoCreateInstance(
        rclsid: *const GUID,
        pUnkOuter: *mut c_void,
        dwClsContext: u32,
        riid: *const GUID,
        ppv: *mut *mut c_void,
    ) -> i32;
}

pub struct Voice {
    voice: *mut c_void,
    com_init: bool,
    stop_flag: std::sync::Arc<std::sync::atomic::AtomicBool>,
}

impl Voice {
    pub fn new() -> Self {
        Self {
            voice: ptr::null_mut(),
            com_init: false,
            stop_flag: std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false)),
        }
    }

    /// Plays neural WAV bytes on a tiny one-shot thread via WinMM waveOut.
    /// Correctly handles LIST/metadata chunks and routes directly to the active output device.
    pub fn play_wav_async(&mut self, wav: Vec<u8>) {
        self.stop_flag.store(true, std::sync::atomic::Ordering::SeqCst);
        let new_flag = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        self.stop_flag = new_flag.clone();

        std::thread::spawn(move || {
            let Some((fmt, pcm_off, pcm_len)) = parse_wav_pcm(&wav) else {
                return;
            };
            let mut wav = wav;
            let mut hwo: HWAVEOUT = ptr::null_mut();
            unsafe {
                if waveOutOpen(&mut hwo, WAVE_MAPPER, &fmt, 0, 0, CALLBACK_NULL) != 0 || hwo.is_null() {
                    return;
                }
                let mut hdr = WAVEHDR {
                    lpData: wav.as_mut_ptr().add(pcm_off),
                    dwBufferLength: pcm_len as u32,
                    dwBytesRecorded: 0,
                    dwUser: 0,
                    dwFlags: 0,
                    dwLoops: 0,
                    lpNext: ptr::null_mut(),
                    reserved: 0,
                };
                let hsz = std::mem::size_of::<WAVEHDR>() as u32;
                if waveOutPrepareHeader(hwo, &mut hdr, hsz) == 0 {
                    if waveOutWrite(hwo, &mut hdr, hsz) == 0 {
                        while (hdr.dwFlags & WHDR_DONE) == 0 {
                            if new_flag.load(std::sync::atomic::Ordering::SeqCst) {
                                waveOutReset(hwo);
                                break;
                            }
                            std::thread::sleep(std::time::Duration::from_millis(15));
                        }
                    }
                    waveOutUnprepareHeader(hwo, &mut hdr, hsz);
                }
                waveOutClose(hwo);
            }
        });
    }

    fn ensure_init(&mut self) -> bool {
        if !self.voice.is_null() {
            return true;
        }
        unsafe {
            let hr = CoInitializeEx(ptr::null_mut(), COINIT_APARTMENTTHREADED);
            if hr >= 0 {
                self.com_init = true;
            }
            let mut obj: *mut c_void = ptr::null_mut();
            let hr2 = CoCreateInstance(
                &CLSID_SP_VOICE,
                ptr::null_mut(),
                CLSCTX_ALL,
                &IID_ISP_VOICE,
                &mut obj,
            );
            if hr2 >= 0 && !obj.is_null() {
                self.voice = obj;
                true
            } else {
                false
            }
        }
    }

    fn escape_xml(s: &str) -> String {
        let mut out = String::with_capacity(s.len());
        for ch in s.chars() {
            match ch {
                '&' => out.push_str("&amp;"),
                '<' => out.push_str("&lt;"),
                '>' => out.push_str("&gt;"),
                '"' => out.push_str("&quot;"),
                _ => out.push(ch),
            }
        }
        out
    }

    pub fn speak(&mut self, text: &str) {
        if text.trim().is_empty() || !self.ensure_init() {
            return;
        }
        let xml = format!(
            "<voice required=\"Gender=Female\"><rate speed=\"1\"><pitch absmiddle=\"+2\">{}</pitch></rate></voice>",
            Self::escape_xml(text),
        );
        let w = wide_null(&xml);
        unsafe {
            let vtbl = *(self.voice as *mut *mut *const c_void);
            let speak_fn: extern "system" fn(*mut c_void, *const u16, u32, *mut u32) -> i32 =
                std::mem::transmute(*vtbl.add(20));
            let hr = speak_fn(
                self.voice,
                w.as_ptr(),
                SPF_ASYNC | SPF_PURGEBEFORESPEAK | SPF_IS_XML,
                ptr::null_mut(),
            );
            // If no female voice matched the XML filter, retry with default system voice so we never stay mute.
            if hr < 0 {
                let plain = wide_null(text);
                let _ = speak_fn(
                    self.voice,
                    plain.as_ptr(),
                    SPF_ASYNC | SPF_PURGEBEFORESPEAK,
                    ptr::null_mut(),
                );
            }
        }
    }

    pub fn stop(&mut self) {
        self.stop_flag.store(true, std::sync::atomic::Ordering::SeqCst);
        if self.voice.is_null() {
            return;
        }
        let empty = wide_null("");
        unsafe {
            let vtbl = *(self.voice as *mut *mut *const c_void);
            let speak_fn: extern "system" fn(*mut c_void, *const u16, u32, *mut u32) -> i32 =
                std::mem::transmute(*vtbl.add(20));
            let _ = speak_fn(
                self.voice,
                empty.as_ptr(),
                SPF_ASYNC | SPF_PURGEBEFORESPEAK | SPF_IS_XML,
                ptr::null_mut(),
            );
        }
    }
}

impl Drop for Voice {
    fn drop(&mut self) {
        self.stop_flag.store(true, std::sync::atomic::Ordering::SeqCst);
        unsafe {
            if !self.voice.is_null() {
                let vtbl = *(self.voice as *mut *mut *const c_void);
                let release_fn: extern "system" fn(*mut c_void) -> u32 =
                    std::mem::transmute(*vtbl.add(2));
                release_fn(self.voice);
                self.voice = ptr::null_mut();
            }
            if self.com_init {
                CoUninitialize();
                self.com_init = false;
            }
        }
    }
}
