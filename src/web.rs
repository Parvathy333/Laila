use crate::http;
use crate::json;

// Zero-dependency, no-API-key live web lookup (on-demand only, zero idle RAM).
// Supports live weather via `wttr.in` and factual lookups via DuckDuckGo Instant Answer + Wikipedia.

pub fn url_encode(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char)
            }
            b' ' => out.push('+'),
            other => {
                out.push('%');
                out.push_str(&format!("{:02X}", other));
            }
        }
    }
    out
}

/// Extracts a city name from phrases like "what's the weather today in Kochi" or "weather in London".
fn extract_weather_city(query: &str) -> Option<String> {
    let query = query.trim();
    let low = query.trim_end_matches(['.', '!', '?']).to_ascii_lowercase();
    if !low.contains("weather")
        && !low.contains("temperature")
        && !low.contains("forecast")
        && !low.contains("rain")
    {
        return None;
    }
    if let Some(idx) = low.rfind(" in ") {
        let city = query[idx + 4..]
            .trim()
            .trim_end_matches(['.', '!', '?', ','])
            .trim();
        let cleaned = city
            .trim_end_matches(" today")
            .trim_end_matches(" now")
            .trim_end_matches(" right now")
            .trim();
        if !cleaned.is_empty() && cleaned.len() <= 40 {
            return Some(cleaned.to_string());
        }
    }
    Some("Kochi".to_string()) // sensible default if user just asks "what's the weather?"
}

/// Detects factual / current-events questions that benefit from a live web lookup.
fn should_search_web(query: &str) -> bool {
    let l = query.trim().to_ascii_lowercase();
    const TRIGGERS: &[&str] = &[
        "who is ",
        "who's ",
        "whos ",
        "who was ",
        "what is the ",
        "what's the ",
        "where is ",
        "when is ",
        "when was ",
        "capital of ",
        "prime minister",
        "president of ",
        "chief minister",
        "google ",
        "search ",
        "look up ",
        "latest ",
        "current ",
        "news ",
    ];
    TRIGGERS.iter().any(|t| l.contains(t))
}

pub fn fetch_weather(city: &str) -> Option<String> {
    let path = format!(
        "/{}?format=%l:+%C,+%t,+humidity+%h,+wind+%w",
        url_encode(city)
    );
    let resp = http::get_text("wttr.in", &path).ok()?;
    if resp.status >= 400 {
        return None;
    }
    let line = resp.body.trim();
    if line.is_empty() || line.len() > 200 {
        return None;
    }
    Some(format!("Live weather: {}", line))
}

fn fetch_ddg_summary(query: &str) -> Option<String> {
    let path = format!(
        "/?q={}&format=json&no_html=1&skip_disambig=1",
        url_encode(query)
    );
    let resp = http::get_text("api.duckduckgo.com", &path).ok()?;
    if resp.status >= 400 {
        return None;
    }
    for field in ["Answer", "AbstractText"] {
        if let Some(val) = json::find_str_field(&resp.body, field) {
            let trimmed = val.trim();
            if !trimmed.is_empty() {
                let snippet: String = trimmed.chars().take(480).collect();
                return Some(snippet);
            }
        }
    }
    None
}

fn fetch_wikipedia_summary(query: &str) -> Option<String> {
    let mut topic = query.trim().trim_end_matches(['.', '!', '?']);
    let low = topic.to_ascii_lowercase();
    for lead in [
        "who is the ",
        "who is ",
        "who's the ",
        "who's ",
        "what is the ",
        "what's the ",
        "what is ",
        "where is ",
        "search ",
        "google ",
        "look up ",
    ] {
        if low.starts_with(lead) && topic.len() > lead.len() {
            if let Some(rest) = topic.get(lead.len()..) {
                topic = rest.trim();
                break;
            }
        }
    }
    if topic.is_empty() {
        return None;
    }
    let wiki_title = topic.replace(' ', "_");
    let path = format!("/api/rest_v1/page/summary/{}", url_encode(&wiki_title));
    let resp = http::get_text("en.wikipedia.org", &path).ok()?;
    if resp.status >= 400 {
        return None;
    }
    let extract = json::find_str_field(&resp.body, "extract")?;
    let trimmed = extract.trim();
    if trimmed.is_empty() {
        return None;
    }
    Some(trimmed.chars().take(520).collect())
}

/// Returns formatted live web context if the user's question needs weather or current facts.
/// Runs synchronously — always call from the background AI worker thread.
pub fn fetch_live_context_if_needed(query: &str) -> Option<String> {
    if let Some(city) = extract_weather_city(query) {
        if let Some(w) = fetch_weather(&city) {
            return Some(format!("\n[Live Web Lookup]\n{}\n", w));
        }
    }
    if should_search_web(query) {
        if let Some(ans) = fetch_ddg_summary(query).or_else(|| fetch_wikipedia_summary(query)) {
            return Some(format!("\n[Live Web Lookup]\n{}\n", ans));
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_weather_city_cleanly() {
        assert_eq!(
            extract_weather_city("What's the weather today in Kochi?"),
            Some("Kochi".to_string())
        );
        assert_eq!(
            extract_weather_city("weather in Thrissur now"),
            Some("Thrissur".to_string())
        );
        assert_eq!(extract_weather_city("tell me a joke"), None);
    }

    #[test]
    fn detects_factual_lookup_queries() {
        assert!(should_search_web("who is the Prime Minister of India?"));
        assert!(should_search_web("capital of Japan"));
        assert!(!should_search_web("good night Laila"));
    }
}
