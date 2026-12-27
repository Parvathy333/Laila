use std::fs;
use std::path::PathBuf;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Personality {
    Direct,
    Friendly,
    Calm,
}

impl Personality {
    pub fn as_str(self) -> &'static str {
        match self {
            Personality::Direct => "direct",
            Personality::Friendly => "friendly",
            Personality::Calm => "calm",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Personality::Direct => "Direct & Honest",
            Personality::Friendly => "Friendly",
            Personality::Calm => "Calm",
        }
    }

    pub fn from_str(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "friendly" => Personality::Friendly,
            "calm" => Personality::Calm,
            _ => Personality::Direct,
        }
    }
}

#[derive(Clone, Debug)]
pub struct Config {
    pub voice_enabled: bool,
    pub personality: Personality,
    pub scale_factor: f32,
    pub groq_model: String,
    pub azure_region: String, // e.g. "centralindia", "eastus"
    pub mic_device: String,   // "auto" or substring of device name
    pub speech_lang: String,  // "auto", "ml", or "en"
    pub hydration_mins: u32,  // 0 = off
    pub break_mins: u32,      // 0 = off
    pub cloud_checkins: bool,
    pub auto_life: bool, // Laila wanders, stretches, exercises, sings on her own
    pub project_dir: String, // Explicitly approved project directory (empty = none)
    pub perm_read: bool, // Explicit permission to read files & Git inside project_dir
    pub perm_cmd: bool,  // Explicit permission to run allowlisted commands (still asks Yes/No)
}

impl Default for Config {
    fn default() -> Self {
        Self {
            voice_enabled: true,
            personality: Personality::Direct,
            scale_factor: 1.35,
            groq_model: "qwen/qwen3.8-27b".to_string(),
            azure_region: "centralindia".to_string(),
            mic_device: "auto".to_string(),
            speech_lang: "auto".to_string(),
            hydration_mins: 0,
            break_mins: 0,
            cloud_checkins: false,
            auto_life: true,
            project_dir: String::new(),
            perm_read: false,
            perm_cmd: false,
        }
    }
}

impl Config {
    fn path() -> Option<PathBuf> {
        let appdata = std::env::var_os("APPDATA")?;
        Some(PathBuf::from(appdata).join("Laila").join("config.txt"))
    }

    pub fn load() -> Self {
        let mut cfg = Self::default();
        let Some(p) = Self::path() else { return cfg };
        let Ok(contents) = fs::read_to_string(p) else {
            return cfg;
        };
        for line in contents.lines() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            if let Some((k, v)) = line.split_once('=') {
                let k = k.trim();
                let v = v.trim();
                match k {
                    "voice_enabled" => cfg.voice_enabled = matches!(v, "1" | "true" | "yes"),
                    "personality" => cfg.personality = Personality::from_str(v),
                    "scale_factor" => {
                        if let Ok(f) = v.parse::<f32>() {
                            if f.is_finite() {
                                cfg.scale_factor = f.clamp(0.85, 2.0);
                            }
                        }
                    }
                    "groq_model" => {
                        if !v.is_empty() && v != "llama-3.3-70b-versatile" {
                            cfg.groq_model = v.to_string();
                        }
                    }
                    "azure_region" => {
                        if !v.is_empty() {
                            cfg.azure_region = v.to_ascii_lowercase();
                        }
                    }
                    "mic_device" => {
                        if !v.is_empty() {
                            cfg.mic_device = v.to_string();
                        }
                    }
                    "speech_lang" => {
                        if matches!(v, "auto" | "ml" | "en") {
                            cfg.speech_lang = v.to_string();
                        }
                    }
                    "hydration_mins" => {
                        if let Ok(m) = v.parse::<u32>() {
                            cfg.hydration_mins = m;
                        }
                    }
                    "break_mins" => {
                        if let Ok(m) = v.parse::<u32>() {
                            cfg.break_mins = m;
                        }
                    }
                    "cloud_checkins" => cfg.cloud_checkins = matches!(v, "1" | "true" | "yes"),
                    "auto_life" => {
                        cfg.auto_life = matches!(v, "1" | "true" | "yes");
                    }
                    "project_dir" => {
                        cfg.project_dir = v.to_string();
                    }
                    "perm_read" => {
                        cfg.perm_read = matches!(v, "1" | "true" | "yes");
                    }
                    "perm_cmd" => {
                        cfg.perm_cmd = matches!(v, "1" | "true" | "yes");
                    }
                    _ => {}
                }
            }
        }
        cfg
    }

    pub fn save(&self) {
        let Some(p) = Self::path() else { return };
        if let Some(parent) = p.parent() {
            let _ = fs::create_dir_all(parent);
        }
        let data = format!(
            "# Laila companion preferences (no secrets stored here)\nvoice_enabled={}\npersonality={}\nscale_factor={:.2}\ngroq_model={}\nazure_region={}\nmic_device={}\nspeech_lang={}\nhydration_mins={}\nbreak_mins={}\nauto_life={}\ncloud_checkins={}\nproject_dir={}\nperm_read={}\nperm_cmd={}\n",
            self.voice_enabled,
            self.personality.as_str(),
            self.scale_factor,
            self.groq_model,
            self.azure_region,
            self.mic_device,
            self.speech_lang,
            self.hydration_mins,
            self.break_mins,
            self.auto_life,
            self.cloud_checkins,
            self.project_dir,
            self.perm_read,
            self.perm_cmd,
        );
        crate::memory::atomic_write(&p, &data);
    }
}
