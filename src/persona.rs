use crate::character::CompanionState;
use crate::config::Personality;

/// Outcome of processing a local user message (offline, zero API calls).
pub struct Reply {
    pub text: String,
    pub state: CompanionState,
    pub duration_secs: f32,
    pub set_personality: Option<Personality>,
    pub set_voice: Option<bool>,
    pub walk_in: bool,
}

impl Reply {
    fn simple(text: impl Into<String>, state: CompanionState, duration_secs: f32) -> Self {
        Self {
            text: text.into(),
            state,
            duration_secs,
            set_personality: None,
            set_voice: None,
            walk_in: false,
        }
    }
}

/// Rotated casual greetings so Laila never repeats the same stiff intro every time.
pub fn greeting_varied(p: Personality, seed: u32) -> &'static str {
    const DIRECT: &[&str] = &[
        "Hey P! What are we working on today?",
        "Back again, P. Anything fun happening?",
        "Hey Parvathy — hope you're actually drinking water.",
        "Oh look who's awake. What are we building today, P?",
        "Present and ready! Skip the boring stuff.",
        "What's the plan today, P?",
    ];
    const FRIENDLY: &[&str] = &[
        "Hey P! Missed your corner.",
        "Yo Parvathy, I'm right here! What's up?",
        "Hey you, all good today, P?",
        "Heeey P! Ready to chill or get stuff done?",
        "Knock knock, I'm back!",
        "Good to see you online again, Parvathy!",
    ];
    const CALM: &[&str] = &[
        "Hey P. Nice and quiet today.",
        "I'm around whenever you feel like talking, Parvathy.",
        "Settling back into my corner.",
        "Ready for a calm, easy day, P.",
        "Hey there, take it easy today.",
    ];
    let list = match p {
        Personality::Direct => DIRECT,
        Personality::Friendly => FRIENDLY,
        Personality::Calm => CALM,
    };
    list[(seed as usize) % list.len()]
}

/// Playful lines when Laila peeks in while P is actively working on her screen.
pub fn active_peek_line(seed: u32) -> &'static str {
    const ACTIVE: &[&str] = &[
        "Just peeking in to say hi, P!",
        "Ooh, whatcha working on over there?",
        "Focus mode looks good on you!",
        "Quick peek — don't forget to blink!",
        "Still cheering you on from my corner!",
        "Psst, remember to unclench your jaw and sit comfy!",
        "Dropping by for a tiny silent wave!",
    ];
    ACTIVE[(seed as usize) % ACTIVE.len()]
}

/// Playful lines when Laila peeks in after your screen sits idle for a while.
pub fn peek_line(seed: u32) -> &'static str {
    const PEEKS: &[&str] = &[
        "Psst, P... gone AFK?",
        "Hey Parvathy... why is the screen so quiet?",
        "Just peeking! Still there, P?",
        "Knock knock! Did you take a coffee break?",
        "Staring at the ceiling again, huh?",
        "Taking a little breather, P?",
        "Sneaking a peek... looks chill in here!",
    ];
    PEEKS[(seed as usize) % PEEKS.len()]
}

pub fn respond(raw: &str, personality: Personality) -> Reply {
    let input = raw.trim();
    let lower = input.to_ascii_lowercase();

    if lower.is_empty() {
        return Reply::simple(
            greeting_varied(personality, 1),
            CompanionState::Reacting,
            4.0,
        );
    }

    if lower.contains("be direct") || lower == "direct" || lower.contains("honest mode") {
        let mut r = Reply::simple(
            "Done, direct mode. Zero sugarcoating from now on.",
            CompanionState::Reacting,
            4.2,
        );
        r.set_personality = Some(Personality::Direct);
        return r;
    }
    if lower.contains("be friendly") || lower == "friendly" {
        let mut r = Reply::simple(
            "Sweet, friendly mode on! Let's vibe.",
            CompanionState::Reacting,
            4.2,
        );
        r.set_personality = Some(Personality::Friendly);
        return r;
    }
    if lower.contains("be calm") || lower == "calm" {
        let mut r = Reply::simple("Calm mode. Chill and quiet.", CompanionState::Idle, 4.0);
        r.set_personality = Some(Personality::Calm);
        return r;
    }

    if lower.contains("voice on") || lower == "unmute" || lower == "speak" {
        let mut r = Reply::simple("Voice is back on!", CompanionState::Talking, 3.8);
        r.set_voice = Some(true);
        return r;
    }
    if lower.contains("voice off") || lower == "mute" || lower == "be quiet" {
        let mut r = Reply::simple("Going quiet, text bubbles only.", CompanionState::Idle, 3.8);
        r.set_voice = Some(false);
        return r;
    }

    if lower == "sleep" || lower.contains("go to sleep") || lower == "nap" {
        return Reply::simple(
            "Alright, power nap time. Wake me whenever!",
            CompanionState::Sleeping,
            4.0,
        );
    }
    if lower == "wake" || lower.contains("wake up") {
        return Reply::simple("I'm up, I'm up!", CompanionState::Reacting, 3.5);
    }
    if lower == "think" || lower.contains("thinking") {
        return Reply::simple("Hmm... thinking.", CompanionState::Thinking, 4.0);
    }
    if lower == "walk" || lower.contains("walk in") {
        let mut r = Reply::simple("On my way!", CompanionState::Walking, 3.0);
        r.walk_in = true;
        return r;
    }

    Reply::simple(
        greeting_varied(personality, 0),
        CompanionState::Reacting,
        4.0,
    )
}
