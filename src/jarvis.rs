use std::time::{Duration, Instant};

use crate::win32;

/// Zero-polling Focus / Pomodoro session backed by `Instant`.
#[derive(Default)]
pub struct FocusSession {
    end_at: Option<Instant>,
    total_mins: u32,
}

impl FocusSession {
    pub fn start(&mut self, mins: u32, now: Instant) {
        let clamped = mins.clamp(1, 180);
        self.total_mins = clamped;
        self.end_at = Some(now + Duration::from_secs(clamped as u64 * 60));
    }

    pub fn stop(&mut self) {
        self.end_at = None;
        self.total_mins = 0;
    }

    pub fn is_active(&self) -> bool {
        self.end_at.is_some()
    }

    pub fn remaining_secs(&self, now: Instant) -> u64 {
        self.end_at
            .map(|end| end.saturating_duration_since(now).as_secs())
            .unwrap_or(0)
    }

    pub fn time_until_end(&self, now: Instant) -> Option<Duration> {
        self.end_at.map(|end| end.saturating_duration_since(now))
    }

    /// Consumes the finished session and returns the completed duration in minutes.
    pub fn take_finished(&mut self, now: Instant) -> Option<u32> {
        if let Some(end) = self.end_at {
            if now >= end {
                let mins = self.total_mins.max(1);
                self.end_at = None;
                self.total_mins = 0;
                return Some(mins);
            }
        }
        None
    }
}

pub enum FocusCommand {
    Start(u32),
    Stop,
    Status,
}

fn word_to_number(word: &str) -> Option<u32> {
    match word {
        "one" | "a" | "an" => Some(1),
        "two" => Some(2),
        "three" => Some(3),
        "four" => Some(4),
        "five" => Some(5),
        "six" => Some(6),
        "seven" => Some(7),
        "eight" => Some(8),
        "nine" => Some(9),
        "ten" => Some(10),
        "eleven" => Some(11),
        "twelve" => Some(12),
        "fifteen" => Some(15),
        "twenty" => Some(20),
        "twentyfive" => Some(25),
        "thirty" => Some(30),
        "forty" => Some(40),
        "fortyfive" => Some(45),
        "fifty" => Some(50),
        "sixty" => Some(60),
        _ => None,
    }
}

pub fn parse_focus_command(raw: &str) -> Option<FocusCommand> {
    let low = raw.trim().to_ascii_lowercase();
    if low.contains("stop focus")
        || low.contains("end focus")
        || low.contains("cancel focus")
        || low.contains("stop pomodoro")
        || low.contains("cancel pomodoro")
    {
        return Some(FocusCommand::Stop);
    }
    if low.contains("focus status") || low.contains("focus time left") || low.contains("pomodoro left") {
        return Some(FocusCommand::Status);
    }
    let mentions_focus = low.contains("focus mode")
        || low.contains("focus session")
        || low.contains("focus minute")
        || low.contains("focus timer")
        || low.contains("pomodoro")
        || low.contains("study session")
        || (low.contains("focus") && (low.contains("min") || low.contains("hour")));
    if mentions_focus {
        if low.contains("half an hour") || low.contains("half hour") {
            return Some(FocusCommand::Start(30));
        }
        // Check numeric digits first.
        if let Some(m) = low
            .split(|c: char| !c.is_ascii_digit())
            .find_map(|tok| tok.parse::<u32>().ok())
            .filter(|&m| (1..=180).contains(&m))
        {
            return Some(FocusCommand::Start(m));
        }
        // Also parse spoken number words (e.g. "two minutes", "five minute", "one hour").
        let tokens: Vec<&str> = low
            .split(|c: char| !c.is_ascii_alphabetic())
            .filter(|s| !s.is_empty())
            .collect();
        for win in tokens.windows(2) {
            if win[1].starts_with("min") || win[1].starts_with("hour") {
                if let Some(n) = word_to_number(win[0]) {
                    let mins = if win[1].starts_with("hour") { n * 60 } else { n };
                    return Some(FocusCommand::Start(mins.clamp(1, 180)));
                }
            }
        }
        return Some(FocusCommand::Start(25));
    }
    None
}

/// Detects one-shot clipboard requests (never polls clipboard in the background).
pub fn is_clipboard_query(raw: &str) -> bool {
    let low = raw.trim().to_ascii_lowercase();
    low.contains("what i copied")
        || low.contains("what did i copy")
        || low.contains("my clipboard")
        || low.contains("from clipboard")
        || low.contains("clipboard")
        || low.contains("copied")
        || low.contains("copy text")
        || low.contains("copy code")
        || low.contains("copy error")
        || low.contains("the copy")
        || low.contains("summarize this")
        || low.contains("explain this")
        || low.contains("translate this")
        || low.contains("what does this say")
}

/// Detects one-shot daily / morning briefing requests.
pub fn is_briefing_query(raw: &str) -> bool {
    let low = raw.trim().to_ascii_lowercase();
    low.contains("morning briefing")
        || low.contains("daily briefing")
        || low.contains("daily summary")
        || low.contains("give me a briefing")
        || low.contains("brief me")
}

/// Detects "what window is active?" title-only check requests (no screenshots).
/// Note: "what am I working on?" is handled by `vision::is_screen_query` so Laila can actually look.
pub fn is_active_window_query(raw: &str) -> bool {
    let low = raw.trim().to_ascii_lowercase();
    low.contains("what window")
        || low.contains("active window")
        || low.contains("what app am i")
}

/// Safe allowlisted targets for quick voice/text app launching via `ShellExecuteW`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LaunchTarget {
    Edge,
    Chrome,
    Google,
    GoogleForms,
    Gmail,
    GoogleDrive,
    GitHub,
    YouTube,
    VSCode,
    Downloads,
    Desktop,
    Documents,
    Explorer,
    Calculator,
    Notepad,
    Paint,
    SnippingTool,
    Clock,
    Terminal,
    Settings,
    TaskManager,
}

impl LaunchTarget {
    pub fn label(self) -> &'static str {
        match self {
            LaunchTarget::Edge => "Microsoft Edge",
            LaunchTarget::Chrome => "Google Chrome",
            LaunchTarget::Google => "Google",
            LaunchTarget::GoogleForms => "Google Forms",
            LaunchTarget::Gmail => "Gmail",
            LaunchTarget::GoogleDrive => "Google Drive",
            LaunchTarget::GitHub => "GitHub",
            LaunchTarget::YouTube => "YouTube",
            LaunchTarget::VSCode => "VS Code",
            LaunchTarget::Downloads => "Downloads",
            LaunchTarget::Desktop => "Desktop",
            LaunchTarget::Documents => "Documents",
            LaunchTarget::Explorer => "File Explorer",
            LaunchTarget::Calculator => "Calculator",
            LaunchTarget::Notepad => "Notepad",
            LaunchTarget::Paint => "Paint",
            LaunchTarget::SnippingTool => "Snipping Tool",
            LaunchTarget::Clock => "Windows Clock",
            LaunchTarget::Terminal => "Windows Terminal",
            LaunchTarget::Settings => "Windows Settings",
            LaunchTarget::TaskManager => "Task Manager",
        }
    }

    pub fn launch(self) {
        let target: String = match self {
            LaunchTarget::Edge => "msedge.exe".to_string(),
            LaunchTarget::Chrome => "chrome.exe".to_string(),
            LaunchTarget::Google => "https://www.google.com".to_string(),
            LaunchTarget::GoogleForms => "https://forms.google.com".to_string(),
            LaunchTarget::Gmail => "https://mail.google.com".to_string(),
            LaunchTarget::GoogleDrive => "https://drive.google.com".to_string(),
            LaunchTarget::GitHub => "https://github.com".to_string(),
            LaunchTarget::YouTube => "https://www.youtube.com".to_string(),
            LaunchTarget::VSCode => "code".to_string(),
            LaunchTarget::Downloads => {
                format!("{}\\Downloads", std::env::var("USERPROFILE").unwrap_or_default())
            }
            LaunchTarget::Desktop => {
                format!("{}\\Desktop", std::env::var("USERPROFILE").unwrap_or_default())
            }
            LaunchTarget::Documents => {
                format!("{}\\Documents", std::env::var("USERPROFILE").unwrap_or_default())
            }
            LaunchTarget::Explorer => "explorer.exe".to_string(),
            LaunchTarget::Calculator => "calc.exe".to_string(),
            LaunchTarget::Notepad => "notepad.exe".to_string(),
            LaunchTarget::Paint => "mspaint.exe".to_string(),
            LaunchTarget::SnippingTool => "ms-screenclip:".to_string(),
            LaunchTarget::Clock => "ms-clock:".to_string(),
            LaunchTarget::Terminal => "wt.exe".to_string(),
            LaunchTarget::Settings => "ms-settings:".to_string(),
            LaunchTarget::TaskManager => "taskmgr.exe".to_string(),
        };
        if !target.is_empty() {
            win32::open_uri(&target);
        }
    }

    pub fn from_name(name: &str) -> Option<LaunchTarget> {
        let low = name.trim().to_ascii_lowercase();
        // Always match specific sites/apps BEFORE generic browser names ("edge", "chrome", "google")
        // so "open Microsoft Edge and go into Gmail" opens Gmail directly in one tab!
        if low.contains("google form") || low.contains("forms") {
            Some(LaunchTarget::GoogleForms)
        } else if low.contains("gmail") || low.contains("email") || low.contains("mail") {
            Some(LaunchTarget::Gmail)
        } else if low.contains("drive") {
            Some(LaunchTarget::GoogleDrive)
        } else if low.contains("github") {
            Some(LaunchTarget::GitHub)
        } else if low.contains("youtube") {
            Some(LaunchTarget::YouTube)
        } else if low.contains("vscode") || low.contains("vs code") || low.contains("visual studio code") {
            Some(LaunchTarget::VSCode)
        } else if low.contains("download") {
            Some(LaunchTarget::Downloads)
        } else if low.contains("desktop") {
            Some(LaunchTarget::Desktop)
        } else if low.contains("document") {
            Some(LaunchTarget::Documents)
        } else if low.contains("explorer") || low.contains("file manager") {
            Some(LaunchTarget::Explorer)
        } else if low.contains("calc") {
            Some(LaunchTarget::Calculator)
        } else if low.contains("notepad") {
            Some(LaunchTarget::Notepad)
        } else if low.contains("paint") {
            Some(LaunchTarget::Paint)
        } else if low.contains("snip") || low.contains("screenshot tool") {
            Some(LaunchTarget::SnippingTool)
        } else if low.contains("clock") {
            Some(LaunchTarget::Clock)
        } else if low.contains("terminal") {
            Some(LaunchTarget::Terminal)
        } else if low.contains("settings") {
            Some(LaunchTarget::Settings)
        } else if low.contains("task manager") || low.contains("taskmgr") {
            Some(LaunchTarget::TaskManager)
        } else if low.contains("edge") {
            Some(LaunchTarget::Edge)
        } else if low.contains("chrome") {
            Some(LaunchTarget::Chrome)
        } else if low.contains("google") {
            Some(LaunchTarget::Google)
        } else {
            None
        }
    }
}

pub fn parse_launch_command(raw: &str) -> Option<LaunchTarget> {
    let low = raw.trim().to_ascii_lowercase();
    // Never treat questions about already-open windows as a launch command.
    if low.contains("what is open")
        || low.contains("what's open")
        || low.contains("whats open")
        || low.contains("what i opened")
        || low.contains("already open")
        || low.contains("already opened")
        || low.contains("is open")
    {
        return None;
    }
    if !(low.contains("open ") || low.contains("launch ") || low.contains("start ") || low.contains("go to ") || low.contains("go into ")) {
        return None;
    }
    LaunchTarget::from_name(&low)
}

/// Minimal RFC-3986 percent-encoding for safe browser search queries.
pub fn url_encode(input: &str) -> String {
    let mut out = String::with_capacity(input.len() * 2);
    for b in input.trim().bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(b as char);
        } else if b == b' ' {
            out.push('+');
        } else {
            out.push_str(&format!("%{:02X}", b));
        }
    }
    out
}

pub enum WebSearch {
    Google(String),
    YouTube(String),
}

impl WebSearch {
    pub fn open(&self) {
        match self {
            WebSearch::Google(q) => {
                win32::open_uri(&format!("https://www.google.com/search?q={}", url_encode(q)));
            }
            WebSearch::YouTube(q) => {
                win32::open_uri(&format!(
                    "https://www.youtube.com/results?search_query={}",
                    url_encode(q)
                ));
            }
        }
    }
}

pub fn parse_search_command(raw: &str) -> Option<WebSearch> {
    let trimmed = raw.trim().trim_end_matches(['?', '.', '!']);
    let low = trimmed.to_ascii_lowercase();
    for prefix in [
        "search youtube for ",
        "youtube search ",
        "play on youtube ",
    ] {
        if let Some(pos) = low.find(prefix) {
            let q = trimmed.get(pos + prefix.len()..).unwrap_or("").trim();
            if !q.is_empty() {
                return Some(WebSearch::YouTube(q.to_string()));
            }
        }
    }
    for prefix in [
        "search google for ",
        "google search ",
        "search for ",
        "google ",
    ] {
        if let Some(pos) = low.find(prefix) {
            let q = trimmed.get(pos + prefix.len()..).unwrap_or("").trim();
            if !q.is_empty() && !q.eq_ignore_ascii_case("forms") && !q.eq_ignore_ascii_case("chrome") {
                return Some(WebSearch::Google(q.to_string()));
            }
        }
    }
    None
}

/// One-shot battery care tracker (checked strictly on existing timer wakeups, never polled).
#[derive(Default)]
pub struct BatteryMonitor {
    warned_low: bool,
    warned_full: bool,
}

impl BatteryMonitor {
    pub fn check(&mut self) -> Option<String> {
        let (pct, plugged) = win32::battery_status()?;
        if !plugged {
            self.warned_full = false;
            if pct <= 20 && !self.warned_low {
                self.warned_low = true;
                return Some(format!(
                    "Hey P, battery's down to {}% — plug in your charger soon!",
                    pct
                ));
            }
            if pct >= 30 {
                self.warned_low = false;
            }
        } else {
            self.warned_low = false;
            if pct >= 100 && !self.warned_full {
                self.warned_full = true;
                return Some("Battery's at 100% — you can unplug if you want, P!".to_string());
            }
            if pct < 95 {
                self.warned_full = false;
            }
        }
        None
    }
}

/// Formats compact tray hover text (`<= 127` UTF-16 chars for `NOTIFYICONDATAW.szTip`).
pub fn format_tray_tip(
    focus_secs_left: Option<u64>,
    pending_tasks: usize,
    next_task: Option<&str>,
) -> String {
    let mut parts: Vec<String> = Vec::new();
    if let Some(secs) = focus_secs_left {
        let mins = (secs + 59) / 60;
        parts.push(format!("Focus: {}m left", mins));
    }
    if pending_tasks > 0 {
        if let Some(name) = next_task {
            let short: String = name.trim().chars().take(34).collect();
            if pending_tasks == 1 {
                parts.push(format!("Task: {}", short));
            } else {
                parts.push(format!("Next: {} (+{})", short, pending_tasks - 1));
            }
        } else if pending_tasks == 1 {
            parts.push("1 task".to_string());
        } else {
            parts.push(format!("{} tasks", pending_tasks));
        }
    }
    if parts.is_empty() {
        "Laila — Ready".to_string()
    } else {
        format!("Laila — {}", parts.join(" · "))
    }
}

/// Builds a concise, silent welcome / daily briefing message.
pub fn format_briefing(time_label: &str, weather: Option<&str>, pending_tasks: usize) -> String {
    let mut s = format!("Briefing ({})", time_label);
    if let Some(w) = weather {
        let w_clean = w.trim();
        if !w_clean.is_empty() {
            s.push_str(&format!(" · {}", w_clean));
        }
    }
    match pending_tasks {
        0 => s.push_str(" · No pending tasks!"),
        1 => s.push_str(" · 1 task pending."),
        n => s.push_str(&format!(" · {} tasks pending.", n)),
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_focus_commands_cleanly() {
        assert!(matches!(
            parse_focus_command("start a 25 min focus session"),
            Some(FocusCommand::Start(25))
        ));
        assert!(matches!(
            parse_focus_command("Laila focus mode for two minutes please"),
            Some(FocusCommand::Start(2))
        ));
        assert!(matches!(
            parse_focus_command("start pomodoro"),
            Some(FocusCommand::Start(25))
        ));
        assert!(matches!(
            parse_focus_command("stop focus"),
            Some(FocusCommand::Stop)
        ));
        assert!(parse_focus_command("hello Laila").is_none());
    }

    #[test]
    fn parses_safe_launch_allowlist_only() {
        assert_eq!(parse_launch_command("open GitHub"), Some(LaunchTarget::GitHub));
        assert_eq!(parse_launch_command("Hey Laila, can you open calculator?"), Some(LaunchTarget::Calculator));
        assert_eq!(parse_launch_command("open Microsoft Edge"), Some(LaunchTarget::Edge));
        assert_eq!(
            parse_launch_command("open Microsoft Edge and go into Gmail"),
            Some(LaunchTarget::Gmail)
        );
        assert_eq!(parse_launch_command("tell me what is open in Edge"), None);
        assert_eq!(parse_launch_command("open google forms"), Some(LaunchTarget::GoogleForms));
        assert_eq!(parse_launch_command("launch notepad"), Some(LaunchTarget::Notepad));
        assert_eq!(parse_launch_command("open downloads"), Some(LaunchTarget::Downloads));
        assert_eq!(parse_launch_command("open cmd.exe /c del *"), None);
    }

    #[test]
    fn parses_google_and_youtube_search_commands() {
        assert!(matches!(
            parse_search_command("search google for rust tutorials"),
            Some(WebSearch::Google(ref q)) if q == "rust tutorials"
        ));
        assert!(matches!(
            parse_search_command("search youtube for lo-fi beats"),
            Some(WebSearch::YouTube(ref q)) if q == "lo-fi beats"
        ));
        assert_eq!(url_encode("rust & win32"), "rust+%26+win32");
    }

    #[test]
    fn detects_clipboard_and_briefing_queries() {
        assert!(is_clipboard_query("explain what I copied"));
        assert!(is_clipboard_query("summarize the copy text"));
        assert!(is_clipboard_query("fix my clipboard error"));
        assert!(is_briefing_query("daily briefing"));
        assert!(is_active_window_query("what window is open?"));
        assert!(!is_active_window_query("what am I working on?"));
    }

    #[test]
    fn formats_tray_tip_and_briefing() {
        assert_eq!(format_tray_tip(None, 0, None), "Laila — Ready");
        assert_eq!(
            format_tray_tip(Some(840), 2, Some("drink water")),
            "Laila — Focus: 14m left · Next: drink water (+1)"
        );
        assert_eq!(
            format_briefing("10:30 AM", Some("29°C Sunny"), 1),
            "Briefing (10:30 AM) · 29°C Sunny · 1 task pending."
        );
    }
}
