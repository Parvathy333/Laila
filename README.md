<p align="center">
  <img src="assets/laila-banner.svg" alt="Laila — Tiny Native Rust/Win32 AI Desktop Companion" width="100%" />
</p>

<p align="center">
  <strong>A featherweight, zero-dependency AI desktop companion for Windows 11.</strong><br/>
  Pure Rust <code>std</code> + Win32 FFI · Built for 8 GB laptops · Zero Electron, zero Chromium, zero WebView2.
</p>

<p align="center">
  <img src="https://img.shields.io/badge/Platform-Windows%2011%20x64-0078D4?style=flat-square&logo=windows&logoColor=white" alt="Platform: Windows 11 x64" />
  <img src="https://img.shields.io/badge/Language-Rust%20(MSVC)-000000?style=flat-square&logo=rust&logoColor=white" alt="Language: Rust MSVC" />
  <img src="https://img.shields.io/badge/Binary-830%20KiB-38BDF8?style=flat-square" alt="Binary: 830 KiB" />
  <img src="https://img.shields.io/badge/Crates-0%20External-10B981?style=flat-square" alt="0 External Crates" />
</p>

---

## ✨ Why Laila?

Laila is a native Windows overlay written in Rust with Win32 bindings. The release size below was measured on Windows x64 using Rust 1.101.0 MSVC and may vary by toolchain.

> **No Electron · No Chromium · No WebView2 · No local LLM · No continuous screen monitoring**

| Metric | Measured Value |
| :--- | :--- |
| Release executable (`target/release/laila.exe`) | **830 KiB** |
| External Cargo crates | **0** |
| Unit tests | **28 offline tests and 2 opt-in integration checks** |

---

## 🐉 Meet Laila

Laila is a procedurally rendered **pure sparkling snow-white Light Fury dragon** (`#F8FAFF` with cool icy-blue pearl shading, zero cream/grey) featuring crystalline sky-cyan cursor-tracking eyes (with dynamic round ↔ vertical slit pupils), wide-spaced curved ear-nubs, swept articulated dragon wings, a seamless split tail fin, **2-segment articulated front legs** (upper arm → elbow → forearm → paw), and silver-slate claws — floating cleanly above your taskbar with per-pixel alpha transparency and zero focus stealing.

- **Alive & expressive** — patrols between bottom corners, peeks up with just her eyes over the taskbar when you're idle, **dog-sits**, stretches, exercises, sings, **dances**, **flies** (with soft breeze streaks), **turns around** (full back view with spine ridge & wagging tail), **yawns**, does **wiggle rolls**, **zoomies**, **angry**, **crying**, and naps.
- **Playful touch reactions** — hover or click to give her a **headpat** (pink heart + blush), **tickle** her (wiggle + sparkles), or over-tickle her (3+ clicks in 5 s or hovering `≥ 1.6 s`) to trigger a sassy **bite** (`CHOMP!`) with **zero AI API calls**.
- **On-demand voice & text animations** — just say or type *turn around*, *yawn*, *fly*, *dance*, *angry*, *cry*, *roll*, *bite/rawr*, *zoomies*, *stretch*, *sing*, *jump/hop*, *peek*, *wave*, *headpat*, or *tickle*.
- **Drag & drop** — pick Laila up and drop her anywhere; she snaps smoothly back to the nearest bottom corner.
- **Modern frosted Win11 UI** — layered speech bubbles with soft ambient + contact shadows, **dynamic upward expansion** for long replies, raised bubble clearance while **flying** (never overlaps Laila or clips the taskbar), sleek rounded consent dialogs, and a compact floating sky-blue mic dot beside her.
- **Thoughtful quiet mode** — spontaneous check-ins and peeks are **silent pop-up bubbles only** (voice plays strictly when you talk or type to her), with genuine active peek lines versus true 2.5+ min idle detection (`GetLastInputInfo`).
- **Embedded app icon** — zero-dependency `build.rs` generates and embeds a crisp transparent floating **mini-Laila pure snow-white dragon** `.ico` (`16/32/48/64`, sky-cyan eyes, lilac-pink nose, arched icy wings & silver-slate claws) right into `laila.exe` and the system tray.

<!-- Want to showcase a live screenshot? Drop it at assets/laila-screenshot.png and uncomment below:
<p align="center">
  <img src="assets/laila-screenshot.png" alt="Laila sitting on the Windows 11 desktop" width="460" />
</p>
-->

---

## 🧠 Features

### 🎙️ Voice & Natural Speech
- **One-click talking** — click the frosted mic dot beside Laila or press `Ctrl + Alt + Space`. No need to click again to stop: **adaptive RMS silence detection** stops automatically when you finish speaking (`2.2 s` natural pause window, `280 ms` Bluetooth warm-up, up to `40 s` utterance).
- **Bluetooth & headset smart select** — prefers Bluetooth/headset microphones automatically (with a `Microphone` picker submenu).
- **Multilingual understanding** — dedicated **Groq `whisper-large-v3`** for fast English capture, and **Google Gemini free-tier STT** (`gemini-flash-lite-latest`, tuned for Indian English, Malayalam & Manglish) with automatic fallback to Groq `whisper-large-v3` for Malayalam / Auto mode.
- **Synced neural voice & speech bubble** — Azure Ava is preferred when configured. Gemini Aoede and Groq Orpheus provide fallback. Malayalam skips the English-only Orpheus route. When voice is enabled, the speech bubble appears **at the exact moment audio starts** and stays visible for the **full spoken duration + 1.8 s** (never vanishing mid-sentence). A new turn interrupts playback. If speech is unavailable, the bubble displays immediately and stays readable.

### Commands and privacy

- Try “Open Chrome and search for Rust tutorials”, “Go to github dot com in Chrome”, “Search YouTube for piano lessons” or “Open Microsoft Edge and go into Gmail”. Explicit browser requests use Windows app registration and fall back to the default browser for links. Laila opens pages and searches. It does not control login forms or click through pages.
- Voice and text share the same command handler after cloud transcription. Try “start a 1 hour focus session”, “focus status”, “stop focus”, “daily briefing” or “mute”. The briefing uses Kochi weather. Reminders work while the overlay is hidden as long as the process is running.
- Ordinary chat sends recent history, saved context and the message to Groq. Factual and weather lookups may use DuckDuckGo, Wikipedia and wttr.in. Enabled voice output sends spoken replies to the configured speech services.
- “Explain what I copied” prompts before sharing up to 4,000 clipboard characters with Groq. Screen requests prompt each time for the entire primary display. Gemini is preferred and Groq may receive the same image as fallback. Approved project file reviews send up to 3,500 characters to Groq.
- Clipboard, screen and file reviews skip local chat history, external speech and model actions. Model-suggested app launches and browser searches require confirmation.
- Settings → Cloud Check-ins (Groq) is off by default. When enabled with Autonomous Life, check-ins use a time label and personality without window titles, saved memories or chat history. Local animation works independently.
- Clear Chat History removes the active file and its rolling backup. Memories and tasks remain. These data files are plain text. Keys use Windows DPAPI.

### 💬 AI Brain & Reliability
- **Free-tier friendly chat** — Groq **`qwen/qwen3.8-27b`** with automatic **backup Groq API key failover** (`groq_backup.dpapi`) and friendly rate-limit messages.
- **Adaptive replies** — quick casual replies when chatting, deeper 4–5 sentence answers when a question deserves it.
- **Three personalities** — *Direct & Honest*, *Friendly*, or *Calm* (switchable anytime).
- **Encrypted & hardened** — all API keys are encrypted locally using **Windows DPAPI** (`CryptProtectData`), with **CRLF header injection sanitization** on every outbound HTTPS request. Plaintext keys never touch disk.

### 🧩 Memory, Productivity & Safe Dev Help
- **Persistent local memory** — atomic UTF-8 files in `%APPDATA%\Laila\` (`memories.txt`, `tasks.txt`, `history.txt`) with **rolling `.bak` backups** in `%APPDATA%\Laila\backups\`.
- **Reminders & timers** — speak or type timers (*"set a timer for 20 sec"*), hydration reminders, and break reminders with real Windows Notification Center toasts.
- **Windows Clock & Calendar** — launch native Windows 11 Clock (`ms-clock:`), run a built-in stopwatch, and export reminders as `.ics` calendar files.
- **Live weather & web lookup** — zero-key on-demand weather (`wttr.in`) and factual lookup (DuckDuckGo Instant Answer + Wikipedia fallback).
- **One-shot screen vision** — explicitly ask Laila to look at your screen once, guarded by a **modern rounded Windows 11 Allow/Cancel dialog** (never continuous capture).
- **Permission-gated Dev Assistant** — opt-in project folder picker, separate toggles for read-only file/Git inspection and allowlisted commands (`cargo`, `git`, `npm test`), secret-file blocking, and path-traversal protection.

---

## 🏗️ Architecture

```mermaid
flowchart LR
    U["User<br/>Voice / Text / Touch"] --> W["Win32 Layered Overlay<br/>MsgWaitForMultipleObjectsEx"]
    W --> C["Procedural Canvas<br/>White Dragon + Bubble"]
    W --> M["Local Fast Path<br/>Memory · Clock · Play Actions"]
    W --> A["AI Worker Thread<br/>WinHTTP (HTTPS)"]
    A --> Z["Azure Speech · Ava"]
    A --> G["Gemini Free Tier<br/>STT & Aoede TTS"]
    A --> Q["Groq API<br/>Qwen Chat + Backup Key"]
    M --> S["%APPDATA%\\Laila<br/>Atomic Files + .bak Backups"]
    A --> D["Windows DPAPI<br/>Encrypted API Keys"]
```

The Windows message loop waits for input, animation frames and deadlines. Network operations and approved development commands run on workers.

---

## 🖱️ Streamlined Right-Click Menu

```text
Talk to Laila (Ctrl+Alt+Space)
Type Message (Ctrl+Alt+L)
Look at Screen…
──────────────────────────────
Voice & Audio          ▸   Voice Output · Microphone · Speech Language
Memory & Reminders     ▸   Pending Tasks · Saved Memories · Hydration · Break · Open Folder
Clock & Dev            ▸   Windows Clock · Time · Stopwatch · .ics · Project Folder & Git
Settings               ▸   Personality · API Keys · Autonomous Life · Cloud Check-ins · Startup · Clear History
──────────────────────────────
Hide Laila / Show Laila
Exit
```

---

## ⌨️ Shortcuts

| Action | Shortcut |
| :--- | :--- |
| Talk by voice (auto-stops on silence) | `Ctrl + Alt + Space` or click the mic dot |
| Type a message | `Ctrl + Alt + L` or double-click Laila |
| Headpat / Tickle | Hover or click Laila |
| Move corner | Drag & drop Laila |
| Settings & tools | Right-click Laila or her system tray icon |

---

## 🚀 Build & Run

Requires **Windows 10/11**, **Rust (MSVC toolchain)**, and the **Windows 10/11 SDK**.

```powershell
cargo test --offline
cargo build --release --offline
.\target\release\laila.exe
```

### First-Time Setup
1. Right-click Laila → **Settings → API Keys**:
   - Add your free **Groq API key** ([console.groq.com/keys](https://console.groq.com/keys)) for chat.
   - *(Optional)* Add a **Backup Groq key** for automatic rate-limit failover.
   - *(Optional, recommended)* Add a free **Gemini API key** ([aistudio.google.com/app/apikey](https://aistudio.google.com/app/apikey)) for natural `Aoede` voice output and sharper Malayalam / Indian English speech recognition.
   - *(Optional)* For Azure Speech, enter `region:key` in the Azure key field using the exact region of your resource. For example, East Asia uses `eastasia`. Never paste a key into ordinary chat.
2. *(Optional)* Toggle **Settings → Start with Windows** so Laila greets you on login.

---

## 📁 Project Structure

```text
assets/
└── laila-banner.svg   # Vector hero banner
src/
├── main.rs            # PerMonitorV2 DPI awareness & single-instance mutex
├── win32.rs           # Minimal Win32 FFI bindings
├── canvas.rs          # Premultiplied-BGRA software buffer & anti-aliased SDF primitives
├── character.rs       # Articulated snow-white Light Fury rig, back-view turn & mic button
├── bubble.rs          # Frosted Windows 11 speech card & cached GDI glyph rasterizer
├── input.rs           # Floating chat input & password-masked API key box
├── persona.rs         # Casual greetings, peek lines & offline play commands
├── config.rs          # Atomic local preferences (%APPDATA%\Laila\config.txt)
├── secrets.rs         # Windows DPAPI encryption for API keys
├── http.rs            # Native WinHTTP HTTPS client (JSON, GET & multipart WAV)
├── json.rs            # Minimal JSON escape/parse helpers
├── audio.rs           # Native WinMM mic recorder (BT auto-select, warm-up, adaptive VAD)
├── tts.rs             # Interruptible event-driven WinMM WAV player with duration tracking
├── jarvis.rs          # Browser navigation, focus sessions, launch and briefing commands
├── ai.rs              # Azure TTS, Gemini TTS/STT, Groq chat/backup failover, action tags
├── vision.rs          # Consent-gated one-shot screen capture & zero-dep PNG/base64
├── clock.rs           # Windows Clock launch, stopwatch, time & .ics export
├── web.rs             # Zero-key live weather (wttr.in) & web lookup (DDG/Wikipedia)
├── memory.rs          # Persistent memories, tasks, reminders & rolling .bak backups
├── dev.rs             # Modern consent dialog, folder picker & safe Dev Assistant
└── app.rs             # Event-driven loop, drag-and-drop, tray icon & context menu
```

---

## 🤝 Contributing

Pull requests, bug fixes, and custom avatar art are always welcome! All core functionality intentionally uses **zero external Cargo crates** and native Win32 APIs to keep Laila fast and tiny.

Run the offline checks before submitting changes. The two opt-in tests are excluded from normal runs.

```powershell
cargo test --offline
cargo build --release --offline
cargo test --release --locked --offline
cargo fmt --all -- --check
cargo clippy --all-targets --locked --offline -- -D warnings
```

The overlay test creates a temporary profile. The separate Azure check makes a real speech request for one word, uses the saved key and plays audio. It requires network access even though Cargo resolves dependencies offline.

```powershell
$original = $env:APPDATA
try {
    $env:APPDATA = Join-Path (Get-Location) ("target/overlay-" + [guid]::NewGuid())
    cargo test --offline --locked overlay_regression -- --ignored
} finally {
    $env:APPDATA = $original
}
cargo test --offline --locked azure_playback_smoke -- --ignored
```
