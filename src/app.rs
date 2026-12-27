use std::cell::RefCell;
use std::ffi::c_void;
use std::ptr;
use std::sync::mpsc::{self, Receiver, Sender};
use std::time::{Duration, Instant};

use crate::ai::{self, Message, Provider};
use crate::audio::{self, MicRecorder, VadStatus};
use crate::bubble::{draw_speech_bubble, measure_bubble_height, TextRenderer};
use crate::canvas::Canvas;
use crate::character::{draw_laila, draw_mic_button, CompanionState, MicVisual, Palette};
use crate::clock::{self, ClockAction, RealStopwatch};
use crate::config::{Config, Personality};
use crate::dev;
use crate::input::{drain_input_events, FloatingInput, InputEvent, InputMode, HOTKEY_MIC_ID, HOTKEY_TALK_ID};
use crate::jarvis::{self, BatteryMonitor, FocusCommand, FocusSession};
use crate::memory::{self, LocalAction, MemoryStore};
use crate::persona;
use crate::secrets;
use crate::tts::Voice;
use crate::vision;
use crate::web;
use crate::win32::*;

const WM_TRAYICON: UINT = WM_APP + 1;
const WM_AI_RESULT: UINT = WM_APP + 2;
const TRAY_ID: UINT = 1;

const MENU_TALK: usize = 1000;
const MENU_MIC_TOGGLE: usize = 1009;
const MENU_TOGGLE_HIDE: usize = 1007;
const MENU_EXIT: usize = 1008;
const MENU_VOICE_TOGGLE: usize = 1010;
const MENU_PERS_DIRECT: usize = 1020;
const MENU_PERS_FRIENDLY: usize = 1021;
const MENU_PERS_CALM: usize = 1022;
const MENU_STARTUP_TOGGLE: usize = 1030;
const MENU_SET_API_KEY: usize = 1040;
const MENU_CLEAR_KEY: usize = 1041;
const MENU_CLEAR_HISTORY: usize = 1042;
const MENU_SET_AZURE_KEY: usize = 1043;
const MENU_CLEAR_AZURE_KEY: usize = 1044;
const MENU_SET_BACKUP_KEY: usize = 1045;
const MENU_CLEAR_BACKUP_KEY: usize = 1046;
const MENU_SET_GEMINI_KEY: usize = 1047;
const MENU_CLEAR_GEMINI_KEY: usize = 1048;
const MENU_MIC_AUTO: usize = 1099;
const MENU_MIC_DEV_BASE: usize = 1100;
const MENU_LANG_AUTO: usize = 1050;
const MENU_LANG_ML: usize = 1051;
const MENU_LANG_EN: usize = 1052;
const MENU_SHOW_TASKS: usize = 1060;
const MENU_SHOW_MEMORIES: usize = 1061;
const MENU_HYDRATION_TOGGLE: usize = 1062;
const MENU_BREAK_TOGGLE: usize = 1063;
const MENU_OPEN_DATA_DIR: usize = 1064;
const MENU_AUTO_LIFE: usize = 1065;
const MENU_DEV_PICK_DIR: usize = 1080;
const MENU_DEV_PERM_READ: usize = 1081;
const MENU_DEV_PERM_CMD: usize = 1082;
const MENU_DEV_GIT_STATUS: usize = 1083;
const MENU_DEV_LIST_FILES: usize = 1084;
const MENU_DEV_CLEAR_DIR: usize = 1085;
const MENU_CLOCK_OPEN_WIN: usize = 1090;
const MENU_CLOCK_SHOW_TIME: usize = 1091;
const MENU_CLOCK_SW_TOGGLE: usize = 1092;
const MENU_CLOCK_SW_RESET: usize = 1093;
const MENU_CLOCK_EXPORT_ICS: usize = 1094;
const MENU_LOOK_SCREEN: usize = 1096;

const MAX_HISTORY_MSGS: usize = 12;
const BASE_WIN_W: f32 = 324.0;
const BASE_WIN_H: f32 = 240.0;

#[derive(Clone, Copy)]
enum PendingEvent {
    LeftClick { x: i32, y: i32 },
    LeftUp,
    DoubleClick { x: i32, y: i32 },
    MouseMove { x: i32, y: i32 },
    RightClick,
    TrayRightClick,
    HotkeyTalk,
    HotkeyMic,
    AiReady,
    DisplayChanged,
    DpiChanged(u32),
    Quit,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Corner {
    BottomRight,
    BottomLeft,
}

impl Corner {
    fn is_left(self) -> bool {
        matches!(self, Corner::BottomLeft)
    }
}

enum WorkerResult {
    ChatReply {
        user: String,
        reply: Result<String, String>,
        wav: Option<Vec<u8>>,
        tts_err: Option<String>,
    },
    VoiceTurn {
        transcript: Result<String, String>,
        reply: Option<Result<String, String>>,
        wav: Option<Vec<u8>>,
        tts_err: Option<String>,
    },
    TtsAudio {
        wav: Option<Vec<u8>>,
    },
    Spontaneous {
        text: String,
    },
}

thread_local! {
    static EVENTS: RefCell<Vec<PendingEvent>> = const { RefCell::new(Vec::new()) };
}

fn push_event(ev: PendingEvent) {
    EVENTS.with(|q| q.borrow_mut().push(ev));
}

/// Returns true when a voice transcript will be handled locally on the UI thread,
/// letting the worker thread skip `ai::chat` + TTS completely (5x faster & saves quota!).
fn is_fast_local_command(text: &str) -> bool {
    let low = text.trim().to_ascii_lowercase();
    low.contains("git status")
        || low.contains("project structure")
        || low.contains("list files")
        || jarvis::parse_focus_command(text).is_some()
        || jarvis::parse_launch_command(text).is_some()
        || jarvis::parse_search_command(text).is_some()
        || jarvis::is_active_window_query(text)
        || jarvis::is_briefing_query(text)
        || vision::is_screen_query(text)
        || clock::parse_clock_command(text).is_some()
        || memory::parse_local_action(text).is_some()
}

fn drain_events() -> Vec<PendingEvent> {
    EVENTS.with(|q| std::mem::take(&mut *q.borrow_mut()))
}

unsafe extern "system" fn wnd_proc(hwnd: HWND, msg: UINT, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        WM_MOUSEACTIVATE => MA_NOACTIVATE,
        WM_NCHITTEST => HTCLIENT,
        WM_LBUTTONDOWN => {
            let x = (lparam & 0xFFFF) as i16 as i32;
            let y = ((lparam >> 16) & 0xFFFF) as i16 as i32;
            push_event(PendingEvent::LeftClick { x, y });
            0
        }
        WM_LBUTTONUP => {
            push_event(PendingEvent::LeftUp);
            0
        }
        WM_MOUSEMOVE => {
            let x = (lparam & 0xFFFF) as i16 as i32;
            let y = ((lparam >> 16) & 0xFFFF) as i16 as i32;
            push_event(PendingEvent::MouseMove { x, y });
            0
        }
        WM_LBUTTONDBLCLK => {
            let x = (lparam & 0xFFFF) as i16 as i32;
            let y = ((lparam >> 16) & 0xFFFF) as i16 as i32;
            push_event(PendingEvent::DoubleClick { x, y });
            0
        }
        WM_RBUTTONUP => {
            push_event(PendingEvent::RightClick);
            0
        }
        WM_HOTKEY => {
            match wparam as i32 {
                HOTKEY_TALK_ID => push_event(PendingEvent::HotkeyTalk),
                HOTKEY_MIC_ID => push_event(PendingEvent::HotkeyMic),
                _ => {}
            }
            0
        }
        WM_AI_RESULT => {
            push_event(PendingEvent::AiReady);
            0
        }
        WM_TRAYICON => {
            let ev = (lparam as u32) & 0xFFFF;
            if ev == WM_RBUTTONUP {
                push_event(PendingEvent::TrayRightClick);
            } else if ev == WM_LBUTTONDOWN {
                push_event(PendingEvent::HotkeyTalk);
            }
            0
        }
        WM_DISPLAYCHANGE => {
            push_event(PendingEvent::DisplayChanged);
            0
        }
        WM_DPICHANGED => {
            let dpi = (wparam & 0xFFFF) as u32;
            push_event(PendingEvent::DpiChanged(dpi));
            0
        }
        WM_CLOSE | WM_DESTROY => {
            push_event(PendingEvent::Quit);
            PostQuitMessage(0);
            0
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

pub struct LailaApp {
    hwnd: HWND,
    mem_dc: HDC,
    dib: HBITMAP,
    old_dib: HGDIOBJ,
    dib_bits: *mut u8,
    win_w: u32,
    win_h: u32,
    pos_x: i32,
    pos_y: i32,
    target_x: i32,
    start_x: i32,
    work_area: RECT,
    scale: f32,
    canvas: Canvas,
    text_renderer: TextRenderer,
    palette: Palette,
    tray_icon: HICON,
    owns_tray_icon: bool,
    tray_added: bool,
    hotkey_talk_ok: bool,
    hotkey_mic_ok: bool,

    config: Config,
    provider: Provider,
    memory: MemoryStore,
    history: Vec<Message>,
    mic: MicRecorder,
    ai_busy: bool,
    ai_tx: Sender<WorkerResult>,
    ai_rx: Receiver<WorkerResult>,

    voice: Voice,
    input: FloatingInput,
    stopwatch: RealStopwatch,

    hidden: bool,
    state: CompanionState,
    state_started: Instant,
    state_until: Option<Instant>,
    bubble_text: Option<String>,
    bubble_until: Option<Instant>,

    blink_active: bool,
    next_blink: Instant,
    blink_end: Instant,
    corner: Corner,
    target_y: i32,
    start_y: i32,
    next_auto_action: Instant,
    next_spontaneous_chat: Instant,
    peeked_this_idle: bool,
    focus: FocusSession,
    battery: BatteryMonitor,
    last_tray_tip: String,
    screen_session_allowed: bool,
    walk_duration_secs: f32,
    facing: f32, // -1.0 = facing left, +1.0 = facing right
    eye_look: (f32, f32), // smoothed cursor-tracking eye offset (-1..1)
    rng_state: u64,
    dragging: bool,
    drag_moved: bool,
    drag_start_cursor: (i32, i32),
    drag_start_pos: (i32, i32),
    drag_click_local: (i32, i32),

    dirty: bool,
    topmost_assert_at: Instant,
    tts_error_warned: bool,
    running: bool,
}

impl LailaApp {
    pub fn new() -> Result<Self, &'static str> {
        let config = Config::load();
        let memory = MemoryStore::load();
        let loaded_history: Vec<Message> = memory
            .history
            .iter()
            .map(|(r, c)| Message {
                role: if r == "assistant" { "assistant" } else { "user" },
                content: c.clone(),
            })
            .collect();
        let (ai_tx, ai_rx) = mpsc::channel();

        unsafe {
            let hinst = GetModuleHandleW(ptr::null());
            let app_icon = LoadIconW(hinst, 1usize as *const u16);
            let class_name = wide_null("LailaOverlayWindow");
            let wc = WNDCLASSEXW {
                cbSize: std::mem::size_of::<WNDCLASSEXW>() as UINT,
                style: CS_HREDRAW | CS_VREDRAW | CS_DBLCLKS,
                lpfnWndProc: Some(wnd_proc),
                cbClsExtra: 0,
                cbWndExtra: 0,
                hInstance: hinst,
                hIcon: app_icon,
                hCursor: LoadCursorW(ptr::null_mut(), IDC_ARROW),
                hbrBackground: ptr::null_mut(),
                lpszMenuName: ptr::null(),
                lpszClassName: class_name.as_ptr(),
                hIconSm: app_icon,
            };
            RegisterClassExW(&wc);

            let title = wide_null("Laila");
            let work = primary_work_area();
            let sys_dpi = GetDpiForSystem().max(96);
            let scale = sys_dpi as f32 / 96.0;

            let win_w = (BASE_WIN_W * scale).round() as u32;
            let win_h = (BASE_WIN_H * scale).round() as u32;
            let start_x = work.right + 10;
            let pos_y = work.bottom - win_h as i32;

            let hwnd = CreateWindowExW(
                WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
                class_name.as_ptr(),
                title.as_ptr(),
                WS_POPUP,
                start_x,
                pos_y,
                win_w as i32,
                win_h as i32,
                ptr::null_mut(),
                ptr::null_mut(),
                hinst,
                ptr::null_mut(),
            );
            if hwnd.is_null() {
                return Err("CreateWindowExW failed");
            }

            let win_dpi = GetDpiForWindow(hwnd).max(96);
            let final_scale = win_dpi as f32 / 96.0;
            let win_w = (BASE_WIN_W * final_scale).round() as u32;
            let win_h = (BASE_WIN_H * final_scale).round() as u32;
            let margin_r = (14.0 * final_scale).round() as i32;
            let target_x = work.right - win_w as i32 - margin_r;
            let start_x = work.right + 10;
            let pos_y = work.bottom - win_h as i32;

            let mem_dc = CreateCompatibleDC(ptr::null_mut());
            let (dib, old_dib, dib_bits) = create_dib(mem_dc, win_w, win_h)?;

            let (tray_icon, owns_tray_icon) = if !app_icon.is_null() {
                (app_icon, false)
            } else {
                (create_tray_icon(), true)
            };
            let tray_added = add_tray_icon(hwnd, tray_icon);

            // Global hotkeys: Ctrl+Alt+L (type) and Ctrl+Alt+Space (mic toggle).
            let hotkey_talk_ok =
                RegisterHotKey(hwnd, HOTKEY_TALK_ID, MOD_CONTROL | MOD_ALT | MOD_NOREPEAT, b'L' as UINT) != 0;
            let hotkey_mic_ok =
                RegisterHotKey(hwnd, HOTKEY_MIC_ID, MOD_CONTROL | MOD_ALT | MOD_NOREPEAT, 0x20) != 0;

            let input = FloatingInput::new(hinst, hwnd, final_scale)?;

            let now = Instant::now();
            let app = Self {
                hwnd,
                mem_dc,
                dib,
                old_dib,
                dib_bits,
                win_w,
                win_h,
                pos_x: start_x,
                pos_y,
                target_x,
                start_x,
                work_area: work,
                scale: final_scale,
                canvas: Canvas::new(win_w, win_h),
                text_renderer: TextRenderer::new(),
                palette: Palette::default(),
                tray_icon,
                owns_tray_icon,
                tray_added,
                hotkey_talk_ok,
                hotkey_mic_ok,
                config,
                provider: Provider::Groq,
                memory,
                history: loaded_history,
                mic: MicRecorder::new(),
                ai_busy: false,
                ai_tx,
                ai_rx,
                voice: Voice::new(),
                input,
                stopwatch: RealStopwatch::new(),
                hidden: false,
                state: CompanionState::Walking,
                state_started: now,
                state_until: Some(now + Duration::from_millis(1200)),
                bubble_text: None,
                bubble_until: None,
                blink_active: false,
                next_blink: now + Duration::from_secs(7),
                blink_end: now,
                corner: Corner::BottomRight,
                target_y: pos_y,
                start_y: pos_y,
                next_auto_action: now + Duration::from_secs(10),
                next_spontaneous_chat: now + Duration::from_secs(600),
                peeked_this_idle: false,
                focus: FocusSession::default(),
                battery: BatteryMonitor::default(),
                last_tray_tip: String::new(),
                screen_session_allowed: false,
                walk_duration_secs: 1.2,
                facing: -1.0, // walking in from the right edge toward bottom-right
                eye_look: (0.0, 0.0),
                rng_state: (memory::now_unix() ^ 0x9E37_79B9_7F4A_7C15).max(1),
                dragging: false,
                drag_moved: false,
                drag_start_cursor: (0, 0),
                drag_start_pos: (0, 0),
                drag_click_local: (0, 0),
                dirty: true,
                topmost_assert_at: now,
                tts_error_warned: false,
                running: true,
            };

            ShowWindow(hwnd, SW_SHOWNOACTIVATE);
            Ok(app)
        }
    }

    fn corner_coords(&self, c: Corner) -> (i32, i32) {
        let pad = (10.0 * self.scale).round() as i32;
        let x = if c.is_left() {
            self.work_area.left + pad
        } else {
            self.work_area.right - self.win_w as i32 - pad
        };
        let y = self.work_area.bottom - self.win_h as i32;
        (x, y)
    }

    fn mic_circle(&self) -> (f32, f32, f32) {
        // Sleek, subtle mini mic dot tucked closely beside Laila on the inner side.
        let r = 8.8 * self.scale;
        let cx = if self.corner.is_left() {
            92.0 * self.scale
        } else {
            self.win_w as f32 - 92.0 * self.scale
        };
        let cy = self.win_h as f32 - 18.0 * self.scale;
        (cx, cy, r)
    }

    fn hit_mic(&self, x: i32, y: i32) -> bool {
        let (cx, cy, r) = self.mic_circle();
        let dx = x as f32 - cx;
        let dy = y as f32 - cy;
        (dx * dx + dy * dy) <= (r + 8.0 * self.scale).powi(2)
    }

    fn recreate_surface_for_dpi(&mut self, dpi: u32) {
        self.scale = dpi.max(96) as f32 / 96.0;
        self.work_area = primary_work_area();
        let new_w = (BASE_WIN_W * self.scale).round() as u32;
        let new_h = (BASE_WIN_H * self.scale).round() as u32;
        if new_w != self.win_w || new_h != self.win_h {
            unsafe {
                SelectObject(self.mem_dc, self.old_dib);
                DeleteObject(self.dib);
                if let Ok((dib, old_dib, bits)) = create_dib(self.mem_dc, new_w, new_h) {
                    self.dib = dib;
                    self.old_dib = old_dib;
                    self.dib_bits = bits;
                    self.win_w = new_w;
                    self.win_h = new_h;
                    self.canvas = Canvas::new(new_w, new_h);
                }
            }
        }
        let (tx, ty) = self.corner_coords(self.corner);
        self.target_x = tx;
        self.target_y = ty;
        self.pos_x = tx;
        self.pos_y = ty;
        self.start_x = tx;
        self.start_y = ty;
        self.dirty = true;
    }

    fn say_silent(&mut self, text: &str, secs: f32) {
        let safe_secs = secs.max(0.5);
        let now = Instant::now();
        self.bubble_text = Some(text.to_string());
        self.bubble_until = Some(now + Duration::from_secs_f32(safe_secs));
        self.state = CompanionState::Talking;
        self.state_started = now;
        self.state_until = Some(now + Duration::from_secs_f32(safe_secs.min(3.0)));
        self.dirty = true;
    }

    fn say(&mut self, text: &str, secs: f32) {
        self.say_silent(text, secs);
        self.spawn_tts_only(text);
    }

    fn spawn_tts_only(&mut self, text: &str) {
        if !self.config.voice_enabled {
            return;
        }
        let azure_key = secrets::load_key("azure_speech");
        let azure_region = self.config.azure_region.clone();
        if let Some(api_key) = secrets::load_key(self.provider.key_name()) {
            let tx = self.ai_tx.clone();
            let hwnd_val = self.hwnd as isize;
            let provider = self.provider;
            let spoken = text.to_string();
            std::thread::spawn(move || {
                let wav = ai::synthesize_best_tts_wav(
                    provider,
                    &api_key,
                    azure_key.as_deref(),
                    &azure_region,
                    &spoken,
                )
                .ok();
                let _ = tx.send(WorkerResult::TtsAudio { wav });
                unsafe {
                    PostMessageW(hwnd_val as HWND, WM_AI_RESULT, 0, 0);
                }
            });
        } else if let Some(akey) = azure_key {
            let tx = self.ai_tx.clone();
            let hwnd_val = self.hwnd as isize;
            let spoken = text.to_string();
            std::thread::spawn(move || {
                let wav = ai::synthesize_azure_tts_wav(&azure_region, &akey, &spoken).ok();
                let _ = tx.send(WorkerResult::TtsAudio { wav });
                unsafe {
                    PostMessageW(hwnd_val as HWND, WM_AI_RESULT, 0, 0);
                }
            });
        } else {
            self.voice.speak(text);
        }
    }

    fn show_input(&mut self, mode: InputMode) {
        if self.hidden {
            self.hidden = false;
            unsafe {
                ShowWindow(self.hwnd, SW_SHOWNOACTIVATE);
            }
            self.dirty = true;
        }
        if self.input.is_visible() && self.input.mode() == mode {
            self.input.hide();
            return;
        }
        let anchor_right = self.pos_x + self.win_w as i32;
        let anchor_bottom = self.pos_y + (self.win_h as i32) - (142.0 * self.scale).round() as i32;
        self.input.show_near(anchor_right, anchor_bottom, self.scale, mode);
    }

    fn start_walk_in(&mut self) {
        let now = Instant::now();
        self.hidden = false;
        let (tx, ty) = self.corner_coords(self.corner);
        self.target_x = tx;
        self.target_y = ty;
        self.start_x = if self.corner.is_left() {
            self.work_area.left - self.win_w as i32 - 10
        } else {
            self.work_area.right + 10
        };
        self.start_y = ty;
        self.pos_x = self.start_x;
        self.pos_y = ty;
        self.facing = if self.target_x < self.start_x { -1.0 } else { 1.0 };
        self.walk_duration_secs = 1.2;
        self.state = CompanionState::Walking;
        self.state_started = now;
        self.state_until = Some(now + Duration::from_millis(1200));
        self.bubble_text = None;
        self.bubble_until = None;
        unsafe {
            ShowWindow(self.hwnd, SW_SHOWNOACTIVATE);
        }
        self.topmost_assert_at = now;
        self.dirty = true;
    }

    fn toggle_mic(&mut self) {
        if self.ai_busy && !self.mic.is_recording() {
            // Allow interrupting an in-progress reply to start listening immediately.
            self.voice.stop();
            self.ai_busy = false;
        }
        if self.mic.is_recording() {
            // Stop & transcribe via Groq Whisper + reply via Groq Chat
            let Some(wav) = self.mic.stop_to_wav() else {
                self.say("Didn't catch that — try speaking a bit louder.", 3.5);
                return;
            };
            let Some(api_key) = secrets::load_key(self.provider.key_name()) else {
                self.say("Save your Groq API key first (right-click → Set Groq API Key).", 5.5);
                self.show_input(InputMode::ApiKey);
                return;
            };

            self.ai_busy = true;
            let now = Instant::now();
            self.state = CompanionState::Thinking;
            self.state_started = now;
            self.state_until = None;
            self.bubble_text = Some("Thinking…".to_string());
            self.bubble_until = None;
            self.dirty = true;

            let tx = self.ai_tx.clone();
            let hwnd_val = self.hwnd as isize;
            let provider = self.provider;
            let model = self.config.groq_model.clone();
            let personality = self.config.personality;
            let history = self.history.clone();
            let want_tts = self.config.voice_enabled;
            let azure_key = secrets::load_key("azure_speech");
            let azure_region = self.config.azure_region.clone();
            let speech_lang = self.config.speech_lang.clone();
            let mem_ctx = self.memory.build_ai_context();

            std::thread::spawn(move || {
                let transcript = ai::transcribe_wav(provider, &api_key, &speech_lang, &wav);
                let reply = match &transcript {
                    Ok(text) if !text.trim().is_empty() => {
                        // Skip AI chat + TTS completely for local voice commands (5x faster & saves quota!).
                        if is_fast_local_command(text) {
                            None
                        } else {
                            let mut ctx = mem_ctx;
                            if jarvis::is_clipboard_query(text) {
                                match read_clipboard_text(4000) {
                                    Some(clip) => {
                                        ctx.push_str(&format!("\n[User Clipboard Content]:\n{}\n", clip));
                                    }
                                    None => {
                                        ctx.push_str("\n[User Clipboard Content]: (empty — no text is currently copied)\n");
                                    }
                                }
                            }
                            if let Some(live) = web::fetch_live_context_if_needed(text) {
                                ctx.push_str(&live);
                            }
                            Some(ai::chat(provider, &api_key, &model, personality, &ctx, &history, text))
                        }
                    }
                    _ => None,
                };
                let (wav_out, tts_err) = if want_tts {
                    if let Some(Ok(ref ai_text)) = reply {
                        match ai::synthesize_best_tts_wav(
                            provider,
                            &api_key,
                            azure_key.as_deref(),
                            &azure_region,
                            ai_text,
                        ) {
                            Ok(w) => (Some(w), None),
                            Err(e) => (None, Some(e)),
                        }
                    } else {
                        (None, None)
                    }
                } else {
                    (None, None)
                };
                let _ = tx.send(WorkerResult::VoiceTurn {
                    transcript,
                    reply,
                    wav: wav_out,
                    tts_err,
                });
                unsafe {
                    PostMessageW(hwnd_val as HWND, WM_AI_RESULT, 0, 0);
                }
            });
        } else {
            // Barge-in: immediately stop Laila speaking when the user presses the mic button!
            self.voice.stop();
            self.bubble_text = None;
            self.bubble_until = None;
            if !secrets::has_key(self.provider.key_name()) {
                self.say("Save your Groq API key first — paste it in the box.", 5.0);
                self.show_input(InputMode::ApiKey);
                return;
            }
            let (dev_id, dev_name) = audio::resolve_device(&self.config.mic_device);
            match self.mic.start(dev_id) {
                Ok(()) => {
                    let now = Instant::now();
                    self.state = CompanionState::Reacting;
                    self.state_started = now;
                    self.state_until = None;
                    let short = if dev_name.to_ascii_lowercase().contains("buds") || dev_name.to_ascii_lowercase().contains("headset") {
                        "Listening (Bluetooth)…"
                    } else {
                        "Listening…"
                    };
                    self.bubble_text = Some(short.to_string());
                    self.bubble_until = None;
                    self.dirty = true;
                }
                Err(msg) => {
                    self.say(msg, 4.5);
                }
            }
        }
    }

    fn run_dev_git_status(&mut self) {
        if self.config.project_dir.is_empty() {
            self.say("Choose a project folder first (right-click -> Dev Assistant).", 5.0);
            return;
        }
        if !self.config.perm_read {
            self.say("Enable 'Permission: Read Files & Git' first.", 4.5);
            return;
        }
        match dev::git_status_summary(&self.config.project_dir) {
            Ok(out) => self.say(&truncate_chars(&out.replace('\n', " | "), 170), 7.5),
            Err(e) => self.say(&truncate_chars(&e, 140), 6.0),
        }
    }

    fn run_dev_list_files(&mut self) {
        if self.config.project_dir.is_empty() {
            self.say("Choose a project folder first (right-click -> Dev Assistant).", 5.0);
            return;
        }
        if !self.config.perm_read {
            self.say("Enable 'Permission: Read Files & Git' first.", 4.5);
            return;
        }
        match dev::list_project_structure(&self.config.project_dir) {
            Ok(out) => self.say(&truncate_chars(&out, 170), 7.5),
            Err(e) => self.say(&truncate_chars(&e, 140), 6.0),
        }
    }

    fn try_dev_command(&mut self, text: &str) -> bool {
        let low = text.trim().to_ascii_lowercase();
        if low.contains("git status") {
            self.run_dev_git_status();
            return true;
        }
        if low.contains("project files") || low.contains("project structure") || low.contains("list files") {
            self.run_dev_list_files();
            return true;
        }
        if low.starts_with("read ") || low.starts_with("review ") {
            if self.config.project_dir.is_empty() || !self.config.perm_read {
                self.say("Choose a project folder and enable Read permission first.", 5.0);
                return true;
            }
            let rel = text.split_once(' ').map(|x| x.1.trim()).unwrap_or("");
            if rel.is_empty() {
                self.say("Tell me which file to read, e.g. 'read Cargo.toml'.", 4.0);
                return true;
            }
            match dev::read_project_file_safe(&self.config.project_dir, rel) {
                Ok((path, snippet)) => {
                    let consent = dev::confirm_action(
                        self.hwnd,
                        "Laila — Confirm sending file to Groq",
                        &format!(
                            "Send up to 3500 chars of this file to Groq for review?\n\n{}",
                            path.display()
                        ),
                    );
                    if !consent {
                        self.say("Okay, I didn't send that file.", 3.5);
                        return true;
                    }
                    let prompt = format!(
                        "Review this file ({}) honestly and concisely in 2 short sentences:\n{}",
                        rel, snippet
                    );
                    self.apply_user_message(&prompt);
                }
                Err(e) => self.say(&truncate_chars(&e, 140), 5.5),
            }
            return true;
        }
        if let Some((prog, args)) = dev::resolve_allowed_command(&low) {
            if self.config.project_dir.is_empty() || !self.config.perm_cmd {
                self.say("Choose a project folder and enable Command permission first.", 5.0);
                return true;
            }
            let cmd_str = format!("{} {}", prog, args.join(" "));
            let consent = dev::confirm_action(
                self.hwnd,
                "Laila — Confirm Command",
                &format!("Run this command?\n\n{}\n\nFolder:\n{}", cmd_str, self.config.project_dir),
            );
            if !consent {
                self.say("Cancelled command.", 3.0);
                return true;
            }
            let cwd = std::path::Path::new(&self.config.project_dir);
            match dev::run_captured(cwd, prog, &args) {
                Ok(out) => self.say(&truncate_chars(&out.replace('\n', " | "), 170), 8.0),
                Err(e) => self.say(&truncate_chars(&e.replace('\n', " | "), 170), 8.0),
            }
            return true;
        }
        false
    }

    fn apply_user_message(&mut self, text: &str) {
        let trimmed = text.trim();
        if trimmed.is_empty() {
            return;
        }
        let lower = trimmed.to_ascii_lowercase();

        // Instant playful voice/text action commands (zero AI cost!).
        if lower.contains("dance") {
            let now = Instant::now();
            self.state = CompanionState::Dancing;
            self.state_started = now;
            self.state_until = Some(now + Duration::from_millis(5000));
            self.bubble_text = Some("Dance time!".to_string());
            self.bubble_until = Some(now + Duration::from_millis(3500));
            self.dirty = true;
            return;
        }
        if lower == "fly" || lower.contains("can you fly") || lower.contains("laila fly") || lower.contains("fly around") {
            let now = Instant::now();
            self.state = CompanionState::Flying;
            self.state_started = now;
            self.state_until = Some(now + Duration::from_millis(5000));
            self.bubble_text = Some("Wheee, flying!".to_string());
            self.bubble_until = Some(now + Duration::from_millis(3500));
            self.dirty = true;
            return;
        }

        // Fast instant offline commands (zero API call needed!)
        let is_local_cmd = matches!(
            lower.as_str(),
            "direct" | "friendly" | "calm" | "voice on" | "voice off" | "mute" | "unmute"
                | "sleep" | "nap" | "wake" | "wake up" | "think" | "walk" | "walk in"
        ) || lower.contains("be direct")
            || lower.contains("be friendly")
            || lower.contains("be calm")
            || lower.contains("go to sleep");

        if is_local_cmd {
            let reply = persona::respond(trimmed, self.config.personality);
            if let Some(p) = reply.set_personality {
                self.config.personality = p;
                self.config.save();
            }
            if let Some(v) = reply.set_voice {
                self.config.voice_enabled = v;
                self.config.save();
                if !v {
                    self.voice.stop();
                }
            }
            if reply.walk_in {
                self.start_walk_in();
                return;
            }
            let now = Instant::now();
            self.bubble_text = Some(reply.text.clone());
            self.bubble_until = Some(now + Duration::from_secs_f32(reply.duration_secs));
            self.state = reply.state;
            self.state_started = now;
            self.state_until = match reply.state {
                CompanionState::Sleeping | CompanionState::Thinking | CompanionState::Idle => None,
                _ => Some(now + Duration::from_secs_f32(reply.duration_secs.min(3.0))),
            };
            if self.config.voice_enabled {
                self.say(&reply.text, reply.duration_secs);
                return;
            }
            self.dirty = true;
            return;
        }

        // Fast local memory, Jarvis & reminder actions (persisted immediately, zero API cost!).
        if self.try_dev_command(trimmed) {
            return;
        }
        if self.try_jarvis_command(trimmed) {
            return;
        }
        if vision::is_screen_query(trimmed) {
            self.trigger_screen_vision(trimmed);
            return;
        }
        if let Some(ca) = clock::parse_clock_command(trimmed) {
            self.handle_clock_action(ca);
            return;
        }
        if let Some(action) = memory::parse_local_action(trimmed) {
            self.handle_local_action(action);
            return;
        }

        // Send to Groq AI on a one-shot background thread.
        let Some(api_key) = secrets::load_key(self.provider.key_name()) else {
            self.say("Save your Groq API key first — paste it in the box.", 5.0);
            self.show_input(InputMode::ApiKey);
            return;
        };

        self.ai_busy = true;
        let now = Instant::now();
        self.state = CompanionState::Thinking;
        self.state_started = now;
        self.state_until = None;
        self.bubble_text = Some("Thinking…".to_string());
        self.bubble_until = None;
        self.dirty = true;

        let tx = self.ai_tx.clone();
        let hwnd_val = self.hwnd as isize;
        let provider = self.provider;
        let model = self.config.groq_model.clone();
        let personality = self.config.personality;
        let history = self.history.clone();
        let mut mem_ctx = self.memory.build_ai_context();
        if jarvis::is_clipboard_query(trimmed) {
            match read_clipboard_text(4000) {
                Some(clip) => {
                    mem_ctx.push_str(&format!("\n[User Clipboard Content]:\n{}\n", clip));
                }
                None => {
                    mem_ctx.push_str("\n[User Clipboard Content]: (empty — no text is currently copied)\n");
                }
            }
        }
        let user_msg = trimmed.to_string();
        let want_tts = self.config.voice_enabled;
        let azure_key = secrets::load_key("azure_speech");
        let azure_region = self.config.azure_region.clone();

        std::thread::spawn(move || {
            let mut ctx = mem_ctx;
            if let Some(live) = web::fetch_live_context_if_needed(&user_msg) {
                ctx.push_str(&live);
            }
            let reply = ai::chat(provider, &api_key, &model, personality, &ctx, &history, &user_msg);
            let (wav_out, tts_err) = if want_tts {
                if let Ok(ref ai_text) = reply {
                    match ai::synthesize_best_tts_wav(
                        provider,
                        &api_key,
                        azure_key.as_deref(),
                        &azure_region,
                        ai_text,
                    ) {
                        Ok(w) => (Some(w), None),
                        Err(e) => (None, Some(e)),
                    }
                } else {
                    (None, None)
                }
            } else {
                (None, None)
            };
            let _ = tx.send(WorkerResult::ChatReply {
                user: user_msg,
                reply,
                wav: wav_out,
                tts_err,
            });
            unsafe {
                PostMessageW(hwnd_val as HWND, WM_AI_RESULT, 0, 0);
            }
        });
    }

    fn push_history(&mut self, user: String, assistant: String) {
        self.memory.push_turn(&user, &assistant);
        self.history.push(Message { role: "user", content: user });
        self.history.push(Message { role: "assistant", content: assistant });
        if self.history.len() > MAX_HISTORY_MSGS {
            let extra = self.history.len() - MAX_HISTORY_MSGS;
            self.history.drain(0..extra);
        }
    }

    fn trigger_screen_vision(&mut self, user_prompt: &str) {
        let Some(api_key) = secrets::load_key(self.provider.key_name()) else {
            self.say("Save your Groq API key first — paste it in the box.", 5.0);
            self.show_input(InputMode::ApiKey);
            return;
        };
        let active_title = vision::active_window_title();
        let label = if active_title.is_empty() || active_title == "Laila" {
            "your primary screen".to_string()
        } else {
            format!("'{}'", truncate_chars(&active_title, 70))
        };
        if !self.screen_session_allowed {
            let ok = dev::confirm_action(
                self.hwnd,
                "Laila — Look at Screen Once",
                &format!(
                    "Allow Laila to look at {} when you ask during this session?\n\n(One-shot only when you ask; never continuous, never stored on disk.)",
                    label
                ),
            );
            if !ok {
                self.say("No worries, I didn't look at your screen.", 3.5);
                return;
            }
            self.screen_session_allowed = true;
        }

        self.ai_busy = true;
        let now = Instant::now();
        self.state = CompanionState::Thinking;
        self.state_started = now;
        self.state_until = None;
        self.bubble_text = Some("Looking at your screen…".to_string());
        self.bubble_until = None;
        self.dirty = true;

        let tx = self.ai_tx.clone();
        let hwnd_val = self.hwnd as isize;
        let provider = self.provider;
        let model = self.config.groq_model.clone();
        let personality = self.config.personality;
        let mut mem_ctx = self.memory.build_ai_context();
        if !active_title.is_empty() && active_title != "Laila" {
            mem_ctx.push_str(&format!("\nActive window title: {}\n", active_title));
        }
        let prompt = user_prompt.to_string();
        let want_tts = self.config.voice_enabled;
        let azure_key = secrets::load_key("azure_speech");
        let azure_region = self.config.azure_region.clone();

        std::thread::spawn(move || {
            let png_b64 = match vision::capture_screen_png_base64(768, 432) {
                Ok(b) => b,
                Err(e) => {
                    let _ = tx.send(WorkerResult::ChatReply {
                        user: prompt,
                        reply: Err(format!("Screen capture failed: {}", e)),
                        wav: None,
                        tts_err: None,
                    });
                    unsafe {
                        PostMessageW(hwnd_val as HWND, WM_AI_RESULT, 0, 0);
                    }
                    return;
                }
            };
            let reply = ai::chat_with_image(
                provider,
                &api_key,
                &model,
                personality,
                &mem_ctx,
                &prompt,
                &png_b64,
            );
            let (wav_out, tts_err) = if want_tts {
                if let Ok(ref ai_text) = reply {
                    match ai::synthesize_best_tts_wav(
                        provider,
                        &api_key,
                        azure_key.as_deref(),
                        &azure_region,
                        ai_text,
                    ) {
                        Ok(w) => (Some(w), None),
                        Err(e) => (None, Some(e)),
                    }
                } else {
                    (None, None)
                }
            } else {
                (None, None)
            };
            let _ = tx.send(WorkerResult::ChatReply {
                user: prompt,
                reply,
                wav: wav_out,
                tts_err,
            });
            unsafe {
                PostMessageW(hwnd_val as HWND, WM_AI_RESULT, 0, 0);
            }
        });
    }

    fn handle_clock_action(&mut self, action: ClockAction) {
        match action {
            ClockAction::OpenWindowsClock => {
                open_uri("ms-clock:");
                self.say("Opened Windows Clock for you!", 3.5);
            }
            ClockAction::ShowTime => {
                let t = clock::format_local_clock();
                self.say(&t, 4.5);
            }
            ClockAction::StopwatchStart => {
                self.stopwatch.start();
                self.say(&format!("Stopwatch running ({}).", self.stopwatch.format_elapsed()), 3.8);
            }
            ClockAction::StopwatchStop => {
                let _ = self.stopwatch.stop();
                self.say(&format!("Stopwatch stopped at {}.", self.stopwatch.format_elapsed()), 4.5);
            }
            ClockAction::StopwatchStatus => {
                let status = if self.stopwatch.is_running() { "running" } else { "stopped" };
                self.say(&format!("Stopwatch {}: {}.", status, self.stopwatch.format_elapsed()), 4.2);
            }
            ClockAction::StopwatchReset => {
                self.stopwatch.reset();
                self.say("Stopwatch reset to 00:00.0.", 3.2);
            }
            ClockAction::ExportLastReminderToCalendar => {
                let latest = self.memory.reminders.iter().rev().find(|r| !r.done);
                let Some(rem) = latest else {
                    self.say("No pending reminder to send to your Calendar yet.", 4.0);
                    return;
                };
                if let Some(path) = clock::export_reminder_ics(&rem.text, rem.due_unix) {
                    open_uri(&path.display().to_string());
                    self.say(&format!("Opened '{}' in your Calendar app!", truncate_chars(&rem.text, 55)), 4.8);
                } else {
                    self.say("Could not create calendar reminder file.", 4.0);
                }
            }
        }
    }

    fn handle_local_action(&mut self, action: LocalAction) {
        match action {
            LocalAction::Remember { category, text } => {
                self.memory.add_memory(category, &text);
                self.say(&format!("Got it, I'll remember: {}", truncate_chars(&text, 90)), 5.0);
            }
            LocalAction::RemindIn { text, delay_secs } => {
                let due = memory::now_unix() + delay_secs;
                self.memory.add_reminder(&text, due, 0);
                let label = if delay_secs >= 3600 {
                    format!("{}h", delay_secs / 3600)
                } else if delay_secs >= 60 {
                    format!("{}m", delay_secs / 60)
                } else {
                    format!("{}s", delay_secs)
                };
                self.say(&format!("Reminder set for {}: {}.", label, truncate_chars(&text, 80)), 5.0);
            }
            LocalAction::AddTask(text) => {
                self.memory.add_reminder(&text, 0, 0);
                self.say(&format!("Added task: {}.", truncate_chars(&text, 85)), 4.5);
            }
            LocalAction::ListTasks => {
                let msg = self.memory.pending_summary();
                self.say(&msg, 6.5);
            }
            LocalAction::ListMemories => {
                let msg = self.memory.memories_summary();
                self.say(&msg, 6.5);
            }
            LocalAction::CompleteTask(query) => {
                if let Some(done_txt) = self.memory.mark_done_matching(&query) {
                    self.say(&format!("Marked done: {}.", truncate_chars(&done_txt, 80)), 4.5);
                } else {
                    self.say("Couldn't find a matching pending task.", 4.0);
                }
            }
        }
    }

    fn update_tray_tooltip(&mut self, now: Instant) {
        let focus_left = if self.focus.is_active() {
            Some(self.focus.remaining_secs(now))
        } else {
            None
        };
        let pending_items: Vec<&str> = self
            .memory
            .reminders
            .iter()
            .filter(|r| !r.done)
            .map(|r| r.text.as_str())
            .collect();
        let tip = jarvis::format_tray_tip(
            focus_left,
            pending_items.len(),
            pending_items.first().copied(),
        );
        if tip != self.last_tray_tip {
            set_tray_tip(self.hwnd, TRAY_ID, &tip);
            self.last_tray_tip = tip;
        }
    }

    fn try_jarvis_command(&mut self, raw: &str) -> bool {
        let now = Instant::now();
        if let Some(cmd) = jarvis::parse_focus_command(raw) {
            match cmd {
                FocusCommand::Start(mins) => {
                    self.focus.start(mins, now);
                    self.update_tray_tooltip(now);
                    self.say(
                        &format!("Focus mode on for {} min. I'll stay quiet till you're done!", mins),
                        4.5,
                    );
                }
                FocusCommand::Stop => {
                    if self.focus.is_active() {
                        self.focus.stop();
                        self.update_tray_tooltip(now);
                        self.say("Focus session stopped.", 3.5);
                    } else {
                        self.say("No focus session running right now.", 3.5);
                    }
                }
                FocusCommand::Status => {
                    if self.focus.is_active() {
                        let secs = self.focus.remaining_secs(now);
                        let m = (secs + 59) / 60;
                        self.say(&format!("{} min left in your focus session, P!", m), 4.0);
                    } else {
                        self.say("No focus session active. Say 'start 25 min focus' anytime!", 4.2);
                    }
                }
            }
            return true;
        }
        if let Some(target) = jarvis::parse_launch_command(raw) {
            target.launch();
            self.say(&format!("Opening {}!", target.label()), 3.2);
            return true;
        }
        if let Some(search) = jarvis::parse_search_command(raw) {
            search.open();
            self.say("Opened that search in your browser!", 3.2);
            return true;
        }
        if jarvis::is_active_window_query(raw) {
            match foreground_window_title() {
                Some(title) => {
                    let short: String = title.chars().take(72).collect();
                    self.say(&format!("Looks like you're in: {}", short), 5.0);
                }
                None => self.say("I couldn't read the active window title right now.", 4.0),
            }
            return true;
        }
        if jarvis::is_briefing_query(raw) {
            let st = local_time();
            let (hr12, ampm) = match st.wHour {
                0 => (12, "AM"),
                1..=11 => (st.wHour, "AM"),
                12 => (12, "PM"),
                _ => (st.wHour - 12, "PM"),
            };
            let time_label = format!("{}:{:02} {}", hr12, st.wMinute, ampm);
            let pending = self.memory.reminders.iter().filter(|r| !r.done).count();
            let tx = self.ai_tx.clone();
            let hwnd_val = self.hwnd as isize;
            self.say_silent("Putting your quick briefing together…", 2.5);
            std::thread::spawn(move || {
                let weather = web::fetch_live_context_if_needed("weather today").map(|raw| {
                    raw.replace("[Live Web Lookup]", "")
                        .replace(':', " ")
                        .lines()
                        .next()
                        .unwrap_or("")
                        .trim()
                        .chars()
                        .take(55)
                        .collect::<String>()
                });
                let text = jarvis::format_briefing(&time_label, weather.as_deref(), pending);
                let _ = tx.send(WorkerResult::Spontaneous { text });
                unsafe {
                    PostMessageW(hwnd_val as HWND, WM_AI_RESULT, 0, 0);
                }
            });
            return true;
        }
        false
    }

    fn say_with_audio(&mut self, text: &str, secs: f32, wav: Option<Vec<u8>>, _tts_err: Option<String>) {
        let now = Instant::now();
        self.bubble_text = Some(text.to_string());
        self.bubble_until = Some(now + Duration::from_secs_f32(secs));
        self.state = CompanionState::Talking;
        self.state_started = now;
        self.state_until = Some(now + Duration::from_secs_f32(secs.min(3.5)));
        if let Some(w) = wav {
            self.voice.play_wav_async(w);
        }
        // Never fall back to robotic SAPI 5 when neural TTS hits a free-tier 429 rate limit;
        // show the clean speech bubble silently instead.
        self.dirty = true;
    }

    fn rand_u32(&mut self) -> u32 {
        // Tiny xorshift64 PRNG (zero external crates).
        let mut x = self.rng_state;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.rng_state = x;
        (x >> 32) as u32
    }

    fn apply_ai_tags(&mut self, raw: &str) -> String {
        let parsed = ai::extract_action_tags(raw);
        for (cat, txt) in parsed.memories {
            self.memory.add_memory(&cat, &txt);
        }
        for (secs, txt) in parsed.reminders {
            self.memory.add_reminder(&txt, memory::now_unix() + secs, 0);
        }
        for t in parsed.tasks {
            self.memory.add_reminder(&t, 0, 0);
        }
        for open_name in parsed.opens {
            if let Some(target) = jarvis::LaunchTarget::from_name(&open_name) {
                target.launch();
            }
        }
        for query in parsed.searches {
            jarvis::WebSearch::Google(query).open();
        }
        parsed.clean_text
    }

    fn trigger_autonomous_action(&mut self, now: Instant) {
        let roll = self.rand_u32() % 12;
        let next_wait = 10 + (self.rand_u32() % 12) as u64; // lively 10..21 s cadence
        self.next_auto_action = now + Duration::from_secs(next_wait);

        match roll {
            0..=1 => {
                // Smooth bottom-corner patrol (BottomLeft <-> BottomRight).
                let dest_corner = if self.corner == Corner::BottomRight {
                    Corner::BottomLeft
                } else {
                    Corner::BottomRight
                };
                let (dx, dy) = self.corner_coords(dest_corner);
                self.start_x = self.pos_x;
                self.start_y = self.pos_y;
                self.target_x = dx;
                self.target_y = dy;
                self.facing = if dx < self.start_x { -1.0 } else { 1.0 };
                self.corner = dest_corner;
                let dist = ((dx - self.start_x) as f32).hypot((dy - self.start_y) as f32);
                self.walk_duration_secs = (dist / 360.0).clamp(1.2, 4.2);
                self.state = CompanionState::Walking;
                self.state_started = now;
                self.state_until = Some(now + Duration::from_secs_f32(self.walk_duration_secs));
                self.dirty = true;
            }
            2..=3 => {
                // Playful autonomous taskbar peek with a genuine silent pop-up (no voice!).
                let line = if system_idle_secs() >= 150 {
                    persona::peek_line(self.rand_u32())
                } else {
                    persona::active_peek_line(self.rand_u32())
                };
                self.bubble_text = Some(line.to_string());
                self.bubble_until = Some(now + Duration::from_millis(4200));
                self.state = CompanionState::Peeking;
                self.state_started = now;
                self.state_until = Some(now + Duration::from_millis(4400));
                self.dirty = true;
            }
            4..=5 => {
                self.state = CompanionState::Dancing;
                self.state_started = now;
                self.state_until = Some(now + Duration::from_millis(4200));
                self.dirty = true;
            }
            6..=7 => {
                self.state = CompanionState::Flying;
                self.state_started = now;
                self.state_until = Some(now + Duration::from_millis(4000));
                self.dirty = true;
            }
            8 => {
                self.state = CompanionState::Stretching;
                self.state_started = now;
                self.state_until = Some(now + Duration::from_millis(3800));
                self.dirty = true;
            }
            9 => {
                self.state = CompanionState::Exercising;
                self.state_started = now;
                self.state_until = Some(now + Duration::from_millis(3600));
                self.dirty = true;
            }
            10 => {
                self.state = CompanionState::Singing;
                self.state_started = now;
                self.state_until = Some(now + Duration::from_millis(4200));
                self.dirty = true;
            }
            _ => {
                self.state = CompanionState::Sleeping;
                self.state_started = now;
                self.state_until = Some(now + Duration::from_millis(5500));
                self.dirty = true;
            }
        }
    }

    fn trigger_spontaneous_chat(&mut self, now: Instant) {
        let next_gap = 600 + (self.rand_u32() % 480) as u64; // every 10..18 minutes (not nagging!)
        self.next_spontaneous_chat = now + Duration::from_secs(next_gap);

        let Some(api_key) = secrets::load_key(self.provider.key_name()) else {
            return;
        };
        let st = local_time();
        let (hr12, ampm) = match st.wHour {
            0 => (12, "AM"),
            1..=11 => (st.wHour, "AM"),
            12 => (12, "PM"),
            _ => (st.wHour - 12, "PM"),
        };
        let time_label = format!("{}:{:02} {}", hr12, st.wMinute, ampm);

        self.ai_busy = true;
        let tx = self.ai_tx.clone();
        let hwnd_val = self.hwnd as isize;
        let provider = self.provider;
        let model = self.config.groq_model.clone();
        let personality = self.config.personality;
        let mut mem_ctx = self.memory.build_ai_context();
        if let Some(title) = foreground_window_title() {
            mem_ctx.push_str(&format!("\nUser's active window title: {}\n", title));
        }

        std::thread::spawn(move || {
            if let Ok(text) = ai::proactive_line(provider, &api_key, &model, personality, &mem_ctx, &time_label) {
                if !text.trim().is_empty() {
                    // Spontaneous pop-ups are always silent text bubbles (never play voice unprompted).
                    let _ = tx.send(WorkerResult::Spontaneous { text });
                    unsafe {
                        PostMessageW(hwnd_val as HWND, WM_AI_RESULT, 0, 0);
                    }
                    return;
                }
            }
            let _ = tx.send(WorkerResult::TtsAudio { wav: None });
            unsafe {
                PostMessageW(hwnd_val as HWND, WM_AI_RESULT, 0, 0);
            }
        });
    }

    fn drain_ai_results(&mut self) {
        while let Ok(res) = self.ai_rx.try_recv() {
            match res {
                WorkerResult::TtsAudio { wav } => {
                    // Do NOT clear `self.ai_busy` here — standalone TTS can return while a chat turn is in flight.
                    if let Some(w) = wav {
                        self.voice.play_wav_async(w);
                    }
                }
                WorkerResult::Spontaneous { text } => {
                    self.ai_busy = false;
                    let dur = (5.0 + (text.len() as f32 / 24.0)).clamp(5.0, 12.0);
                    self.say_silent(&text, dur);
                }
                WorkerResult::ChatReply { user, reply, wav, tts_err } => {
                    self.ai_busy = false;
                    match reply {
                        Ok(raw_text) => {
                            let text = self.apply_ai_tags(&raw_text);
                            self.push_history(user, text.clone());
                            let dur = (4.8 + (text.len() as f32 / 24.0)).clamp(4.8, 15.0);
                            self.say_with_audio(&text, dur, wav, tts_err);
                        }
                        Err(e) => {
                            self.say(&friendly_error_message(&e), 5.5);
                        }
                    }
                }
                WorkerResult::VoiceTurn { transcript, reply, wav, tts_err } => {
                    self.ai_busy = false;
                    match (transcript, reply) {
                        (Ok(user_text), maybe_reply) => {
                            if user_text.trim().is_empty() {
                                self.say("I didn't hear any speech — try speaking a little closer to the mic.", 4.5);
                                continue;
                            }
                            // Execute local dev / Jarvis / clock / screen / memory / reminder commands identically to typed input!
                            if self.try_dev_command(&user_text) {
                                continue;
                            }
                            if self.try_jarvis_command(&user_text) {
                                continue;
                            }
                            if vision::is_screen_query(&user_text) {
                                self.trigger_screen_vision(&user_text);
                                continue;
                            }
                            if let Some(ca) = clock::parse_clock_command(&user_text) {
                                self.handle_clock_action(ca);
                                continue;
                            }
                            if let Some(action) = memory::parse_local_action(&user_text) {
                                self.handle_local_action(action);
                                continue;
                            }
                            match maybe_reply {
                                Some(Ok(raw_ai)) => {
                                    let ai_text = self.apply_ai_tags(&raw_ai);
                                    self.push_history(user_text, ai_text.clone());
                                    let dur = (4.8 + (ai_text.len() as f32 / 24.0)).clamp(4.8, 15.0);
                                    self.say_with_audio(&ai_text, dur, wav, tts_err);
                                }
                                Some(Err(e)) => {
                                    self.say(&friendly_error_message(&e), 5.5);
                                }
                                None => {
                                    self.say("Didn't catch that — try again.", 4.0);
                                }
                            }
                        }
                        (Err(e), _) => {
                            self.say(&friendly_error_message(&e), 5.5);
                        }
                    }
                }
            }
        }
    }

    fn show_context_menu(&mut self) {
        unsafe {
            let menu = CreatePopupMenu();
            if menu.is_null() {
                return;
            }
            let append = |m: HMENU, id: usize, label: &str, checked: bool| {
                let w = wide_null(label);
                let flags = MF_STRING | if checked { MF_CHECKED } else { MF_UNCHECKED };
                AppendMenuW(m, flags, id, w.as_ptr());
            };

            append(menu, MENU_MIC_TOGGLE, "Talk to Laila (Ctrl+Alt+Space)", self.mic.is_recording());
            append(menu, MENU_TALK, "Type Message (Ctrl+Alt+L)", false);
            append(menu, MENU_LOOK_SCREEN, "Look at Screen…", false);
            AppendMenuW(menu, MF_SEPARATOR, 0, ptr::null());

            // Voice && Audio submenu
            let mic_devs = audio::list_devices();
            let audio_menu = CreatePopupMenu();
            if !audio_menu.is_null() {
                append(audio_menu, MENU_VOICE_TOGGLE, "Voice Output", self.config.voice_enabled);
                AppendMenuW(audio_menu, MF_SEPARATOR, 0, ptr::null());

                let mic_menu = CreatePopupMenu();
                if !mic_menu.is_null() {
                    let is_auto = self.config.mic_device.eq_ignore_ascii_case("auto");
                    append(mic_menu, MENU_MIC_AUTO, "Auto (Bluetooth / Headset)", is_auto);
                    for (i, (_, name)) in mic_devs.iter().enumerate() {
                        let active = !is_auto
                            && name.to_ascii_lowercase().contains(&self.config.mic_device.to_ascii_lowercase());
                        append(mic_menu, MENU_MIC_DEV_BASE + i, name, active);
                    }
                    let w_sub = wide_null("Microphone");
                    AppendMenuW(audio_menu, MF_POPUP, mic_menu as usize, w_sub.as_ptr());
                }

                let lang_menu = CreatePopupMenu();
                if !lang_menu.is_null() {
                    append(lang_menu, MENU_LANG_AUTO, "Auto Detect (EN / ML)", self.config.speech_lang == "auto");
                    append(lang_menu, MENU_LANG_ML, "Malayalam (ml)", self.config.speech_lang == "ml");
                    append(lang_menu, MENU_LANG_EN, "English (en)", self.config.speech_lang == "en");
                    let w_sub = wide_null("Speech Language");
                    AppendMenuW(audio_menu, MF_POPUP, lang_menu as usize, w_sub.as_ptr());
                }

                let w_sub = wide_null("Voice && Audio");
                AppendMenuW(menu, MF_POPUP, audio_menu as usize, w_sub.as_ptr());
            }

            // Memory && Reminders submenu
            let mem_menu = CreatePopupMenu();
            if !mem_menu.is_null() {
                append(mem_menu, MENU_SHOW_TASKS, "Pending Tasks", false);
                append(mem_menu, MENU_SHOW_MEMORIES, "Saved Memories", false);
                AppendMenuW(mem_menu, MF_SEPARATOR, 0, ptr::null());
                append(mem_menu, MENU_HYDRATION_TOGGLE, "Hydration Reminder (60 min)", self.config.hydration_mins > 0);
                append(mem_menu, MENU_BREAK_TOGGLE, "Break Reminder (50 min)", self.config.break_mins > 0);
                AppendMenuW(mem_menu, MF_SEPARATOR, 0, ptr::null());
                append(mem_menu, MENU_OPEN_DATA_DIR, "Open Memory Folder", false);
                let w_sub = wide_null("Memory && Reminders");
                AppendMenuW(menu, MF_POPUP, mem_menu as usize, w_sub.as_ptr());
            }

            // Clock && Dev submenu
            let tools_menu = CreatePopupMenu();
            if !tools_menu.is_null() {
                append(tools_menu, MENU_CLOCK_OPEN_WIN, "Open Windows Clock", false);
                append(tools_menu, MENU_CLOCK_SHOW_TIME, "Show Current Time", false);
                AppendMenuW(tools_menu, MF_SEPARATOR, 0, ptr::null());
                let sw_label = if self.stopwatch.is_running() {
                    format!("Stop Stopwatch ({})", self.stopwatch.format_elapsed())
                } else {
                    format!("Start Stopwatch ({})", self.stopwatch.format_elapsed())
                };
                append(tools_menu, MENU_CLOCK_SW_TOGGLE, &sw_label, self.stopwatch.is_running());
                append(tools_menu, MENU_CLOCK_SW_RESET, "Reset Stopwatch", false);
                append(tools_menu, MENU_CLOCK_EXPORT_ICS, "Export Reminder (.ics)", false);
                AppendMenuW(tools_menu, MF_SEPARATOR, 0, ptr::null());

                let has_dir = !self.config.project_dir.is_empty();
                let dir_label = if has_dir {
                    "Change Project Folder…"
                } else {
                    "Choose Project Folder…"
                };
                append(tools_menu, MENU_DEV_PICK_DIR, dir_label, has_dir);
                append(tools_menu, MENU_DEV_PERM_READ, "Read Files && Git", self.config.perm_read);
                append(tools_menu, MENU_DEV_PERM_CMD, "Run Approved Commands", self.config.perm_cmd);
                append(tools_menu, MENU_DEV_GIT_STATUS, "Check Git Status", false);
                append(tools_menu, MENU_DEV_LIST_FILES, "Show Project Structure", false);
                if has_dir {
                    append(tools_menu, MENU_DEV_CLEAR_DIR, "Remove Project Folder", false);
                }

                let w_sub = wide_null("Clock && Dev");
                AppendMenuW(menu, MF_POPUP, tools_menu as usize, w_sub.as_ptr());
            }

            // Settings submenu
            let settings_menu = CreatePopupMenu();
            if !settings_menu.is_null() {
                let pers_menu = CreatePopupMenu();
                if !pers_menu.is_null() {
                    append(
                        pers_menu,
                        MENU_PERS_DIRECT,
                        &Personality::Direct.label().replace('&', "&&"),
                        self.config.personality == Personality::Direct,
                    );
                    append(
                        pers_menu,
                        MENU_PERS_FRIENDLY,
                        &Personality::Friendly.label().replace('&', "&&"),
                        self.config.personality == Personality::Friendly,
                    );
                    append(
                        pers_menu,
                        MENU_PERS_CALM,
                        &Personality::Calm.label().replace('&', "&&"),
                        self.config.personality == Personality::Calm,
                    );
                    let w_sub = wide_null("Personality");
                    AppendMenuW(settings_menu, MF_POPUP, pers_menu as usize, w_sub.as_ptr());
                }

                let keys_menu = CreatePopupMenu();
                if !keys_menu.is_null() {
                    let has = secrets::has_key(self.provider.key_name());
                    let has_bk = secrets::has_key("groq_backup");
                    let has_gem = secrets::has_key("gemini");
                    let has_az = secrets::has_key("azure_speech");

                    append(
                        keys_menu,
                        MENU_SET_API_KEY,
                        if has { "Update Groq Key…" } else { "Set Groq Key…" },
                        has,
                    );
                    append(
                        keys_menu,
                        MENU_SET_BACKUP_KEY,
                        if has_bk { "Update Backup Groq Key…" } else { "Set Backup Groq Key…" },
                        has_bk,
                    );
                    append(
                        keys_menu,
                        MENU_SET_GEMINI_KEY,
                        if has_gem { "Update Gemini Key…" } else { "Set Gemini Key…" },
                        has_gem,
                    );
                    let az_label = if has_az {
                        format!("Update Azure Speech Key… ({})", self.config.azure_region)
                    } else {
                        "Set Azure Speech Key…".to_string()
                    };
                    append(keys_menu, MENU_SET_AZURE_KEY, &az_label, has_az);

                    if has || has_bk || has_gem || has_az {
                        AppendMenuW(keys_menu, MF_SEPARATOR, 0, ptr::null());
                        if has {
                            append(keys_menu, MENU_CLEAR_KEY, "Remove Groq Key", false);
                        }
                        if has_bk {
                            append(keys_menu, MENU_CLEAR_BACKUP_KEY, "Remove Backup Groq Key", false);
                        }
                        if has_gem {
                            append(keys_menu, MENU_CLEAR_GEMINI_KEY, "Remove Gemini Key", false);
                        }
                        if has_az {
                            append(keys_menu, MENU_CLEAR_AZURE_KEY, "Remove Azure Key", false);
                        }
                    }

                    let w_sub = wide_null("API Keys");
                    AppendMenuW(settings_menu, MF_POPUP, keys_menu as usize, w_sub.as_ptr());
                }

                AppendMenuW(settings_menu, MF_SEPARATOR, 0, ptr::null());
                append(settings_menu, MENU_AUTO_LIFE, "Autonomous Life", self.config.auto_life);
                append(settings_menu, MENU_STARTUP_TOGGLE, "Start with Windows", is_startup_enabled());
                AppendMenuW(settings_menu, MF_SEPARATOR, 0, ptr::null());
                append(settings_menu, MENU_CLEAR_HISTORY, "Clear Chat History", false);

                let w_sub = wide_null("Settings");
                AppendMenuW(menu, MF_POPUP, settings_menu as usize, w_sub.as_ptr());
            }

            AppendMenuW(menu, MF_SEPARATOR, 0, ptr::null());
            append(menu, MENU_TOGGLE_HIDE, if self.hidden { "Show Laila" } else { "Hide Laila" }, false);
            append(menu, MENU_EXIT, "Exit", false);

            let mut pt = POINT::default();
            GetCursorPos(&mut pt);
            SetForegroundWindow(self.hwnd);
            let cmd = TrackPopupMenu(
                menu,
                TPM_RETURNCMD | TPM_NONOTIFY | TPM_RIGHTBUTTON,
                pt.x,
                pt.y,
                0,
                self.hwnd,
                ptr::null(),
            ) as usize;
            DestroyMenu(menu);

            let now = Instant::now();
            match cmd {
                MENU_MIC_TOGGLE => self.toggle_mic(),
                MENU_TALK => self.show_input(InputMode::Chat),
                MENU_LOOK_SCREEN => self.trigger_screen_vision("Look at my screen and tell me what I'm doing or what tasks you see."),
                MENU_SET_API_KEY => self.show_input(InputMode::ApiKey),
                MENU_SET_BACKUP_KEY => self.show_input(InputMode::BackupApiKey),
                MENU_CLEAR_BACKUP_KEY => {
                    secrets::delete_key("groq_backup");
                    self.say("Removed your backup Groq API key.", 3.5);
                }
                MENU_SET_GEMINI_KEY => self.show_input(InputMode::GeminiKey),
                MENU_CLEAR_GEMINI_KEY => {
                    secrets::delete_key("gemini");
                    self.say("Removed Gemini STT key. Using Groq Whisper.", 4.0);
                }
                MENU_CLEAR_KEY => {
                    secrets::delete_key(self.provider.key_name());
                    self.say("Removed your saved Groq API key.", 3.8);
                }
                MENU_SET_AZURE_KEY => self.show_input(InputMode::AzureKey),
                MENU_CLEAR_AZURE_KEY => {
                    secrets::delete_key("azure_speech");
                    self.tts_error_warned = false;
                    self.say("Removed Azure Speech key. Using Groq Orpheus fallback.", 4.0);
                }
                MENU_CLEAR_HISTORY => {
                    self.history.clear();
                    self.memory.clear_history();
                    self.say("Cleared chat history.", 3.0);
                }
                MENU_SHOW_TASKS => {
                    let msg = self.memory.pending_summary();
                    self.say(&msg, 6.5);
                }
                MENU_SHOW_MEMORIES => {
                    let msg = self.memory.memories_summary();
                    self.say(&msg, 6.5);
                }
                MENU_CLOCK_OPEN_WIN => self.handle_clock_action(ClockAction::OpenWindowsClock),
                MENU_CLOCK_SHOW_TIME => self.handle_clock_action(ClockAction::ShowTime),
                MENU_CLOCK_SW_TOGGLE => {
                    if self.stopwatch.is_running() {
                        self.handle_clock_action(ClockAction::StopwatchStop);
                    } else {
                        self.handle_clock_action(ClockAction::StopwatchStart);
                    }
                }
                MENU_CLOCK_SW_RESET => self.handle_clock_action(ClockAction::StopwatchReset),
                MENU_CLOCK_EXPORT_ICS => self.handle_clock_action(ClockAction::ExportLastReminderToCalendar),
                MENU_HYDRATION_TOGGLE => {
                    if self.config.hydration_mins > 0 {
                        self.config.hydration_mins = 0;
                        self.memory.reminders.retain(|r| !(r.repeat_secs > 0 && r.text.to_ascii_lowercase().contains("water")));
                        self.memory.save_reminders();
                        self.say("Hydration reminder turned off.", 3.5);
                    } else {
                        self.config.hydration_mins = 60;
                        self.memory.add_reminder("Time to drink some water!", memory::now_unix() + 3600, 3600);
                        self.say("Hydration reminder on (every 60 minutes).", 4.0);
                    }
                    self.config.save();
                }
                MENU_BREAK_TOGGLE => {
                    if self.config.break_mins > 0 {
                        self.config.break_mins = 0;
                        self.memory.reminders.retain(|r| !(r.repeat_secs > 0 && r.text.to_ascii_lowercase().contains("break")));
                        self.memory.save_reminders();
                        self.say("Break reminder turned off.", 3.5);
                    } else {
                        self.config.break_mins = 50;
                        self.memory.add_reminder("Quick break — stretch and rest your eyes.", memory::now_unix() + 3000, 3000);
                        self.say("Break reminder on (every 50 minutes).", 4.0);
                    }
                    self.config.save();
                }
                MENU_DEV_PICK_DIR => {
                    if let Some(dir) = dev::pick_project_folder(self.hwnd) {
                        self.config.project_dir = dir.clone();
                        self.config.save();
                        self.say(&format!("Approved project folder: {}", truncate_chars(&dir, 75)), 5.0);
                    }
                }
                MENU_DEV_PERM_READ => {
                    self.config.perm_read = !self.config.perm_read;
                    self.config.save();
                    let msg = if self.config.perm_read {
                        "Read-only file & Git permission turned ON."
                    } else {
                        "Read-only file & Git permission turned OFF."
                    };
                    self.say(msg, 4.0);
                }
                MENU_DEV_PERM_CMD => {
                    self.config.perm_cmd = !self.config.perm_cmd;
                    self.config.save();
                    let msg = if self.config.perm_cmd {
                        "Approved command permission ON (I'll still ask Yes/No every time)."
                    } else {
                        "Command permission turned OFF."
                    };
                    self.say(msg, 4.5);
                }
                MENU_DEV_GIT_STATUS => self.run_dev_git_status(),
                MENU_DEV_LIST_FILES => self.run_dev_list_files(),
                MENU_DEV_CLEAR_DIR => {
                    self.config.project_dir.clear();
                    self.config.perm_read = false;
                    self.config.perm_cmd = false;
                    self.config.save();
                    self.say("Cleared approved project folder and dev permissions.", 4.0);
                }
                MENU_OPEN_DATA_DIR => {
                    if let Some(dir) = memory::data_dir() {
                        let _ = std::fs::create_dir_all(&dir);
                        open_folder(&dir);
                    }
                }
                MENU_PERS_DIRECT => {
                    self.config.personality = Personality::Direct;
                    self.config.save();
                    self.say("Personality set to Direct & Honest.", 3.8);
                }
                MENU_PERS_FRIENDLY => {
                    self.config.personality = Personality::Friendly;
                    self.config.save();
                    self.say("Personality set to Friendly!", 3.8);
                }
                MENU_PERS_CALM => {
                    self.config.personality = Personality::Calm;
                    self.config.save();
                    self.say("Personality set to Calm.", 3.8);
                }
                MENU_VOICE_TOGGLE => {
                    self.config.voice_enabled = !self.config.voice_enabled;
                    self.config.save();
                    if self.config.voice_enabled {
                        self.say("Voice output is on.", 3.5);
                    } else {
                        self.voice.stop();
                        self.say("Voice output is off.", 3.0);
                    }
                }
                MENU_STARTUP_TOGGLE => {
                    let target = !is_startup_enabled();
                    if set_startup_enabled(target) {
                        let msg = if target {
                            "Laila will start with Windows."
                        } else {
                            "Removed Laila from Windows startup."
                        };
                        self.say(msg, 3.8);
                    }
                }
                MENU_AUTO_LIFE => {
                    self.config.auto_life = !self.config.auto_life;
                    self.config.save();
                    if self.config.auto_life {
                        self.next_auto_action = now + Duration::from_secs(6);
                        self.say("Yay! I'll wander and stretch when I'm bored.", 3.8);
                    } else {
                        self.say("Okay, I'll stay put in my corner.", 3.5);
                    }
                }
                MENU_TOGGLE_HIDE => {
                    self.hidden = !self.hidden;
                    if self.hidden {
                        self.input.hide();
                    }
                    ShowWindow(self.hwnd, if self.hidden { SW_HIDE } else { SW_SHOWNOACTIVATE });
                    if !self.hidden {
                        self.dirty = true;
                    }
                }
                MENU_LANG_AUTO => {
                    self.config.speech_lang = "auto".to_string();
                    self.config.save();
                    self.say("Speech language set to Auto Detect.", 3.5);
                }
                MENU_LANG_ML => {
                    self.config.speech_lang = "ml".to_string();
                    self.config.save();
                    self.say("Speech language set to Malayalam. Go ahead!", 4.0);
                }
                MENU_LANG_EN => {
                    self.config.speech_lang = "en".to_string();
                    self.config.save();
                    self.say("Speech language set to English.", 3.5);
                }
                MENU_MIC_AUTO => {
                    self.config.mic_device = "auto".to_string();
                    self.config.save();
                    let (_, name) = audio::resolve_device("auto");
                    self.say(&format!("Mic set to Auto ({}).", name), 4.0);
                }
                id if id >= MENU_MIC_DEV_BASE && id < MENU_MIC_DEV_BASE + mic_devs.len() => {
                    let name = mic_devs[id - MENU_MIC_DEV_BASE].1.clone();
                    self.config.mic_device = name.clone();
                    self.config.save();
                    self.say(&format!("Mic set to {}.", name), 4.0);
                }
                MENU_EXIT => {
                    self.running = false;
                }
                _ => {}
            }
        }
    }

    fn handle_events(&mut self) {
        for ev in drain_events() {
            match ev {
                PendingEvent::MouseMove { x, y } => {
                    if self.dragging {
                        let mut pt = POINT::default();
                        unsafe { GetCursorPos(&mut pt); }
                        let dx = pt.x - self.drag_start_cursor.0;
                        let dy = pt.y - self.drag_start_cursor.1;
                        if dx.abs() > 6 || dy.abs() > 6 {
                            self.drag_moved = true;
                            self.pos_x = self.drag_start_pos.0 + dx;
                            self.pos_y = self.drag_start_pos.1 + dy;
                            self.dirty = true;
                        }
                    } else if !self.mic.is_recording()
                        && !self.ai_busy
                        && !self.hit_mic(x, y)
                        && self.state != CompanionState::Walking
                    {
                        let char_scale = self.scale * self.config.scale_factor;
                        let head_y = self.win_h as f32 - 44.0 * char_scale;
                        let now = Instant::now();
                        if (y as f32) < head_y {
                            if self.state != CompanionState::Headpat {
                                self.state = CompanionState::Headpat;
                                self.state_started = now;
                                self.state_until = Some(now + Duration::from_millis(900));
                                self.dirty = true;
                            } else {
                                self.state_until = Some(now + Duration::from_millis(700));
                            }
                        } else if self.state != CompanionState::Tickle {
                            self.state = CompanionState::Tickle;
                            self.state_started = now;
                            self.state_until = Some(now + Duration::from_millis(850));
                            self.dirty = true;
                        } else {
                            self.state_until = Some(now + Duration::from_millis(650));
                        }
                    }
                }
                PendingEvent::LeftClick { x, y } => {
                    if self.hit_mic(x, y) {
                        self.toggle_mic();
                    } else {
                        if self.hidden {
                            self.hidden = false;
                            unsafe {
                                ShowWindow(self.hwnd, SW_SHOWNOACTIVATE);
                            }
                        }
                        let mut pt = POINT::default();
                        unsafe {
                            GetCursorPos(&mut pt);
                            SetCapture(self.hwnd);
                        }
                        self.dragging = true;
                        self.drag_moved = false;
                        self.drag_start_cursor = (pt.x, pt.y);
                        self.drag_start_pos = (self.pos_x, self.pos_y);
                        self.drag_click_local = (x, y);
                    }
                }
                PendingEvent::LeftUp => {
                    if !self.dragging {
                        continue;
                    }
                    self.dragging = false;
                    unsafe { ReleaseCapture(); }
                    let now = Instant::now();
                    if self.drag_moved {
                        // Snap smoothly back into the nearest bottom corner so she never blocks center work!
                        let mid = (self.work_area.left + self.work_area.right) / 2;
                        let center_x = self.pos_x + (self.win_w as i32) / 2;
                        let dest_corner = if center_x < mid {
                            Corner::BottomLeft
                        } else {
                            Corner::BottomRight
                        };
                        let (dx, dy) = self.corner_coords(dest_corner);
                        self.start_x = self.pos_x;
                        self.start_y = self.pos_y;
                        self.target_x = dx;
                        self.target_y = dy;
                        self.facing = if dx < self.start_x { -1.0 } else { 1.0 };
                        self.corner = dest_corner;
                        let dist = ((dx - self.start_x) as f32).hypot((dy - self.start_y) as f32);
                        self.walk_duration_secs = (dist / 420.0).clamp(0.45, 2.2);
                        self.state = CompanionState::Walking;
                        self.state_started = now;
                        self.state_until = Some(now + Duration::from_secs_f32(self.walk_duration_secs));
                        self.dirty = true;
                    } else if !self.mic.is_recording() && !self.ai_busy {
                        let y = self.drag_click_local.1;
                        let char_scale = self.scale * self.config.scale_factor;
                        let head_y = self.win_h as f32 - 44.0 * char_scale;
                        let seed = self.rand_u32() as usize;
                        if (y as f32) < head_y {
                            const PATS: &[&str] = &[
                                "Hehe, headpats!",
                                "Hey, easy with the crests!",
                                "Okay fine, that feels nice.",
                                "More pats please!",
                            ];
                            self.state = CompanionState::Headpat;
                            self.state_started = now;
                            self.state_until = Some(now + Duration::from_millis(1600));
                            self.bubble_text = Some(PATS[seed % PATS.len()].to_string());
                            self.bubble_until = Some(now + Duration::from_millis(2600));
                            self.dirty = true;
                        } else {
                            const TICKLES: &[&str] = &[
                                "Hey, ticklish!",
                                "Boop!",
                                "Whoa careful!",
                                "Stop stop, that tickles!",
                            ];
                            self.state = CompanionState::Tickle;
                            self.state_started = now;
                            self.state_until = Some(now + Duration::from_millis(1500));
                            self.bubble_text = Some(TICKLES[seed % TICKLES.len()].to_string());
                            self.bubble_until = Some(now + Duration::from_millis(2500));
                            self.dirty = true;
                        }
                    }
                }
                PendingEvent::DoubleClick { x, y } => {
                    if !self.hit_mic(x, y) {
                        self.show_input(InputMode::Chat);
                    }
                }
                PendingEvent::HotkeyTalk => {
                    self.show_input(InputMode::Chat);
                }
                PendingEvent::HotkeyMic => {
                    self.toggle_mic();
                }
                PendingEvent::AiReady => {
                    self.drain_ai_results();
                }
                PendingEvent::RightClick | PendingEvent::TrayRightClick => {
                    self.show_context_menu();
                }
                PendingEvent::DisplayChanged => {
                    let dpi = unsafe { GetDpiForWindow(self.hwnd).max(96) };
                    self.recreate_surface_for_dpi(dpi);
                }
                PendingEvent::DpiChanged(dpi) => {
                    self.recreate_surface_for_dpi(dpi);
                }
                PendingEvent::Quit => {
                    self.running = false;
                }
            }
        }

        for ie in drain_input_events() {
            match ie {
                InputEvent::SubmitChat(text) => {
                    self.input.hide();
                    self.apply_user_message(&text);
                }
                InputEvent::SubmitApiKey(key) => {
                    self.input.hide();
                    let cleaned = key.trim().trim_matches('"').trim_matches('\'').trim();
                    if cleaned.is_empty() {
                        continue;
                    }
                    match secrets::save_key(self.provider.key_name(), cleaned) {
                        Ok(()) => {
                            self.tts_error_warned = false;
                            self.say(
                                "Groq key saved securely with Windows DPAPI! Click the mic or press Ctrl+Alt+L.",
                                5.5,
                            );
                        }
                        Err(e) => {
                            self.say(&format!("Could not save key: {}", e), 5.0);
                        }
                    }
                }
                InputEvent::SubmitAzureKey(raw) => {
                    self.input.hide();
                    let cleaned = raw.trim().trim_matches('"').trim_matches('\'').trim();
                    if cleaned.is_empty() {
                        continue;
                    }
                    let (region, key) = if let Some((r, k)) = cleaned.split_once(':') {
                        (r.trim().to_ascii_lowercase(), k.trim())
                    } else {
                        (self.config.azure_region.clone(), cleaned)
                    };
                    if key.is_empty() {
                        self.say("Azure Speech key was empty.", 3.5);
                        continue;
                    }
                    if !region.is_empty() {
                        self.config.azure_region = region;
                        self.config.save();
                    }
                    match secrets::save_key("azure_speech", key) {
                        Ok(()) => {
                            self.tts_error_warned = false;
                            self.say(
                                &format!(
                                    "Azure Neural voice saved ({})! Malayalam & Indian English ready.",
                                    self.config.azure_region
                                ),
                                5.5,
                            );
                        }
                        Err(e) => {
                            self.say(&format!("Could not save Azure key: {}", e), 5.0);
                        }
                    }
                }
                InputEvent::SubmitBackupApiKey(key) => {
                    self.input.hide();
                    let cleaned = key.trim().trim_matches('"').trim_matches('\'').trim();
                    if cleaned.is_empty() {
                        continue;
                    }
                    match secrets::save_key("groq_backup", cleaned) {
                        Ok(()) => {
                            self.say(
                                "Backup Groq key saved securely! I'll switch to it automatically if your main key hits a limit.",
                                5.5,
                            );
                        }
                        Err(e) => {
                            self.say(&format!("Could not save backup key: {}", e), 5.0);
                        }
                    }
                }
                InputEvent::SubmitGeminiKey(key) => {
                    self.input.hide();
                    let cleaned = key.trim().trim_matches('"').trim_matches('\'').trim();
                    if cleaned.is_empty() {
                        continue;
                    }
                    match secrets::save_key("gemini", cleaned) {
                        Ok(()) => {
                            self.say(
                                "Gemini key saved securely! I'll use it first for Malayalam & English voice.",
                                5.5,
                            );
                        }
                        Err(e) => {
                            self.say(&format!("Could not save Gemini key: {}", e), 5.0);
                        }
                    }
                }
                InputEvent::Dismiss => {
                    self.input.hide();
                }
            }
        }
    }

    fn ensure_surface_height(&mut self, desired_h: u32) {
        let base_h = (BASE_WIN_H * self.scale).round() as u32;
        let max_h = (self.work_area.bottom - self.work_area.top - 12).max(base_h as i32) as u32;
        let new_h = desired_h.clamp(base_h, max_h);
        if new_h == self.win_h {
            return;
        }
        // Keep the bottom edge (where Laila stands above the taskbar) rock-steady.
        let bottom_y = self.pos_y + self.win_h as i32;
        let target_bottom_y = self.target_y + self.win_h as i32;
        let start_bottom_y = self.start_y + self.win_h as i32;
        unsafe {
            SelectObject(self.mem_dc, self.old_dib);
            DeleteObject(self.dib);
            if let Ok((dib, old_dib, bits)) = create_dib(self.mem_dc, self.win_w, new_h) {
                self.dib = dib;
                self.old_dib = old_dib;
                self.dib_bits = bits;
                self.win_h = new_h;
                self.canvas = Canvas::new(self.win_w, new_h);
                self.pos_y = (bottom_y - new_h as i32).max(self.work_area.top);
                self.target_y = (target_bottom_y - new_h as i32).max(self.work_area.top);
                self.start_y = (start_bottom_y - new_h as i32).max(self.work_area.top);
            }
        }
    }

    fn render(&mut self, now: Instant) {
        if self.hidden {
            return;
        }
        let char_scale = self.scale * self.config.scale_factor;
        let head_offset = if self.state == CompanionState::Peeking {
            34.0 * char_scale
        } else {
            76.0 * char_scale
        };
        let desired_h = if let Some(ref text) = self.bubble_text {
            let bh = measure_bubble_height(&self.text_renderer, text, self.scale * 1.05);
            (head_offset + bh + 12.0 * self.scale).ceil() as u32
        } else {
            (BASE_WIN_H * self.scale).round() as u32
        };
        self.ensure_surface_height(desired_h);

        let t = now.duration_since(self.state_started).as_secs_f32();
        self.canvas.clear();

        // Floating mic button directly beside Laila.
        let (mx, my, mr) = self.mic_circle();
        let mic_vis = if self.mic.is_recording() {
            MicVisual::Recording
        } else if self.ai_busy {
            MicVisual::Busy
        } else {
            MicVisual::Idle
        };
        draw_mic_button(&mut self.canvas, mx, my, mr, mic_vis, t, self.mic.live_level);

        let char_cx = if self.corner.is_left() {
            52.0 * self.scale
        } else {
            self.win_w as f32 - 52.0 * self.scale
        };
        let char_foot_y = self.win_h as f32 - 4.0 * self.scale;

        // Smooth subtle cursor-tracking eye gaze (zero CPU cost when hidden).
        let mut pt = POINT::default();
        if unsafe { GetCursorPos(&mut pt) } != 0 {
            let head_screen_x = self.pos_x as f32 + char_cx;
            let head_screen_y = self.pos_y as f32 + char_foot_y - 44.0 * char_scale;
            let tx = ((pt.x as f32 - head_screen_x) / 280.0).clamp(-1.0, 1.0);
            let ty = ((pt.y as f32 - head_screen_y) / 240.0).clamp(-1.0, 1.0);
            self.eye_look.0 += (tx - self.eye_look.0) * 0.25;
            self.eye_look.1 += (ty - self.eye_look.1) * 0.25;
        }

        draw_laila(
            &mut self.canvas,
            char_cx,
            char_foot_y,
            char_scale,
            self.state,
            t,
            self.blink_active,
            self.facing,
            self.eye_look,
            &self.palette,
        );

        if let Some(ref text) = self.bubble_text {
            let anchor_x = if self.corner.is_left() {
                char_cx + 12.0 * self.scale
            } else {
                char_cx - 12.0 * self.scale
            };
            let anchor_y = if self.state == CompanionState::Peeking {
                char_foot_y - 30.0 * char_scale
            } else {
                char_foot_y - 72.0 * char_scale
            };
            draw_speech_bubble(
                &mut self.canvas,
                &self.text_renderer,
                text,
                anchor_x,
                anchor_y,
                self.scale * 1.05,
                false,
            );
        }

        unsafe {
            let len = (self.win_w * self.win_h * 4) as usize;
            ptr::copy_nonoverlapping(self.canvas.data.as_ptr(), self.dib_bits, len);
            let dst = POINT { x: self.pos_x, y: self.pos_y };
            let sz = SIZE { cx: self.win_w as LONG, cy: self.win_h as LONG };
            let src = POINT { x: 0, y: 0 };
            let blend = BLENDFUNCTION {
                BlendOp: AC_SRC_OVER,
                BlendFlags: 0,
                SourceConstantAlpha: 255,
                AlphaFormat: AC_SRC_ALPHA,
            };
            UpdateLayeredWindow(
                self.hwnd,
                ptr::null_mut(),
                &dst,
                &sz,
                self.mem_dc,
                &src,
                0,
                &blend,
                ULW_ALPHA,
            );
            // Re-assert topmost periodically instead of every single animation frame.
            if now.duration_since(self.topmost_assert_at) >= Duration::from_secs(3) {
                SetWindowPos(
                    self.hwnd,
                    HWND_TOPMOST,
                    0,
                    0,
                    0,
                    0,
                    SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
                );
                self.topmost_assert_at = now;
            }
        }
        self.dirty = false;
    }

    pub fn run(&mut self) {
        self.render(Instant::now());

        while self.running {
            unsafe {
                let mut msg = MSG::default();
                while PeekMessageW(&mut msg, ptr::null_mut(), 0, 0, PM_REMOVE) != 0 {
                    if msg.message == WM_QUIT {
                        self.running = false;
                        break;
                    }
                    TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }
            }
            if !self.running {
                break;
            }

            self.handle_events();
            if !self.running {
                break;
            }

            let now = Instant::now();

            // Fire any due reminders (event-driven, zero polling!) with a real Windows notification toast.
            if !self.mic.is_recording() && !self.ai_busy {
                let due = self.memory.collect_due(memory::now_unix());
                if let Some(first) = due.first() {
                    show_tray_toast(self.hwnd, TRAY_ID, "Laila Reminder", first);
                    self.say(&format!("Reminder: {}", first), 7.5);
                }
            }

            // Auto-stop recording when you pause speaking (no second click needed!).
            if self.mic.is_recording() {
                match self.mic.poll_vad(now) {
                    VadStatus::SpeechEnded => {
                        self.toggle_mic();
                    }
                    VadStatus::NoSpeechTimeout => {
                        // Even if VAD didn't trigger clearly on a quiet mic, stop after 9s and let Whisper check it!
                        self.toggle_mic();
                    }
                    VadStatus::KeepRecording => {}
                }
            }

            if self.state == CompanionState::Walking {
                let elapsed = now.duration_since(self.state_started).as_secs_f32();
                let dur = self.walk_duration_secs.max(0.5);
                let frac = (elapsed / dur).clamp(0.0, 1.0);
                // Smooth cubic ease-in-out for natural start/stop momentum along the bottom edge.
                let eased = if frac < 0.5 {
                    4.0 * frac * frac * frac
                } else {
                    1.0 - (-2.0 * frac + 2.0).powi(3) * 0.5
                };
                self.pos_x = self.start_x + ((self.target_x - self.start_x) as f32 * eased).round() as i32;
                self.pos_y = self.start_y + ((self.target_y - self.start_y) as f32 * eased).round() as i32;
                self.dirty = true;
                if frac >= 1.0 {
                    self.pos_x = self.target_x;
                    self.pos_y = self.target_y;
                    // Face slightly inward toward the desktop once parked in a corner.
                    self.facing = if self.corner.is_left() { 1.0 } else { -1.0 };
                    if self.walk_duration_secs <= 1.25 && self.start_x > self.work_area.right {
                        if secrets::has_key(self.provider.key_name()) {
                            let seed = self.rand_u32();
                            self.say(persona::greeting_varied(self.config.personality, seed), 4.5);
                        } else {
                            self.say("Hi, I'm Laila! Click the mic or right-click to add your Groq key.", 6.0);
                        }
                    } else {
                        self.state = CompanionState::Idle;
                        self.state_until = None;
                        self.dirty = true;
                    }
                }
            }

            // Focus / Pomodoro completion check (event-driven, zero polling).
            if let Some(mins) = self.focus.take_finished(now) {
                let msg = format!("{} min focus done! Time to stretch, P.", mins);
                self.say_silent(&msg, 6.0);
                show_tray_toast(self.hwnd, TRAY_ID, "Laila — Focus Complete", &msg);
                self.state = CompanionState::Dancing;
                self.state_started = now;
                self.state_until = Some(now + Duration::from_millis(5000));
                self.update_tray_tooltip(now);
                self.dirty = true;
            }

            // Free-will autonomous actions (corners-only moves, peeking on idle, stretching, exercising, singing).
            // Stay calm & quiet while Focus / Pomodoro mode is active.
            if self.config.auto_life
                && !self.focus.is_active()
                && !self.hidden
                && !self.mic.is_recording()
                && !self.ai_busy
                && !self.input.is_visible()
                && self.state == CompanionState::Idle
                && self.bubble_text.is_none()
            {
                // Piggyback one-shot laptop battery care on this wakeup (never polls separately).
                if let Some(batt_msg) = self.battery.check() {
                    self.say_silent(&batt_msg, 6.0);
                    show_tray_toast(self.hwnd, TRAY_ID, "Laila — Battery", &batt_msg);
                } else {
                    let idle_secs = system_idle_secs();
                    if idle_secs < 10 {
                        self.peeked_this_idle = false;
                    }
                    if idle_secs >= 150 && !self.peeked_this_idle {
                        // Genuine idle (no mouse/keyboard input for 2.5+ min) -> silent peek pop-up only!
                        self.peeked_this_idle = true;
                        let line = persona::peek_line(self.rand_u32());
                        self.say_silent(line, 5.5);
                        self.state = CompanionState::Peeking;
                        self.state_started = now;
                        self.state_until = Some(now + Duration::from_millis(5500));
                        self.dirty = true;
                    } else if now >= self.next_spontaneous_chat {
                        self.trigger_spontaneous_chat(now);
                    } else if now >= self.next_auto_action {
                        self.trigger_autonomous_action(now);
                    }
                }
            }
            self.update_tray_tooltip(now);

            if let Some(until) = self.state_until {
                if now >= until && self.state != CompanionState::Walking && !self.dragging {
                    // Safety net: if Laila ever ended up away from her corner, walk straight home!
                    let (cx, cy) = self.corner_coords(self.corner);
                    if (self.pos_x - cx).abs() > 16 || (self.pos_y - cy).abs() > 16 {
                        self.start_x = self.pos_x;
                        self.start_y = self.pos_y;
                        self.target_x = cx;
                        self.target_y = cy;
                        self.facing = if cx < self.start_x { -1.0 } else { 1.0 };
                        let dist = ((cx - self.start_x) as f32).hypot((cy - self.start_y) as f32);
                        self.walk_duration_secs = (dist / 420.0).clamp(0.45, 2.2);
                        self.state = CompanionState::Walking;
                        self.state_started = now;
                        self.state_until = Some(now + Duration::from_secs_f32(self.walk_duration_secs));
                    } else {
                        self.state = CompanionState::Idle;
                        self.state_until = None;
                    }
                    self.dirty = true;
                }
            }

            if let Some(until) = self.bubble_until {
                if now >= until {
                    self.bubble_text = None;
                    self.bubble_until = None;
                    self.dirty = true;
                }
            }

            if self.state == CompanionState::Idle && !self.hidden && !self.mic.is_recording() && !self.ai_busy {
                if self.blink_active && now >= self.blink_end {
                    self.blink_active = false;
                    // Natural varied blink interval (3..7 seconds) instead of robotic fixed cadence.
                    let next_ms = 3200 + (self.rand_u32() % 3800) as u64;
                    self.next_blink = now + Duration::from_millis(next_ms);
                    self.dirty = true;
                } else if !self.blink_active && now >= self.next_blink {
                    self.blink_active = true;
                    self.blink_end = now + Duration::from_millis(135);
                    self.dirty = true;
                }
            } else if self.blink_active {
                self.blink_active = false;
            }

            let animating = self.mic.is_recording()
                || self.ai_busy
                || matches!(
                    self.state,
                    CompanionState::Walking
                        | CompanionState::Talking
                        | CompanionState::Reacting
                        | CompanionState::Thinking
                        | CompanionState::Sleeping
                        | CompanionState::Stretching
                        | CompanionState::Exercising
                        | CompanionState::Singing
                        | CompanionState::Peeking
                        | CompanionState::Headpat
                        | CompanionState::Tickle
                        | CompanionState::Dancing
                        | CompanionState::Flying
                );
            if self.dirty || (animating && !self.hidden) {
                self.render(now);
            }

            let timeout_ms: DWORD = if self.hidden {
                INFINITE
            } else {
                let mut wait = if self.mic.is_recording() {
                    Duration::from_millis(65)
                } else if self.ai_busy {
                    Duration::from_millis(140)
                } else {
                    match self.state {
                        CompanionState::Walking => Duration::from_millis(33),
                        CompanionState::Talking | CompanionState::Reacting | CompanionState::Stretching | CompanionState::Exercising | CompanionState::Singing | CompanionState::Peeking | CompanionState::Headpat | CompanionState::Tickle | CompanionState::Dancing | CompanionState::Flying => Duration::from_millis(45),
                        CompanionState::Thinking | CompanionState::Sleeping => Duration::from_millis(180),
                        CompanionState::Idle => {
                            let mut w = if self.blink_active {
                                self.blink_end.saturating_duration_since(now)
                            } else {
                                self.next_blink.saturating_duration_since(now)
                            };
                            if self.config.auto_life {
                                w = w.min(self.next_auto_action.saturating_duration_since(now));
                            }
                            if let Some(fw) = self.focus.time_until_end(now) {
                                w = w.min(fw);
                            }
                            w
                        }
                    }
                };
                if let Some(u) = self.bubble_until {
                    wait = wait.min(u.saturating_duration_since(now));
                }
                if let Some(u) = self.state_until {
                    wait = wait.min(u.saturating_duration_since(now));
                }
                if let Some(rem_secs) = self.memory.secs_until_next(memory::now_unix()) {
                    wait = wait.min(Duration::from_secs(rem_secs.max(1)));
                }
                wait.as_millis().max(1) as DWORD
            };

            unsafe {
                MsgWaitForMultipleObjectsEx(0, ptr::null(), timeout_ms, QS_ALLINPUT, MWMO_INPUTAVAILABLE);
            }
        }
    }
}

impl Drop for LailaApp {
    fn drop(&mut self) {
        unsafe {
            if self.hotkey_talk_ok {
                UnregisterHotKey(self.hwnd, HOTKEY_TALK_ID);
            }
            if self.hotkey_mic_ok {
                UnregisterHotKey(self.hwnd, HOTKEY_MIC_ID);
            }
            if self.tray_added {
                let mut nid: NOTIFYICONDATAW = std::mem::zeroed();
                nid.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as DWORD;
                nid.hWnd = self.hwnd;
                nid.uID = TRAY_ID;
                Shell_NotifyIconW(NIM_DELETE, &mut nid);
            }
            if self.owns_tray_icon && !self.tray_icon.is_null() {
                DestroyIcon(self.tray_icon);
            }
            SelectObject(self.mem_dc, self.old_dib);
            DeleteObject(self.dib);
            DeleteDC(self.mem_dc);
            if !self.hwnd.is_null() {
                DestroyWindow(self.hwnd);
            }
        }
    }
}

fn friendly_error_message(raw: &str) -> String {
    let low = raw.to_ascii_lowercase();
    if low.contains("429") || low.contains("rate") || low.contains("limit") || low.contains("quota") || low.contains("exceeded") {
        "Hey P, I hit my free limit for a bit! Give me a minute and try again.".to_string()
    } else if low.contains("401") || low.contains("invalid api key") || low.contains("invalid_api_key") {
        "My API key looks off — check it in right-click -> AI Brain.".to_string()
    } else if low.contains("network") || low.contains("no response") || low.contains("winhttp") || low.contains("timeout") {
        "Can't reach the internet right now. Try again in a moment!".to_string()
    } else {
        "Oops, something glitched on my end. Try saying that again!".to_string()
    }
}

fn truncate_chars(s: &str, max_chars: usize) -> String {
    let mut chars = s.chars();
    let out: String = chars.by_ref().take(max_chars).collect();
    if chars.next().is_some() {
        format!("{}…", out)
    } else {
        out
    }
}

unsafe fn create_dib(mem_dc: HDC, w: u32, h: u32) -> Result<(HBITMAP, HGDIOBJ, *mut u8), &'static str> {
    let bmi = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as DWORD,
            biWidth: w as LONG,
            biHeight: -(h as LONG),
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
        return Err("CreateDIBSection failed");
    }
    let old = SelectObject(mem_dc, dib);
    Ok((dib, old, bits as *mut u8))
}

unsafe fn create_tray_icon() -> HICON {
    let size: u32 = 16;
    let mut c = Canvas::new(size, size);
    c.fill_circle(8.0, 8.0, 7.2, crate::canvas::Color::rgb(126, 118, 214));
    c.fill_circle(8.0, 8.0, 5.2, crate::canvas::Color::rgb(252, 250, 255));
    c.fill_circle(6.2, 7.8, 1.1, crate::canvas::Color::rgb(42, 46, 62));
    c.fill_circle(9.8, 7.8, 1.1, crate::canvas::Color::rgb(42, 46, 62));
    c.fill_circle(8.0, 10.3, 1.2, crate::canvas::Color::rgb(96, 182, 196));

    let bmi = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as DWORD,
            biWidth: size as LONG,
            biHeight: -(size as LONG),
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
    let dc = CreateCompatibleDC(ptr::null_mut());
    let color_bmp = CreateDIBSection(dc, &bmi, DIB_RGB_COLORS, &mut bits, ptr::null_mut(), 0);
    if !color_bmp.is_null() && !bits.is_null() {
        ptr::copy_nonoverlapping(c.data.as_ptr(), bits as *mut u8, (size * size * 4) as usize);
    }
    let mask_bytes = vec![0u8; (size * 2) as usize];
    let mask_bmp = CreateBitmap(size as i32, size as i32, 1, 1, mask_bytes.as_ptr() as *const c_void);
    let info = ICONINFO {
        fIcon: 1,
        xHotspot: 0,
        yHotspot: 0,
        hbmMask: mask_bmp,
        hbmColor: color_bmp,
    };
    let icon = CreateIconIndirect(&info);
    DeleteObject(color_bmp);
    DeleteObject(mask_bmp);
    DeleteDC(dc);
    icon
}

unsafe fn add_tray_icon(hwnd: HWND, icon: HICON) -> bool {
    let mut nid: NOTIFYICONDATAW = std::mem::zeroed();
    nid.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as DWORD;
    nid.hWnd = hwnd;
    nid.uID = TRAY_ID;
    nid.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
    nid.uCallbackMessage = WM_TRAYICON;
    nid.hIcon = icon;
    let tip = wide_null("Laila — AI Companion");
    let n = tip.len().min(nid.szTip.len());
    nid.szTip[..n].copy_from_slice(&tip[..n]);
    Shell_NotifyIconW(NIM_ADD, &mut nid) != 0
}
