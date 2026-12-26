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
            // Soft plum-indigo outline (modern vinyl-toy feel instead of harsh flat black)
            outline: Color::rgb(52, 46, 78),
            body: Color::rgb(138, 124, 224),       // cozy lavender hoodie-cloak
            body_shade: Color::rgb(96, 82, 182),   // deep violet shadow
            accent: Color::rgb(122, 102, 218),     // soft violet hair
            face: Color::rgb(255, 246, 238),       // warm ivory skin
            cheek: Color::rgba(250, 148, 168, 165),
            eye: Color::rgb(38, 36, 68),
            shine: Color::rgb(255, 255, 255),
            scarf: Color::rgb(78, 194, 208),       // bright teal scarf
        }
    }
}

/// Draws Laila centered horizontally around `cx` with feet resting on `foot_y`.
/// `scale` is DPI-adjusted scale factor (1.0 at 96 DPI, 1.25 at 120% / 120 DPI).
/// `facing` is `-1.0` (looking/walking left) or `+1.0` (looking/walking right).
/// `eye_look` is a normalized `(dx, dy)` offset in `[-1.0, 1.0]` for subtle cursor tracking.
pub fn draw_laila(
    canvas: &mut Canvas,
    cx: f32,
    foot_y: f32,
    scale: f32,
    state: CompanionState,
    t: f32,
    blink: bool,
    facing: f32,
    eye_look: (f32, f32),
    pal: &Palette,
) {
    let s = scale;
    let dir = if facing < 0.0 { -1.0_f32 } else { 1.0_f32 };
    let accent_hi = Color::rgb(164, 152, 242);
    let scarf_lo = Color::rgb(56, 148, 166);
    let scarf_hi = Color::rgb(138, 218, 228);
    let ear_inner = Color::rgba(246, 164, 184, 215);
    let mouth_inner = Color::rgb(228, 118, 134);

    // Subtle organic breathing curve shared across states.
    let breath = (t * 2.2).sin();

    // Motion parameters derived strictly from state & elapsed time `t`.
    let (bob, tilt_x, squash, leg_phase, wave_arm, mouth_open, ear_perk) = match state {
        CompanionState::Idle => (
            breath * -0.7 * s,
            0.0,
            breath * 0.015,
            0.0,
            false,
            0.0,
            (t * 1.1).sin() * 0.8 * s,
        ),
        CompanionState::Walking => {
            let step = (t * 11.0).sin();
            (
                step.abs() * -5.4 * s,
                dir * 2.2 * s + (t * 5.5).sin() * 1.1 * s,
                (step.abs() - 0.5) * 0.11,
                step * dir,
                false,
                0.0,
                step.abs() * 2.2 * s,
            )
        }
        CompanionState::Talking => {
            let talk = (t * 11.5).sin() * 0.5 + 0.5;
            let bob_t = (t * 7.0).sin().abs();
            (
                bob_t * -2.4 * s,
                (t * 3.5).sin() * 0.7 * s,
                (talk - 0.5) * 0.04,
                0.0,
                true,
                talk * 0.85 + 0.15 * ((t * 19.0).sin() * 0.5 + 0.5),
                talk * 1.2 * s,
            )
        }
        CompanionState::Thinking => (
            (t * 2.4).sin() * -1.4 * s,
            -1.4 * s,
            breath * 0.02,
            0.0,
            false,
            0.12,
            -1.2 * s,
        ),
        CompanionState::Reacting => {
            let hop = (t * 12.0).sin().abs();
            (
                hop * -7.4 * s,
                (t * 7.5).sin() * 1.8 * s,
                (hop - 0.45) * 0.12,
                0.0,
                true,
                0.92,
                2.5 * s,
            )
        }
        CompanionState::Sleeping => (
            (t * 1.3).sin() * 1.0 * s,
            2.2 * s,
            (t * 1.3).sin() * 0.035,
            0.0,
            false,
            0.0,
            -2.0 * s,
        ),
        CompanionState::Stretching => {
            let stretch = (t * 2.4).sin() * 0.5 + 0.5;
            (
                stretch * -5.8 * s,
                (t * 1.2).sin() * 2.6 * s,
                stretch * 0.09,
                0.0,
                true,
                0.28,
                stretch * 2.0 * s,
            )
        }
        CompanionState::Exercising => {
            let bounce = (t * 9.8).sin();
            (
                bounce.abs() * -9.2 * s,
                (t * 4.9).sin() * 2.8 * s,
                (bounce.abs() - 0.5) * 0.14,
                bounce * 0.95,
                true,
                0.55,
                bounce.abs() * 2.2 * s,
            )
        }
        CompanionState::Singing => (
            (t * 4.6).sin().abs() * -4.0 * s,
            (t * 2.3).sin() * 3.4 * s,
            (t * 4.6).sin() * 0.04,
            0.0,
            true,
            (t * 7.2).sin() * 0.38 + 0.55,
            (t * 4.6).sin() * 1.6 * s,
        ),
        CompanionState::Peeking => (
            ((t * 3.2).sin() * 0.5 + 0.5) * -3.4 * s,
            (t * 1.9).sin() * 4.0 * s,
            0.02,
            0.0,
            true,
            0.38,
            2.2 * s,
        ),
    };

    // Ground shadow shrinks smoothly as Laila hops higher.
    let lift_ratio = ((-bob) / (10.0 * s)).clamp(0.0, 0.45);
    let shadow_rx = (22.0 - lift_ratio * 10.0) * s;
    let shadow_alpha = ((56.0 - lift_ratio * 48.0).max(18.0)) as u8;
    canvas.fill_ellipse(cx, foot_y - 2.0 * s, shadow_rx, 4.4 * s, Color::rgba(20, 22, 36, shadow_alpha));

    let body_cx = cx + tilt_x;
    let body_cy = foot_y - 25.0 * s + bob;
    // Sleeker, cuter chibi hoodie-cloak silhouette (not a wide flat snowman!)
    let body_rx = 14.8 * s * (1.0 - squash * 0.50);
    let body_ry = 13.6 * s * (1.0 + squash * 0.50);
    let skin_hi = Color::rgb(255, 253, 250);
    let skin_lo = Color::rgb(232, 214, 206);
    let cloak_hi = Color::rgb(184, 172, 248);
    let hair_hi = Color::rgb(182, 168, 250);
    let hair_lo = Color::rgb(78, 62, 158);

    // Feet / little 3D boots with crisp highlight
    let l_step = leg_phase * 5.0 * s;
    let r_step = -leg_phase * 5.0 * s;
    let foot_base_y = foot_y - 5.5 * s + (bob * 0.3);
    for (fx, fy) in [
        (body_cx - 7.6 * s + l_step, foot_base_y - l_step.max(0.0) * 0.2),
        (body_cx + 7.6 * s + r_step, foot_base_y - r_step.max(0.0) * 0.2),
    ] {
        canvas.fill_ellipse(fx, fy, 6.2 * s, 4.4 * s, pal.outline);
        canvas.fill_ellipse_3d(fx, fy - 0.5 * s, 4.8 * s, 3.1 * s, Color::rgb(68, 62, 102), Color::rgb(122, 114, 168), Color::rgb(42, 38, 66));
    }

    // 3D sculpted lavender hoodie-cloak body (soft gradient + cozy white trim!)
    canvas.fill_ellipse(body_cx, body_cy + 10.2 * s, body_rx + 2.0 * s, body_ry + 2.0 * s, pal.outline);
    canvas.fill_ellipse_3d(body_cx, body_cy + 10.2 * s, body_rx, body_ry, pal.body, cloak_hi, pal.body_shade);
    // Cozy cream front trim + cute tiny golden pendant
    canvas.fill_ellipse(body_cx, body_cy + 17.5 * s, body_rx * 0.72, 2.8 * s, Color::rgba(255, 250, 245, 200));
    canvas.draw_capsule(body_cx, body_cy + 4.5 * s, body_cx, body_cy + 16.5 * s, 0.9 * s, Color::rgba(255, 250, 255, 130));
    canvas.fill_circle(body_cx, body_cy + 8.5 * s, 2.1 * s, Color::rgb(252, 212, 128));
    canvas.fill_circle(body_cx - 0.6 * s, body_cy + 7.9 * s, 0.75 * s, pal.shine);
    // Soft ambient occlusion shadow under scarf/head
    canvas.fill_ellipse(body_cx, body_cy + 1.8 * s, 12.2 * s, 3.6 * s, Color::rgba(46, 36, 86, 55));

    // Scarf / collar with layered shade & fluttering tail trailing opposite facing direction
    let trail = -dir;
    let walk_boost = if state == CompanionState::Walking { 5.5 * s } else { 0.0 };
    let tail_sway = (t * 4.2).sin() * 2.4 * s + trail * walk_boost;
    let tail_sway2 = (t * 4.2 - 0.7).sin() * 3.2 * s + trail * (walk_boost * 1.35);
    canvas.draw_capsule(
        body_cx + trail * -9.5 * s,
        body_cy + 3.0 * s,
        body_cx + trail * -15.5 * s + tail_sway,
        body_cy + 11.4 * s,
        3.5 * s,
        pal.outline,
    );
    canvas.draw_capsule(
        body_cx + trail * -15.5 * s + tail_sway,
        body_cy + 11.4 * s,
        body_cx + trail * -17.8 * s + tail_sway2,
        body_cy + 15.6 * s,
        2.9 * s,
        pal.outline,
    );
    canvas.draw_capsule(
        body_cx + trail * -9.5 * s,
        body_cy + 3.0 * s,
        body_cx + trail * -15.5 * s + tail_sway,
        body_cy + 11.4 * s,
        2.2 * s,
        pal.scarf,
    );
    canvas.draw_capsule(
        body_cx + trail * -15.5 * s + tail_sway,
        body_cy + 11.4 * s,
        body_cx + trail * -17.8 * s + tail_sway2,
        body_cy + 15.6 * s,
        1.7 * s,
        scarf_lo,
    );

    canvas.fill_rounded_rect(body_cx - 16.0 * s, body_cy - 1.8 * s, 32.0 * s, 8.0 * s, 4.0 * s, pal.outline);
    canvas.fill_rounded_rect(body_cx - 14.2 * s, body_cy - 0.3 * s, 28.4 * s, 5.1 * s, 2.7 * s, pal.scarf);
    canvas.fill_rounded_rect(body_cx - 11.5 * s, body_cy + 0.3 * s, 16.0 * s, 1.8 * s, 0.9 * s, scarf_hi);
    // Tiny knot
    canvas.fill_circle(body_cx + 8.6 * s, body_cy + 2.4 * s, 3.0 * s, pal.outline);
    canvas.fill_circle(body_cx + 8.6 * s, body_cy + 2.4 * s, 1.9 * s, scarf_hi);

    // Left arm
    let (lx, ly) = if matches!(state, CompanionState::Stretching | CompanionState::Exercising) {
        let lift = if state == CompanionState::Stretching {
            -12.5 * s + (t * 2.4).sin() * 3.0 * s
        } else {
            -11.5 * s + (t * 9.8).sin() * 10.5 * s
        };
        (body_cx - 24.5 * s, body_cy + lift)
    } else if state == CompanionState::Walking {
        (body_cx - 21.5 * s, body_cy + 12.0 * s - leg_phase * 4.8 * s)
    } else {
        (body_cx - 21.0 * s, body_cy + 12.8 * s + breath * 0.6 * s)
    };
    // Sleeves + cute little rounded paws
    canvas.draw_capsule(body_cx - 12.2 * s, body_cy + 4.2 * s, lx, ly, 4.3 * s, pal.outline);
    canvas.draw_capsule(body_cx - 12.2 * s, body_cy + 4.2 * s, lx, ly, 2.8 * s, pal.body);
    canvas.fill_circle(lx, ly, 2.3 * s, pal.face);

    // Right arm
    let (rx, ry) = if state == CompanionState::Stretching {
        (body_cx + 23.0 * s, body_cy - 12.5 * s + (t * 2.4).sin() * 3.0 * s)
    } else if state == CompanionState::Exercising {
        (body_cx + 23.0 * s, body_cy - 11.5 * s - (t * 9.8).sin() * 10.5 * s)
    } else if wave_arm {
        let wave = (t * 11.5).sin() * 4.8 * s;
        (body_cx + 23.0 * s + wave, body_cy - 7.8 * s)
    } else {
        let dy = if state == CompanionState::Walking {
            body_cy + 12.0 * s + leg_phase * 4.8 * s
        } else {
            body_cy + 12.4 * s + breath * 0.6 * s
        };
        (body_cx + 19.0 * s, dy)
    };
    canvas.draw_capsule(body_cx + 12.2 * s, body_cy + 4.2 * s, rx, ry, 4.3 * s, pal.outline);
    canvas.draw_capsule(body_cx + 12.2 * s, body_cy + 4.2 * s, rx, ry, 2.8 * s, pal.body);
    canvas.fill_circle(rx, ry, 2.3 * s, pal.face);

    // 3D Head & lush framing violet bob hair (eliminates the bald egg look!)
    let head_cy = body_cy - 18.8 * s;
    let head_rx = 20.6 * s * (1.0 - squash * 0.30);
    let head_ry = 17.6 * s * (1.0 + squash * 0.30);

    // Back hair volume (frames both sides of the face)
    canvas.fill_ellipse(body_cx, head_cy - 2.0 * s, head_rx + 4.4 * s, head_ry + 4.0 * s, pal.outline);
    canvas.fill_ellipse_3d(body_cx, head_cy - 2.0 * s, head_rx + 2.6 * s, head_ry + 2.2 * s, pal.accent, hair_hi, hair_lo);
    // Cute side hair curls
    for side in [-1.0_f32, 1.0_f32] {
        canvas.fill_ellipse(body_cx + side * (head_rx + 0.5 * s), head_cy + 7.5 * s, 5.8 * s, 8.2 * s, pal.outline);
        canvas.fill_ellipse_3d(body_cx + side * (head_rx + 0.5 * s), head_cy + 7.5 * s, 4.3 * s, 6.8 * s, pal.accent, hair_hi, hair_lo);
    }

    // Layered cat-companion ears with pink inner highlight & perk motion
    canvas.fill_triangle(
        body_cx - 20.5 * s, head_cy - 7.5 * s,
        body_cx - 14.2 * s, head_cy - 28.5 * s - ear_perk,
        body_cx - 3.6 * s, head_cy - 16.0 * s,
        pal.outline,
    );
    canvas.fill_triangle(
        body_cx - 17.8 * s, head_cy - 9.2 * s,
        body_cx - 13.8 * s, head_cy - 24.2 * s - ear_perk,
        body_cx - 6.2 * s, head_cy - 15.2 * s,
        pal.accent,
    );
    canvas.fill_triangle(
        body_cx - 15.4 * s, head_cy - 10.6 * s,
        body_cx - 13.6 * s, head_cy - 20.0 * s - ear_perk * 0.85,
        body_cx - 9.2 * s, head_cy - 14.4 * s,
        ear_inner,
    );

    canvas.fill_triangle(
        body_cx + 20.5 * s, head_cy - 7.5 * s,
        body_cx + 14.2 * s, head_cy - 28.5 * s - ear_perk,
        body_cx + 3.6 * s, head_cy - 16.0 * s,
        pal.outline,
    );
    canvas.fill_triangle(
        body_cx + 17.8 * s, head_cy - 9.2 * s,
        body_cx + 13.8 * s, head_cy - 24.2 * s - ear_perk,
        body_cx + 6.2 * s, head_cy - 15.2 * s,
        pal.accent,
    );
    canvas.fill_triangle(
        body_cx + 15.4 * s, head_cy - 10.6 * s,
        body_cx + 13.6 * s, head_cy - 20.0 * s - ear_perk * 0.85,
        body_cx + 9.2 * s, head_cy - 14.4 * s,
        ear_inner,
    );

    // 3D sculpted face sphere (warm ivory with soft cheek shadow & specular forehead)
    canvas.fill_ellipse(body_cx, head_cy + 0.5 * s, head_rx + 1.4 * s, head_ry + 1.4 * s, pal.outline);
    canvas.fill_ellipse_3d(body_cx, head_cy + 0.5 * s, head_rx - 0.3 * s, head_ry - 0.3 * s, pal.face, skin_hi, skin_lo);

    // Layered 3D bangs sweeping across forehead
    canvas.fill_ellipse_3d(body_cx, head_cy - 13.0 * s, 18.0 * s, 7.0 * s, pal.accent, hair_hi, hair_lo);
    canvas.fill_ellipse_3d(body_cx - 9.0 * s, head_cy - 10.6 * s, 6.2 * s, 5.2 * s, pal.accent, hair_hi, hair_lo);
    canvas.fill_ellipse_3d(body_cx + 9.0 * s, head_cy - 10.6 * s, 6.2 * s, 5.2 * s, pal.accent, hair_hi, hair_lo);
    canvas.fill_ellipse_3d(body_cx - 0.8 * s, head_cy - 11.2 * s, 5.0 * s, 4.5 * s, pal.accent, hair_hi, hair_lo);
    // Soft glossy hair halo highlight
    canvas.draw_capsule(
        body_cx - 9.5 * s,
        head_cy - 14.5 * s,
        body_cx - 1.0 * s,
        head_cy - 15.8 * s,
        1.4 * s,
        Color::rgba(232, 224, 255, 220),
    );
    canvas.fill_circle(body_cx + 4.8 * s, head_cy - 14.8 * s, 1.3 * s, Color::rgba(232, 224, 255, 220));

    // Cute side hair clip / bow matching the teal scarf
    let bx = body_cx + 12.2 * s;
    let by = head_cy - 13.0 * s;
    canvas.fill_triangle(bx, by, bx - 4.8 * s, by - 3.2 * s, bx - 4.2 * s, by + 2.8 * s, pal.outline);
    canvas.fill_triangle(bx, by, bx + 4.8 * s, by - 2.6 * s, bx + 4.2 * s, by + 3.2 * s, pal.outline);
    canvas.fill_triangle(bx, by, bx - 3.8 * s, by - 2.3 * s, bx - 3.4 * s, by + 1.9 * s, scarf_hi);
    canvas.fill_triangle(bx, by, bx + 3.8 * s, by - 1.9 * s, bx + 3.4 * s, by + 2.3 * s, pal.scarf);
    canvas.fill_circle(bx, by, 1.8 * s, pal.outline);
    canvas.fill_circle(bx, by, 1.0 * s, pal.shine);

    // Rosy cheeks with tiny soft blush lines
    let cheek_y = head_cy + 4.6 * s;
    canvas.fill_ellipse(body_cx - 12.2 * s, cheek_y, 4.3 * s, 2.5 * s, pal.cheek);
    canvas.fill_ellipse(body_cx + 12.2 * s, cheek_y, 4.3 * s, 2.5 * s, pal.cheek);
    let blush_line = Color::rgba(232, 108, 132, 155);
    for side in [-1.0_f32, 1.0_f32] {
        let chx = body_cx + side * 12.2 * s;
        canvas.draw_capsule(chx - 1.4 * s, cheek_y + 0.8 * s, chx - 0.5 * s, cheek_y - 0.8 * s, 0.45 * s, blush_line);
        canvas.draw_capsule(chx + 0.6 * s, cheek_y + 0.8 * s, chx + 1.5 * s, cheek_y - 0.8 * s, 0.45 * s, blush_line);
    }

    // Expressive eyes
    let eye_y = head_cy - 0.5 * s;
    let eye_dx = 8.2 * s;
    if state == CompanionState::Sleeping || blink {
        canvas.draw_capsule(body_cx - eye_dx - 3.2 * s, eye_y, body_cx - eye_dx + 3.2 * s, eye_y + 1.0 * s, 1.35 * s, pal.eye);
        canvas.draw_capsule(body_cx + eye_dx - 3.2 * s, eye_y + 1.0 * s, body_cx + eye_dx + 3.2 * s, eye_y, 1.35 * s, pal.eye);
    } else if state == CompanionState::Reacting {
        canvas.draw_capsule(body_cx - eye_dx - 3.4 * s, eye_y + 1.6 * s, body_cx - eye_dx, eye_y - 2.2 * s, 1.45 * s, pal.eye);
        canvas.draw_capsule(body_cx - eye_dx, eye_y - 2.2 * s, body_cx - eye_dx + 3.4 * s, eye_y + 1.6 * s, 1.45 * s, pal.eye);
        canvas.draw_capsule(body_cx + eye_dx - 3.4 * s, eye_y + 1.6 * s, body_cx + eye_dx, eye_y - 2.2 * s, 1.45 * s, pal.eye);
        canvas.draw_capsule(body_cx + eye_dx, eye_y - 2.2 * s, body_cx + eye_dx + 3.4 * s, eye_y + 1.6 * s, 1.45 * s, pal.eye);
    } else {
        let (look_x, look_y) = match state {
            CompanionState::Thinking => (1.8 * s * dir, -1.6 * s),
            CompanionState::Walking => (1.9 * s * dir, 0.0),
            CompanionState::Peeking => ((t * 2.2).sin() * 1.4 * s, 0.0),
            _ => (
                eye_look.0.clamp(-1.0, 1.0) * 1.9 * s,
                eye_look.1.clamp(-1.0, 1.0) * 1.4 * s,
            ),
        };
        for side in [-1.0_f32, 1.0_f32] {
            let ex = body_cx + side * eye_dx + look_x * 0.45;
            let ey = eye_y + look_y * 0.45;
            canvas.fill_ellipse(ex, ey, 3.7 * s, 4.5 * s, pal.eye);
            // Subtle bottom iris glow shifts slightly faster for depth.
            canvas.fill_ellipse(ex + look_x * 0.35, ey + 1.5 * s + look_y * 0.25, 2.3 * s, 1.55 * s, accent_hi);
            // Cute tiny upper eyelash flick on outer corner
            canvas.draw_capsule(
                ex + side * 2.6 * s,
                ey - 2.6 * s,
                ex + side * 4.4 * s,
                ey - 3.6 * s,
                0.85 * s,
                pal.eye,
            );
            // Dual specular catchlights
            canvas.fill_circle(ex - 1.1 * s, ey - 1.5 * s, 1.35 * s, pal.shine);
            canvas.fill_circle(ex + 1.2 * s, ey + 1.1 * s, 0.7 * s, pal.shine);
        }
        // Soft curved friendly eyebrows (never flat worried horizontal bars!)
        let brow_y = eye_y - 7.1 * s;
        let brow_lift = match state {
            CompanionState::Thinking => 1.3 * s,
            CompanionState::Peeking => -1.4 * s,
            _ => -0.6 * s,
        };
        canvas.draw_capsule(
            body_cx - eye_dx - 2.6 * s,
            brow_y + 0.6 * s,
            body_cx - eye_dx + 1.8 * s,
            brow_y + brow_lift,
            0.7 * s,
            Color::rgba(78, 62, 138, 175),
        );
        canvas.draw_capsule(
            body_cx + eye_dx - 1.8 * s,
            brow_y + brow_lift,
            body_cx + eye_dx + 2.6 * s,
            brow_y + 0.6 * s,
            0.7 * s,
            Color::rgba(78, 62, 138, 175),
        );
    }

    // Mouth with subtle interior tongue tint when talking/singing/reacting
    let my = head_cy + 7.4 * s;
    if mouth_open > 0.25 {
        let mh = (1.5 + mouth_open * 2.7) * s;
        canvas.fill_ellipse(body_cx, my + 0.5 * s, 3.6 * s, mh, pal.eye);
        if mh > 2.4 * s {
            canvas.fill_ellipse(body_cx, my + 1.4 * s, 2.2 * s, mh * 0.45, mouth_inner);
        }
    } else if state == CompanionState::Thinking {
        canvas.draw_capsule(body_cx - 2.6 * s, my + 0.5 * s, body_cx + 2.6 * s, my - 0.5 * s, 1.05 * s, pal.eye);
    } else {
        canvas.draw_capsule(body_cx - 3.3 * s, my - 0.5 * s, body_cx, my + 1.7 * s, 1.05 * s, pal.eye);
        canvas.draw_capsule(body_cx, my + 1.7 * s, body_cx + 3.3 * s, my - 0.5 * s, 1.05 * s, pal.eye);
    }

    // Floating status badge for Reacting / Thinking / Sleeping / Peeking / Singing
    if state == CompanionState::Reacting {
        // Happy little floating sparkles!
        let spark_col = Color::rgba(248, 152, 178, 240);
        for i in 0..2 {
            let phase = (t * 2.2 + i as f32 * 0.5).fract();
            let sx = body_cx + (if i == 0 { 22.0 } else { -22.0 }) * s;
            let sy = head_cy - 10.0 * s - phase * 16.0 * s;
            let r = (2.8 - phase * 1.4).max(1.0) * s;
            canvas.draw_capsule(sx - r, sy, sx + r, sy, 0.85 * s, spark_col);
            canvas.draw_capsule(sx, sy - r, sx, sy + r, 0.85 * s, spark_col);
        }
    } else if state == CompanionState::Thinking {
        let base_x = body_cx + 22.0 * s;
        let base_y = head_cy - 18.0 * s;
        for i in 0..3 {
            let phase = ((t * 3.8 + i as f32 * 0.85).sin() * 0.5 + 0.5).clamp(0.28, 1.0);
            let r = (2.2 + i as f32 * 1.1) * s;
            canvas.fill_circle(
                base_x + i as f32 * 6.5 * s,
                base_y - i as f32 * 5.0 * s,
                r,
                Color::rgba(122, 108, 218, (phase * 235.0) as u8),
            );
        }
    } else if state == CompanionState::Sleeping {
        for i in 0..2 {
            let lift = ((t * 0.9 + i as f32 * 0.5).fract()) * 14.0 * s;
            let fade = (1.0 - (lift / (14.0 * s))).clamp(0.15, 0.95);
            let zx = body_cx + (19.0 + i as f32 * 7.0) * s;
            let zy = head_cy - 15.0 * s - lift;
            let sz = (6.5 - i as f32 * 1.5) * s;
            let zc = Color::rgba(122, 108, 218, (fade * 225.0) as u8);
            canvas.draw_capsule(zx, zy, zx + sz, zy, 1.05 * s, zc);
            canvas.draw_capsule(zx + sz, zy, zx, zy + sz, 1.05 * s, zc);
            canvas.draw_capsule(zx, zy + sz, zx + sz, zy + sz, 1.05 * s, zc);
        }
    } else if state == CompanionState::Peeking {
        let spark = Color::rgba(238, 168, 68, 240);
        let sx = body_cx + 22.0 * s;
        let sy = head_cy - 18.0 * s + (t * 4.2).sin() * 2.0 * s;
        canvas.draw_capsule(sx, sy, sx + 2.0 * s, sy - 9.0 * s, 1.35 * s, spark);
        canvas.fill_circle(sx - 0.5 * s, sy + 4.0 * s, 1.5 * s, spark);
    } else if state == CompanionState::Singing {
        let note_col = Color::rgba(122, 108, 218, 238);
        for i in 0..2 {
            let phase = (t * 1.5 + i as f32 * 0.5).fract();
            let nx = body_cx + (20.0 + i as f32 * 10.0) * s + (t * 3.0 + i as f32).sin() * 3.8 * s;
            let ny = head_cy - 10.0 * s - phase * 24.0 * s;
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
