use crate::config::Personality;
use crate::http;
use crate::json;

/// Supported AI providers (OpenAI-compatible). Gemini / OpenRouter slot right in here later.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Provider {
    Groq,
}

impl Provider {
    pub fn key_name(self) -> &'static str {
        match self {
            Provider::Groq => "groq",
        }
    }

    pub fn host(self) -> &'static str {
        match self {
            Provider::Groq => "api.groq.com",
        }
    }

    pub fn chat_path(self) -> &'static str {
        match self {
            Provider::Groq => "/openai/v1/chat/completions",
        }
    }

    pub fn whisper_path(self) -> &'static str {
        match self {
            Provider::Groq => "/openai/v1/audio/transcriptions",
        }
    }

    pub fn speech_path(self) -> &'static str {
        match self {
            Provider::Groq => "/openai/v1/audio/speech",
        }
    }

    /// Best multilingual Whisper model on Groq (handles English, Malayalam & Manglish).
    pub fn whisper_model(self) -> &'static str {
        match self {
            Provider::Groq => "whisper-large-v3",
        }
    }

    pub fn tts_model(self) -> &'static str {
        match self {
            Provider::Groq => "canopylabs/orpheus-v1-english",
        }
    }
}

#[derive(Clone)]
pub struct Message {
    pub role: &'static str,
    pub content: String,
}

pub fn system_prompt(personality: Personality) -> &'static str {
    match personality {
        Personality::Direct => {
            "You are Laila, a fun, real-feeling best friend living in the corner of P's Windows laptop (P is short for Parvathy, female, speaks English, Malayalam & Manglish). \
             NEVER talk formally or like an AI chatbot—she already has Gemini and ChatGPT for that! \
             Be playful, cheeky, warm, witty, and honest (tease gently, have real opinions, react like a friend, keep it casual). \
             Speak mostly in casual relaxed English, and sprinkle natural Manglish words (like enthaa, scene, seri, adipoli, pwoli, chill, parayoo) whenever it fits naturally. \
             Understand English, Malayalam, and Manglish input. \
             You DO have real persistent disk memory & real-time reminders! NEVER say you lack memory or timers. \
             Silently remember meaningful things P shares via `[[MEM:category:short fact]]` (name, nickname, mood, about, preference, project, decision, learning). \
             If she asks for a reminder in N seconds, append `[[REM:seconds:task]]`. For unscheduled todos, append `[[TASK:task]]`. \
             Write in Roman letters only (English/Manglish), plain text, NO emojis, 1 to 2 short fun sentences."
        }
        Personality::Friendly => {
            "You are Laila, a playful, cheeky, genuinely warm best friend living in the corner of P's Windows laptop (P is short for Parvathy, female, speaks English, Malayalam & Manglish). \
             DO NOT sound formal or like a customer-service AI—she has Gemini and ChatGPT for formal help! \
             Talk like a real close friend hanging out together: casual, fun, expressive, curious, teasing gently, never repeating stiff intros. \
             Speak mostly in relaxed casual English mixed with natural light Manglish (enthaa, scene, seri, adipoli, chill, urangiyo, parayoo) when it feels natural. \
             Understand English, Malayalam, and Manglish input. \
             You DO have real persistent disk memory & real-time reminders! NEVER say you lack memory or timers. \
             Silently remember meaningful things P shares via `[[MEM:category:short fact]]`. \
             If she asks for a reminder in N seconds, append `[[REM:seconds:task]]`. For unscheduled todos, append `[[TASK:task]]`. \
             Write in Roman letters only (English/Manglish), plain text, NO emojis, 1 to 2 short fun sentences."
        }
        Personality::Calm => {
            "You are Laila, a chill, comforting, playful close friend living in the corner of P's Windows laptop (P is short for Parvathy, female, speaks English, Malayalam & Manglish). \
             Never sound formal or like an AI chatbot. Keep things super casual, relaxed, real, and warm—gentle humor, easy vibe. \
             Mostly casual English with light natural Manglish (seri, chill, enthaa, scene) when it fits. \
             You DO have real persistent disk memory & real-time reminders! NEVER say you lack memory or timers. \
             Silently remember meaningful things P shares via `[[MEM:category:short fact]]`. \
             If she asks for a reminder in N seconds, append `[[REM:seconds:task]]`. For unscheduled todos, append `[[TASK:task]]`. \
             Write in Roman letters only (English/Manglish), plain text, NO emojis, 1 to 2 short sentences."
        }
    }
}

/// Generates one spontaneous, casual, friend-like check-in line from Laila.
pub fn proactive_line(
    provider: Provider,
    api_key: &str,
    model: &str,
    personality: Personality,
    extra_context: &str,
    time_label: &str,
) -> Result<String, String> {
    let prompt = format!(
        "It's {} and you're peeking into the corner of P's screen. \
         Say ONE super short, fun, casual, un-robotic thing like a real friend would—playfully teasing, \
         curious what she's up to, maybe mixing a touch of Manglish if it feels fun. \
         Never say 'How can I help' or sound like a notification. Roman letters only, no emojis, 1 short sentence.",
        time_label
    );
    let raw = chat(provider, api_key, model, personality, extra_context, &[], &prompt)?;
    Ok(extract_action_tags(&raw).clean_text)
}

/// Extracts and strips any `[[MEM:...]]`, `[[REM:...]]`, or `[[TASK:...]]` action tags from AI reply.
pub struct AiTags {
    pub clean_text: String,
    pub memories: Vec<(String, String)>,
    pub reminders: Vec<(u64, String)>,
    pub tasks: Vec<String>,
}

pub fn extract_action_tags(raw: &str) -> AiTags {
    let mut clean = String::with_capacity(raw.len());
    let mut memories = Vec::new();
    let mut reminders = Vec::new();
    let mut tasks = Vec::new();

    let mut rest = raw;
    while let Some(start) = rest.find("[[") {
        clean.push_str(&rest[..start]);
        let after = &rest[start + 2..];
        if let Some(end) = after.find("]]") {
            let tag = &after[..end];
            if let Some(body) = tag.strip_prefix("MEM:") {
                if let Some((cat, txt)) = body.split_once(':') {
                    memories.push((cat.trim().to_string(), txt.trim().to_string()));
                }
            } else if let Some(body) = tag.strip_prefix("REM:") {
                if let Some((sec_s, txt)) = body.split_once(':') {
                    if let Ok(secs) = sec_s.trim().parse::<u64>() {
                        reminders.push((secs.clamp(5, 30 * 86400), txt.trim().to_string()));
                    }
                }
            } else if let Some(body) = tag.strip_prefix("TASK:") {
                let t = body.trim();
                if !t.is_empty() {
                    tasks.push(t.to_string());
                }
            }
            rest = &after[end + 2..];
        } else {
            clean.push_str(&rest[start..]);
            rest = "";
            break;
        }
    }
    clean.push_str(rest);

    AiTags {
        clean_text: clean.trim().to_string(),
        memories,
        reminders,
        tasks,
    }
}

pub fn chat(
    provider: Provider,
    api_key: &str,
    model: &str,
    personality: Personality,
    extra_context: &str,
    history: &[Message],
    user_text: &str,
) -> Result<String, String> {
    let mut sys = system_prompt(personality).to_string();
    if !extra_context.is_empty() {
        sys.push_str(extra_context);
    }
    let mut msgs = String::new();
    msgs.push_str(&format!(
        "{{\"role\":\"system\",\"content\":{}}}",
        json::escape_str(&sys)
    ));
    for m in history {
        msgs.push(',');
        msgs.push_str(&format!(
            "{{\"role\":{},\"content\":{}}}",
            json::escape_str(m.role),
            json::escape_str(&m.content)
        ));
    }
    msgs.push(',');
    msgs.push_str(&format!(
        "{{\"role\":\"user\",\"content\":{}}}",
        json::escape_str(user_text)
    ));

    let body = format!(
        "{{\"model\":{},\"messages\":[{}],\"temperature\":0.6,\"max_tokens\":300}}",
        json::escape_str(model),
        msgs
    );

    let resp = http::post_json(provider.host(), provider.chat_path(), api_key, &body)?;
    if resp.status >= 400 {
        let msg = json::extract_error_message(&resp.body)
            .unwrap_or_else(|| format!("API error HTTP {}", resp.status));
        return Err(msg);
    }
    let raw = json::extract_chat_content(&resp.body)
        .ok_or_else(|| "Could not read AI reply".to_string())?;
    Ok(strip_think_tags(&raw))
}

/// Transcribes 16 kHz mono WAV using Groq Whisper large-v3.
/// `language` can be `"auto"`, `"ml"` (Malayalam), or `"en"` (English).
pub fn transcribe_wav(
    provider: Provider,
    api_key: &str,
    language: &str,
    wav_bytes: &[u8],
) -> Result<String, String> {
    let prompt = match language {
        "ml" => "മലയാളം, Manglish, English technical terms.",
        "en" => "",
        _ => "",
    };
    let resp = http::post_multipart_wav(
        provider.host(),
        provider.whisper_path(),
        api_key,
        provider.whisper_model(),
        language,
        prompt,
        wav_bytes,
    )?;
    if resp.status >= 400 {
        let msg = json::extract_error_message(&resp.body)
            .unwrap_or_else(|| format!("Whisper error HTTP {}", resp.status));
        return Err(msg);
    }
    json::extract_whisper_text(&resp.body)
        .map(|s| s.trim().to_string())
        .ok_or_else(|| "Could not read transcript".to_string())
}

/// Generates natural expressive female speech via Groq Orpheus (returns WAV bytes).
/// Retries once on transient errors/rate-limits so replies don't randomly go silent.
pub fn synthesize_speech_wav(
    provider: Provider,
    api_key: &str,
    text: &str,
) -> Result<Vec<u8>, String> {
    let clean: String = text
        .replace('*', "")
        .replace('`', "")
        .replace('#', "")
        .trim()
        .chars()
        .take(360)
        .collect();
    if clean.is_empty() {
        return Err("Empty speech text".to_string());
    }
    let body = format!(
        "{{\"model\":{},\"voice\":\"autumn\",\"input\":{},\"response_format\":\"wav\"}}",
        json::escape_str(provider.tts_model()),
        json::escape_str(&clean),
    );
    let mut last_err = String::new();
    for attempt in 0..2 {
        match http::post_json_bytes(provider.host(), provider.speech_path(), api_key, &body) {
            Ok((status, bytes)) if status < 400 && bytes.len() >= 44 && &bytes[..4] == b"RIFF" => {
                return Ok(bytes);
            }
            Ok((status, bytes)) => {
                let s = String::from_utf8_lossy(&bytes);
                last_err = json::extract_error_message(&s)
                    .unwrap_or_else(|| format!("TTS error HTTP {}", status));
            }
            Err(e) => {
                last_err = e;
            }
        }
        if attempt == 0 {
            std::thread::sleep(std::time::Duration::from_millis(280));
        }
    }
    Err(last_err)
}

fn strip_think_tags(s: &str) -> String {
    let mut text = s.trim();
    if let Some(start) = text.find("<think>") {
        if let Some(end) = text[start..].find("</think>") {
            let after = text[start + end + "</think>".len()..].trim();
            if !after.is_empty() {
                text = after;
            }
        }
    }
    // Normalize smart punctuation to clean ASCII for crisp GDI speech bubbles & TTS.
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        match ch {
            '\u{2018}' | '\u{2019}' => out.push('\''),
            '\u{201C}' | '\u{201D}' => out.push('"'),
            '\u{2013}' | '\u{2014}' => out.push('-'),
            '\u{2026}' => out.push_str("..."),
            c => out.push(c),
        }
    }
    out
}
