use crate::canvas::{Canvas, Color};

/// Companion behavioral states.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum CompanionState {
    Idle,
    Walking,
    Talking,
    Thinking,
    Reacting,
    Sleeping,
    Stretching,
    Exercising,
    Singing,
    Peeking,
}

/// Customizable color palette so future character packs can swap themes easily.
#[derive(Clone, Copy)]
pub struct Palette {
    pub outline: Color,
    pub body: Color,
    pub body_shade: Color,
    pub accent: Color,
    pub face: Color,
    pub cheek: Color,
    pub eye: Color,
    pub shine: Color,
    pub scarf: Color,
}

impl Default for Palette {
    fn default() -> Self {
        Self {
            outline: Color::rgb(42, 46, 62),
            body: Color::rgb(245, 243, 250),
            body_shade: Color::rgb(218, 212, 232),
            accent: Color::rgb(126, 118, 214),
            face: Color::rgb(255, 252, 250),
            cheek: Color::rgba(244, 152, 168, 175),
            eye: Color::rgb(40, 44, 64),
            shine: Color::rgb(255, 255, 255),
            scarf: Color::rgb(96, 182, 196),
        }
    }
}

/// Draws Laila centered horizontally around `cx` with feet resting on `foot_y`.
/// `scale` is DPI-adjusted scale factor (1.0 at 96 DPI, 1.25 at 120% / 120 DPI).
pub fn draw_laila(
    canvas: &mut Canvas,
    cx: f32,
    foot_y: f32,
    scale: f32,
    state: CompanionState,
    t: f32,
    blink: bool,
    pal: &Palette,
) {
    let s = scale;

    // Motion parameters derived strictly from state & elapsed time `t`.
    let (bob, tilt_x, leg_phase, wave_arm, mouth_open) = match state {
        CompanionState::Idle => (0.0, 0.0, 0.0, false, 0.0),
        CompanionState::Walking => (
            (t * 10.0).sin().abs() * -4.0 * s,
            (t * 5.0).sin() * 1.4 * s,
            (t * 10.0).sin(),
            false,
            0.0,
        ),
        CompanionState::Talking => (
            (t * 7.0).sin().abs() * -2.2 * s,
            0.0,
            0.0,
            true,
            ((t * 12.0).sin() * 0.5 + 0.5),
        ),
        CompanionState::Thinking => (
            (t * 2.5).sin() * -1.2 * s,
            -1.2 * s,
            0.0,
            false,
            0.15,
        ),
        CompanionState::Reacting => (
            (t * 12.0).sin().abs() * -6.5 * s,
            (t * 8.0).sin() * 1.6 * s,
            0.0,
            true,
            0.9,
        ),
        CompanionState::Sleeping => (
            (t * 1.4).sin() * 0.9 * s,
            2.0 * s,
            0.0,
            false,
            0.0,
        ),
        CompanionState::Stretching => (
            ((t * 2.4).sin() * 0.5 + 0.5) * -5.2 * s,
            (t * 1.2).sin() * 2.4 * s,
            0.0,
            true,
            0.25,
        ),
        CompanionState::Exercising => (
            (t * 9.5).sin().abs() * -8.5 * s,
            (t * 4.7).sin() * 2.8 * s,
            (t * 9.5).sin() * 0.9,
            true,
            0.55,
        ),
        CompanionState::Singing => (
            (t * 4.5).sin().abs() * -3.5 * s,
            (t * 2.25).sin() * 3.0 * s,
            0.0,
            true,
            (t * 7.0).sin() * 0.4 + 0.5,
        ),
        CompanionState::Peeking => (
            ((t * 3.2).sin() * 0.5 + 0.5) * -3.0 * s,
            (t * 1.8).sin() * 3.5 * s,
            0.0,
            true,
            0.35,
        ),
    };

    // Ground shadow
    canvas.fill_ellipse(cx, foot_y - 2.0 * s, 21.0 * s, 4.2 * s, Color::rgba(20, 22, 34, 52));

    let body_cx = cx + tilt_x;
    let body_cy = foot_y - 26.0 * s + bob;

    // Feet / little boots
    let l_step = leg_phase * 5.0 * s;
    let r_step = -leg_phase * 5.0 * s;
    let foot_base_y = foot_y - 6.0 * s + (bob * 0.35);
    canvas.fill_ellipse(body_cx - 9.0 * s + l_step, foot_base_y, 6.8 * s, 4.8 * s, pal.outline);
    canvas.fill_ellipse(body_cx + 9.0 * s + r_step, foot_base_y, 6.8 * s, 4.8 * s, pal.outline);
    canvas.fill_ellipse(body_cx - 9.0 * s + l_step, foot_base_y - 0.8 * s, 5.0 * s, 3.2 * s, pal.accent);
    canvas.fill_ellipse(body_cx + 9.0 * s + r_step, foot_base_y - 0.8 * s, 5.0 * s, 3.2 * s, pal.accent);

    // Rounded cloak / torso outline & fill
    canvas.fill_ellipse(body_cx, body_cy + 10.0 * s, 20.5 * s, 16.5 * s, pal.outline);
    canvas.fill_ellipse(body_cx, body_cy + 10.0 * s, 18.2 * s, 14.3 * s, pal.body);
    canvas.fill_ellipse(body_cx + 2.5 * s, body_cy + 13.0 * s, 15.0 * s, 10.5 * s, pal.body_shade);

    // Scarf / collar accent
    canvas.fill_rounded_rect(body_cx - 15.5 * s, body_cy - 1.5 * s, 31.0 * s, 7.5 * s, 3.8 * s, pal.outline);
    canvas.fill_rounded_rect(body_cx - 13.8 * s, body_cy - 0.1 * s, 27.6 * s, 4.9 * s, 2.6 * s, pal.scarf);
    // Tiny scarf tail
    let tail_sway = (t * 4.0).sin() * 2.0 * s;
    canvas.draw_capsule(
        body_cx + 9.0 * s,
        body_cy + 3.0 * s,
        body_cx + 15.0 * s + tail_sway,
        body_cy + 12.0 * s,
        3.1 * s,
        pal.outline,
    );
    canvas.draw_capsule(
        body_cx + 9.0 * s,
        body_cy + 3.0 * s,
        body_cx + 15.0 * s + tail_sway,
        body_cy + 12.0 * s,
        1.9 * s,
        pal.scarf,
    );

    // Left arm (raises high during Stretching / Exercising!)
    let (lx, ly) = if matches!(state, CompanionState::Stretching | CompanionState::Exercising) {
        let lift = if state == CompanionState::Stretching {
            -12.0 * s + (t * 2.4).sin() * 3.0 * s
        } else {
            -11.0 * s + (t * 9.5).sin() * 10.0 * s
        };
        (body_cx - 24.0 * s, body_cy + lift)
    } else if state == CompanionState::Walking {
        (body_cx - 21.0 * s, body_cy + 12.0 * s - leg_phase * 4.5 * s)
    } else {
        (body_cx - 21.0 * s, body_cy + 13.0 * s)
    };
    canvas.draw_capsule(body_cx - 15.0 * s, body_cy + 4.0 * s, lx, ly, 4.6 * s, pal.outline);
    canvas.draw_capsule(body_cx - 15.0 * s, body_cy + 4.0 * s, lx, ly, 2.9 * s, pal.body);

    // Right arm (waves during Talking / Reacting / Stretching / Exercising / Singing)
    let (rx, ry) = if state == CompanionState::Stretching {
        (body_cx + 24.0 * s, body_cy - 12.0 * s + (t * 2.4).sin() * 3.0 * s)
    } else if state == CompanionState::Exercising {
        (body_cx + 24.0 * s, body_cy - 11.0 * s - (t * 9.5).sin() * 10.0 * s)
    } else if wave_arm {
        let wave = (t * 11.0).sin() * 4.5 * s;
        (body_cx + 24.5 * s + wave, body_cy - 7.5 * s)
    } else {
        let dy = if state == CompanionState::Walking {
            body_cy + 12.0 * s + leg_phase * 4.5 * s
        } else {
            body_cy + 13.0 * s
        };
        (body_cx + 21.0 * s, dy)
    };
    canvas.draw_capsule(body_cx + 15.0 * s, body_cy + 4.0 * s, rx, ry, 4.6 * s, pal.outline);
    canvas.draw_capsule(body_cx + 15.0 * s, body_cy + 4.0 * s, rx, ry, 2.9 * s, pal.body);

    // Head
    let head_cy = body_cy - 18.0 * s;
    // Cute cat-like / companion ears
    canvas.fill_triangle(
        body_cx - 20.0 * s, head_cy - 8.0 * s,
        body_cx - 14.0 * s, head_cy - 28.0 * s,
        body_cx - 4.0 * s, head_cy - 16.0 * s,
        pal.outline,
    );
    canvas.fill_triangle(
        body_cx - 17.5 * s, head_cy - 9.5 * s,
        body_cx - 13.8 * s, head_cy - 24.0 * s,
        body_cx - 6.5 * s, head_cy - 15.5 * s,
        pal.accent,
    );

    canvas.fill_triangle(
        body_cx + 20.0 * s, head_cy - 8.0 * s,
        body_cx + 14.0 * s, head_cy - 28.0 * s,
        body_cx + 4.0 * s, head_cy - 16.0 * s,
        pal.outline,
    );
    canvas.fill_triangle(
        body_cx + 17.5 * s, head_cy - 9.5 * s,
        body_cx + 13.8 * s, head_cy - 24.0 * s,
        body_cx + 6.5 * s, head_cy - 15.5 * s,
        pal.accent,
    );

    // Head sphere
    canvas.fill_ellipse(body_cx, head_cy, 23.0 * s, 19.5 * s, pal.outline);
    canvas.fill_ellipse(body_cx, head_cy, 20.7 * s, 17.3 * s, pal.face);

    // Soft forehead hair / tuft
    canvas.fill_ellipse(body_cx, head_cy - 13.5 * s, 16.5 * s, 6.2 * s, pal.accent);
    canvas.fill_circle(body_cx - 8.0 * s, head_cy - 11.0 * s, 5.2 * s, pal.accent);
    canvas.fill_circle(body_cx + 8.0 * s, head_cy - 11.0 * s, 5.2 * s, pal.accent);

    // Cheeks
    let cheek_y = head_cy + 4.5 * s;
    canvas.fill_ellipse(body_cx - 11.8 * s, cheek_y, 3.8 * s, 2.3 * s, pal.cheek);
    canvas.fill_ellipse(body_cx + 11.8 * s, cheek_y, 3.8 * s, 2.3 * s, pal.cheek);

    // Eyes
    let eye_y = head_cy - 0.5 * s;
    let eye_dx = 8.2 * s;
    if state == CompanionState::Sleeping || blink {
        // Gentle closed curved eyes
        canvas.draw_capsule(body_cx - eye_dx - 3.0 * s, eye_y, body_cx - eye_dx + 3.0 * s, eye_y + 1.0 * s, 1.3 * s, pal.eye);
        canvas.draw_capsule(body_cx + eye_dx - 3.0 * s, eye_y + 1.0 * s, body_cx + eye_dx + 3.0 * s, eye_y, 1.3 * s, pal.eye);
    } else if state == CompanionState::Reacting {
        // Bright happy eyes
        canvas.draw_capsule(body_cx - eye_dx - 3.2 * s, eye_y + 1.5 * s, body_cx - eye_dx, eye_y - 2.0 * s, 1.4 * s, pal.eye);
        canvas.draw_capsule(body_cx - eye_dx, eye_y - 2.0 * s, body_cx - eye_dx + 3.2 * s, eye_y + 1.5 * s, 1.4 * s, pal.eye);
        canvas.draw_capsule(body_cx + eye_dx - 3.2 * s, eye_y + 1.5 * s, body_cx + eye_dx, eye_y - 2.0 * s, 1.4 * s, pal.eye);
        canvas.draw_capsule(body_cx + eye_dx, eye_y - 2.0 * s, body_cx + eye_dx + 3.2 * s, eye_y + 1.5 * s, 1.4 * s, pal.eye);
    } else {
        let look_x = if state == CompanionState::Thinking { 1.8 * s } else { 0.0 };
        let look_y = if state == CompanionState::Thinking { -1.6 * s } else { 0.0 };
        for side in [-1.0_f32, 1.0_f32] {
            let ex = body_cx + side * eye_dx + look_x;
            let ey = eye_y + look_y;
            canvas.fill_ellipse(ex, ey, 3.3 * s, 4.1 * s, pal.eye);
            canvas.fill_circle(ex - 1.0 * s, ey - 1.4 * s, 1.2 * s, pal.shine);
        }
    }

    // Mouth
    let my = head_cy + 7.2 * s;
    if mouth_open > 0.25 {
        canvas.fill_ellipse(body_cx, my + 0.5 * s, 3.4 * s, (1.5 + mouth_open * 2.5) * s, pal.eye);
    } else if state == CompanionState::Thinking {
        canvas.draw_capsule(body_cx - 2.6 * s, my + 0.5 * s, body_cx + 2.6 * s, my - 0.5 * s, 1.05 * s, pal.eye);
    } else {
        // Subtle smile
        canvas.draw_capsule(body_cx - 3.2 * s, my - 0.4 * s, body_cx, my + 1.6 * s, 1.05 * s, pal.eye);
        canvas.draw_capsule(body_cx, my + 1.6 * s, body_cx + 3.2 * s, my - 0.4 * s, 1.05 * s, pal.eye);
    }

    // Floating status badge for Thinking / Sleeping
    if state == CompanionState::Thinking {
        let base_x = body_cx + 22.0 * s;
        let base_y = head_cy - 18.0 * s;
        for i in 0..3 {
            let phase = ((t * 3.5 + i as f32 * 0.8).sin() * 0.5 + 0.5).clamp(0.25, 1.0);
            let r = (2.2 + i as f32 * 1.1) * s;
            canvas.fill_circle(
                base_x + i as f32 * 6.5 * s,
                base_y - i as f32 * 5.0 * s,
                r,
                Color::rgba(126, 118, 214, (phase * 230.0) as u8),
            );
        }
    } else if state == CompanionState::Sleeping {
        let lift = (t * 1.5).sin() * 3.0 * s;
        let zx = body_cx + 20.0 * s;
        let zy = head_cy - 20.0 * s - lift;
        let zc = Color::rgba(126, 118, 214, 210);
        canvas.draw_capsule(zx, zy, zx + 7.0 * s, zy, 1.1 * s, zc);
        canvas.draw_capsule(zx + 7.0 * s, zy, zx, zy + 7.0 * s, 1.1 * s, zc);
        canvas.draw_capsule(zx, zy + 7.0 * s, zx + 7.0 * s, zy + 7.0 * s, 1.1 * s, zc);
    } else if state == CompanionState::Peeking {
        // Playful curious "?!" accent spark beside her head while peeking in!
        let spark = Color::rgba(232, 168, 72, 235);
        let sx = body_cx + 22.0 * s;
        let sy = head_cy - 18.0 * s + (t * 4.0).sin() * 2.0 * s;
        canvas.draw_capsule(sx, sy, sx + 2.0 * s, sy - 9.0 * s, 1.3 * s, spark);
        canvas.fill_circle(sx - 0.5 * s, sy + 4.0 * s, 1.5 * s, spark);
    } else if state == CompanionState::Singing {
        // Floating musical notes while humming/singing!
        let note_col = Color::rgba(126, 118, 214, 235);
        for i in 0..2 {
            let phase = (t * 1.6 + i as f32 * 0.5).fract();
            let nx = body_cx + (20.0 + i as f32 * 10.0) * s + (t * 3.0 + i as f32).sin() * 3.5 * s;
            let ny = head_cy - 10.0 * s - phase * 22.0 * s;
            canvas.fill_circle(nx, ny, 2.7 * s, note_col);
            canvas.draw_capsule(nx + 2.2 * s, ny, nx + 2.2 * s, ny - 8.5 * s, 0.9 * s, note_col);
            canvas.draw_capsule(nx + 2.2 * s, ny - 8.5 * s, nx + 6.5 * s, ny - 6.0 * s, 0.9 * s, note_col);
        }
    }
}

/// Visual state of the floating mic button right beside Laila.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum MicVisual {
    Idle,
    Recording,
    Busy,
}

/// Draws a compact circular floating mic button centered at `(cx, cy)` with radius `r`.
pub fn draw_mic_button(canvas: &mut Canvas, cx: f32, cy: f32, r: f32, state: MicVisual, t: f32, level: f32) {
    let s = r / 15.0;

    // Live audio-reactive pulse ring while recording
    if state == MicVisual::Recording {
        let base_pulse = ((t * 4.5).sin() * 0.5 + 0.5) * 2.8 * s;
        let audio_boost = level.clamp(0.0, 1.0) * 10.5 * s;
        canvas.fill_circle(cx, cy, r + base_pulse + audio_boost, Color::rgba(232, 92, 102, 78));
    }

    // Soft drop shadow
    canvas.fill_circle(cx, cy + 1.8 * s, r + 0.5 * s, Color::rgba(20, 22, 34, 55));

    let bg = match state {
        MicVisual::Idle => Color::rgba(126, 118, 214, 240),
        MicVisual::Recording => Color::rgba(228, 82, 92, 248),
        MicVisual::Busy => Color::rgba(92, 176, 192, 244),
    };
    let ring = Color::rgba(255, 255, 255, 230);
    canvas.fill_circle(cx, cy, r, ring);
    canvas.fill_circle(cx, cy, r - 1.6 * s, bg);

    // Simple crisp white microphone glyph
    let fg = Color::rgb(255, 255, 255);
    if state == MicVisual::Recording {
        // Solid stop square while recording so user knows one click stops
        canvas.fill_rounded_rect(cx - 4.6 * s, cy - 4.6 * s, 9.2 * s, 9.2 * s, 2.0 * s, fg);
    } else if state == MicVisual::Busy {
        // Three pulsing dots while Whisper/AI is working
        for i in -1..=1 {
            let phase = ((t * 6.0 + i as f32 * 0.9).sin() * 0.5 + 0.5).clamp(0.35, 1.0);
            canvas.fill_circle(
                cx + i as f32 * 4.4 * s,
                cy,
                1.7 * s,
                Color::rgba(255, 255, 255, (phase * 255.0) as u8),
            );
        }
    } else {
        // Mic capsule
        canvas.fill_rounded_rect(cx - 2.6 * s, cy - 6.6 * s, 5.2 * s, 8.2 * s, 2.6 * s, fg);
        // U-cradle
        canvas.draw_capsule(cx - 4.8 * s, cy - 0.5 * s, cx - 4.8 * s, cy + 1.6 * s, 0.95 * s, fg);
        canvas.draw_capsule(cx + 4.8 * s, cy - 0.5 * s, cx + 4.8 * s, cy + 1.6 * s, 0.95 * s, fg);
        canvas.draw_capsule(cx - 4.8 * s, cy + 1.6 * s, cx, cy + 3.8 * s, 0.95 * s, fg);
        canvas.draw_capsule(cx + 4.8 * s, cy + 1.6 * s, cx, cy + 3.8 * s, 0.95 * s, fg);
        // Stem + base
        canvas.draw_capsule(cx, cy + 3.8 * s, cx, cy + 6.8 * s, 0.95 * s, fg);
        canvas.draw_capsule(cx - 3.2 * s, cy + 6.8 * s, cx + 3.2 * s, cy + 6.8 * s, 0.95 * s, fg);
    }
}
