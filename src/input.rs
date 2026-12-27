use std::ffi::c_void;
use std::ptr;

use crate::win32::*;

pub const HOTKEY_TALK_ID: i32 = 1;
pub const HOTKEY_MIC_ID: i32 = 2;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum InputMode {
    Chat,
    ApiKey,
    BackupApiKey,
    GeminiKey,
    AzureKey,
}

thread_local! {
    static INPUT_EVENTS: std::cell::RefCell<Vec<InputEvent>> = const { std::cell::RefCell::new(Vec::new()) };
    static ORIG_EDIT_PROC: std::cell::Cell<isize> = const { std::cell::Cell::new(0) };
    static CURRENT_MODE: std::cell::Cell<InputMode> = const { std::cell::Cell::new(InputMode::Chat) };
}

pub enum InputEvent {
    SubmitChat(String),
    SubmitApiKey(String),
    SubmitBackupApiKey(String),
    SubmitGeminiKey(String),
    SubmitAzureKey(String),
    Dismiss,
}

pub fn drain_input_events() -> Vec<InputEvent> {
    INPUT_EVENTS.with(|q| std::mem::take(&mut *q.borrow_mut()))
}

unsafe extern "system" fn edit_subclass_proc(
    hwnd: HWND,
    msg: UINT,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if msg == WM_KEYDOWN {
        if wparam == VK_RETURN {
            let text = get_window_text(hwnd);
            set_window_text(hwnd, "");
            let mode = CURRENT_MODE.with(|m| m.get());
            let ev = match mode {
                InputMode::Chat => InputEvent::SubmitChat(text),
                InputMode::ApiKey => InputEvent::SubmitApiKey(text),
                InputMode::BackupApiKey => InputEvent::SubmitBackupApiKey(text),
                InputMode::GeminiKey => InputEvent::SubmitGeminiKey(text),
                InputMode::AzureKey => InputEvent::SubmitAzureKey(text),
            };
            INPUT_EVENTS.with(|q| q.borrow_mut().push(ev));
            return 0;
        } else if wparam == VK_ESCAPE {
            set_window_text(hwnd, "");
            INPUT_EVENTS.with(|q| q.borrow_mut().push(InputEvent::Dismiss));
            return 0;
        }
    } else if msg == WM_CHAR && (wparam == 13 || wparam == 27) {
        return 0;
    }

    let orig = ORIG_EDIT_PROC.with(|p| p.get());
    if orig != 0 {
        let f: unsafe extern "system" fn(HWND, UINT, WPARAM, LPARAM) -> LRESULT =
            std::mem::transmute(orig);
        CallWindowProcW(Some(f), hwnd, msg, wparam, lparam)
    } else {
        DefWindowProcW(hwnd, msg, wparam, lparam)
    }
}

unsafe extern "system" fn popup_wnd_proc(
    hwnd: HWND,
    msg: UINT,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_ACTIVATE => {
            if (wparam & 0xFFFF) == WA_INACTIVE {
                INPUT_EVENTS.with(|q| q.borrow_mut().push(InputEvent::Dismiss));
            }
            0
        }
        WM_CTLCOLOREDIT => {
            let hdc = wparam as HDC;
            SetTextColor(hdc, 0x0038_2824);
            SetBkColor(hdc, 0x00FF_FCFC);
            GetSysColorBrush(COLOR_WINDOW) as LRESULT
        }
        WM_CLOSE => {
            INPUT_EVENTS.with(|q| q.borrow_mut().push(InputEvent::Dismiss));
            0
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

/// Tiny native Win32 floating input bar for chat or password-masked API key entry.
pub struct FloatingInput {
    hwnd: HWND,
    edit: HWND,
    font: HFONT,
    visible: bool,
    mode: InputMode,
}

impl FloatingInput {
    pub fn new(hinst: HINSTANCE, owner: HWND, scale: f32) -> Result<Self, &'static str> {
        unsafe {
            let class_name = wide_null("LailaFloatingInput");
            let wc = WNDCLASSEXW {
                cbSize: std::mem::size_of::<WNDCLASSEXW>() as UINT,
                style: CS_HREDRAW | CS_VREDRAW,
                lpfnWndProc: Some(popup_wnd_proc),
                cbClsExtra: 0,
                cbWndExtra: 0,
                hInstance: hinst,
                hIcon: ptr::null_mut(),
                hCursor: LoadCursorW(ptr::null_mut(), IDC_ARROW),
                hbrBackground: GetSysColorBrush(COLOR_WINDOW),
                lpszMenuName: ptr::null(),
                lpszClassName: class_name.as_ptr(),
                hIconSm: ptr::null_mut(),
            };
            RegisterClassExW(&wc);

            let width = (284.0 * scale).round() as i32;
            let height = (40.0 * scale).round() as i32;

            let hwnd = CreateWindowExW(
                WS_EX_TOPMOST | WS_EX_TOOLWINDOW,
                class_name.as_ptr(),
                wide_null("Talk to Laila").as_ptr(),
                WS_POPUP | WS_BORDER,
                0,
                0,
                width,
                height,
                owner,
                ptr::null_mut(),
                hinst,
                ptr::null_mut(),
            );
            if hwnd.is_null() {
                return Err("failed to create floating input window");
            }

            let pad_x = (10.0 * scale).round() as i32;
            let pad_y = (8.0 * scale).round() as i32;
            let edit = CreateWindowExW(
                0,
                wide_null("EDIT").as_ptr(),
                wide_null("").as_ptr(),
                WS_CHILD | WS_VISIBLE | ES_AUTOHSCROLL,
                pad_x,
                pad_y,
                width - pad_x * 2,
                height - pad_y * 2,
                hwnd,
                ptr::null_mut(),
                hinst,
                ptr::null_mut(),
            );
            if edit.is_null() {
                DestroyWindow(hwnd);
                return Err("failed to create EDIT control");
            }

            let font = CreateFontW(
                -(14.0 * scale).round() as i32,
                0,
                0,
                0,
                FW_NORMAL,
                0,
                0,
                0,
                DEFAULT_CHARSET,
                OUT_DEFAULT_PRECIS,
                CLIP_DEFAULT_PRECIS,
                ANTIALIASED_QUALITY,
                DEFAULT_PITCH | FF_SWISS,
                wide_null("Segoe UI").as_ptr(),
            );
            SendMessageW(edit, WM_SETFONT, font as WPARAM, 1);

            let prev =
                SetWindowLongPtrW(edit, GWLP_WNDPROC, edit_subclass_proc as *const () as isize);
            ORIG_EDIT_PROC.with(|p| p.set(prev));

            let corner_pref: u32 = 2; // DWMWCP_ROUND
            let _ = DwmSetWindowAttribute(
                hwnd,
                33,
                &corner_pref as *const u32 as *const c_void,
                std::mem::size_of::<u32>() as DWORD,
            );

            Ok(Self {
                hwnd,
                edit,
                font,
                visible: false,
                mode: InputMode::Chat,
            })
        }
    }

    pub fn is_visible(&self) -> bool {
        self.visible
    }

    pub fn mode(&self) -> InputMode {
        self.mode
    }

    pub fn show_near(
        &mut self,
        anchor_right: i32,
        anchor_bottom: i32,
        scale: f32,
        mode: InputMode,
    ) {
        self.mode = mode;
        CURRENT_MODE.with(|m| m.set(mode));

        let width = (284.0 * scale).round() as i32;
        let height = (40.0 * scale).round() as i32;
        let work = primary_work_area();
        let x = (anchor_right - width)
            .clamp(work.left + 8, (work.right - width - 8).max(work.left + 8));
        let y = (anchor_bottom - height)
            .clamp(work.top + 8, (work.bottom - height - 8).max(work.top + 8));
        let pad_x = (10.0 * scale).round() as i32;
        let pad_y = (8.0 * scale).round() as i32;

        const EM_SETPASSWORDCHAR: UINT = 0x00CC;
        unsafe {
            set_window_text(self.edit, "");
            match mode {
                InputMode::Chat => {
                    SendMessageW(self.edit, EM_SETPASSWORDCHAR, 0, 0);
                    let cue = wide_null("Ask Laila… (Enter to send)");
                    SendMessageW(self.edit, EM_SETCUEBANNER, 1, cue.as_ptr() as LPARAM);
                }
                InputMode::ApiKey => {
                    SendMessageW(self.edit, EM_SETPASSWORDCHAR, '•' as WPARAM, 0);
                    let cue = wide_null("Paste Groq API key… (Enter saves encrypted)");
                    SendMessageW(self.edit, EM_SETCUEBANNER, 1, cue.as_ptr() as LPARAM);
                }
                InputMode::BackupApiKey => {
                    SendMessageW(self.edit, EM_SETPASSWORDCHAR, '•' as WPARAM, 0);
                    let cue = wide_null("Paste BACKUP Groq key… (Enter saves encrypted)");
                    SendMessageW(self.edit, EM_SETCUEBANNER, 1, cue.as_ptr() as LPARAM);
                }
                InputMode::GeminiKey => {
                    SendMessageW(self.edit, EM_SETPASSWORDCHAR, '•' as WPARAM, 0);
                    let cue = wide_null("Paste Gemini Free-tier key… (Enter saves encrypted)");
                    SendMessageW(self.edit, EM_SETCUEBANNER, 1, cue.as_ptr() as LPARAM);
                }
                InputMode::AzureKey => {
                    SendMessageW(self.edit, EM_SETPASSWORDCHAR, '•' as WPARAM, 0);
                    let cue = wide_null("Azure key or region:key (Enter saves encrypted)");
                    SendMessageW(self.edit, EM_SETCUEBANNER, 1, cue.as_ptr() as LPARAM);
                }
            }
            SetWindowPos(self.hwnd, HWND_TOPMOST, x, y, width, height, 0);
            SetWindowPos(
                self.edit,
                ptr::null_mut(),
                pad_x,
                pad_y,
                width - pad_x * 2,
                height - pad_y * 2,
                SWP_NOACTIVATE,
            );
            ShowWindow(self.hwnd, SW_SHOW);
            SetForegroundWindow(self.hwnd);
            SetFocus(self.edit);
        }
        self.visible = true;
    }

    pub fn hide(&mut self) {
        if !self.visible {
            return;
        }
        unsafe {
            set_window_text(self.edit, "");
            ShowWindow(self.hwnd, SW_HIDE);
        }
        self.visible = false;
    }
}

impl Drop for FloatingInput {
    fn drop(&mut self) {
        unsafe {
            if !self.hwnd.is_null() {
                DestroyWindow(self.hwnd);
            }
            if !self.font.is_null() {
                DeleteObject(self.font);
            }
        }
    }
}

fn get_window_text(hwnd: HWND) -> String {
    unsafe {
        let len = GetWindowTextLengthW(hwnd);
        if len <= 0 {
            return String::new();
        }
        let mut buf = vec![0u16; (len + 1) as usize];
        let copied = GetWindowTextW(hwnd, buf.as_mut_ptr(), buf.len() as i32);
        String::from_utf16_lossy(&buf[..copied.max(0) as usize])
    }
}

fn set_window_text(hwnd: HWND, s: &str) {
    let w = wide_null(s);
    unsafe {
        SetWindowTextW(hwnd, w.as_ptr());
    }
}
