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
    let title = wide_null("Choose a project folder for Laila (read-only unless you approve commands)");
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
        let end = path_buf.iter().position(|&c| c == 0).unwrap_or(path_buf.len());
        let p = String::from_utf16_lossy(&path_buf[..end]).trim().to_string();
        if p.is_empty() { None } else { Some(p) }
    }
}

/// Explicit native Yes/No consent prompt before running a command or sending file contents to Groq.
pub fn confirm_action(owner: HWND, title: &str, body: &str) -> bool {
    let wt = wide_null(title);
    let wb = wide_null(body);
    unsafe { MessageBoxW(owner, wb.as_ptr(), wt.as_ptr(), MB_YESNO | MB_ICONQUESTION | MB_TOPMOST) == IDYES }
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
        if matches!(name.as_str(), ".git" | "target" | "node_modules" | ".venv" | "dist" | "build") {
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
pub fn read_project_file_safe(project_dir: &str, rel_path: &str) -> Result<(PathBuf, String), String> {
    if rel_path.contains("..") || Path::new(rel_path).is_absolute() {
        return Err("Blocked: only relative paths inside the approved project folder are allowed.".to_string());
    }
    let root = fs::canonicalize(project_dir).map_err(|_| "Project folder not found.".to_string())?;
    let target = fs::canonicalize(root.join(rel_path)).map_err(|_| format!("File not found: {}", rel_path))?;
    if !target.starts_with(&root) {
        return Err("Blocked: path escapes approved project folder.".to_string());
    }
    if is_secret_filename(&target) {
        return Err("Blocked for safety: refusing to read potential secret/key file.".to_string());
    }
    let content = fs::read_to_string(&target).map_err(|e| format!("Could not read file: {}", e))?;
    let snippet: String = content.chars().take(3500).collect();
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

pub fn run_captured(cwd: &Path, program: &str, args: &[&str]) -> Result<String, String> {
    let out = Command::new(program)
        .args(args)
        .current_dir(cwd)
        .output()
        .map_err(|e| format!("Failed to run {}: {}", program, e))?;
    let mut combined = String::from_utf8_lossy(&out.stdout).to_string();
    let err = String::from_utf8_lossy(&out.stderr);
    if !err.trim().is_empty() {
        if !combined.is_empty() {
            combined.push('\n');
        }
        combined.push_str(&err);
    }
    let truncated: String = combined.chars().take(2400).collect();
    if out.status.success() {
        Ok(if truncated.trim().is_empty() { "Done (no output).".to_string() } else { truncated })
    } else {
        Err(if truncated.trim().is_empty() {
            format!("Exited with {}", out.status)
        } else {
            truncated
        })
    }
}
