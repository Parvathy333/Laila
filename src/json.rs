//! Minimal zero-dependency JSON helpers for OpenAI-compatible & Whisper APIs.

pub fn escape_str(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => {
                out.push_str(&format!("\\u{:04x}", c as u32));
            }
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// Parses a JSON string literal starting at `bytes[idx] == b'"'`.
fn parse_string(s: &str, start: usize) -> Option<(String, usize)> {
    let bytes = s.as_bytes();
    if bytes.get(start) != Some(&b'"') {
        return None;
    }
    let mut i = start + 1;
    let mut out = String::new();
    while i < bytes.len() {
        let b = bytes[i];
        if b == b'"' {
            return Some((out, i + 1));
        }
        if b == b'\\' {
            i += 1;
            let esc = *bytes.get(i)?;
            match esc {
                b'"' => out.push('"'),
                b'\\' => out.push('\\'),
                b'/' => out.push('/'),
                b'n' => out.push('\n'),
                b'r' => out.push('\r'),
                b't' => out.push('\t'),
                b'b' => out.push('\x08'),
                b'f' => out.push('\x0c'),
                b'u' => {
                    let hex = s.get(i + 1..i + 5)?;
                    let code = u16::from_str_radix(hex, 16).ok()?;
                    i += 4;
                    if (0xD800..=0xDBFF).contains(&code) {
                        // UTF-16 surrogate pair
                        if s.get(i + 1..i + 3) == Some("\\u") {
                            let hex2 = s.get(i + 3..i + 7)?;
                            if let Ok(low @ 0xDC00..=0xDFFF) = u16::from_str_radix(hex2, 16) {
                                let cp = 0x10000
                                    + (((code as u32 - 0xD800) << 10) | (low as u32 - 0xDC00));
                                if let Some(ch) = char::from_u32(cp) {
                                    out.push(ch);
                                }
                                i += 6;
                            }
                        }
                    } else if let Some(ch) = char::from_u32(code as u32) {
                        out.push(ch);
                    }
                }
                other => out.push(other as char),
            }
            i += 1;
        } else {
            let ch = s[i..].chars().next()?;
            out.push(ch);
            i += ch.len_utf8();
        }
    }
    None
}

/// Finds the first `"key": "value"` string value inside a JSON slice.
pub fn find_str_field(json: &str, key: &str) -> Option<String> {
    let needle = format!("\"{}\"", key);
    let mut offset = 0;
    while let Some(pos) = json[offset..].find(&needle) {
        let abs = offset + pos;
        let mut i = abs + needle.len();
        let bytes = json.as_bytes();
        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        if bytes.get(i) == Some(&b':') {
            i += 1;
            while i < bytes.len() && bytes[i].is_ascii_whitespace() {
                i += 1;
            }
            if bytes.get(i) == Some(&b'"') {
                return parse_string(json, i).map(|(v, _)| v);
            }
        }
        offset = abs + needle.len();
    }
    None
}

/// Extracts `choices[0].message.content` from an OpenAI-compatible chat response.
pub fn extract_chat_content(json: &str) -> Option<String> {
    if let Some(mpos) = json.find("\"message\"") {
        if let Some(val) = find_str_field(&json[mpos..], "content") {
            return Some(val);
        }
    }
    find_str_field(json, "content")
}

/// Extracts `"text"` from a Whisper transcription response.
pub fn extract_whisper_text(json: &str) -> Option<String> {
    find_str_field(json, "text")
}

/// Extracts an API error message if present (`error.message`).
pub fn extract_error_message(json: &str) -> Option<String> {
    if let Some(epos) = json.find("\"error\"") {
        if let Some(msg) = find_str_field(&json[epos..], "message") {
            return Some(msg);
        }
    }
    find_str_field(json, "message")
}
