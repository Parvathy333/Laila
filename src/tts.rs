#![allow(clippy::upper_case_acronyms)] // Match the Windows SDK type names.
#![allow(non_snake_case)]

use std::ffi::c_void;
use std::ptr;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use crate::win32::{CloseHandle, HANDLE};

type HWAVEOUT = *mut c_void;
const WAVE_MAPPER: u32 = u32::MAX;
const WAVE_FORMAT_PCM: u16 = 1;
const CALLBACK_EVENT: u32 = 0x0005_0000;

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

#[link(name = "kernel32")]
extern "system" {
    fn CreateEventW(attrs: *mut c_void, manual: i32, initial: i32, name: *const u16) -> HANDLE;
    fn SetEvent(event: HANDLE) -> i32;
    fn ResetEvent(event: HANDLE) -> i32;
    fn WaitForMultipleObjects(count: u32, events: *const HANDLE, all: i32, ms: u32) -> u32;
}

struct Event(usize);
impl Event {
    fn new() -> Option<Self> {
        let h = unsafe { CreateEventW(ptr::null_mut(), 1, 0, ptr::null()) };
        (!h.is_null()).then_some(Self(h as usize))
    }
    fn raw(&self) -> HANDLE {
        self.0 as HANDLE
    }
}
impl Drop for Event {
    fn drop(&mut self) {
        unsafe {
            CloseHandle(self.raw());
        }
    }
}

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
        let sz =
            u32::from_le_bytes([wav[pos + 4], wav[pos + 5], wav[pos + 6], wav[pos + 7]]) as usize;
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
            if wFormatTag == WAVE_FORMAT_PCM
                && nChannels > 0
                && nSamplesPerSec > 0
                && wBitsPerSample > 0
            {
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

// Each playback owns the WAV and header until WinMM releases them. A new turn
// signals the previous stop event even if its worker has not yet started.
#[derive(Default)]
pub struct Voice {
    stop: Option<Arc<Event>>,
    playing: Option<Arc<AtomicBool>>,
}
impl Voice {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn is_playing(&self) -> bool {
        self.playing
            .as_ref()
            .is_some_and(|p| p.load(Ordering::Acquire))
    }
    pub fn stop(&mut self) {
        if let Some(event) = self.stop.take() {
            unsafe {
                SetEvent(event.raw());
            }
        }
        if let Some(p) = self.playing.take() {
            p.store(false, Ordering::Release);
        }
    }
    /// Starts async playback and returns the parsed WAV duration in seconds (if valid).
    pub fn play_wav_async(&mut self, wav: Vec<u8>) -> Option<f32> {
        self.stop();
        let dur = parse_wav_pcm(&wav)
            .map(|(fmt, _, len)| len as f32 / fmt.nAvgBytesPerSec.max(1) as f32);
        let Some(event) = Event::new() else {
            return None;
        };
        let stop = Arc::new(event);
        let playing = Arc::new(AtomicBool::new(true));
        self.stop = Some(stop.clone());
        self.playing = Some(playing.clone());
        let spawned = std::thread::Builder::new()
            .name("playback".into())
            .spawn(move || {
                play(wav, stop);
                playing.store(false, Ordering::Release);
            });
        if spawned.is_err() {
            self.playing = None;
            return None;
        }
        dur
    }
}
impl Drop for Voice {
    fn drop(&mut self) {
        self.stop();
    }
}

fn play(mut wav: Vec<u8>, stop: Arc<Event>) -> bool {
    let Some((fmt, offset, len)) = parse_wav_pcm(&wav) else {
        return false;
    };
    let Some(done) = Event::new() else {
        return false;
    };
    let mut finished = false;
    let mut hwo = ptr::null_mut();
    let events = [stop.raw(), done.raw()];
    let size = std::mem::size_of::<WAVEHDR>() as u32;
    let timeout =
        (len as u64 * 1000 / fmt.nAvgBytesPerSec.max(1) as u64 + 5000).min(120_000) as u32;
    unsafe {
        if WaitForMultipleObjects(1, events.as_ptr(), 0, 0) == 0 {
            return false;
        }
        if waveOutOpen(&mut hwo, WAVE_MAPPER, &fmt, done.0, 0, CALLBACK_EVENT) != 0 || hwo.is_null()
        {
            return false;
        }
        let mut hdr: Box<WAVEHDR> = Box::new(std::mem::zeroed());
        hdr.lpData = wav.as_mut_ptr().add(offset);
        hdr.dwBufferLength = len as u32;
        let header = &raw mut *hdr;
        if waveOutPrepareHeader(hwo, header, size) == 0 {
            ResetEvent(done.raw()); // Clear the device-open signal before queueing.
            if waveOutWrite(hwo, header, size) == 0 {
                finished = WaitForMultipleObjects(2, events.as_ptr(), 0, timeout) == 1;
                waveOutReset(hwo);
            }
            if waveOutUnprepareHeader(hwo, header, size) != 0 {
                // A disconnected driver may retain a queued header. Never free live buffers.
                if waveOutClose(hwo) != 0 {
                    std::mem::forget((hdr, wav, done));
                }
                return false;
            }
        }
        waveOutClose(hwo) == 0 && finished
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn truncated_wav_is_rejected() {
        for n in 0..50 {
            assert!(parse_wav_pcm(&vec![0; n]).is_none());
        }
    }

    #[test]
    #[ignore = "Uses the configured Azure Speech account and local audio output"]
    fn azure_playback_smoke() {
        let key = crate::secrets::load_key("azure_speech").expect("Azure key missing");
        let region = crate::config::Config::load().azure_region;
        let wav = crate::ai::synthesize_azure_tts_wav(&region, &key, "Ready.")
            .expect("Azure synthesis failed");
        let (fmt, _, n) = parse_wav_pcm(&wav).expect("invalid speech");
        assert_eq!(fmt.nSamplesPerSec, 24000);
        assert!(n > 0);
        let mut voice = Voice::new();
        for _ in 0..5 {
            voice.play_wav_async(wav.clone());
            std::thread::sleep(std::time::Duration::from_millis(15));
            voice.stop();
        }
        assert!(
            play(wav, Arc::new(Event::new().unwrap())),
            "WinMM playback did not complete"
        );
    }
}
