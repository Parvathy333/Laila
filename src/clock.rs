use std::fs;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use crate::memory;
use crate::win32;

/// Native stopwatch using monotonic `Instant`.
pub struct RealStopwatch {
    running_since: Option<Instant>,
    accumulated: Duration,
}

impl RealStopwatch {
    pub fn new() -> Self {
        Self {
            running_since: None,
            accumulated: Duration::ZERO,
        }
    }

    pub fn is_running(&self) -> bool {
        self.running_since.is_some()
    }

    pub fn start(&mut self) {
        if self.running_since.is_none() {
            self.running_since = Some(Instant::now());
        }
    }

    pub fn stop(&mut self) -> Duration {
        if let Some(started) = self.running_since.take() {
            self.accumulated += started.elapsed();
        }
        self.accumulated
    }

    pub fn reset(&mut self) {
        self.running_since = None;
        self.accumulated = Duration::ZERO;
    }

    pub fn elapsed(&self) -> Duration {
        match self.running_since {
            Some(started) => self.accumulated + started.elapsed(),
            None => self.accumulated,
        }
    }

    pub fn format_elapsed(&self) -> String {
        let e = self.elapsed();
        let total_secs = e.as_secs();
        let hrs = total_secs / 3600;
        let mins = (total_secs % 3600) / 60;
        let secs = total_secs % 60;
        let tenths = e.subsec_millis() / 100;
        if hrs > 0 {
            format!("{}:{:02}:{:02}.{}", hrs, mins, secs, tenths)
        } else {
            format!("{:02}:{:02}.{}", mins, secs, tenths)
        }
    }
}

pub enum ClockAction {
    OpenWindowsClock,
    ShowTime,
    StopwatchStart,
    StopwatchStop,
    StopwatchStatus,
    StopwatchReset,
    ExportLastReminderToCalendar,
}

pub fn parse_clock_command(raw: &str) -> Option<ClockAction> {
    let l = raw
        .trim()
        .trim_end_matches(['.', '!', '?'])
        .to_ascii_lowercase();

    if l.contains("open clock")
        || l.contains("open timer")
        || l.contains("open alarm")
        || l.contains("windows clock")
        || l.contains("windows timer")
        || l.contains("set alarm")
        || l.contains("set an alarm")
    {
        return Some(ClockAction::OpenWindowsClock);
    }

    if l.contains("add to calendar")
        || l.contains("open calendar")
        || l.contains("export reminder")
        || l.contains("send to calendar")
        || l.contains("calendar event")
    {
        return Some(ClockAction::ExportLastReminderToCalendar);
    }

    if l.contains("reset stopwatch") || l.contains("clear stopwatch") {
        return Some(ClockAction::StopwatchReset);
    }
    if l.contains("stop stopwatch") || l.contains("pause stopwatch") {
        return Some(ClockAction::StopwatchStop);
    }
    if l.contains("start stopwatch") || l == "stopwatch start" {
        return Some(ClockAction::StopwatchStart);
    }
    if l == "stopwatch" || l.contains("stopwatch status") || l.contains("stopwatch time") {
        return Some(ClockAction::StopwatchStatus);
    }

    if l.contains("what time is it")
        || l.contains("what's the time")
        || l.contains("whats the time")
        || l.contains("current time")
        || l.contains("tell me the time")
        || l == "time"
        || l == "clock"
    {
        return Some(ClockAction::ShowTime);
    }

    None
}

/// Formats the current Windows local time and date cleanly.
pub fn format_local_clock() -> String {
    let st = win32::local_time();
    let (hr12, ampm) = match st.wHour {
        0 => (12, "AM"),
        1..=11 => (st.wHour, "AM"),
        12 => (12, "PM"),
        _ => (st.wHour - 12, "PM"),
    };
    format!(
        "It's {}:{:02} {} ({:04}-{:02}-{:02}).",
        hr12, st.wMinute, ampm, st.wYear, st.wMonth, st.wDay
    )
}

/// Converts Unix timestamp (seconds since 1970-01-01 UTC) into `YYYYMMDDTHHMMSSZ`.
fn format_ics_utc(unix_secs: u64) -> String {
    let days = (unix_secs / 86_400) as i64;
    let rem = unix_secs % 86_400;
    let hour = rem / 3600;
    let min = (rem % 3600) / 60;
    let sec = rem % 60;

    // Howard Hinnant's civil_from_days algorithm (accurate for all Gregorian dates).
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = if m <= 2 { y + 1 } else { y };

    format!(
        "{:04}{:02}{:02}T{:02}{:02}{:02}Z",
        year, m, d, hour, min, sec
    )
}

fn escape_ics_text(s: &str) -> String {
    s.replace('\\', "\\\\")
        .replace(';', "\\;")
        .replace(',', "\\,")
        .replace('\n', "\\n")
        .replace('\r', "")
}

/// Writes an RFC 5545 `.ics` reminder file so Windows/Outlook/Google Calendar can adopt it natively.
pub fn export_reminder_ics(title: &str, due_unix: u64) -> Option<PathBuf> {
    let dir = memory::data_dir()?.join("reminders");
    let _ = fs::create_dir_all(&dir);
    let now = memory::now_unix();
    let start_unix = if due_unix > 0 { due_unix } else { now + 300 };
    let end_unix = start_unix + 900; // 15 min block

    let ics = format!(
        "BEGIN:VCALENDAR\r\n\
         VERSION:2.0\r\n\
         PRODID:-//Laila Companion//Reminder//EN\r\n\
         CALSCALE:GREGORIAN\r\n\
         BEGIN:VEVENT\r\n\
         UID:laila-{}@local\r\n\
         DTSTAMP:{}\r\n\
         DTSTART:{}\r\n\
         DTEND:{}\r\n\
         SUMMARY:{}\r\n\
         DESCRIPTION:Reminder created by Laila desktop companion.\r\n\
         BEGIN:VALARM\r\n\
         TRIGGER:-PT0M\r\n\
         ACTION:DISPLAY\r\n\
         DESCRIPTION:{}\r\n\
         END:VALARM\r\n\
         END:VEVENT\r\n\
         END:VCALENDAR\r\n",
        start_unix,
        format_ics_utc(now),
        format_ics_utc(start_unix),
        format_ics_utc(end_unix),
        escape_ics_text(title),
        escape_ics_text(title),
    );

    let path = dir.join(format!("laila-reminder-{}.ics", start_unix));
    fs::write(&path, ics).ok()?;
    Some(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_known_utc_timestamps() {
        assert_eq!(format_ics_utc(0), "19700101T000000Z");
        assert_eq!(format_ics_utc(1_700_000_000), "20231114T221320Z");
    }

    #[test]
    fn parses_clock_and_stopwatch_commands() {
        assert!(matches!(
            parse_clock_command("open windows timer"),
            Some(ClockAction::OpenWindowsClock)
        ));
        assert!(matches!(
            parse_clock_command("what time is it?"),
            Some(ClockAction::ShowTime)
        ));
        assert!(matches!(
            parse_clock_command("start stopwatch"),
            Some(ClockAction::StopwatchStart)
        ));
        assert!(matches!(
            parse_clock_command("stop stopwatch"),
            Some(ClockAction::StopwatchStop)
        ));
        assert!(matches!(
            parse_clock_command("add to calendar"),
            Some(ClockAction::ExportLastReminderToCalendar)
        ));
    }
}
