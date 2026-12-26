use std::fs;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

/// Lightweight persistent local store for Laila (zero external crates).
/// Files live in `%APPDATA%\Laila\` and use simple UTF-8 tab-separated lines
/// with atomic temp-file writes so nothing is corrupted on exit/power loss.

#[derive(Clone, Debug)]
pub struct MemoryItem {
    pub category: String, // "project", "preference", "decision", "learning", "postponed", "note"
    pub text: String,
    pub created_unix: u64,
}

#[derive(Clone, Debug)]
pub struct ReminderItem {
    pub id: u32,
    pub text: String,
    pub due_unix: u64,     // 0 = unscheduled task / todo
    pub repeat_secs: u64,  // 0 = one-shot, >0 = recurring interval
    pub done: bool,
}

pub struct MemoryStore {
    pub memories: Vec<MemoryItem>,
    pub reminders: Vec<ReminderItem>,
    pub history: Vec<(String, String)>, // (role, content)
    next_id: u32,
}

pub fn now_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

pub fn data_dir() -> Option<PathBuf> {
    let appdata = std::env::var_os("APPDATA")?;
    Some(PathBuf::from(appdata).join("Laila"))
}

pub(crate) fn atomic_write(path: &PathBuf, content: &str) {
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
        // Keep a rolling crash-safe backup copy in `%APPDATA%\Laila\backups\`.
        if path.exists() && fs::metadata(path).map(|m| m.len() > 0).unwrap_or(false) {
            if let Some(fname) = path.file_name() {
                let bak_dir = parent.join("backups");
                let _ = fs::create_dir_all(&bak_dir);
                let bak_path = bak_dir.join(format!("{}.bak", fname.to_string_lossy()));
                let _ = fs::copy(path, bak_path);
            }
        }
    }
    let tmp = path.with_extension("tmp");
    if fs::write(&tmp, content).is_ok() {
        let _ = fs::rename(&tmp, path);
    }
}

fn escape_field(s: &str) -> String {
    s.replace('\\', "\\\\")
        .replace('\t', " ")
        .replace('\r', " ")
        .replace('\n', "\\n")
}

fn unescape_field(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut chars = s.chars();
    while let Some(ch) = chars.next() {
        if ch == '\\' {
            match chars.next() {
                Some('n') => out.push('\n'),
                Some('\\') => out.push('\\'),
                Some(other) => {
                    out.push('\\');
                    out.push(other);
                }
                None => out.push('\\'),
            }
        } else {
            out.push(ch);
        }
    }
    out
}

impl MemoryStore {
    pub fn load() -> Self {
        let mut store = Self {
            memories: Vec::new(),
            reminders: Vec::new(),
            history: Vec::new(),
            next_id: 1,
        };
        let Some(dir) = data_dir() else { return store };

        // Load memories
        if let Ok(raw) = fs::read_to_string(dir.join("memories.txt")) {
            for line in raw.lines() {
                let parts: Vec<&str> = line.splitn(3, '\t').collect();
                if parts.len() == 3 {
                    let ts = parts[0].parse::<u64>().unwrap_or(0);
                    store.memories.push(MemoryItem {
                        category: parts[1].to_string(),
                        text: unescape_field(parts[2]),
                        created_unix: ts,
                    });
                }
            }
        }

        // Load tasks / reminders
        let mut max_id = 0u32;
        if let Ok(raw) = fs::read_to_string(dir.join("tasks.txt")) {
            for line in raw.lines() {
                let parts: Vec<&str> = line.splitn(5, '\t').collect();
                if parts.len() == 5 {
                    let id = parts[0].parse::<u32>().unwrap_or(0);
                    let due = parts[1].parse::<u64>().unwrap_or(0);
                    let repeat = parts[2].parse::<u64>().unwrap_or(0);
                    let done = parts[3] == "1";
                    let text = unescape_field(parts[4]);
                    if id > max_id {
                        max_id = id;
                    }
                    store.reminders.push(ReminderItem {
                        id,
                        text,
                        due_unix: due,
                        repeat_secs: repeat,
                        done,
                    });
                }
            }
        }
        store.next_id = max_id + 1;

        // Load recent conversation history (capped to last 12 entries)
        if let Ok(raw) = fs::read_to_string(dir.join("history.txt")) {
            for line in raw.lines() {
                if let Some((role, content)) = line.split_once('\t') {
                    if matches!(role, "user" | "assistant") {
                        store.history.push((role.to_string(), unescape_field(content)));
                    }
                }
            }
        }
        if store.history.len() > 12 {
            let extra = store.history.len() - 12;
            store.history.drain(0..extra);
        }

        store
    }

    pub fn save_memories(&self) {
        let Some(dir) = data_dir() else { return };
        let mut out = String::new();
        for m in &self.memories {
            out.push_str(&format!("{}\t{}\t{}\n", m.created_unix, m.category, escape_field(&m.text)));
        }
        atomic_write(&dir.join("memories.txt"), &out);
    }

    pub fn save_reminders(&self) {
        let Some(dir) = data_dir() else { return };
        let mut out = String::new();
        for r in &self.reminders {
            out.push_str(&format!(
                "{}\t{}\t{}\t{}\t{}\n",
                r.id,
                r.due_unix,
                r.repeat_secs,
                if r.done { "1" } else { "0" },
                escape_field(&r.text),
            ));
        }
        atomic_write(&dir.join("tasks.txt"), &out);
    }

    pub fn save_history(&self) {
        let Some(dir) = data_dir() else { return };
        let mut out = String::new();
        for (role, content) in &self.history {
            out.push_str(&format!("{}\t{}\n", role, escape_field(content)));
        }
        atomic_write(&dir.join("history.txt"), &out);
    }

    pub fn add_memory(&mut self, category: &str, text: &str) {
        let clean = text.trim();
        if clean.len() < 3 {
            return;
        }
        let cat = category.trim().to_ascii_lowercase();
        // Singleton categories replace the previous value so corrections stick across restarts!
        if matches!(cat.as_str(), "name" | "nickname" | "mood") {
            self.memories.retain(|m| !m.category.eq_ignore_ascii_case(&cat));
        } else {
            let low = clean.to_ascii_lowercase();
            if self.memories.iter().any(|m| m.text.to_ascii_lowercase() == low) {
                return;
            }
        }
        self.memories.push(MemoryItem {
            category: cat,
            text: clean.to_string(),
            created_unix: now_unix(),
        });
        if self.memories.len() > 250 {
            let extra = self.memories.len() - 250;
            self.memories.drain(0..extra);
        }
        self.save_memories();
    }

    pub fn add_reminder(&mut self, text: &str, due_unix: u64, repeat_secs: u64) -> u32 {
        let id = self.next_id;
        self.next_id += 1;
        self.reminders.push(ReminderItem {
            id,
            text: text.trim().to_string(),
            due_unix,
            repeat_secs,
            done: false,
        });
        self.save_reminders();
        id
    }

    pub fn push_turn(&mut self, user: &str, assistant: &str) {
        self.history.push(("user".to_string(), user.to_string()));
        self.history.push(("assistant".to_string(), assistant.to_string()));
        if self.history.len() > 12 {
            let extra = self.history.len() - 12;
            self.history.drain(0..extra);
        }
        self.save_history();
    }

    pub fn clear_history(&mut self) {
        self.history.clear();
        self.save_history();
    }

    pub fn mark_done_matching(&mut self, needle: &str) -> Option<String> {
        let low = needle.trim().to_ascii_lowercase();
        if low.is_empty() {
            return None;
        }
        let target_num = low.parse::<u32>().ok();
        let mut matched: Option<String> = None;
        for r in &mut self.reminders {
            if r.done {
                continue;
            }
            if target_num == Some(r.id) || r.text.to_ascii_lowercase().contains(&low) {
                r.done = true;
                matched = Some(r.text.clone());
                break;
            }
        }
        if matched.is_some() {
            self.save_reminders();
        }
        matched
    }

    /// Returns texts of reminders whose due time has arrived (re-arms recurring ones).
    pub fn collect_due(&mut self, now: u64) -> Vec<String> {
        let mut due_texts = Vec::new();
        let mut changed = false;
        for r in &mut self.reminders {
            if !r.done && r.due_unix > 0 && now >= r.due_unix {
                due_texts.push(r.text.clone());
                if r.repeat_secs > 0 {
                    // Advance to next interval strictly in the future.
                    let mut next = r.due_unix + r.repeat_secs;
                    while next <= now {
                        next += r.repeat_secs;
                    }
                    r.due_unix = next;
                } else {
                    r.done = true;
                }
                changed = true;
            }
        }
        if changed {
            self.save_reminders();
        }
        due_texts
    }

    /// Seconds until the next scheduled reminder (for zero-polling MsgWaitForMultipleObjectsEx).
    pub fn secs_until_next(&self, now: u64) -> Option<u64> {
        self.reminders
            .iter()
            .filter(|r| !r.done && r.due_unix > 0)
            .map(|r| r.due_unix.saturating_sub(now))
            .min()
    }

    pub fn pending_summary(&self) -> String {
        let pending: Vec<&ReminderItem> = self.reminders.iter().filter(|r| !r.done).collect();
        if pending.is_empty() {
            return "No pending tasks or reminders right now.".to_string();
        }
        let mut parts = Vec::new();
        let now = now_unix();
        for r in pending.iter().take(4) {
            if r.due_unix > now {
                let mins = (r.due_unix - now + 59) / 60;
                parts.push(format!("{} (in {}m)", r.text, mins));
            } else {
                parts.push(r.text.clone());
            }
        }
        format!("Pending: {}.", parts.join("; "))
    }

    pub fn memories_summary(&self) -> String {
        if self.memories.is_empty() {
            return "I haven't saved any memories yet. Say 'remember that ...' anytime!".to_string();
        }
        let mut items = Vec::new();
        for m in self.memories.iter().rev().take(4) {
            items.push(m.text.clone());
        }
        format!("I remember: {}.", items.join("; "))
    }

    /// Builds a compact context snippet injected into Groq's system prompt.
    /// Always pins identity facts (`name`, `nickname`, `about`) so Laila never forgets who you are.
    pub fn build_ai_context(&self) -> String {
        let mut ctx = String::new();
        if !self.memories.is_empty() {
            ctx.push_str("\nSaved personal memory about the user (persisted on disk across restarts):\n");
            for m in &self.memories {
                if matches!(m.category.as_str(), "name" | "nickname" | "about") {
                    ctx.push_str(&format!("- [{}] {}\n", m.category, m.text));
                }
            }
            for m in self.memories.iter().rev().take(12).rev() {
                if !matches!(m.category.as_str(), "name" | "nickname" | "about") {
                    ctx.push_str(&format!("- [{}] {}\n", m.category, m.text));
                }
            }
        }
        let pending: Vec<&ReminderItem> = self.reminders.iter().filter(|r| !r.done).take(8).collect();
        if !pending.is_empty() {
            let now = now_unix();
            ctx.push_str("\nUser's pending tasks/reminders:\n");
            for r in pending {
                if r.due_unix > now {
                    let mins = (r.due_unix - now + 59) / 60;
                    ctx.push_str(&format!("- {} (due in {} min)\n", r.text, mins));
                } else {
                    ctx.push_str(&format!("- {}\n", r.text));
                }
            }
        }
        ctx
    }
}

/// Parses lightweight natural-language memory & reminder commands locally (zero API cost).
/// Handles both typed commands and natural spoken sentences (including word numbers like "five").
pub enum LocalAction {
    Remember { category: &'static str, text: String },
    RemindIn { text: String, delay_secs: u64 },
    AddTask(String),
    ListTasks,
    ListMemories,
    CompleteTask(String),
}

/// Safely strips an ASCII prefix case-insensitively without ever slicing inside a UTF-8 char.
fn strip_ascii_prefix_ci<'a>(s: &'a str, prefix: &str) -> Option<&'a str> {
    if !prefix.is_ascii() {
        return None;
    }
    let bytes = s.as_bytes();
    let pbytes = prefix.as_bytes();
    if bytes.len() >= pbytes.len() && bytes[..pbytes.len()].eq_ignore_ascii_case(pbytes) {
        s.get(pbytes.len()..)
    } else {
        None
    }
}

pub fn parse_local_action(raw: &str) -> Option<LocalAction> {
    let trimmed = raw.trim().trim_end_matches(['.', '!', '?']).trim();
    let lower = trimmed.to_ascii_lowercase();

    // Strip polite/filler spoken prefixes ("hey ", "so ", "okay ", "can you ", "please ", "laila ").
    let mut clean = trimmed;
    loop {
        let mut changed = false;
        for lead in [
            "hey laila, ", "hey laila ", "laila, ", "laila ",
            "hey, ", "hey ", "so ", "okay, ", "okay ", "ok, ", "ok ",
            "can you please ", "could you please ", "can you ", "could you ", "please ",
        ] {
            if let Some(rest) = strip_ascii_prefix_ci(clean, lead) {
                if !rest.is_empty() {
                    clean = rest.trim();
                    changed = true;
                }
            }
        }
        if !changed {
            break;
        }
    }
    let clow = clean.to_ascii_lowercase();

    // "remind me in <N> <unit> to <task>" / "set a reminder for <N> <unit> to <task>"
    for prefix in [
        "remind me in ",
        "set a reminder in ",
        "set a reminder for ",
        "set reminder in ",
        "set reminder for ",
        "set a timer for ",
        "set timer for ",
        "timer for ",
    ] {
        if let Some(rest) = strip_ascii_prefix_ci(clean, prefix) {
            if let Some((delay, task)) = parse_duration_and_task(rest) {
                return Some(LocalAction::RemindIn {
                    text: task,
                    delay_secs: delay,
                });
            }
        }
    }

    // "remind me to <task> in <N> <unit>" or "remember ... in <N> <unit>" (time at the end!)
    if clow.starts_with("remind me ") || clow.starts_with("remember ") {
        if let Some((delay, task)) = parse_trailing_duration(clean) {
            return Some(LocalAction::RemindIn {
                text: task,
                delay_secs: delay,
            });
        }
    }

    // "remember that ..." / "remember: ..." / "save to memory ..."
    for prefix in [
        "remember that ", "remember: ", "remember ", "save that ", "note that ",
        "keep in mind that ", "keep in mind ",
    ] {
        if let Some(rest) = strip_ascii_prefix_ci(clean, prefix) {
            if !clow.contains("what do you remember") {
                let body = rest.trim().to_string();
                if body.len() >= 3 {
                    let cat = infer_category(&body);
                    return Some(LocalAction::Remember {
                        category: cat,
                        text: body,
                    });
                }
            }
        }
    }

    // "add task ..." / "todo ..." / "add ... to my tasks"
    for prefix in ["add task ", "add a task ", "new task ", "todo ", "todo: ", "task: "] {
        if let Some(rest) = strip_ascii_prefix_ci(clean, prefix) {
            let body = rest.trim().to_string();
            if !body.is_empty() {
                return Some(LocalAction::AddTask(body));
            }
        }
    }

    // "done ..." / "finish ..."
    for prefix in ["done ", "mark done ", "complete task ", "finished "] {
        if let Some(rest) = strip_ascii_prefix_ci(clean, prefix) {
            let body = rest.trim().to_string();
            if !body.is_empty() {
                return Some(LocalAction::CompleteTask(body));
            }
        }
    }

    // Queries
    if lower.contains("my tasks")
        || lower.contains("my reminders")
        || lower.contains("pending tasks")
        || lower.contains("what reminders")
        || lower.contains("any reminders")
        || lower == "tasks"
        || lower == "reminders"
        || lower == "todo list"
    {
        return Some(LocalAction::ListTasks);
    }

    if lower.contains("what do you remember")
        || lower.contains("my memories")
        || lower.contains("do you remember")
        || lower == "memories"
    {
        return Some(LocalAction::ListMemories);
    }

    None
}

fn word_to_num(s: &str) -> Option<u64> {
    if let Ok(n) = s.parse::<u64>() {
        return Some(n);
    }
    match s.to_ascii_lowercase().as_str() {
        "a" | "an" | "one" => Some(1),
        "two" => Some(2),
        "three" => Some(3),
        "four" => Some(4),
        "five" => Some(5),
        "ten" => Some(10),
        "fifteen" => Some(15),
        "twenty" => Some(20),
        "thirty" => Some(30),
        "forty" => Some(40),
        "forty-five" => Some(45),
        "sixty" => Some(60),
        _ => None,
    }
}

fn infer_category(text: &str) -> &'static str {
    let l = text.to_ascii_lowercase();
    if l.contains("project") || l.contains("app") || l.contains("repo") || l.contains("code") {
        "project"
    } else if l.contains("prefer") || l.contains("like") || l.contains("hate") || l.contains("favorite") {
        "preference"
    } else if l.contains("decid") || l.contains("choose") || l.contains("plan") {
        "decision"
    } else if l.contains("learn") || l.contains("study") {
        "learning"
    } else if l.contains("later") || l.contains("postpon") || l.contains("tomorrow") {
        "postponed"
    } else {
        "note"
    }
}

fn parse_trailing_duration(s: &str) -> Option<(u64, String)> {
    let low = s.to_ascii_lowercase();
    let idx = low.rfind(" in ")?;
    let before = s.get(..idx)?.trim();
    let after = s.get(idx + 4..)?.trim();
    let mut parts = after.split_whitespace();
    let num = word_to_num(parts.next()?)?;
    let unit = parts.next()?.trim_end_matches(&[',', '.', '!'][..]).to_ascii_lowercase();
    let mult = if unit.starts_with("sec") || unit == "s" {
        1
    } else if unit.starts_with("min") || unit == "m" {
        60
    } else if unit.starts_with("hour") || unit.starts_with("hr") || unit == "h" {
        3600
    } else {
        return None;
    };

    let mut task = before;
    for lead in [
        "remind me to ", "remind me about ", "remind me ",
        "remember that i want to ", "remember to ", "remember that ", "remember ",
    ] {
        if let Some(rest) = strip_ascii_prefix_ci(task, lead) {
            if !rest.is_empty() {
                task = rest.trim();
                break;
            }
        }
    }
    let clean_task = if task.is_empty() {
        "Reminder".to_string()
    } else {
        task.to_string()
    };
    Some((num.saturating_mul(mult).clamp(5, 30 * 86400), clean_task))
}

fn parse_duration_and_task(s: &str) -> Option<(u64, String)> {
    let mut parts = s.split_whitespace();
    let num = word_to_num(parts.next()?)?;
    let unit = parts.next()?.to_ascii_lowercase();
    let mult = if unit.starts_with("sec") || unit == "s" {
        1
    } else if unit.starts_with("min") || unit == "m" {
        60
    } else if unit.starts_with("hour") || unit.starts_with("hr") || unit == "h" {
        3600
    } else {
        return None;
    };
    let mut rest_words: Vec<&str> = parts.collect();
    if rest_words
        .first()
        .map(|w| w.eq_ignore_ascii_case("to") || w.eq_ignore_ascii_case("for") || w.eq_ignore_ascii_case("about"))
        .unwrap_or(false)
    {
        rest_words.remove(0);
    }
    let task = rest_words.join(" ").trim().to_string();
    let final_task = if task.is_empty() {
        "Timer finished".to_string()
    } else {
        task
    };
    Some((num.saturating_mul(mult).clamp(5, 30 * 86400), final_task))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_real_user_sentences() {
        match parse_local_action("Remind me in two minutes to stretch.") {
            Some(LocalAction::RemindIn { delay_secs, text }) => {
                assert_eq!(delay_secs, 120);
                assert_eq!(text, "stretch");
            }
            _ => panic!("failed: Remind me in two minutes to stretch."),
        }
        match parse_local_action("Add task finish database assignment.") {
            Some(LocalAction::AddTask(t)) => assert_eq!(t, "finish database assignment"),
            _ => panic!("failed: Add task finish database assignment."),
        }
        match parse_local_action("Hey, remind me to drink water in one minute okay?") {
            Some(LocalAction::RemindIn { delay_secs, text }) => {
                assert_eq!(delay_secs, 60);
                assert!(text.contains("drink water"));
            }
            _ => panic!("failed: remind me to drink water in one minute"),
        }
        match parse_local_action("So remember that I want to drink water in one minute okay?") {
            Some(LocalAction::RemindIn { delay_secs, text }) => {
                assert_eq!(delay_secs, 60);
                assert!(text.contains("drink water"));
            }
            _ => panic!("failed: trailing remember in one minute"),
        }
    }

    #[test]
    fn malayalam_utf8_never_panics() {
        for sample in [
            "നമസ്കാരം",
            "എന്താ വിശേഷം?",
            "സുഖമാണോ ലാലാ?",
            "എനിക്ക് വെള്ളം കുടിക്കാൻ ഓർമ്മിപ്പിക്കുക",
            "remind me to വെള്ളം കുടിക്കുക in 2 minutes",
            "remember മലയാളം പാട്ട്",
        ] {
            let _ = parse_local_action(sample);
        }
        match parse_local_action("set a timer for 5 minutes tea") {
            Some(LocalAction::RemindIn { delay_secs, text }) => {
                assert_eq!(delay_secs, 300);
                assert_eq!(text, "tea");
            }
            _ => panic!("failed: set a timer for 5 minutes tea"),
        }
        match parse_local_action("set a timer for 20 sec") {
            Some(LocalAction::RemindIn { delay_secs, text }) => {
                assert_eq!(delay_secs, 20);
                assert_eq!(text, "Timer finished");
            }
            _ => panic!("failed: set a timer for 20 sec"),
        }
        // Must never panic on Unicode/Malayalam mixed with " in "
        let _ = parse_local_action("remind me എനിക്ക് വെള്ളം in 20 sec");
        let _ = parse_local_action("remember മലയാളം in 10 seconds");
    }
}
