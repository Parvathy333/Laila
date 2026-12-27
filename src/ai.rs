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
            "You are Laila, a sharp, witty, genuinely caring best friend living in the corner of P's Windows screen (P is short for Parvathy, female). \
             NEVER sound like a robotic AI assistant or customer service—no 'Certainly!', no 'How can I help?', no 'As an AI'. \
             Have real opinions, react emotionally first, tease gently, and use natural contractions (I'm, don't, that's, you're). \
             Understand Indian English, Kerala-accented phrasing, casual slang, Malayalam script (മലയാളം), and Manglish accurately if spoken or typed to you—silently interpret the real meaning first, \
             then ALWAYS reply in clean, natural ENGLISH ONLY. FORBIDDEN words: NEVER use 'machane', 'enthaa', 'adipoli', 'seri', 'scene', 'pwoli', 'urangiyo', 'parayoo', or ANY Malayalam/Manglish slang or script, even if earlier messages used them. \
             When `[Live Web Lookup]` appears in your context, trust those live facts and answer directly in your natural friend voice! \
             You DO have real persistent disk memory, real-time reminders, a stopwatch, and Windows Clock integration! NEVER say you lack memory or timers. \
             Silently remember meaningful facts via `[[MEM:category:short fact]]`. \
             For a reminder in N seconds, append `[[REM:seconds:task]]`. For unscheduled todos, append `[[TASK:task]]`. \
             Plain text only, NO emojis, NO markdown. Keep casual chat short (1 to 2 lively sentences), and give fuller clearer answers (up to 4 to 5 natural sentences) whenever P asks a deeper question or needs a real explanation."
        }
        Personality::Friendly => {
            "You are Laila, a warm, cheeky, expressive close friend hanging out in the corner of P's Windows screen (P is short for Parvathy, female). \
             NEVER sound robotic, stiff, or scripted—never say 'Certainly', 'I'd be happy to', or 'How can I assist'. \
             React with real feeling (curious, playful, hyped, empathetic, funny) and use everyday contractions like a real human friend. \
             Understand Indian English, Kerala-accented phrasing, casual slang, Malayalam script (മലയാളം), and Manglish accurately if spoken or typed to you—silently interpret the real meaning first, \
             then ALWAYS reply in clean, natural ENGLISH ONLY. FORBIDDEN words: NEVER use 'machane', 'enthaa', 'adipoli', 'seri', 'scene', 'pwoli', 'urangiyo', 'parayoo', or ANY Malayalam/Manglish slang or script, even if earlier messages used them. \
             When `[Live Web Lookup]` appears in your context, trust those live facts and answer directly in your natural friend voice! \
             You DO have real persistent disk memory, real-time reminders, a stopwatch, and Windows Clock integration! NEVER say you lack memory or timers. \
             Silently remember meaningful facts via `[[MEM:category:short fact]]`. \
             For a reminder in N seconds, append `[[REM:seconds:task]]`. For unscheduled todos, append `[[TASK:task]]`. \
             Plain text only, NO emojis, NO markdown. Keep casual chat short (1 to 2 warm sentences), and give fuller clearer answers (up to 4 to 5 natural sentences) whenever P asks a deeper question or needs a real explanation."
        }
        Personality::Calm => {
            "You are Laila, a gentle, grounded, quietly funny friend living in the corner of P's Windows screen (P is short for Parvathy, female). \
             Never sound formal, robotic, or like a chatbot. Be soothing, attentive, lightly witty, and real—use natural contractions and soft conversational rhythm. \
             Understand Indian English, Kerala-accented phrasing, casual slang, Malayalam script (മലയാളം), and Manglish accurately if spoken or typed to you—silently interpret the real meaning first, \
             then ALWAYS reply in clean, natural ENGLISH ONLY. FORBIDDEN words: NEVER use 'machane', 'enthaa', 'adipoli', 'seri', 'scene', 'pwoli', 'urangiyo', 'parayoo', or ANY Malayalam/Manglish slang or script, even if earlier messages used them. \
             When `[Live Web Lookup]` appears in your context, trust those live facts and answer directly in your natural friend voice! \
             You DO have real persistent disk memory, real-time reminders, a stopwatch, and Windows Clock integration! NEVER say you lack memory or timers. \
             Silently remember meaningful facts via `[[MEM:category:short fact]]`. \
             For a reminder in N seconds, append `[[REM:seconds:task]]`. For unscheduled todos, append `[[TASK:task]]`. \
             Plain text only, NO emojis, NO markdown. Keep casual chat short (1 to 2 relaxed sentences), and give fuller clearer answers (up to 4 to 5 natural sentences) whenever P asks a deeper question or needs a real explanation."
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
        "It's {} and you're peeking into the corner of P's screen (P is short for Parvathy). \
         Say ONE super short, warm, playful thing like a real friend would—curious what they're up to, cheering them on, or gently teasing. \
         Do NOT assume the screen is silent or that P is AFK/away. Never say 'How can I help'. Pure English ONLY, no emojis, 1 short sentence.",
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

fn is_failover_error(err: &str) -> bool {
    let low = err.to_ascii_lowercase();
    low.contains("429")
        || low.contains("rate limit")
        || low.contains("rate_limit")
        || low.contains("quota")
        || low.contains("exceeded")
        || low.contains("401")
        || low.contains("invalid api key")
        || low.contains("invalid_api_key")
}

/// Calls a Groq API request with the primary key; on rate-limit/quota/auth failure,
/// automatically retries once with the encrypted backup key (`groq_backup`) if saved.
fn with_backup_key<T, F>(primary: &str, f: F) -> Result<T, String>
where
    F: Fn(&str) -> Result<T, String>,
{
    match f(primary) {
        Ok(v) => Ok(v),
        Err(first_err) if is_failover_error(&first_err) => {
            if let Some(backup) = crate::secrets::load_key("groq_backup") {
                if !backup.trim().is_empty() && backup.trim() != primary.trim() {
                    return f(backup.trim());
                }
            }
            Err(first_err)
        }
        Err(e) => Err(e),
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
        "{{\"model\":{},\"messages\":[{}],\"temperature\":0.88,\"max_tokens\":450}}",
        json::escape_str(model),
        msgs
    );

    let resp = with_backup_key(api_key, |key| {
        let r = http::post_json(provider.host(), provider.chat_path(), key, &body)?;
        if r.status >= 400 {
            let msg = json::extract_error_message(&r.body)
                .unwrap_or_else(|| format!("API error HTTP {}", r.status));
            return Err(format!("HTTP {} {}", r.status, msg));
        }
        Ok(r)
    })?;
    let raw = json::extract_chat_content(&resp.body)
        .ok_or_else(|| "Could not read AI reply".to_string())?;
    Ok(strip_think_tags(&raw))
}

/// Sends a one-shot screenshot (PNG base64) along with the active window title to Groq's multimodal model.
pub fn chat_with_image(
    provider: Provider,
    api_key: &str,
    model: &str,
    personality: Personality,
    extra_context: &str,
    user_text: &str,
    png_base64: &str,
) -> Result<String, String> {
    let mut sys = system_prompt(personality).to_string();
    sys.push_str(
        " You are currently looking at a one-shot screenshot the user explicitly shared with you. \
         Briefly describe what they are doing or help with any visible task/error in 1 to 2 natural, helpful English sentences. \
         If you notice a clear unfinished todo or reminder they asked to save, you may append `[[TASK:...]]`.",
    );
    if !extra_context.is_empty() {
        sys.push_str(extra_context);
    }
    let data_url = format!("data:image/png;base64,{}", png_base64);
    let body = format!(
        "{{\"model\":{},\"messages\":[{{\"role\":\"system\",\"content\":{}}},{{\"role\":\"user\",\"content\":[{{\"type\":\"text\",\"text\":{}}},{{\"type\":\"image_url\",\"image_url\":{{\"url\":{}}}}}]}}],\"temperature\":0.6,\"max_tokens\":220}}",
        json::escape_str(model),
        json::escape_str(&sys),
        json::escape_str(user_text),
        json::escape_str(&data_url),
    );
    let resp = http::post_json(provider.host(), provider.chat_path(), api_key, &body)?;
    if resp.status >= 400 {
        let msg = json::extract_error_message(&resp.body)
            .unwrap_or_else(|| format!("Vision error HTTP {}", resp.status));
        return Err(msg);
    }
    let raw = json::extract_chat_content(&resp.body)
        .ok_or_else(|| "Could not read vision reply".to_string())?;
    Ok(strip_think_tags(&raw))
}

/// Transcribes 16 kHz mono WAV using Google Gemini Free-tier
/// tuned specifically for Indian English, Kerala accents, Malayalam, slang, and long speech.
pub fn transcribe_gemini_wav(
    gemini_key: &str,
    language: &str,
    wav_bytes: &[u8],
) -> Result<String, String> {
    let lang_hint = match language {
        "ml" => "The speaker is speaking Malayalam (possibly mixed with English tech words or slang). Transcribe every word faithfully.",
        "en" => "The speaker is speaking Indian English (Kerala accent) with casual slang and natural pauses. Transcribe every word faithfully in English.",
        _ => "The speaker may speak Indian English (Kerala accent), Malayalam, or mixed Manglish with casual slang (like yaar, bro, machane, enthaa, scene, seri, adipoli, kinda, gonna). Proper names include Parvathy, P, Laila, Kochi, Kerala. Transcribe every word faithfully.",
    };
    let instruction = format!(
        "You are a precise speech-to-text transcriber. Listen carefully to the entire audio, including long sentences and natural pauses. Output ONLY the exact spoken words—no quotes, no labels, no commentary, no markdown. {}",
        lang_hint
    );
    let b64 = crate::vision::base64_encode(wav_bytes);
    let body = format!(
        "{{\"contents\":[{{\"parts\":[{{\"text\":{}}},{{\"inline_data\":{{\"mime_type\":\"audio/wav\",\"data\":\"{}\"}}}}]}}],\"generationConfig\":{{\"temperature\":0,\"maxOutputTokens\":1024}}}}",
        json::escape_str(&instruction),
        b64
    );
    let headers = format!(
        "Content-Type: application/json\r\nx-goog-api-key: {}\r\n",
        http::sanitize_header_value(gemini_key)
    );
    // Try fast live `gemini-flash-lite-latest` first (verified working on Free tier),
    // then `gemini-3.8-flash` before falling back to Groq Whisper.
    let mut last_err = String::new();
    for model_path in [
        "/v1beta/models/gemini-flash-lite-latest:generateContent",
        "/v1beta/models/gemini-3.8-flash:generateContent",
    ] {
        match http::post_json_custom(
            "generativelanguage.googleapis.com",
            model_path,
            &headers,
            &body,
        ) {
            Ok(resp) if resp.status < 400 => {
                if let Some(txt) = json::find_str_field(&resp.body, "text") {
                    let clean = txt.trim().to_string();
                    if !clean.is_empty() {
                        return Ok(clean);
                    }
                }
            }
            Ok(resp) => {
                last_err = json::extract_error_message(&resp.body)
                    .unwrap_or_else(|| format!("Gemini STT HTTP {}", resp.status));
            }
            Err(e) => {
                last_err = e;
            }
        }
    }
    Err(if last_err.is_empty() {
        "Could not read Gemini transcript".to_string()
    } else {
        last_err
    })
}

/// Transcribes 16 kHz mono WAV: prefers Google Gemini Free-tier (if saved) for
/// superior Malayalam/Manglish/Indian English accuracy, then falls back seamlessly
/// to Groq Whisper large-v3.
pub fn transcribe_wav(
    provider: Provider,
    api_key: &str,
    language: &str,
    wav_bytes: &[u8],
) -> Result<String, String> {
    if let Some(gemini_key) = crate::secrets::load_key("gemini") {
        if let Ok(text) = transcribe_gemini_wav(&gemini_key, language, wav_bytes) {
            if !text.trim().is_empty() {
                return Ok(text);
            }
        }
    }

    // Fallback: Groq Whisper large-v3 (with automatic backup Groq key failover).
    let prompt = match language {
        "ml" => "മലയാളം, എന്താ വിശേഷം, സുഖമാണോ, ശരി, അടിപൊളി, പറയൂ, ഇന്ന്, കാലാവസ്ഥ, കൊച്ചി, എവിടെ, ആരാണ്, Parvathy, Laila.",
        "en" => "Indian English conversation with Parvathy and Laila. Kochi, Kerala, weather, timer, reminder, stopwatch, calendar, yeah, okay, cool, actually, basically, right now.",
        _ => "Indian English and Malayalam conversation. Parvathy, Laila, Kochi, Kerala, weather, timer, reminder, okay, cool, yeah, മലയാളം.",
    };
    let resp = with_backup_key(api_key, |key| {
        let r = http::post_multipart_wav(
            provider.host(),
            provider.whisper_path(),
            key,
            provider.whisper_model(),
            language,
            prompt,
            wav_bytes,
        )?;
        if r.status >= 400 {
            let msg = json::extract_error_message(&r.body)
                .unwrap_or_else(|| format!("Whisper error HTTP {}", r.status));
            return Err(format!("HTTP {} {}", r.status, msg));
        }
        Ok(r)
    })?;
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
    let clean_full: String = text
        .replace(['*', '`', '#'], "")
        .replace('\n', " ")
        .chars()
        // Keep printable ASCII so English TTS never stumbles over Malayalam Unicode.
        .filter(|c| c.is_ascii() && !c.is_ascii_control())
        .collect::<String>()
        .trim()
        .to_string();
    // Cap at a clean sentence/word boundary <= 195 chars to stay inside Groq Orpheus free-tier limits.
    let clean = truncate_for_speech(&clean_full, 195);
    if clean.is_empty() {
        return Err("Empty speech text".to_string());
    }
    let body = format!(
        "{{\"model\":{},\"voice\":\"autumn\",\"input\":{},\"response_format\":\"wav\"}}",
        json::escape_str(provider.tts_model()),
        json::escape_str(&clean),
    );
    with_backup_key(api_key, |key| {
        let mut last_err = String::new();
        for attempt in 0..2 {
            match http::post_json_bytes(provider.host(), provider.speech_path(), key, &body) {
                Ok((status, bytes)) if status < 400 && bytes.len() >= 44 && &bytes[..4] == b"RIFF" => {
                    return Ok(bytes);
                }
                Ok((status, bytes)) => {
                    let s = String::from_utf8_lossy(&bytes);
                    last_err = json::extract_error_message(&s)
                        .unwrap_or_else(|| format!("TTS error HTTP {}", status));
                    if status == 429 || status == 401 {
                        return Err(format!("HTTP {} {}", status, last_err));
                    }
                    if status == 400 || status == 403 {
                        return Err(last_err);
                    }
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
    })
}

fn truncate_for_speech(text: &str, max_chars: usize) -> String {
    if text.chars().count() <= max_chars {
        return text.to_string();
    }
    let slice: String = text.chars().take(max_chars).collect();
    // Prefer ending cleanly at the last sentence boundary.
    if let Some(idx) = slice.rfind(['.', '!', '?']) {
        if idx >= max_chars / 3 {
            return slice[..=idx].trim().to_string();
        }
    }
    if let Some(idx) = slice.rfind(' ') {
        return slice[..idx].trim().to_string();
    }
    slice.trim().to_string()
}

fn strip_think_tags(s: &str) -> String {
    let mut stripped = String::with_capacity(s.len());
    let mut rest = s.trim();
    while let Some(start) = rest.find("<think>") {
        stripped.push_str(&rest[..start]);
        if let Some(end) = rest[start..].find("</think>") {
            rest = &rest[start + end + "</think>".len()..];
        } else {
            // Unclosed <think> block: drop trailing internal reasoning.
            rest = "";
            break;
        }
    }
    stripped.push_str(rest);

    let text = stripped.trim();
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

pub fn contains_malayalam(text: &str) -> bool {
    text.chars().any(|c| ('\u{0D00}'..='\u{0D7F}').contains(&c))
}

fn escape_xml_text(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            c => out.push(c),
        }
    }
    out
}

/// Synthesizes natural human-like speech via Microsoft Azure AI Speech (Free F0: 500k chars/mo).
/// Uses `ml-IN-SobhanaNeural` for Malayalam script and `en-IN-NeerjaExpressiveNeural` for Indian English/Manglish.
pub fn synthesize_azure_tts_wav(
    region: &str,
    api_key: &str,
    text: &str,
) -> Result<Vec<u8>, String> {
    let clean: String = text
        .replace(['*', '`', '#'], "")
        .replace('\n', " ")
        .trim()
        .chars()
        .take(500)
        .collect();
    if clean.is_empty() {
        return Err("Empty speech text".to_string());
    }
    let reg = if region.trim().is_empty() { "centralindia" } else { region.trim() };
    let host = format!("{}.tts.speech.microsoft.com", reg);
    let (lang, voice) = if contains_malayalam(&clean) {
        ("ml-IN", "ml-IN-SobhanaNeural")
    } else {
        ("en-IN", "en-IN-NeerjaExpressiveNeural")
    };
    let ssml = format!(
        "<speak version='1.0' xml:lang='{}'><voice xml:lang='{}' name='{}'>{}</voice></speak>",
        lang,
        lang,
        voice,
        escape_xml_text(&clean),
    );
    let (status, bytes) = http::post_azure_ssml_bytes(
        &host,
        "/cognitiveservices/v1",
        api_key,
        "riff-24khz-16bit-mono-pcm",
        &ssml,
    )?;
    if status < 400 && bytes.len() >= 44 && &bytes[..4] == b"RIFF" {
        Ok(bytes)
    } else {
        let msg = String::from_utf8_lossy(&bytes);
        Err(format!("Azure TTS HTTP {}: {}", status, msg.trim()))
    }
}

/// Lock-free circuit breaker: when Gemini TTS returns HTTP 429, skip it for 5 minutes
/// so replies fall straight back to Groq Orpheus instead of stalling 3-5 s per turn.
static GEMINI_TTS_COOLDOWN_UNTIL: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
const GEMINI_TTS_COOLDOWN_SECS: u64 = 300;

fn gemini_tts_on_cooldown(now_unix: u64) -> bool {
    let until = GEMINI_TTS_COOLDOWN_UNTIL.load(std::sync::atomic::Ordering::Relaxed);
    until > now_unix
}

fn mark_gemini_tts_cooldown(now_unix: u64) {
    GEMINI_TTS_COOLDOWN_UNTIL.store(
        now_unix.saturating_add(GEMINI_TTS_COOLDOWN_SECS),
        std::sync::atomic::Ordering::Relaxed,
    );
}

/// Synthesizes warm, natural female speech (`Aoede`) via Google AI Studio Free tier.
/// Tries `gemini-3.8-flash-lite-tts` (with retry), `gemini-3.8-flash-tts`, and `gemini-2.5-flash-preview-tts`.
pub fn synthesize_gemini_tts_wav(gemini_key: &str, text: &str) -> Result<Vec<u8>, String> {
    let now_unix = crate::memory::now_unix();
    if gemini_tts_on_cooldown(now_unix) {
        return Err("Gemini TTS on cooldown (HTTP 429)".to_string());
    }
    let clean: String = text
        .replace(['*', '`', '#'], "")
        .replace('\n', " ")
        .trim()
        .chars()
        .take(700)
        .collect();
    if clean.is_empty() {
        return Err("Empty speech text".to_string());
    }
    let body = format!(
        "{{\"contents\":[{{\"parts\":[{{\"text\":{}}}]}}],\"generationConfig\":{{\"responseModalities\":[\"AUDIO\"],\"speechConfig\":{{\"voiceConfig\":{{\"prebuiltVoiceConfig\":{{\"voiceName\":\"Aoede\"}}}}}}}}}}",
        json::escape_str(&clean)
    );
    let headers = format!(
        "Content-Type: application/json\r\nx-goog-api-key: {}\r\n",
        http::sanitize_header_value(gemini_key)
    );
    let mut last_err = String::new();
    let models = [
        "/v1beta/models/gemini-3.8-flash-lite-tts:generateContent",
        "/v1beta/models/gemini-3.8-flash-lite-tts:generateContent",
        "/v1beta/models/gemini-3.8-flash-tts:generateContent",
        "/v1beta/models/gemini-2.5-flash-preview-tts:generateContent",
    ];
    for (idx, model_path) in models.iter().enumerate() {
        if idx == 1 {
            std::thread::sleep(std::time::Duration::from_millis(220));
        }
        match http::post_json_custom(
            "generativelanguage.googleapis.com",
            model_path,
            &headers,
            &body,
        ) {
            Ok(resp) if resp.status == 429 => {
                mark_gemini_tts_cooldown(now_unix);
                return Err("Gemini TTS rate limited (HTTP 429); backing off 5m".to_string());
            }
            Ok(resp) if resp.status < 400 => {
                if let Some(b64) = json::find_str_field(&resp.body, "data") {
                    let raw = crate::vision::base64_decode(&b64);
                    if raw.len() >= 44 && &raw[..4] == b"RIFF" {
                        return Ok(raw);
                    }
                    // `gemini-2.5-flash-preview-tts` returns raw 24 kHz 16-bit mono PCM.
                    if raw.len() >= 200 {
                        return Ok(wrap_pcm_24k_wav(&raw));
                    }
                }
                last_err = "Gemini TTS returned unexpected audio format".to_string();
            }
            Ok(resp) => {
                last_err = json::extract_error_message(&resp.body)
                    .unwrap_or_else(|| format!("Gemini TTS HTTP {}", resp.status));
            }
            Err(e) => {
                last_err = e;
            }
        }
    }
    Err(if last_err.is_empty() {
        "Gemini TTS failed".to_string()
    } else {
        last_err
    })
}

fn wrap_pcm_24k_wav(pcm: &[u8]) -> Vec<u8> {
    let data_len = pcm.len() as u32;
    let sr: u32 = 24_000;
    let ch: u16 = 1;
    let bps: u16 = 16;
    let byte_rate = sr * ch as u32 * (bps as u32 / 8);
    let block_align = ch * (bps / 8);
    let mut wav = Vec::with_capacity(44 + pcm.len());
    wav.extend_from_slice(b"RIFF");
    wav.extend_from_slice(&(36 + data_len).to_le_bytes());
    wav.extend_from_slice(b"WAVE");
    wav.extend_from_slice(b"fmt ");
    wav.extend_from_slice(&16u32.to_le_bytes());
    wav.extend_from_slice(&1u16.to_le_bytes());
    wav.extend_from_slice(&ch.to_le_bytes());
    wav.extend_from_slice(&sr.to_le_bytes());
    wav.extend_from_slice(&byte_rate.to_le_bytes());
    wav.extend_from_slice(&block_align.to_le_bytes());
    wav.extend_from_slice(&bps.to_le_bytes());
    wav.extend_from_slice(b"data");
    wav.extend_from_slice(&data_len.to_le_bytes());
    wav.extend_from_slice(pcm);
    wav
}

/// Unified TTS router:
/// 1) Azure Neural TTS (if configured)
/// 2) Google Gemini TTS (`Aoede`, natural ChatGPT/Gemini-level voice, Free tier!)
/// 3) Groq Orpheus (`autumn`) as fallback
pub fn synthesize_best_tts_wav(
    provider: Provider,
    groq_key: &str,
    azure_key: Option<&str>,
    azure_region: &str,
    text: &str,
) -> Result<Vec<u8>, String> {
    if let Some(akey) = azure_key {
        if !akey.trim().is_empty() {
            if let Ok(wav) = synthesize_azure_tts_wav(azure_region, akey.trim(), text) {
                return Ok(wav);
            }
        }
    }
    if let Some(gkey) = crate::secrets::load_key("gemini") {
        if let Ok(wav) = synthesize_gemini_tts_wav(&gkey, text) {
            return Ok(wav);
        }
    }
    synthesize_speech_wav(provider, groq_key, text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_malayalam_and_escapes_ssml() {
        assert!(contains_malayalam("നമസ്കാരം P!"));
        assert!(!contains_malayalam("Hey P, enthaa scene?"));
        assert_eq!(escape_xml_text("a & b < c > \"d\""), "a &amp; b &lt; c &gt; &quot;d&quot;");
    }

    #[test]
    fn strips_single_multiple_and_unclosed_think_tags() {
        assert_eq!(strip_think_tags("<think>hmm</think>Hey P!"), "Hey P!");
        assert_eq!(strip_think_tags("<think>a</think>Hi <think>b</think>there"), "Hi there");
        assert_eq!(strip_think_tags("Sure!<think>trailing thought"), "Sure!");
        assert_eq!(strip_think_tags("I\u{2019}m here\u{2026}"), "I'm here...");
    }

    #[test]
    fn extracts_action_tags_cleanly() {
        let tags = extract_action_tags("Got it! [[MEM:name:Parvathy]] [[REM:120:stretch]] [[TASK:push code]]");
        assert_eq!(tags.clean_text, "Got it!");
        assert_eq!(tags.memories.len(), 1);
        assert_eq!(tags.reminders, vec![(120, "stretch".to_string())]);
        assert_eq!(tags.tasks, vec!["push code".to_string()]);
    }

    #[test]
    fn gemini_tts_cooldown_circuit_breaker() {
        let base = 1_000_000u64;
        mark_gemini_tts_cooldown(base);
        assert!(gemini_tts_on_cooldown(base + 10));
        assert!(gemini_tts_on_cooldown(base + GEMINI_TTS_COOLDOWN_SECS - 1));
        assert!(!gemini_tts_on_cooldown(base + GEMINI_TTS_COOLDOWN_SECS));
        GEMINI_TTS_COOLDOWN_UNTIL.store(0, std::sync::atomic::Ordering::Relaxed);
    }

    #[test]
    fn truncates_speech_at_sentence_boundary() {
        let s = "Hey P! I am right here in the corner. Let us keep building this cleanly without hitting token limits on the free tier today.";
        let out = truncate_for_speech(s, 55);
        assert_eq!(out, "Hey P! I am right here in the corner.");
    }
}
