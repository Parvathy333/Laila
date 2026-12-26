# Laila — Lightweight Native Rust/Win32 AI Desktop Companion

**Laila** is a tiny, zero-dependency (pure `std` + Win32 FFI) personal AI desktop companion for Windows 11. Built specifically to stay ultra-light on low-RAM laptops (tested on Intel Core i3-1215U, 8 GB single-channel RAM, 120% DPI scaling) — **no Electron, no Chromium, no WebView2, no local LLM, and no background polling**.

## Performance (measured on Windows 11 x64, 120% DPI)

| Metric | Measured Value |
| :--- | :--- |
| Release executable (`target/release/laila.exe`) | **~456 KB** |
| Idle Working Set (RAM) | **~21.9 MB** (`4.5 MB` private) |
| Idle CPU (6 s window) | **0.00%** |
| External Cargo crates | **0** |

## Current Features

- **Transparent layered Win32 overlay** (`WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE`) with per-pixel alpha click-through via `UpdateLayeredWindow` and `PerMonitorV2` DPI scaling.
- **Bottom-corner anchoring** (`BottomLeft`, `BottomRight`) — Laila patrols smoothly along the taskbar with cubic ease-in-out momentum, directional facing, and smooth cursor-tracking eyes.
- **3D vinyl-toy chibi avatar & embedded app icon** — analytical 3D spherical shading (`fill_ellipse_3d`), framing bob hair, side bow, mood eyebrows, blush, sparkles, and a zero-dependency `build.rs` that embeds a multi-size `16/32/48/64` `.ico` icon into `laila.exe` and the system tray.
- **Live Weather & Web Lookup (`src/web.rs`)** — zero-API-key on-demand weather (`wttr.in`) and factual lookup (DuckDuckGo Instant Answer + Wikipedia summary fallback).
- **Windows Clock, Timer, Stopwatch & Calendar (`src/clock.rs`)** — launch native Windows 11 Clock (`ms-clock:`), run a monotonic stopwatch, trigger real Windows Notification Center toasts (`NIF_INFO`), and export reminders as `.ics` calendar events.
- **Autonomous free-will actions** — bottom-corner strolls, stretching, exercising, singing (with floating notes), power naps, and playful **peeking** (`GetLastInputInfo` after 2.5 min idle).
- **Floating mic button + silence auto-stop (VAD) + barge-in** — one click (or `Ctrl+Alt+Space`) opens the mic with in-place PCM auto-gain, 1.35s silence stop, 8s auto-cutoff, automatic `WAVE_MAPPER` fallback, and instant speech interruption when you click the mic mid-reply.
- **Groq AI integration + optional Azure Neural TTS (via native WinHTTP)**
  - Chat: `qwen/qwen3.8-27b` (warm English friend persona for Parvathy / P; understands Indian English, Malayalam & Manglish).
  - Speech-to-text: `whisper-large-v3` with tailored Indian English, Malayalam, and balanced bilingual priming prompts.
  - Text-to-speech: optional free-tier **Azure Neural TTS** (`ml-IN-SobhanaNeural` / `en-IN-NeerjaExpressiveNeural`), falling back cleanly to `canopylabs/orpheus-v1-english` (`autumn`) and Windows SAPI 5.
- **DPAPI-encrypted secret store** (`src/secrets.rs`) — API keys are encrypted with Windows `CryptProtectData` to `%APPDATA%\Laila\groq.dpapi`. No plaintext keys ever touch disk.
- **Persistent local memory & reminders** (`src/memory.rs`) — atomic UTF-8 files in `%APPDATA%\Laila\` (`memories.txt`, `tasks.txt`, `history.txt`). Supports both direct spoken/typed reminders and silent AI action tags (`[[MEM:...]]`, `[[REM:...]]`, `[[TASK:...]]`).
- **Permission-gated Dev Assistant** (`src/dev.rs`) — native folder picker, explicit toggles for read-only file/Git access and allowlisted dev commands (`cargo check/test/build`, `git status/diff`, `npm test`), native `Yes/No` confirmation dialogs, secret-file blocking, and path-traversal protection.

## Project Structure

```text
src/
├── main.rs       # PerMonitorV2 DPI awareness & single-instance mutex
├── win32.rs      # Minimal Win32 FFI bindings (user32/gdi32/kernel32/shell32/advapi32/dwmapi)
├── canvas.rs     # Premultiplied-BGRA software buffer & anti-aliased SDF primitives
├── character.rs  # Procedural 2D character renderer, states & floating mic button
├── bubble.rs     # Cached native GDI Segoe UI grayscale text rasterizer & speech bubble
├── input.rs      # Floating chat input & password-masked API key box
├── persona.rs    # Varied casual English greetings, peek lines & offline commands
├── config.rs     # Local preferences (%APPDATA%\Laila\config.txt, atomic writes)
├── secrets.rs    # Windows DPAPI secret encryption/decryption
├── http.rs       # Native WinHTTP HTTPS client (JSON, GET, SSML & multipart WAV)
├── json.rs       # Minimal JSON escape/parse helpers
├── audio.rs      # Native WinMM mic recorder with auto-gain, adaptive RMS VAD & fallback
├── tts.rs        # Zero-copy WinMM waveOut WAV player + resilient SAPI 5 fallback
├── ai.rs         # Groq chat/Whisper/Orpheus + optional Azure Neural TTS & action tags
├── clock.rs      # Native Windows Clock, stopwatch, local time & .ics reminder export
├── web.rs        # Zero-key live weather (wttr.in) & web facts (DDG/Wikipedia)
├── memory.rs     # Persistent memories, tasks, reminders & conversation history
├── dev.rs        # Permission-gated folder/file/Git inspection & allowlisted commands
└── app.rs        # Event-driven MsgWaitForMultipleObjectsEx loop, tray icon & menus
```

## Build & Run

Requires **Windows 10/11**, **Rust (MSVC toolchain)**, and the **Windows 10/11 SDK**.

```powershell
cargo test --offline
cargo build --release --offline
.\target\release\laila.exe
```

### First-run setup
1. Get a free Groq API key at https://console.groq.com/keys.
2. Right-click Laila → **AI Brain (Groq)** → **Set Groq API Key…** (stored encrypted via Windows DPAPI).
3. To enable the natural `autumn` voice, accept the terms for `canopylabs/orpheus-v1-english` once at:
   https://console.groq.com/playground?model=canopylabs%2Forpheus-v1-english

## Shortcuts

- **`Ctrl + Alt + L`** — Open/close text input bar
- **`Ctrl + Alt + Space`** — Start voice capture (auto-stops on silence)
- **Click mic button** beside Laila — Start voice capture
- **Double-click Laila** — Open text input bar
- **Right-click Laila or tray icon** — Settings, Personality, Microphone, Speech Language, Memory & Tasks, Dev Assistant, Startup toggle

## Known Issues / Good Next Steps for Contributors

- **Malayalam voice recognition & Manglish TTS:** `whisper-large-v3` in `Auto` mode can misclassify short Malayalam clips (forcing `Speech Language -> Malayalam (ml)` helps). Orpheus `autumn` is English-trained and still sounds slightly robotic on Manglish words — adding a multilingual neural TTS provider or local pitch/prosody polish would be a great upgrade.
- **On-demand screen vision:** Add an explicit one-shot *"Look at my screen once"* action with confirmation dialog (never continuous capture).
- **Custom 2D sprite pack loader:** `character.rs` is cleanly separated so PNG/GIF sprite packs can replace or complement the procedural avatar.
- **More AI providers:** Extend `Provider` in `src/ai.rs` for Gemini and OpenRouter (OpenAI-compatible).
- **Startup polish:** Add a clean `CHANGELOG.md` and consider an optional lightweight settings dialog if right-click submenus grow larger.
