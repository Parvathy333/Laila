#![allow(clippy::upper_case_acronyms)] // Match the Windows SDK type names.
#![allow(non_snake_case)]

use std::ffi::c_void;
use std::ptr;
use std::time::{Duration, Instant};

// Native WinMM microphone recorder (winmm.dll) with adaptive RMS noise-floor VAD.
// Opens the microphone strictly on demand and closes it immediately on stop/cancel.

type HWAVEIN = *mut c_void;

const WAVE_MAPPER: u32 = u32::MAX;
const WAVE_FORMAT_PCM: u16 = 1;
const CALLBACK_NULL: u32 = 0;
const TIME_BYTES: u32 = 0x0004;

const SAMPLE_RATE: u32 = 16_000;
const CHANNELS: u16 = 1;
const BITS_PER_SAMPLE: u16 = 16;
const MAX_RECORD_SECS: u32 = 45;

// Calibration & silence-detection timings (relaxed for natural speech on Bluetooth & laptop mics)
const WARMUP_DURATION: Duration = Duration::from_millis(280);
const CALIBRATION_DURATION: Duration = Duration::from_millis(520);
const SILENCE_STOP_DURATION: Duration = Duration::from_millis(2200);
const NO_SPEECH_TIMEOUT: Duration = Duration::from_secs(12);
const MAX_UTTERANCE_DURATION: Duration = Duration::from_secs(40);

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum VadStatus {
    KeepRecording,
    SpeechEnded,
    NoSpeechTimeout,
}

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

#[repr(C)]
struct MMTIME {
    wType: u32,
    u: [u32; 2],
}

#[repr(C)]
struct WAVEINCAPSW {
    wMid: u16,
    wPid: u16,
    vDriverVersion: u32,
    szPname: [u16; 32],
    dwFormats: u32,
    wChannels: u16,
    wReserved1: u16,
}

#[link(name = "winmm")]
extern "system" {
    fn waveInGetNumDevs() -> u32;
    fn waveInGetDevCapsW(uDeviceID: usize, pwic: *mut WAVEINCAPSW, cbwic: u32) -> u32;
    fn waveInOpen(
        phwi: *mut HWAVEIN,
        uDeviceID: u32,
        pwfx: *const WAVEFORMATEX,
        dwCallback: usize,
        dwInstance: usize,
        fdwOpen: u32,
    ) -> u32;
    fn waveInPrepareHeader(hwi: HWAVEIN, pwh: *mut WAVEHDR, cbwh: u32) -> u32;
    fn waveInAddBuffer(hwi: HWAVEIN, pwh: *mut WAVEHDR, cbwh: u32) -> u32;
    fn waveInStart(hwi: HWAVEIN) -> u32;
    fn waveInStop(hwi: HWAVEIN) -> u32;
    fn waveInReset(hwi: HWAVEIN) -> u32;
    fn waveInGetPosition(hwi: HWAVEIN, pmmt: *mut MMTIME, cbmmt: u32) -> u32;
    fn waveInUnprepareHeader(hwi: HWAVEIN, pwh: *mut WAVEHDR, cbwh: u32) -> u32;
    fn waveInClose(hwi: HWAVEIN) -> u32;
}

pub struct MicRecorder {
    hwi: HWAVEIN,
    hdr: Box<WAVEHDR>,
    buffer: Vec<u8>,
    active: bool,
    started_at: Instant,
    noise_sum: f64,
    noise_samples: u32,
    speech_threshold: f32,
    silence_threshold: f32,
    speech_streak: u8,
    heard_speech: bool,
    last_speech_at: Instant,
    last_pos: usize,
    pub live_level: f32, // 0.0..1.0 visual feedback for the mic button
}

/// Lists all Windows recording devices `(device_id, name)`.
pub fn list_devices() -> Vec<(u32, String)> {
    let mut out = Vec::new();
    unsafe {
        let count = waveInGetNumDevs();
        let sz = std::mem::size_of::<WAVEINCAPSW>() as u32;
        for id in 0..count {
            let mut caps: WAVEINCAPSW = std::mem::zeroed();
            if waveInGetDevCapsW(id as usize, &mut caps, sz) == 0 {
                let end = caps
                    .szPname
                    .iter()
                    .position(|&c| c == 0)
                    .unwrap_or(caps.szPname.len());
                let name = String::from_utf16_lossy(&caps.szPname[..end])
                    .trim()
                    .to_string();
                out.push((id, name));
            }
        }
    }
    out
}

/// Resolves preferred device ID: explicit name substring if set, else Bluetooth/Headset if present, else WAVE_MAPPER.
pub fn resolve_device(preferred: &str) -> (u32, String) {
    let devs = list_devices();
    let pref = preferred.trim().to_ascii_lowercase();
    if !pref.is_empty() && pref != "auto" {
        if let Some((id, name)) = devs
            .iter()
            .find(|(_, n)| n.to_ascii_lowercase().contains(&pref))
        {
            return (*id, name.clone());
        }
    }
    // Prefer connected Bluetooth / Headset mic automatically when available.
    if let Some((id, name)) = devs.iter().find(|(_, n)| {
        let l = n.to_ascii_lowercase();
        l.contains("headset")
            || l.contains("buds")
            || l.contains("bluetooth")
            || l.contains("airpods")
    }) {
        return (*id, name.clone());
    }
    if let Some((id, name)) = devs.first() {
        return (*id, name.clone());
    }
    (WAVE_MAPPER, "Default".to_string())
}

impl MicRecorder {
    pub fn new() -> Self {
        let now = Instant::now();
        Self {
            hwi: ptr::null_mut(),
            hdr: Box::new(WAVEHDR {
                lpData: ptr::null_mut(),
                dwBufferLength: 0,
                dwBytesRecorded: 0,
                dwUser: 0,
                dwFlags: 0,
                dwLoops: 0,
                lpNext: ptr::null_mut(),
                reserved: 0,
            }),
            buffer: Vec::new(),
            active: false,
            started_at: now,
            noise_sum: 0.0,
            noise_samples: 0,
            speech_threshold: 130.0,
            silence_threshold: 90.0,
            speech_streak: 0,
            heard_speech: false,
            last_speech_at: now,
            last_pos: 0,
            live_level: 0.0,
        }
    }

    pub fn is_recording(&self) -> bool {
        self.active
    }

    pub fn start(&mut self, device_id: u32) -> Result<(), &'static str> {
        if self.active {
            return Ok(());
        }
        let byte_rate = SAMPLE_RATE * CHANNELS as u32 * (BITS_PER_SAMPLE as u32 / 8);
        let max_bytes = (byte_rate * MAX_RECORD_SECS) as usize;
        self.buffer = vec![0u8; max_bytes];

        let wfx = WAVEFORMATEX {
            wFormatTag: WAVE_FORMAT_PCM,
            nChannels: CHANNELS,
            nSamplesPerSec: SAMPLE_RATE,
            nAvgBytesPerSec: byte_rate,
            nBlockAlign: CHANNELS * (BITS_PER_SAMPLE / 8),
            wBitsPerSample: BITS_PER_SAMPLE,
            cbSize: 0,
        };

        let mut hwi: HWAVEIN = ptr::null_mut();
        unsafe {
            let mut res = waveInOpen(&mut hwi, device_id, &wfx, 0, 0, CALLBACK_NULL);
            // Fall back to default mapper if the selected/Bluetooth device just disconnected.
            if (res != 0 || hwi.is_null()) && device_id != WAVE_MAPPER {
                res = waveInOpen(&mut hwi, WAVE_MAPPER, &wfx, 0, 0, CALLBACK_NULL);
            }
            if res != 0 || hwi.is_null() {
                self.free_buffer();
                return Err("Could not open default microphone");
            }
            self.hdr.lpData = self.buffer.as_mut_ptr();
            self.hdr.dwBufferLength = max_bytes as u32;
            self.hdr.dwBytesRecorded = 0;
            self.hdr.dwFlags = 0;

            let hdr_size = std::mem::size_of::<WAVEHDR>() as u32;
            if waveInPrepareHeader(hwi, &mut *self.hdr, hdr_size) != 0 {
                waveInClose(hwi);
                self.free_buffer();
                return Err("Mic buffer prepare failed");
            }
            if waveInAddBuffer(hwi, &mut *self.hdr, hdr_size) != 0 {
                waveInUnprepareHeader(hwi, &mut *self.hdr, hdr_size);
                waveInClose(hwi);
                self.free_buffer();
                return Err("Mic buffer queue failed");
            }
            if waveInStart(hwi) != 0 {
                waveInReset(hwi);
                waveInUnprepareHeader(hwi, &mut *self.hdr, hdr_size);
                waveInClose(hwi);
                self.free_buffer();
                return Err("Mic start failed");
            }
        }

        let now = Instant::now();
        self.hwi = hwi;
        self.active = true;
        self.started_at = now;
        self.noise_sum = 0.0;
        self.noise_samples = 0;
        self.speech_threshold = 130.0;
        self.silence_threshold = 90.0;
        self.speech_streak = 0;
        self.heard_speech = false;
        self.last_speech_at = now;
        self.last_pos = 0;
        self.live_level = 0.0;
        Ok(())
    }

    pub fn poll_vad(&mut self, now: Instant) -> VadStatus {
        if !self.active || self.hwi.is_null() {
            return VadStatus::KeepRecording;
        }
        let elapsed = now.duration_since(self.started_at);
        if elapsed >= MAX_UTTERANCE_DURATION {
            return if self.heard_speech {
                VadStatus::SpeechEnded
            } else {
                VadStatus::NoSpeechTimeout
            };
        }

        let pos = unsafe {
            let mut mmt = MMTIME {
                wType: TIME_BYTES,
                u: [0, 0],
            };
            let sz = std::mem::size_of::<MMTIME>() as u32;
            if waveInGetPosition(self.hwi, &mut mmt, sz) == 0 && mmt.wType == TIME_BYTES {
                (mmt.u[0] as usize).min(self.buffer.len())
            } else {
                (self.hdr.dwBytesRecorded as usize).min(self.buffer.len())
            }
        };

        let aligned_pos = pos & !1;
        let aligned_prev = self.last_pos & !1;
        if aligned_pos >= aligned_prev + 320 {
            let chunk = &self.buffer[aligned_prev..aligned_pos];
            let rms = compute_rms_i16(chunk);
            self.last_pos = aligned_pos;

            // Normalized visual level (0.0..1.0) so the user sees live mic reaction even on quiet mics.
            self.live_level = (rms / 550.0).clamp(0.0, 1.0);

            if elapsed < WARMUP_DURATION {
                // Skip initial Bluetooth HFP switch transition.
            } else if elapsed < CALIBRATION_DURATION {
                // Measure room / headset noise floor; cap so speaking immediately won't raise threshold too high.
                let sample_rms = rms.min(160.0);
                self.noise_sum += sample_rms as f64;
                self.noise_samples += 1;
                let floor = (self.noise_sum / self.noise_samples as f64) as f32;
                self.speech_threshold = (floor * 2.4 + 34.0).clamp(42.0, 320.0);
                self.silence_threshold = (floor * 1.65 + 18.0).clamp(28.0, 220.0);
            } else if !self.heard_speech {
                if rms >= self.speech_threshold {
                    self.speech_streak = self.speech_streak.saturating_add(1);
                    // Require 2 brief chunks to ignore single keyboard clicks, unless clearly loud.
                    if self.speech_streak >= 2 || rms >= self.speech_threshold * 1.8 {
                        self.heard_speech = true;
                        self.last_speech_at = now;
                    }
                } else {
                    self.speech_streak = 0;
                }
            } else if rms >= self.silence_threshold {
                self.last_speech_at = now;
            }
        }

        if self.heard_speech {
            if now.duration_since(self.last_speech_at) >= SILENCE_STOP_DURATION {
                return VadStatus::SpeechEnded;
            }
        } else if elapsed >= NO_SPEECH_TIMEOUT {
            return VadStatus::NoSpeechTimeout;
        }

        VadStatus::KeepRecording
    }

    pub fn stop_to_wav(&mut self) -> Option<Vec<u8>> {
        if !self.active || self.hwi.is_null() {
            return None;
        }
        let recorded: usize;
        unsafe {
            waveInStop(self.hwi);
            waveInReset(self.hwi);
            let hdr_bytes = (self.hdr.dwBytesRecorded as usize).min(self.buffer.len());
            recorded = hdr_bytes.max(self.last_pos).min(self.buffer.len()) & !1;
            let hdr_size = std::mem::size_of::<WAVEHDR>() as u32;
            waveInUnprepareHeader(self.hwi, &mut *self.hdr, hdr_size);
            waveInClose(self.hwi);
        }
        self.hwi = ptr::null_mut();
        self.active = false;
        self.live_level = 0.0;

        let wav = if recorded >= 6400 {
            normalize_pcm_i16(&mut self.buffer[..recorded]);
            Some(build_wav(&self.buffer[..recorded]))
        } else {
            None
        };
        // Release capture buffer immediately so idle RAM stays minimal.
        self.free_buffer();
        wav
    }

    pub fn cancel(&mut self) {
        if self.active && !self.hwi.is_null() {
            let _ = self.stop_to_wav();
        }
    }

    fn free_buffer(&mut self) {
        self.buffer = Vec::new();
    }
}

impl Drop for MicRecorder {
    fn drop(&mut self) {
        self.cancel();
    }
}

fn compute_rms_i16(bytes: &[u8]) -> f32 {
    let n = bytes.len() / 2;
    if n == 0 {
        return 0.0;
    }
    let mut sum_sq: f64 = 0.0;
    for pair in bytes.as_chunks::<2>().0 {
        let sample = i16::from_le_bytes([pair[0], pair[1]]) as f64;
        sum_sq += sample * sample;
    }
    (sum_sq / n as f64).sqrt() as f32
}

/// Gently normalizes quiet laptop/Bluetooth mic PCM in-place (zero extra allocation)
/// so Whisper receives crisp, consistent speech levels without clipping.
fn normalize_pcm_i16(bytes: &mut [u8]) {
    let mut peak: i32 = 0;
    for pair in bytes.as_chunks::<2>().0 {
        let v = (i16::from_le_bytes([pair[0], pair[1]]) as i32).abs();
        if v > peak {
            peak = v;
        }
    }
    // Skip pure silence or already-loud audio.
    if !(180..23_000).contains(&peak) {
        return;
    }
    let target_peak = 24_000.0_f32;
    let gain = (target_peak / peak as f32).clamp(1.0, 6.0);
    for pair in bytes.as_chunks_mut::<2>().0 {
        let s = i16::from_le_bytes([pair[0], pair[1]]) as f32;
        let boosted = (s * gain).round().clamp(i16::MIN as f32, i16::MAX as f32) as i16;
        let out = boosted.to_le_bytes();
        pair[0] = out[0];
        pair[1] = out[1];
    }
}

fn build_wav(pcm: &[u8]) -> Vec<u8> {
    let data_len = pcm.len() as u32;
    let byte_rate = SAMPLE_RATE * CHANNELS as u32 * (BITS_PER_SAMPLE as u32 / 8);
    let block_align = CHANNELS * (BITS_PER_SAMPLE / 8);
    let mut wav = Vec::with_capacity(44 + pcm.len());
    wav.extend_from_slice(b"RIFF");
    wav.extend_from_slice(&(36 + data_len).to_le_bytes());
    wav.extend_from_slice(b"WAVE");
    wav.extend_from_slice(b"fmt ");
    wav.extend_from_slice(&16u32.to_le_bytes());
    wav.extend_from_slice(&WAVE_FORMAT_PCM.to_le_bytes());
    wav.extend_from_slice(&CHANNELS.to_le_bytes());
    wav.extend_from_slice(&SAMPLE_RATE.to_le_bytes());
    wav.extend_from_slice(&byte_rate.to_le_bytes());
    wav.extend_from_slice(&block_align.to_le_bytes());
    wav.extend_from_slice(&BITS_PER_SAMPLE.to_le_bytes());
    wav.extend_from_slice(b"data");
    wav.extend_from_slice(&data_len.to_le_bytes());
    wav.extend_from_slice(pcm);
    wav
}
