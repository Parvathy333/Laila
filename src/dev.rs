#![allow(clippy::upper_case_acronyms)] // Match the Windows SDK type names.
#![allow(non_snake_case)]

use std::ffi::c_void;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::ptr;

use crate::win32::{wide_null, HWND};

// Native Windows folder picker (SHBrowseForFolderW) & confirmation MessageBoxW.
// Zero external crates, strict permission gating, blocks secrets and path traversal.

#[repr(C)]
struct BROWSEINFOW {
    hwndOwner: HWND,
    pidlRoot: *mut c_void,
    pszDisplayName: *mut u16,
    lpszTitle: *const u16,
    ulFlags: u32,
    lpfn: *mut c_void,
    lParam: isize,
    iImage: i32,
}

const BIF_RETURNONLYFSDIRS: u32 = 0x0001;
const BIF_NEWDIALOGSTYLE: u32 = 0x0040;
const MB_YESNO: u32 = 0x0000_0004;
const MB_ICONQUESTION: u32 = 0x0000_0020;
const MB_TOPMOST: u32 = 0x0004_0000;
const IDYES: i32 = 6;

#[link(name = "shell32")]
extern "system" {
    fn SHBrowseForFolderW(lpbi: *mut BROWSEINFOW) -> *mut c_void;
    fn SHGetPathFromIDListW(pidl: *mut c_void, pszPath: *mut u16) -> i32;
}

#[link(name = "ole32")]
extern "system" {
    fn CoTaskMemFree(pv: *mut c_void);
}

#[link(name = "user32")]
extern "system" {
    fn MessageBoxW(hWnd: HWND, lpText: *const u16, lpCaption: *const u16, uType: u32) -> i32;
}

/// Shows a native Windows folder picker so the user explicitly approves a project directory.
pub fn pick_project_folder(owner: HWND) -> Option<String> {
    let mut display = vec![0u16; 260];
    let title =
        wide_null("Choose a project folder for Laila (read-only unless you approve commands)");
    let mut bi = BROWSEINFOW {
        hwndOwner: owner,
        pidlRoot: ptr::null_mut(),
        pszDisplayName: display.as_mut_ptr(),
        lpszTitle: title.as_ptr(),
        ulFlags: BIF_RETURNONLYFSDIRS | BIF_NEWDIALOGSTYLE,
        lpfn: ptr::null_mut(),
        lParam: 0,
        iImage: 0,
    };
    unsafe {
        let pidl = SHBrowseForFolderW(&mut bi);
        if pidl.is_null() {
            return None;
        }
        let mut path_buf = vec![0u16; 520];
        let ok = SHGetPathFromIDListW(pidl, path_buf.as_mut_ptr());
        CoTaskMemFree(pidl);
        if ok == 0 {
            return None;
        }
        let end = path_buf
            .iter()
            .position(|&c| c == 0)
            .unwrap_or(path_buf.len());
        let p = String::from_utf16_lossy(&path_buf[..end])
            .trim()
            .to_string();
        if p.is_empty() {
            None
        } else {
            Some(p)
        }
    }
}

/// Modern, clean Windows 11-style consent dialog (rounded corners, Segoe UI, soft palette).
/// Falls back to MessageBoxW only if window creation ever fails.
pub fn confirm_action(owner: HWND, title: &str, body: &str) -> bool {
    use crate::win32::*;
    use std::cell::Cell;

    const BTN_ALLOW: usize = 2001;
    const BTN_CANCEL: usize = 2002;
    const WM_COMMAND: UINT = 0x0111;
    const BS_PUSHBUTTON: DWORD = 0x0000_0000;
    const BS_DEFPUSHBUTTON: DWORD = 0x0000_0001;
    const WM_PAINT: UINT = 0x000F;
    const WM_CTLCOLORSTATIC: UINT = 0x0138;
    const SS_LEFT: DWORD = 0x0000_0000;

    thread_local! {
        static RESULT: Cell<Option<bool>> = const { Cell::new(None) };
    }

    unsafe extern "system" fn dlg_proc(
        hwnd: HWND,
        msg: UINT,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        match msg {
            WM_COMMAND => {
                let id = wparam & 0xFFFF;
                if id == BTN_ALLOW {
                    RESULT.with(|r| r.set(Some(true)));
                    return 0;
                } else if id == BTN_CANCEL {
                    RESULT.with(|r| r.set(Some(false)));
                    return 0;
                }
                0
            }
            WM_CTLCOLORSTATIC => {
                let hdc = wparam as HDC;
                SetTextColor(hdc, 0x0040_2A20); // dark slate ink (BGR)
                SetBkColor(hdc, 0x00FF_FCFA); // crisp porcelain white (BGR)
                GetSysColorBrush(COLOR_WINDOW) as LRESULT
            }
            WM_KEYDOWN => {
                if wparam == VK_ESCAPE {
                    RESULT.with(|r| r.set(Some(false)));
                    return 0;
                } else if wparam == VK_RETURN {
                    RESULT.with(|r| r.set(Some(true)));
                    return 0;
                }
                0
            }
            WM_CLOSE => {
                RESULT.with(|r| r.set(Some(false)));
                0
            }
            WM_PAINT => DefWindowProcW(hwnd, msg, wparam, lparam),
            _ => DefWindowProcW(hwnd, msg, wparam, lparam),
        }
    }

    RESULT.with(|r| r.set(None));

    unsafe {
        let hinst = GetModuleHandleW(ptr::null());
        let cls = wide_null("LailaModernConsentDlg");
        let wc = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as UINT,
            style: CS_HREDRAW | CS_VREDRAW,
            lpfnWndProc: Some(dlg_proc),
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: hinst,
            hIcon: ptr::null_mut(),
            hCursor: LoadCursorW(ptr::null_mut(), IDC_ARROW),
            hbrBackground: GetSysColorBrush(COLOR_WINDOW),
            lpszMenuName: ptr::null(),
            lpszClassName: cls.as_ptr(),
            hIconSm: ptr::null_mut(),
        };
        RegisterClassExW(&wc);

        let dpi = if !owner.is_null() {
            GetDpiForWindow(owner).max(96)
        } else {
            GetDpiForSystem().max(96)
        };
        let s = dpi as f32 / 96.0;
        let dlg_w = (360.0 * s).round() as i32;
        let dlg_h = (230.0 * s).round() as i32;
        let work = primary_work_area();
        let x = work.left + (work.right - work.left - dlg_w) / 2;
        let y = work.top + (work.bottom - work.top - dlg_h) / 2;

        let hwnd = CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_TOOLWINDOW,
            cls.as_ptr(),
            wide_null(title).as_ptr(),
            WS_POPUP | WS_BORDER,
            x,
            y,
            dlg_w,
            dlg_h,
            owner,
            ptr::null_mut(),
            hinst,
            ptr::null_mut(),
        );
        if hwnd.is_null() {
            let wt = wide_null(title);
            let wb = wide_null(body);
            return MessageBoxW(
                owner,
                wb.as_ptr(),
                wt.as_ptr(),
                MB_YESNO | MB_ICONQUESTION | MB_TOPMOST,
            ) == IDYES;
        }

        // Rounded corners on Windows 11
        let corner_pref: u32 = 2; // DWMWCP_ROUND
        let _ = DwmSetWindowAttribute(
            hwnd,
            33,
            &corner_pref as *const u32 as *const c_void,
            std::mem::size_of::<u32>() as DWORD,
        );

        let font_title = CreateFontW(
            -(17.0 * s).round() as i32,
            0,
            0,
            0,
            FW_SEMIBOLD,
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
        let font_body = CreateFontW(
            -(13.5 * s).round() as i32,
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

        let pad = (22.0 * s).round() as i32;
        let lbl_title = CreateWindowExW(
            0,
            wide_null("STATIC").as_ptr(),
            wide_null(title).as_ptr(),
            WS_CHILD | WS_VISIBLE | SS_LEFT,
            pad,
            (18.0 * s).round() as i32,
            dlg_w - pad * 2,
            (26.0 * s).round() as i32,
            hwnd,
            ptr::null_mut(),
            hinst,
            ptr::null_mut(),
        );
        SendMessageW(lbl_title, WM_SETFONT, font_title as WPARAM, 1);

        let lbl_body = CreateWindowExW(
            0,
            wide_null("STATIC").as_ptr(),
            wide_null(body).as_ptr(),
            WS_CHILD | WS_VISIBLE | SS_LEFT,
            pad,
            (52.0 * s).round() as i32,
            dlg_w - pad * 2,
            (117.0 * s).round() as i32,
            hwnd,
            ptr::null_mut(),
            hinst,
            ptr::null_mut(),
        );
        SendMessageW(lbl_body, WM_SETFONT, font_body as WPARAM, 1);

        let btn_w = (96.0 * s).round() as i32;
        let btn_h = (32.0 * s).round() as i32;
        let btn_y = dlg_h - btn_h - (18.0 * s).round() as i32;

        let btn_cancel = CreateWindowExW(
            0,
            wide_null("BUTTON").as_ptr(),
            wide_null("Cancel").as_ptr(),
            WS_CHILD | WS_VISIBLE | BS_PUSHBUTTON,
            dlg_w - pad - btn_w * 2 - (10.0 * s).round() as i32,
            btn_y,
            btn_w,
            btn_h,
            hwnd,
            BTN_CANCEL as HMENU,
            hinst,
            ptr::null_mut(),
        );
        SendMessageW(btn_cancel, WM_SETFONT, font_body as WPARAM, 1);

        let btn_allow = CreateWindowExW(
            0,
            wide_null("BUTTON").as_ptr(),
            wide_null("Allow").as_ptr(),
            WS_CHILD | WS_VISIBLE | BS_DEFPUSHBUTTON,
            dlg_w - pad - btn_w,
            btn_y,
            btn_w,
            btn_h,
            hwnd,
            BTN_ALLOW as HMENU,
            hinst,
            ptr::null_mut(),
        );
        SendMessageW(btn_allow, WM_SETFONT, font_body as WPARAM, 1);

        ShowWindow(hwnd, SW_SHOW);
        SetForegroundWindow(hwnd);
        SetFocus(btn_cancel);

        let mut msg = MSG::default();
        loop {
            if let Some(ans) = RESULT.with(|r| r.get()) {
                DestroyWindow(hwnd);
                DeleteObject(font_title);
                DeleteObject(font_body);
                return ans;
            }
            if PeekMessageW(&mut msg, ptr::null_mut(), 0, 0, PM_REMOVE) != 0 {
                if msg.message == WM_QUIT {
                    PostQuitMessage(msg.wParam as i32);
                    DestroyWindow(hwnd);
                    DeleteObject(font_title);
                    DeleteObject(font_body);
                    return false;
                }
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            } else {
                MsgWaitForMultipleObjectsEx(
                    0,
                    ptr::null(),
                    INFINITE,
                    QS_ALLINPUT,
                    MWMO_INPUTAVAILABLE,
                );
            }
        }
    }
}

fn is_secret_filename(path: &Path) -> bool {
    let name = path
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    name == ".env"
        || name.starts_with(".env.")
        || name.ends_with(".dpapi")
        || name.ends_with(".pem")
        || name.ends_with(".key")
        || name.ends_with(".pfx")
        || name.ends_with(".p12")
        || name.contains("secret")
        || name.contains("credential")
        || name.contains("password")
}

/// Lists top-level files/folders in the approved project directory (skips heavy build dirs).
pub fn list_project_structure(project_dir: &str) -> Result<String, String> {
    let root = Path::new(project_dir);
    if !root.is_dir() {
        return Err("Approved project folder does not exist.".to_string());
    }
    let mut entries = Vec::new();
    let rd = fs::read_dir(root).map_err(|e| format!("Could not read folder: {}", e))?;
    for entry in rd.flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        if matches!(
            name.as_str(),
            ".git" | "target" | "node_modules" | ".venv" | "dist" | "build"
        ) {
            continue;
        }
        let is_dir = entry.file_type().map(|t| t.is_dir()).unwrap_or(false);
        entries.push(if is_dir { format!("{}/", name) } else { name });
    }
    entries.sort();
    entries.truncate(28);
    if entries.is_empty() {
        return Ok("Folder is empty (excluding build folders).".to_string());
    }
    Ok(format!("Project files: {}", entries.join(", ")))
}

/// Reads a single explicitly requested file inside `project_dir` (blocks traversal & secrets).
pub fn read_project_file_safe(
    project_dir: &str,
    rel_path: &str,
) -> Result<(PathBuf, String), String> {
    if rel_path.contains("..") || Path::new(rel_path).is_absolute() {
        return Err(
            "Blocked: only relative paths inside the approved project folder are allowed."
                .to_string(),
        );
    }
    let root =
        fs::canonicalize(project_dir).map_err(|_| "Project folder not found.".to_string())?;
    let target = fs::canonicalize(root.join(rel_path))
        .map_err(|_| format!("File not found: {}", rel_path))?;
    if !target.starts_with(&root) {
        return Err("Blocked: path escapes approved project folder.".to_string());
    }
    if is_secret_filename(&target) {
        return Err("Blocked for safety: refusing to read potential secret/key file.".to_string());
    }
    use std::io::Read;
    let file = fs::File::open(&target).map_err(|e| format!("Could not read file: {e}"))?;
    let mut bytes = Vec::new();
    file.take(14004)
        .read_to_end(&mut bytes)
        .map_err(|e| e.to_string())?;
    if bytes.contains(&0) {
        return Err("Please choose a text file.".into());
    }
    let snippet: String = String::from_utf8_lossy(&bytes).chars().take(3500).collect();
    Ok((target, snippet))
}

/// Runs a concise read-only Git summary inside the approved project folder.
pub fn git_status_summary(project_dir: &str) -> Result<String, String> {
    let root = Path::new(project_dir);
    if !root.is_dir() {
        return Err("Approved project folder does not exist.".to_string());
    }
    let status = run_captured(root, "git", &["status", "--short", "--branch"])?;
    let log = run_captured(root, "git", &["log", "-n", "3", "--oneline"]).unwrap_or_default();
    let mut out = String::new();
    if !status.trim().is_empty() {
        out.push_str(&format!("Status:\n{}\n", status.trim()));
    }
    if !log.trim().is_empty() {
        out.push_str(&format!("Recent commits:\n{}", log.trim()));
    }
    if out.is_empty() {
        Ok("Git repo is clean.".to_string())
    } else {
        Ok(out.chars().take(1800).collect())
    }
}

/// Allowlisted safe dev commands only — never executes arbitrary destructive shell commands.
pub fn resolve_allowed_command(raw: &str) -> Option<(&'static str, Vec<&'static str>)> {
    let l = raw.trim().to_ascii_lowercase();
    if l.contains("cargo test") || l == "run tests" {
        Some(("cargo", vec!["test", "--offline"]))
    } else if l.contains("cargo check") {
        Some(("cargo", vec!["check", "--offline"]))
    } else if l.contains("cargo build") {
        Some(("cargo", vec!["build", "--release", "--offline"]))
    } else if l.contains("git status") {
        Some(("git", vec!["status", "--short", "--branch"]))
    } else if l.contains("git diff") {
        Some(("git", vec!["diff", "--stat"]))
    } else if l.contains("npm test") {
        Some(("npm.cmd", vec!["test"]))
    } else {
        None
    }
}

// Drain both pipes concurrently so a noisy build cannot block waiting for the UI.
// Keep only a small preview, and bound waits even if a grandchild inherits a pipe.
fn drain(mut input: impl std::io::Read + Send + 'static) -> std::sync::mpsc::Receiver<String> {
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let mut kept = Vec::new();
        let mut buf = [0u8; 4096];
        while let Ok(n) = input.read(&mut buf) {
            if n == 0 {
                break;
            }
            let room = 9600 - kept.len();
            kept.extend_from_slice(&buf[..n.min(room)]);
        }
        let _ = tx.send(String::from_utf8_lossy(&kept).into_owned());
    });
    rx
}

pub fn run_captured(cwd: &Path, program: &str, args: &[&str]) -> Result<String, String> {
    use std::os::windows::process::CommandExt;
    use std::process::Stdio;
    use std::time::{Duration, Instant};
    let mut child = Command::new(program)
        .args(args)
        .current_dir(cwd)
        .creation_flags(0x08000000) // CREATE_NO_WINDOW
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("Failed to run {program}: {e}"))?;
    let out = drain(child.stdout.take().ok_or("Missing output pipe")?);
    let err = drain(child.stderr.take().ok_or("Missing error pipe")?);
    let deadline = Instant::now() + Duration::from_secs(120);
    let status = loop {
        if let Some(status) = child.try_wait().map_err(|e| e.to_string())? {
            break status;
        }
        if Instant::now() >= deadline {
            child.kill().map_err(|e| e.to_string())?;
            let _ = child.wait();
            return Err("Command timed out after 120 seconds.".into());
        }
        std::thread::sleep(Duration::from_millis(100));
    };
    let read = |pipe: std::sync::mpsc::Receiver<String>| {
        pipe.recv_timeout(Duration::from_secs(1))
            .unwrap_or_default()
    };
    let combined = format!("{}\n{}", read(out), read(err));
    let text: String = combined.trim().chars().take(2400).collect();
    if status.success() {
        Ok(if text.is_empty() {
            "Done (no output).".into()
        } else {
            text
        })
    } else {
        Err(if text.is_empty() {
            format!("Exited with {status}")
        } else {
            text
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn project_preview_is_bounded_and_commands_are_fixed() {
        let cwd = std::env::current_dir().unwrap();
        let root = cwd.to_str().unwrap();
        assert!(read_project_file_safe(root, "../Cargo.toml").is_err());
        assert!(
            read_project_file_safe(root, "src/app.rs")
                .unwrap()
                .1
                .chars()
                .count()
                <= 3500
        );
        assert!(is_secret_filename(Path::new(".env.local")));
        assert!(resolve_allowed_command("git push").is_none());
        assert!(git_status_summary(root).is_ok());
    }
}
