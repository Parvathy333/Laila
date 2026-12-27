use crate::canvas::{Canvas, Color};

/// Companion behavioral states.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum CompanionState {
    Idle,
    Walking,
    RunningBack,
    Talking,
    Thinking,
    Reacting,
    Sleeping,
    Stretching,
    Yawning,
    Exercising,
    Singing,
    Peeking,
    Headpat,
    Tickle,
    Biting,
    Angry,
    Crying,
    Rolling,
    Dancing,
    Flying,
    Turning,
}

/// Pure sparkling snow-white Light Fury palette with cool icy-blue/lavender-pearl shading.
/// Zero cream/beige/skin-tone — faithful to the HTTYD movie screenshots.
#[derive(Clone, Copy)]
pub struct Palette {
    pub outline: Color,
    pub body: Color,
    pub body_hi: Color,
    pub body_lo: Color,
    pub belly: Color,
    pub wing: Color,
    pub wing_sheen: Color,
    pub eye_outer: Color,
    pub eye_inner: Color,
    pub pupil: Color,
    pub shine: Color,
    pub blush: Color,
    pub mouth_in: Color,
    pub nose: Color,
    pub claw: Color,
}

impl Default for Palette {
    fn default() -> Self {
        Self {
            // Delicate cool ice-slate rim — crisp against both dark & light desktops without turning her grey
            outline: Color::rgba(142, 162, 196, 205),
            // Crisp pure snow-white scales
            body: Color::rgb(248, 250, 255),
            body_hi: Color::rgb(255, 255, 255),
            // Cool ice-blue pearl shadow (never muddy grey or beige!)
            body_lo: Color::rgb(206, 220, 244),
            // Soft glacier-white chest
            belly: Color::rgb(236, 244, 255),
            // Translucent icy-pearl wing membranes
            wing: Color::rgb(242, 247, 255),
            wing_sheen: Color::rgb(218, 234, 254),
            // Vibrant crystalline sky-cyan eyes
            eye_outer: Color::rgb(52, 174, 246),
            eye_inner: Color::rgb(172, 236, 255),
            pupil: Color::rgb(14, 22, 34),
            shine: Color::rgb(255, 255, 255),
            // Subtle cool-pink cheek blush & tiny lilac-pink nose
            blush: Color::rgba(248, 176, 204, 92),
            mouth_in: Color::rgb(236, 134, 162),
            nose: Color::rgba(222, 178, 202, 225),
            claw: Color::rgb(138, 154, 182),
        }
    }
}

/// Articulated pose parameters driving Laila's dragon rig per frame.
struct DragonPose {
    bob: f32,
    sway: f32,
    squash: f32,
    body_pitch: f32,   // radians (+ tilts nose down, - tilts up)
    roll_angle: f32,   // radians (for joyful barrel roll!)
    head_dx: f32,
    head_dy: f32,
    head_tilt: f32,    // radians
    ear_pin: f32,      // 0.0 = relaxed upright, 1.0 = pinned flat back (sassy/angry)
    ear_twitch: f32,
    wing_angle: f32,   // -1.0 = swept fully down, +1.0 = swept high up
    wing_spread: f32,  // 0.6 = folded snug, 1.35 = flared wide
    front_l: (f32, f32),
    front_r: (f32, f32),
    hind_tuck: f32,    // 0.0 = seated, 1.0 = tucked sleekly back (flying/leaping)
    tail_lift: f32,
    tail_wag: f32,
    mouth_open: f32,
    show_teeth: bool,
    blep: bool,
    slit_pupil: f32,   // 0.0 = big cute round, 1.0 = sharp cat/dragon vertical slit
    scrunch_nose: bool,
}

#[inline]
fn rot_pt(px: f32, py: f32, ox: f32, oy: f32, ang: f32) -> (f32, f32) {
    let (sn, cs) = ang.sin_cos();
    let dx = px - ox;
    let dy = py - oy;
    (ox + dx * cs - dy * sn, oy + dx * sn + dy * cs)
}

fn compute_pose(state: CompanionState, t: f32, s: f32, dir: f32) -> DragonPose {
    let breath = (t * 2.1).sin();
    let gentle_wag = (t * 2.3).sin();
    let rare_twitch = if (t * 0.72).sin() > 0.94 {
        (t * 20.0).sin() * 1.6 * s
    } else {
        0.0
    };
    let periodic_blep = (t * 0.25).sin() > 0.88;

    let mut p = DragonPose {
        bob: breath * -0.8 * s,
        sway: 0.0,
        squash: breath * 0.015,
        body_pitch: 0.0,
        roll_angle: 0.0,
        head_dx: 0.0,
        head_dy: breath * -0.6 * s,
        head_tilt: (t * 0.9).sin() * 0.04,
        ear_pin: 0.0,
        ear_twitch: rare_twitch,
        wing_angle: (t * 1.6).sin() * 0.14 - 0.18,
        wing_spread: 0.82,
        front_l: (0.0, 0.0),
        front_r: (0.0, 0.0),
        hind_tuck: 0.0,
        tail_lift: (t * 1.5).sin() * 1.2 * s,
        tail_wag: gentle_wag * 3.2 * s,
        mouth_open: 0.0,
        show_teeth: false,
        blep: false,
        slit_pupil: 0.0,
        scrunch_nose: false,
    };

    match state {
        CompanionState::Idle => {
            p.blep = periodic_blep;
            // Cute dog-sit: occasional gentle front-paw lift & soft sway!
            let sit_wave = (t * 1.1).sin().max(0.0);
            p.front_l = (-1.2 * s, -sit_wave * 2.2 * s);
            p.front_r = (1.2 * s, -sit_wave * 2.2 * s);
        }
        CompanionState::Walking => {
            let st = (t * 10.5).sin();
            let step = st * dir;
            p.bob = st.abs() * -4.2 * s;
            p.sway = dir * 1.6 * s;
            p.squash = (st.abs() - 0.5) * 0.08;
            p.body_pitch = 0.06 * dir;
            p.head_dx = dir * 1.8 * s;
            p.head_dy = st.abs() * -1.4 * s;
            p.head_tilt = (t * 5.2).sin() * 0.07;
            p.wing_angle = st.abs() * 0.35 - 0.1;
            p.wing_spread = 0.95;
            p.front_l = (step * 5.5 * s, (-step).max(0.0) * -4.2 * s);
            p.front_r = (-step * 5.5 * s, step.max(0.0) * -4.2 * s);
            p.tail_wag = (t * 7.0).sin() * 4.5 * s;
            p.tail_lift = 3.0 * s;
        }
        CompanionState::RunningBack => {
            // Playful dragon zoomies: low crouch, pumping limbs, streaming tail & flared wings!
            let run = (t * 16.5).sin();
            let run2 = (t * 16.5 + 1.5).sin();
            p.bob = run.abs() * -7.5 * s;
            p.sway = dir * 3.2 * s;
            p.squash = run * 0.09;
            p.body_pitch = 0.18 * dir;
            p.head_dx = dir * 4.2 * s;
            p.head_dy = 2.6 * s + run.abs() * -1.6 * s;
            p.head_tilt = -0.1 * dir;
            p.ear_pin = 0.72;
            p.wing_angle = run2 * 0.45 + 0.15;
            p.wing_spread = 1.15;
            p.front_l = (run * 7.8 * s, (-run).max(0.0) * -6.5 * s);
            p.front_r = (-run * 7.8 * s, run.max(0.0) * -6.5 * s);
            p.hind_tuck = 0.55;
            p.tail_lift = 6.5 * s;
            p.tail_wag = (t * 14.0).sin() * 5.0 * s;
            p.mouth_open = 0.45;
            p.blep = true;
        }
        CompanionState::Talking => {
            let talk = (t * 7.5).sin().abs();
            p.bob = talk * -1.8 * s;
            p.sway = (t * 2.8).sin() * 1.1 * s;
            p.head_dx = (t * 2.8).sin() * 1.2 * s;
            p.head_dy = -talk * 1.2 * s;
            p.head_tilt = (t * 3.6).sin() * 0.09;
            p.wing_angle = talk * 0.25 - 0.12;
            p.wing_spread = 0.92;
            // Expressive little gesturing paw when chatting!
            p.front_r = (dir * 2.5 * s, -(t * 5.5).sin().abs() * 5.0 * s);
            p.mouth_open = ((t * 11.5).sin() * 0.5 + 0.5) * 0.78;
            p.tail_wag = (t * 4.5).sin() * 3.8 * s;
        }
        CompanionState::Thinking => {
            p.bob = -(t * 2.0).sin() * 0.9 * s;
            p.sway = -1.2 * s;
            p.head_dx = -1.8 * s;
            p.head_tilt = 0.16;
            p.wing_angle = -0.25;
            p.wing_spread = 0.78;
            // Cute thinking paw tucked near chin!
            p.front_l = (2.8 * s, -8.5 * s);
            p.tail_wag = (t * 1.4).sin() * 2.0 * s;
        }
        CompanionState::Reacting => {
            let bounce = (t * 11.0).sin().abs();
            p.bob = bounce * -7.2 * s;
            p.sway = (t * 5.5).sin() * 2.2 * s;
            p.squash = (t * 11.0).sin() * 0.05;
            p.head_dy = -bounce * 1.8 * s;
            p.wing_angle = bounce * 0.75 + 0.05;
            p.wing_spread = 1.22;
            p.front_l = (-2.5 * s, -bounce * 6.5 * s);
            p.front_r = (2.5 * s, -bounce * 6.5 * s);
            p.tail_lift = 4.5 * s;
            p.tail_wag = (t * 10.0).sin() * 5.5 * s;
            p.mouth_open = 0.8;
        }
        CompanionState::Sleeping => {
            p.bob = breath * 0.9 * s;
            p.sway = 1.8 * s;
            p.squash = breath * 0.025 + 0.04;
            p.head_dx = 3.2 * s;
            p.head_dy = 5.4 * s;
            p.head_tilt = 0.22;
            p.ear_pin = 0.28;
            p.wing_angle = -0.58;
            p.wing_spread = 0.68;
            p.front_l = (1.5 * s, 1.0 * s);
            p.front_r = (-1.5 * s, 1.0 * s);
            p.tail_lift = -1.5 * s;
            p.tail_wag = breath * 1.0 * s;
        }
        CompanionState::Stretching => {
            // Classic cat/dragon play-bow stretch: chest low, front paws way forward, rump & tail high!
            let k = (t * 1.4).sin().abs();
            p.bob = k * 2.2 * s;
            p.squash = 0.07 * k;
            p.body_pitch = 0.14 * dir;
            p.head_dx = dir * 3.5 * s;
            p.head_dy = 3.8 * s;
            p.head_tilt = -0.14 * dir;
            p.wing_angle = 0.65 * k;
            p.wing_spread = 1.18;
            p.front_l = (-4.5 * s, -1.0 * s - k * 3.5 * s);
            p.front_r = (4.5 * s, -1.0 * s - k * 3.5 * s);
            p.tail_lift = 8.0 * s;
            p.mouth_open = 0.25 * k;
        }
        CompanionState::Yawning => {
            // Big adorable dragon yawn: eyes squeezed shut, head tilts back, wide pink mouth, wings lift & paws reach!
            let curve = (t * 1.15).sin().max(0.0);
            p.bob = -curve * 2.0 * s;
            p.squash = -0.05 * curve;
            p.head_dy = -curve * 3.2 * s;
            p.head_tilt = -0.16 * curve * dir;
            p.ear_pin = 0.35 * curve;
            p.wing_angle = -0.15 + curve * 0.62;
            p.wing_spread = 0.88 + curve * 0.28;
            p.front_l = (-3.5 * s * curve, -6.5 * s * curve);
            p.front_r = (3.5 * s * curve, -6.5 * s * curve);
            p.mouth_open = curve * 1.05;
            p.show_teeth = curve > 0.35;
            p.tail_lift = 3.0 * s * curve;
        }
        CompanionState::Exercising => {
            let hop = (t * 9.5).sin();
            p.bob = hop.abs() * -9.0 * s;
            p.sway = hop * 2.0 * s;
            p.squash = (hop.abs() - 0.5) * 0.1;
            p.head_dy = hop.abs() * -1.8 * s;
            p.wing_angle = hop.abs() * 0.85 - 0.1;
            p.wing_spread = 1.2;
            p.front_l = (-3.0 * s, -hop.abs() * 8.0 * s);
            p.front_r = (3.0 * s, -hop.abs() * 8.0 * s);
            p.hind_tuck = hop.abs() * 0.45;
            p.mouth_open = 0.45;
        }
        CompanionState::Singing => {
            let sway = (t * 2.4).sin();
            p.bob = (t * 4.8).sin().abs() * -3.5 * s;
            p.sway = sway * 2.8 * s;
            p.head_dx = sway * 2.0 * s;
            p.head_dy = -1.6 * s;
            p.head_tilt = sway * 0.15;
            p.wing_angle = (t * 5.2).sin().abs() * 0.55 - 0.1;
            p.wing_spread = 1.1;
            p.front_l = (-2.0 * s, -(t * 4.8).sin().abs() * 4.5 * s);
            p.front_r = (2.0 * s, -(t * 4.8 + 1.5).sin().abs() * 4.5 * s);
            p.mouth_open = (t * 7.2).sin() * 0.3 + 0.55;
            p.tail_wag = sway * 6.0 * s;
        }
        CompanionState::Headpat => {
            let sway = (t * 4.2).sin();
            p.bob = sway.abs() * -1.2 * s;
            p.sway = sway * 2.2 * s;
            p.squash = -0.05;
            p.head_dx = sway * 1.4 * s;
            p.head_dy = 1.8 * s;
            p.head_tilt = sway * 0.12;
            p.ear_pin = 0.18;
            p.wing_angle = sway.abs() * 0.25 - 0.2;
            p.front_l = (0.0, -1.5 * s);
            p.front_r = (0.0, -1.5 * s);
            p.tail_wag = (t * 6.5).sin() * 5.0 * s;
            p.blep = true;
        }
        CompanionState::Tickle => {
            let wig = (t * 15.0).sin();
            p.bob = wig.abs() * -4.6 * s;
            p.sway = wig * 3.8 * s;
            p.squash = wig * 0.06;
            p.head_dx = -wig * 2.2 * s;
            p.head_tilt = wig * 0.16;
            p.ear_pin = 0.35;
            p.wing_angle = wig.abs() * 0.72 - 0.1;
            p.wing_spread = 1.15;
            p.front_l = (wig * 4.0 * s, -wig.abs() * 7.0 * s);
            p.front_r = (-wig * 4.0 * s, -(-wig).abs() * 5.5 * s);
            p.tail_wag = wig * 6.5 * s;
            p.mouth_open = 0.85;
            p.slit_pupil = 0.45;
        }
        CompanionState::Biting => {
            // Sassy angry Light Fury chomp! Pinned ears, sharp vertical slit pupils, teeth & lunge!
            let chomp = (t * 14.0).sin();
            let lunge = (t * 7.0).sin().max(0.0);
            p.bob = -lunge * 5.5 * s;
            p.sway = dir * lunge * 5.2 * s;
            p.squash = chomp * 0.05;
            p.body_pitch = 0.22 * dir;
            p.head_dx = dir * (4.0 + lunge * 5.5) * s;
            p.head_dy = 1.8 * s;
            p.head_tilt = dir * 0.12;
            p.ear_pin = 1.0; // ears pinned flat back like a spicy cat!
            p.wing_angle = 0.45 + chomp.abs() * 0.45;
            p.wing_spread = 1.32; // puffed up wings!
            p.front_l = (dir * 3.0 * s, -lunge * 6.5 * s);
            p.front_r = (dir * 7.0 * s, -lunge * 8.5 * s); // playful swipe!
            p.tail_lift = 7.5 * s;
            p.tail_wag = (t * 18.0).sin() * 6.5 * s;
            p.mouth_open = 0.55 + chomp.abs() * 0.6;
            p.show_teeth = true;
            p.slit_pupil = 1.0;
            p.scrunch_nose = true;
        }
        CompanionState::Angry => {
            // Fierce little grumpy Light Fury: pinned ears, sharp slit pupils, tense tremble, puffed wings!
            let huff = (t * 6.0).sin().abs();
            let quiver = (t * 22.0).sin() * 0.7 * s;
            p.bob = huff * -1.4 * s;
            p.sway = quiver;
            p.head_dy = 1.6 * s;
            p.head_tilt = -0.05 * dir;
            p.ear_pin = 1.0;
            p.wing_angle = 0.25 + huff * 0.2;
            p.wing_spread = 1.24;
            p.front_l = (-1.5 * s, 0.5 * s);
            p.front_r = (1.5 * s, 0.5 * s);
            p.tail_lift = 6.5 * s;
            p.tail_wag = (t * 16.0).sin() * 5.0 * s;
            p.slit_pupil = 1.0;
            p.scrunch_nose = true;
            p.mouth_open = 0.12;
        }
        CompanionState::Crying => {
            // Sad sniffly little dragon: droopy head & ears, trembling shoulders, tucked wings, falling tears!
            let sob = (t * 6.5).sin();
            p.bob = sob.abs() * 1.6 * s;
            p.sway = (t * 2.2).sin() * 0.9 * s;
            p.head_dy = 3.2 * s + sob.abs() * 0.9 * s;
            p.head_tilt = (t * 1.8).sin() * 0.08;
            p.ear_pin = 0.65;
            p.wing_angle = -0.62;
            p.wing_spread = 0.68;
            p.front_l = (2.0 * s, -4.5 * s);
            p.front_r = (-2.0 * s, -4.5 * s);
            p.tail_lift = -3.0 * s;
            p.tail_wag = sob * 1.2 * s;
        }
        CompanionState::Rolling => {
            // Cute playful tumble-wiggle side-to-side (stays upright — zero cursed upside-down twisting!)
            let hop = (t * 8.0).sin().abs();
            let sway = (t * 4.0).sin();
            p.bob = -hop * 10.5 * s;
            p.sway = sway * 8.0 * s;
            p.squash = hop * 0.08;
            p.body_pitch = 0.0;
            p.roll_angle = 0.0;
            p.head_dx = sway * 2.5 * s;
            p.head_tilt = sway * 0.14;
            p.wing_angle = (t * 10.0).sin() * 0.65;
            p.wing_spread = 1.05;
            // Happy kicked-up front paws!
            p.front_l = (-3.5 * s, -7.0 * s - hop * 5.0 * s);
            p.front_r = (3.5 * s, -7.0 * s - (1.0 - hop) * 5.0 * s);
            p.hind_tuck = 0.25;
            p.mouth_open = 0.6;
            p.tail_wag = (t * 14.0).sin() * 5.5 * s;
            p.tail_lift = 4.0 * s;
        }
        CompanionState::Dancing => {
            let beat = (t * 9.0).sin();
            let groove = (t * 4.5).sin();
            p.bob = beat.abs() * -7.2 * s;
            p.sway = groove * 5.2 * s;
            p.squash = beat * 0.07;
            p.head_dx = groove * 2.4 * s;
            p.head_tilt = groove * 0.2;
            p.wing_angle = beat.abs() * 0.85 - 0.1;
            p.wing_spread = 1.18;
            p.front_l = (groove * 4.0 * s, -beat.abs() * 8.5 * s);
            p.front_r = (-groove * 4.0 * s, -(-beat).max(0.0) * 8.5 * s - 2.0 * s);
            p.tail_wag = groove * 7.0 * s;
            p.tail_lift = 4.0 * s;
            p.mouth_open = 0.55;
        }
        CompanionState::Flying => {
            // Whole-body soaring motion: body lifts & pitches dynamically with EVERY wingbeat,
            // legs tuck sleekly backward and pump lightly, head leads forward, tail streams behind!
            let flap = (t * 11.5).sin();
            let downstroke = -flap;
            p.bob = -18.5 * s + downstroke * 6.0 * s + (t * 2.2).sin() * 2.2 * s;
            p.sway = (t * 1.9).sin() * 4.5 * s;
            p.body_pitch = (0.12 + flap * 0.06) * dir;
            p.head_dx = dir * 2.6 * s;
            p.head_dy = -1.4 * s + downstroke * 1.8 * s;
            p.head_tilt = -0.07 * dir;
            p.ear_pin = 0.45;
            p.wing_angle = flap * 0.98;
            p.wing_spread = 1.28;
            // Front paws tucked UP and slightly back cleanly (no stiff hanging sticks!)
            p.front_l = (-dir * 3.8 * s, -5.5 * s - downstroke * 2.4 * s);
            p.front_r = (-dir * 6.2 * s, -6.5 * s + downstroke * 1.8 * s);
            p.hind_tuck = 1.0;
            p.tail_lift = -2.0 * s + flap * 3.5 * s;
            p.tail_wag = (t * 5.0).sin() * 4.0 * s;
            p.mouth_open = 0.3;
        }
        CompanionState::Peeking | CompanionState::Turning => {}
    }

    p
}

/// Draws Laila as an articulated, pure sparkling snow-white Light Fury dragon.
/// Anchored around `cx` with feet resting on `foot_y`.
#[allow(clippy::too_many_arguments)]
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

    if state == CompanionState::Peeking {
        draw_taskbar_peek(canvas, cx, foot_y, s, t, blink, eye_look, pal);
        return;
    }

    if state == CompanionState::Turning {
        draw_turn_around(canvas, cx, foot_y, s, t, dir, pal);
        return;
    }

    let p = compute_pose(state, t, s, dir);
    let body_cx = cx + p.sway;
    let body_cy = foot_y - 22.0 * s + p.bob;
    let pivot_x = body_cx;
    let pivot_y = body_cy - 3.0 * s;
    let total_rot = p.body_pitch + p.roll_angle;

    let rp = |x: f32, y: f32| -> (f32, f32) {
        if total_rot.abs() > 0.002 {
            rot_pt(x, y, pivot_x, pivot_y, total_rot)
        } else {
            (x, y)
        }
    };

    // Ground contact shadow shrinks nicely when soaring/rolling/hopping!
    let elev = (-p.bob).max(0.0);
    let shadow_rx = (22.5 * s - elev * 0.42).max(9.5 * s);
    let shadow_alpha = (50.0 - elev * 1.4).clamp(14.0, 52.0) as u8;
    canvas.fill_ellipse(
        cx,
        foot_y - 1.8 * s,
        shadow_rx,
        (3.8 * s - elev * 0.06).max(1.8 * s),
        Color::rgba(36, 52, 82, shadow_alpha),
    );

    // --- 1. Long graceful curling Light Fury tail + split heart/feather fin ---
    let tail_dir = -dir;
    let (t1x, t1y) = rp(body_cx + tail_dir * 12.0 * s, body_cy + 12.0 * s);
    let (t2x, t2y) = rp(
        body_cx + tail_dir * 25.0 * s,
        body_cy + 10.0 * s - p.tail_lift * 0.45 + p.tail_wag * 0.4,
    );
    let (t3x, t3y) = rp(
        body_cx + tail_dir * 32.0 * s,
        body_cy + 3.0 * s - p.tail_lift + p.tail_wag,
    );
    canvas.draw_capsule(t1x, t1y, t2x, t2y, 4.4 * s, pal.body_lo);
    canvas.draw_capsule(t1x, t1y - 0.5 * s, t2x, t2y - 0.5 * s, 3.4 * s, pal.body);
    canvas.draw_capsule(t2x, t2y, t3x, t3y, 3.1 * s, pal.body_lo);
    canvas.draw_capsule(t2x, t2y - 0.4 * s, t3x, t3y - 0.4 * s, 2.2 * s, pal.body);

    // Seamless icy-pearl tail fin (no detached floating circles!)
    let fan_dir = tail_dir;
    let (ftx, fty) = rp(
        body_cx + fan_dir * 42.0 * s,
        body_cy - 1.5 * s - p.tail_lift * 1.1 + p.tail_wag * 1.0,
    );
    let (fmx, fmy) = rp(
        body_cx + fan_dir * 42.5 * s,
        body_cy + 5.8 * s - p.tail_lift * 0.8 + p.tail_wag * 0.8,
    );
    let (fmid_x, fmid_y) = rp(
        body_cx + fan_dir * 45.2 * s,
        body_cy + 2.2 * s - p.tail_lift * 0.95 + p.tail_wag * 0.9,
    );
    canvas.fill_triangle(t3x, t3y, ftx, fty, fmid_x, fmid_y, pal.wing);
    canvas.fill_triangle(t3x, t3y, fmid_x, fmid_y, fmx, fmy, pal.wing_sheen);
    canvas.draw_capsule(t3x, t3y, ftx, fty, 0.7 * s, pal.outline);
    canvas.draw_capsule(t3x, t3y, fmx, fmy, 0.7 * s, pal.outline);
    canvas.draw_capsule(t3x, t3y, fmid_x, fmid_y, 0.6 * s, pal.body_lo);

    // --- 2. Swept dragon wings (arched wrist + scalloped trailing edge, never a cape!) ---
    let wing_y_off = -p.wing_angle * 16.0 * s;
    for side in [-1.0_f32, 1.0_f32] {
        let sp = p.wing_spread;
        let (sh_x, sh_y) = rp(body_cx + side * 9.0 * s, body_cy - 1.2 * s);
        let (el_x, el_y) = rp(
            body_cx + side * (20.5 * s * sp),
            body_cy - 12.2 * s + wing_y_off * 0.65,
        );
        let (tip_x, tip_y) = rp(
            body_cx + side * (36.5 * s * sp),
            body_cy - 6.8 * s + wing_y_off * 1.25,
        );
        let (mid_x, mid_y) = rp(
            body_cx + side * (26.5 * s * sp),
            body_cy + 1.8 * s + wing_y_off * 0.72,
        );
        let (in_x, in_y) = rp(
            body_cx + side * (17.5 * s * sp),
            body_cy + 4.8 * s + wing_y_off * 0.38,
        );
        let (bx, by) = rp(body_cx + side * 10.6 * s, body_cy + 3.6 * s);

        // Crisp translucent snow-white / icy-blue dragon wing panes
        canvas.fill_triangle(sh_x, sh_y, el_x, el_y, tip_x, tip_y, pal.wing);
        canvas.fill_triangle(el_x, el_y, tip_x, tip_y, mid_x, mid_y, pal.wing_sheen);
        canvas.fill_triangle(sh_x, sh_y, el_x, el_y, mid_x, mid_y, pal.wing);
        canvas.fill_triangle(sh_x, sh_y, mid_x, mid_y, in_x, in_y, pal.wing_sheen);
        canvas.fill_triangle(sh_x, sh_y, in_x, in_y, bx, by, pal.wing);

        // Crisp swept trailing edge & delicate dragon wing-finger ribs
        let rib = Color::rgba(156, 178, 214, 185);
        canvas.draw_capsule(tip_x, tip_y, mid_x, mid_y, 0.7 * s, rib);
        canvas.draw_capsule(mid_x, mid_y, in_x, in_y, 0.7 * s, rib);
        canvas.draw_capsule(in_x, in_y, bx, by, 0.7 * s, rib);
        canvas.draw_capsule(el_x, el_y, mid_x, mid_y, 0.75 * s, rib);
        canvas.draw_capsule(el_x, el_y, in_x, in_y, 0.7 * s, rib);

        // Sculpted snow-white leading wing-arm bone
        canvas.draw_capsule(sh_x, sh_y, el_x, el_y, 2.5 * s, pal.body_lo);
        canvas.draw_capsule(sh_x, sh_y - 0.5 * s, el_x, el_y - 0.5 * s, 1.8 * s, pal.body_hi);
        canvas.draw_capsule(el_x, el_y, tip_x, tip_y, 1.8 * s, pal.body_lo);
        canvas.draw_capsule(el_x, el_y - 0.4 * s, tip_x, tip_y - 0.4 * s, 1.15 * s, pal.body_hi);
    }

    // --- 3. Hind thighs & rear paws (tuck sleekly back when flying/running!) ---
    for side in [-1.0_f32, 1.0_f32] {
        let tuck_dx = -dir * p.hind_tuck * 7.5 * s;
        let tuck_dy = -p.hind_tuck * 3.5 * s;
        let (hx, hy) = rp(body_cx + side * 11.4 * s + tuck_dx * 0.4, body_cy + 10.5 * s + tuck_dy * 0.4);
        canvas.fill_ellipse_3d(hx, hy, 7.2 * s, 7.8 * s, pal.body, pal.body_hi, pal.body_lo);
        let (rpx, rpy) = rp(body_cx + side * 12.2 * s + tuck_dx, body_cy + 17.8 * s + tuck_dy);
        canvas.fill_ellipse_3d(rpx, rpy, 5.0 * s, 3.0 * s, pal.body, pal.body_hi, pal.body_lo);
        for k in [-1.0_f32, 0.0_f32, 1.0_f32] {
            canvas.fill_circle(rpx + k * 2.1 * s, rpy + 1.4 * s, 1.05 * s, pal.claw);
        }
    }

    // --- 4. Pure snow-white seated torso & graceful neck ---
    let (nx, ny) = rp(body_cx + p.head_dx * 0.35, body_cy - 5.2 * s + p.head_dy * 0.35);
    canvas.fill_ellipse_3d(nx, ny, 12.8 * s, 12.0 * s, pal.body, pal.body_hi, pal.body_lo);
    let (tx, ty) = rp(body_cx, body_cy + 5.8 * s);
    canvas.fill_ellipse_3d(
        tx,
        ty,
        14.2 * s * (1.0 + p.squash * 0.45),
        14.8 * s * (1.0 - p.squash * 0.35),
        pal.body,
        pal.body_hi,
        pal.body_lo,
    );
    let (cx_b, cy_b) = rp(body_cx, body_cy + 3.2 * s);
    canvas.fill_ellipse_3d(cx_b, cy_b, 9.2 * s, 10.6 * s, pal.belly, pal.body_hi, pal.body);

    // --- 5. Articulated 2-segment front legs & paws (upper arm + elbow + forearm + paw!) ---
    for (side, (dx, dy)) in [(-1.0_f32, p.front_l), (1.0_f32, p.front_r)] {
        let (sx, sy) = rp(body_cx + side * 8.6 * s, body_cy + 1.2 * s);
        let (px, py) = rp(body_cx + side * 7.2 * s + dx, body_cy + 18.2 * s + dy);

        // Compute natural anatomical elbow bend between shoulder and paw
        let mx = (sx + px) * 0.5;
        let my = (sy + py) * 0.5;
        let limb_dx = px - sx;
        let limb_dy = py - sy;
        let limb_len = limb_dx.hypot(limb_dy).max(0.001);
        // Bend outward slightly in idle/sit/yawn/cry, and backward when soaring/walking
        let bend_amt = match state {
            CompanionState::Flying | CompanionState::RunningBack => 4.2 * s,
            CompanionState::Yawning | CompanionState::Stretching => 3.8 * s,
            CompanionState::Crying | CompanionState::Thinking => 4.8 * s,
            CompanionState::Biting => 4.4 * s,
            CompanionState::Dancing | CompanionState::Singing => 3.4 * s,
            CompanionState::Walking => 2.8 * s,
            _ => 2.6 * s,
        };
        let lift_bend = (1.0 - (limb_len / (19.0 * s)).clamp(0.0, 1.0)) * 3.8 * s;
        let (ex, ey) = (
            mx + side * (bend_amt + lift_bend * 0.65),
            my - 1.2 * s - lift_bend * 0.35,
        );

        // Upper arm segment (shoulder -> elbow)
        canvas.draw_capsule(sx, sy, ex, ey, 4.6 * s, pal.body_lo);
        canvas.draw_capsule(
            sx - side * 0.25 * s,
            sy - 0.4 * s,
            ex - side * 0.25 * s,
            ey - 0.35 * s,
            3.7 * s,
            pal.body,
        );
        canvas.draw_capsule(
            sx - 0.4 * s,
            sy - 0.7 * s,
            ex - 0.4 * s,
            ey - 0.7 * s,
            2.1 * s,
            pal.body_hi,
        );

        // Smooth rounded elbow joint cap
        canvas.fill_circle(ex, ey, 4.1 * s, pal.body_lo);
        canvas.fill_circle(ex - side * 0.25 * s, ey - 0.3 * s, 3.25 * s, pal.body);

        // Forearm segment (elbow -> wrist/paw)
        canvas.draw_capsule(ex, ey, px, py, 3.85 * s, pal.body_lo);
        canvas.draw_capsule(
            ex - side * 0.2 * s,
            ey - 0.3 * s,
            px - side * 0.2 * s,
            py - 0.3 * s,
            3.05 * s,
            pal.body,
        );
        canvas.draw_capsule(
            ex - 0.35 * s,
            ey - 0.6 * s,
            px - 0.35 * s,
            py - 0.6 * s,
            1.7 * s,
            pal.body_hi,
        );

        // Sculpted snow-white paw pad + cool silver-slate claws
        canvas.fill_ellipse_3d(px, py + 0.5 * s, 5.2 * s, 3.1 * s, pal.body, pal.body_hi, pal.body_lo);
        for k in [-1.0_f32, 0.0_f32, 1.0_f32] {
            canvas.fill_circle(px + k * 2.2 * s, py + 1.9 * s, 1.1 * s, pal.claw);
        }
    }

    // --- 6. Articulated pure-white Light Fury head (tilts, pins ears, scrunches nose, bites!) ---
    let (head_cx, head_cy) = rp(body_cx + p.head_dx, body_cy - 18.8 * s + p.head_dy);
    let head_rot = total_rot + p.head_tilt;
    let rh = |ox: f32, oy: f32| -> (f32, f32) {
        rot_pt(head_cx + ox, head_cy + oy, head_cx, head_cy, head_rot)
    };

    // Wide-spaced plump curved top ear-nubs (pin flat back when biting/running!)
    let pin_y = p.ear_pin * 6.2 * s;
    let pin_x = p.ear_pin * 4.2 * s;
    for side in [-1.0_f32, 1.0_f32] {
        let tw = if side > 0.0 { p.ear_twitch } else { 0.0 };
        let (e0x, e0y) = rh(side * 11.4 * s, -9.2 * s + pin_y * 0.25);
        let (e1x, e1y) = rh(side * (11.6 * s + pin_x * 0.7) + tw * 0.6, -16.8 * s + pin_y * 0.75);
        let (e2x, e2y) = rh(side * (8.4 * s + pin_x) + tw, -18.5 * s + pin_y);
        canvas.draw_capsule(e0x, e0y, e1x, e1y, 4.8 * s, pal.body_lo);
        canvas.draw_capsule(e1x, e1y, e2x, e2y, 4.1 * s, pal.body_lo);
        canvas.fill_circle(e2x, e2y, 4.1 * s, pal.body_lo);
        canvas.draw_capsule(e0x, e0y - 0.5 * s, e1x, e1y - 0.4 * s, 3.9 * s, pal.body);
        canvas.draw_capsule(e1x, e1y - 0.4 * s, e2x, e2y - 0.3 * s, 3.3 * s, pal.body);
        canvas.fill_circle(e2x, e2y - 0.3 * s, 3.3 * s, pal.body);
        canvas.fill_circle(e2x - 0.3 * s, e2y - 1.1 * s, 1.8 * s, pal.body_hi);

        // Smaller plump rounded cheek-flap (sweeps back cleanly when pinning ears!)
        let (c0x, c0y) = rh(side * 18.0 * s, -4.6 * s + pin_y * 0.2);
        let (c1x, c1y) = rh(side * (22.6 * s + pin_x * 0.4), -8.2 * s + pin_y * 0.65);
        canvas.draw_capsule(c0x, c0y, c1x, c1y, 3.1 * s, pal.body_lo);
        canvas.fill_circle(c1x, c1y, 3.1 * s, pal.body_lo);
        canvas.draw_capsule(c0x, c0y - 0.4 * s, c1x, c1y - 0.3 * s, 2.4 * s, pal.body);
        canvas.fill_circle(c1x, c1y - 0.3 * s, 2.4 * s, pal.body);
    }

    // Soft cool chin shadow under head onto chest
    let (shc_x, shc_y) = rh(0.0, 14.2 * s);
    canvas.fill_ellipse(shc_x, shc_y, 15.2 * s, 4.0 * s, Color::rgba(156, 178, 214, 72));

    // Smooth pure snow-white head (zero grey/beige cast!)
    let hrx = 21.6 * s * (1.0 - p.squash * 0.2);
    let hry = 15.8 * s * (1.0 + p.squash * 0.2);
    canvas.fill_ellipse(head_cx, head_cy, hrx + 0.85 * s, hry + 0.85 * s, pal.body_lo);
    canvas.fill_ellipse_3d(head_cx, head_cy, hrx, hry, pal.body, pal.body_hi, pal.body_lo);

    // Glistening pure white crown highlight
    let (gl_x, gl_y) = rh(-3.2 * s, -9.2 * s);
    canvas.fill_ellipse(gl_x, gl_y, 8.8 * s, 3.0 * s, Color::rgba(255, 255, 255, 225));

    // Cute cozy festive Santa cap (tilts & bounces with head_rot, leaves ear-nubs peeking out!)
    draw_santa_cap(canvas, head_cx, head_cy, head_rot, s, dir);

    // Subtle cool-pink cheek blush (brighter during Headpat / Tickle)
    let blush_col = if matches!(state, CompanionState::Headpat | CompanionState::Tickle) {
        Color::rgba(250, 148, 184, 175)
    } else {
        pal.blush
    };
    let (bl_x, bl_y) = rh(-14.0 * s, 4.8 * s);
    let (br_x, br_y) = rh(14.0 * s, 4.8 * s);
    canvas.fill_ellipse(bl_x, bl_y, 3.5 * s, 1.8 * s, blush_col);
    canvas.fill_ellipse(br_x, br_y, 3.5 * s, 1.8 * s, blush_col);

    // Dreamy icy sky-cyan Light Fury eyes (round when cute, vertical slit when sassy/biting!)
    let (eye_cx, eye_cy) = rh(0.0, -0.6 * s);
    draw_lightfury_eyes(
        canvas,
        eye_cx,
        eye_cy,
        s,
        state,
        blink,
        eye_look,
        p.slit_pupil,
        pal,
    );

    // Cute tiny lilac-pink nose & nostrils (scrunched ridges when biting!)
    let (n_x, n_y) = rh(0.0, 5.2 * s);
    canvas.fill_ellipse(n_x, n_y, 2.5 * s, 1.45 * s, pal.nose);
    let (nl_x, nl_y) = rh(-1.8 * s, 5.6 * s);
    let (nr_x, nr_y) = rh(1.8 * s, 5.6 * s);
    canvas.fill_circle(nl_x, nl_y, 0.72 * s, pal.outline);
    canvas.fill_circle(nr_x, nr_y, 0.72 * s, pal.outline);
    if p.scrunch_nose {
        let (sl0x, sl0y) = rh(-3.2 * s, 3.2 * s);
        let (sl1x, sl1y) = rh(3.2 * s, 3.2 * s);
        canvas.draw_capsule(sl0x, sl0y, sl1x, sl1y, 0.65 * s, pal.outline);
    }

    // Expressive mouth (sweet smile / adorable blep tongue / wide yawn / sassy toothy bite!)
    let (mx, my) = rh(0.0, 9.8 * s);
    if p.mouth_open > 0.25 {
        let mw = if p.show_teeth { 7.8 * s } else { 4.8 * s };
        let mh = (1.6 + p.mouth_open * 3.4) * s;
        canvas.fill_ellipse(mx, my + 0.2 * s, mw + 0.7 * s, mh + 0.7 * s, pal.outline);
        canvas.fill_ellipse(mx, my + 0.3 * s, mw, mh, Color::rgb(72, 34, 52));
        // Soft rose-pink tongue inside yawn/bite
        canvas.fill_ellipse(mx, my + mh * 0.45, mw * 0.58, mh * 0.48, pal.mouth_in);
        if p.show_teeth {
            // Tiny adorable sharp white dragon teeth along top & bottom jaw!
            for k in [-2.0_f32, -1.0, 0.0, 1.0, 2.0] {
                let tx_t = mx + k * 2.5 * s;
                let ty_t = my - mh * 0.68;
                let tooth_h = if k.abs() == 1.0 { 2.3 * s } else { 1.6 * s };
                canvas.fill_triangle(
                    tx_t - 0.85 * s,
                    ty_t,
                    tx_t + 0.85 * s,
                    ty_t,
                    tx_t,
                    ty_t + tooth_h,
                    pal.body_hi,
                );
                let ty_b = my + mh * 0.74;
                canvas.fill_triangle(
                    tx_t - 0.7 * s,
                    ty_b,
                    tx_t + 0.7 * s,
                    ty_b,
                    tx_t,
                    ty_b - 1.3 * s,
                    pal.body_hi,
                );
            }
        }
    } else if state == CompanionState::Thinking {
        canvas.fill_circle(mx + 1.4 * s, my, 1.3 * s, pal.outline);
    } else if state == CompanionState::Angry || state == CompanionState::Crying {
        // Grumpy/sad curved frown
        let (ml0x, ml0y) = rh(-6.6 * s, 11.4 * s);
        let (ml1x, ml1y) = rh(-2.0 * s, 9.2 * s);
        let (mr1x, mr1y) = rh(2.0 * s, 9.2 * s);
        let (mr0x, mr0y) = rh(6.6 * s, 11.4 * s);
        canvas.draw_capsule(ml0x, ml0y, ml1x, ml1y, 0.72 * s, pal.outline);
        canvas.draw_capsule(ml1x, ml1y, mr1x, mr1y, 0.72 * s, pal.outline);
        canvas.draw_capsule(mr1x, mr1y, mr0x, mr0y, 0.72 * s, pal.outline);
    } else {
        let (ml0x, ml0y) = rh(-7.2 * s, 8.8 * s);
        let (ml1x, ml1y) = rh(-2.4 * s, 10.4 * s);
        let (mr1x, mr1y) = rh(2.4 * s, 10.4 * s);
        let (mr0x, mr0y) = rh(7.2 * s, 8.8 * s);
        canvas.draw_capsule(ml0x, ml0y, ml1x, ml1y, 0.68 * s, pal.outline);
        canvas.draw_capsule(ml1x, ml1y, mr1x, mr1y, 0.7 * s, pal.outline);
        canvas.draw_capsule(mr1x, mr1y, mr0x, mr0y, 0.68 * s, pal.outline);
        if p.blep {
            // Super cute tiny Light Fury blep tongue peek (just like reference #6!)
            let (bx_t, by_t) = rh(0.0, 11.4 * s);
            canvas.fill_ellipse(bx_t, by_t, 2.3 * s, 2.1 * s, pal.mouth_in);
            canvas.fill_circle(bx_t - 0.5 * s, by_t - 0.4 * s, 0.7 * s, Color::rgba(255, 224, 234, 190));
        }
    }

    // --- 7. Playful state accents ---
    match state {
        CompanionState::Headpat => {
            let lift = (t * 2.2).sin().abs() * 5.0 * s;
            let hx = head_cx + 16.0 * s;
            let hy = head_cy - 19.0 * s - lift;
            let hc = Color::rgba(246, 128, 168, 240);
            canvas.fill_circle(hx - 2.3 * s, hy, 2.6 * s, hc);
            canvas.fill_circle(hx + 2.3 * s, hy, 2.6 * s, hc);
            canvas.fill_triangle(hx - 4.7 * s, hy + 0.8 * s, hx + 4.7 * s, hy + 0.8 * s, hx, hy + 6.0 * s, hc);
        }
        CompanionState::Biting | CompanionState::Angry => {
            // Fiery little anger spark puff beside head!
            let pulse = ((t * 14.0).sin() * 0.5 + 0.5) * 2.5 * s;
            let ax = head_cx + dir * 20.0 * s;
            let ay = head_cy - 14.0 * s;
            let ac = Color::rgba(255, 108, 128, 240);
            canvas.draw_capsule(ax - 3.0 * s - pulse, ay, ax + 3.0 * s + pulse, ay, 1.0 * s, ac);
            canvas.draw_capsule(ax, ay - 3.0 * s - pulse, ax, ay + 3.0 * s + pulse, 1.0 * s, ac);
        }
        CompanionState::Crying => {
            // Animated falling sparkling sky-blue tears!
            let tc = Color::rgba(112, 208, 255, 228);
            for side in [-1.0_f32, 1.0_f32] {
                for i in 0..2 {
                    let drop = (t * 2.2 + i as f32 * 0.5 + if side > 0.0 { 0.25 } else { 0.0 }).fract();
                    let tx = head_cx + side * (10.5 * s);
                    let ty = head_cy + 5.0 * s + drop * 15.0 * s;
                    canvas.fill_circle(tx, ty, (2.1 - drop * 0.7) * s, tc);
                }
            }
        }
        CompanionState::Tickle | CompanionState::Rolling => {
            for (ox, oy) in [(-24.0, -7.0), (25.0, -10.0), (21.0, 11.0)] {
                let pulse = ((t * 9.0 + ox).sin() * 0.5 + 0.5) * 2.2 * s;
                canvas.fill_circle(head_cx + ox * s, head_cy + oy * s, 1.3 * s + pulse, pal.eye_inner);
            }
        }
        CompanionState::Thinking => {
            for i in 0..3 {
                let phase = ((t * 3.5 + i as f32 * 0.8).sin() * 0.5 + 0.5).clamp(0.25, 1.0);
                canvas.fill_circle(
                    head_cx + (20.0 + i as f32 * 6.0) * s,
                    head_cy - (16.0 + i as f32 * 4.5) * s,
                    (2.0 + i as f32 * 1.0) * s,
                    Color::rgba(74, 178, 246, (phase * 230.0) as u8),
                );
            }
        }
        CompanionState::Singing | CompanionState::Dancing => {
            let nc = pal.eye_outer;
            for i in 0..2 {
                let phase = (t * 1.8 + i as f32 * 0.5).fract();
                let side = if i == 0 { -1.0 } else { 1.0 };
                let nx = head_cx + side * (22.0 * s) + (t * 4.0 + i as f32).sin() * 3.0 * s;
                let ny = head_cy - 8.0 * s - phase * 22.0 * s;
                canvas.fill_circle(nx, ny, 2.4 * s, nc);
                canvas.draw_capsule(nx + 2.0 * s, ny, nx + 2.0 * s, ny - 8.0 * s, 0.8 * s, nc);
                canvas.draw_capsule(nx + 2.0 * s, ny - 8.0 * s, nx + 5.8 * s, ny - 5.5 * s, 0.8 * s, nc);
            }
        }
        CompanionState::Sleeping | CompanionState::Yawning => {
            if state == CompanionState::Sleeping {
                let lift = (t * 1.5).sin() * 3.0 * s;
                let zx = head_cx + 19.0 * s;
                let zy = head_cy - 18.0 * s - lift;
                let zc = pal.eye_outer;
                canvas.draw_capsule(zx, zy, zx + 6.5 * s, zy, 1.0 * s, zc);
                canvas.draw_capsule(zx + 6.5 * s, zy, zx, zy + 6.5 * s, 1.0 * s, zc);
                canvas.draw_capsule(zx, zy + 6.5 * s, zx + 6.5 * s, zy + 6.5 * s, 1.0 * s, zc);
            }
        }
        // Soft white breeze streaks while soaring or zooming (no dark grey dots!)
        CompanionState::Flying | CompanionState::RunningBack => {
            let bc = Color::rgba(232, 244, 255, 165);
            for (i, oy) in [18.0_f32, 22.5, 16.0].iter().enumerate() {
                let phase = (t * 4.2 + i as f32 * 0.35).fract();
                let sx = body_cx - dir * (18.0 * s - phase * 24.0 * s);
                let sy = foot_y - 4.0 * s - (*oy - 18.0) * s;
                canvas.draw_capsule(sx - 6.0 * s, sy, sx + 6.0 * s, sy, 0.95 * s, bc);
            }
        }
        _ => {}
    }
}

/// Cute back-view turnaround: shows Laila's smooth white back, spine ridge,
/// folded dragon wings, wagging tail with split heart-fin, and a tiny side peek!
#[allow(clippy::too_many_arguments)]
fn draw_turn_around(
    canvas: &mut Canvas,
    cx: f32,
    foot_y: f32,
    s: f32,
    t: f32,
    dir: f32,
    pal: &Palette,
) {
    let bob = (t * 3.0).sin() * -1.4 * s;
    let sway = (t * 2.2).sin() * 1.8 * s;
    let wag = (t * 5.8).sin() * 7.5 * s;
    let wing_flutter = (t * 4.2).sin() * 3.2 * s;
    let body_cx = cx + sway;
    let body_cy = foot_y - 22.0 * s + bob;

    // Ground contact shadow
    canvas.fill_ellipse(
        cx,
        foot_y - 1.8 * s,
        22.0 * s,
        3.8 * s,
        Color::rgba(36, 52, 82, 48),
    );

    // Hind paws peeking at bottom edge
    for side in [-1.0_f32, 1.0_f32] {
        let px = body_cx + side * 11.8 * s;
        let py = body_cy + 17.6 * s;
        canvas.fill_ellipse_3d(px, py, 5.2 * s, 3.0 * s, pal.body, pal.body_hi, pal.body_lo);
        for k in [-1.0_f32, 0.0_f32, 1.0_f32] {
            canvas.fill_circle(px + k * 2.0 * s, py + 1.5 * s, 1.0 * s, pal.claw);
        }
    }

    // Smooth pure snow-white back & shoulders
    canvas.fill_ellipse_3d(body_cx, body_cy + 5.8 * s, 14.5 * s, 14.8 * s, pal.body, pal.body_hi, pal.body_lo);
    canvas.fill_ellipse_3d(body_cx, body_cy - 5.2 * s, 12.6 * s, 11.8 * s, pal.body, pal.body_hi, pal.body_lo);

    // Back-view dragon wings neatly arched & gently fluttering
    for side in [-1.0_f32, 1.0_f32] {
        let sh_x = body_cx + side * 7.5 * s;
        let sh_y = body_cy - 2.0 * s;
        let el_x = body_cx + side * 19.5 * s;
        let el_y = body_cy - 10.5 * s - wing_flutter * 0.5;
        let tip_x = body_cx + side * 34.0 * s;
        let tip_y = body_cy - 3.5 * s - wing_flutter;
        let mid_x = body_cx + side * 24.0 * s;
        let mid_y = body_cy + 4.5 * s - wing_flutter * 0.4;
        let bx = body_cx + side * 8.5 * s;
        let by = body_cy + 5.2 * s;

        canvas.fill_triangle(sh_x, sh_y, el_x, el_y, tip_x, tip_y, pal.wing);
        canvas.fill_triangle(el_x, el_y, tip_x, tip_y, mid_x, mid_y, pal.wing_sheen);
        canvas.fill_triangle(sh_x, sh_y, el_x, el_y, mid_x, mid_y, pal.wing);
        canvas.fill_triangle(sh_x, sh_y, mid_x, mid_y, bx, by, pal.wing_sheen);

        let rib = Color::rgba(156, 178, 214, 190);
        canvas.draw_capsule(tip_x, tip_y, mid_x, mid_y, 0.7 * s, rib);
        canvas.draw_capsule(mid_x, mid_y, bx, by, 0.7 * s, rib);
        canvas.draw_capsule(el_x, el_y, mid_x, mid_y, 0.75 * s, rib);
        canvas.draw_capsule(sh_x, sh_y, el_x, el_y, 2.4 * s, pal.body_lo);
        canvas.draw_capsule(sh_x, sh_y - 0.5 * s, el_x, el_y - 0.5 * s, 1.7 * s, pal.body_hi);
        canvas.draw_capsule(el_x, el_y, tip_x, tip_y, 1.7 * s, pal.body_lo);
    }

    // Delicate icy-blue dorsal ridge bumps along her spine
    for i in 0..4 {
        let ry = body_cy - 10.0 * s + i as f32 * 5.2 * s;
        canvas.fill_ellipse(body_cx, ry, 1.7 * s, 2.2 * s, pal.body_lo);
    }

    // Wagging foreground tail curving playfully out behind her!
    let t1x = body_cx;
    let t1y = body_cy + 10.5 * s;
    let t2x = body_cx + wag * 0.55;
    let t2y = body_cy + 14.5 * s;
    let t3x = body_cx + wag;
    let t3y = body_cy + 6.5 * s;
    canvas.draw_capsule(t1x, t1y, t2x, t2y, 4.2 * s, pal.body_lo);
    canvas.draw_capsule(t1x, t1y - 0.4 * s, t2x, t2y - 0.4 * s, 3.2 * s, pal.body);
    canvas.draw_capsule(t2x, t2y, t3x, t3y, 3.0 * s, pal.body_lo);
    canvas.draw_capsule(t2x, t2y - 0.4 * s, t3x, t3y - 0.4 * s, 2.1 * s, pal.body);

    // Split icy-pearl heart/feather tail fin
    let fin_top_l = (t3x - 7.5 * s, t3y - 7.5 * s);
    let fin_top_r = (t3x + 7.5 * s, t3y - 7.5 * s);
    let fin_mid = (t3x, t3y - 2.5 * s);
    canvas.fill_triangle(t3x, t3y, fin_top_l.0, fin_top_l.1, fin_mid.0, fin_mid.1, pal.wing);
    canvas.fill_triangle(t3x, t3y, fin_top_r.0, fin_top_r.1, fin_mid.0, fin_mid.1, pal.wing_sheen);
    canvas.draw_capsule(t3x, t3y, fin_top_l.0, fin_top_l.1, 0.7 * s, pal.outline);
    canvas.draw_capsule(t3x, t3y, fin_top_r.0, fin_top_r.1, 0.7 * s, pal.outline);

    // Back of pure snow-white head + wide curved ear-nubs (no eyes from behind!)
    let head_cx = body_cx + sway * 0.4;
    let head_cy = body_cy - 18.8 * s;
    for side in [-1.0_f32, 1.0_f32] {
        let e0x = head_cx + side * 11.2 * s;
        let e0y = head_cy - 8.5 * s;
        let e1x = head_cx + side * 11.6 * s;
        let e1y = head_cy - 16.5 * s;
        let e2x = head_cx + side * 8.4 * s;
        let e2y = head_cy - 18.4 * s;
        canvas.draw_capsule(e0x, e0y, e1x, e1y, 4.8 * s, pal.body_lo);
        canvas.draw_capsule(e1x, e1y, e2x, e2y, 4.1 * s, pal.body_lo);
        canvas.fill_circle(e2x, e2y, 4.1 * s, pal.body_lo);
        canvas.draw_capsule(e0x, e0y - 0.5 * s, e1x, e1y - 0.4 * s, 3.9 * s, pal.body);
        canvas.draw_capsule(e1x, e1y - 0.4 * s, e2x, e2y - 0.3 * s, 3.3 * s, pal.body);
        canvas.fill_circle(e2x, e2y - 0.3 * s, 3.3 * s, pal.body);

        let c0x = head_cx + side * 17.8 * s;
        let c0y = head_cy - 4.4 * s;
        let c1x = head_cx + side * 22.4 * s;
        let c1y = head_cy - 8.0 * s;
        canvas.draw_capsule(c0x, c0y, c1x, c1y, 3.1 * s, pal.body_lo);
        canvas.fill_circle(c1x, c1y, 3.1 * s, pal.body_lo);
        canvas.draw_capsule(c0x, c0y - 0.4 * s, c1x, c1y - 0.3 * s, 2.4 * s, pal.body);
        canvas.fill_circle(c1x, c1y - 0.3 * s, 2.4 * s, pal.body);
    }

    let hrx = 21.6 * s;
    let hry = 15.8 * s;
    canvas.fill_ellipse(head_cx, head_cy, hrx + 0.85 * s, hry + 0.85 * s, pal.body_lo);
    canvas.fill_ellipse_3d(head_cx, head_cy, hrx, hry, pal.body, pal.body_hi, pal.body_lo);

    // Matching festive Santa cap on back-view turnaround!
    draw_santa_cap(canvas, head_cx, head_cy, 0.0, s, dir);

    // Subtle sassy sparkle beside head when looking away
    let spx = head_cx - dir * 20.0 * s;
    let spy = head_cy - 10.0 * s;
    let pulse = ((t * 7.0).sin() * 0.5 + 0.5) * 1.4 * s;
    canvas.fill_circle(spx, spy, 1.4 * s + pulse, pal.eye_inner);
}

/// Sleek, miniature festive Santa cap perched jauntily on Laila's crown.
/// Built from smooth curved tapered cloth segments + continuous soft fur cuff (zero lumpy circles!).
fn draw_santa_cap(canvas: &mut Canvas, head_cx: f32, head_cy: f32, head_rot: f32, s: f32, dir: f32) {
    let rh = |ox: f32, oy: f32| -> (f32, f32) {
        rot_pt(head_cx + ox, head_cy + oy, head_cx, head_cy, head_rot)
    };
    let red_deep = Color::rgb(176, 26, 40);
    let red_main = Color::rgb(218, 40, 56);
    let red_hi = Color::rgb(248, 104, 114);
    let cuff_sh = Color::rgb(202, 216, 238);
    let cuff_hi = Color::rgb(252, 253, 255);

    // Subtle jaunty tilt off-center so both ear-nubs stay fully visible!
    let tilt = if dir >= 0.0 { 1.0_f32 } else { -1.0_f32 };

    // Soft curved velvet cloth built from tapering smooth capsules (base -> bend -> droop tip)
    let pts = [
        (0.0 * s, -12.8 * s, 7.6 * s),
        (tilt * 1.4 * s, -15.6 * s, 6.2 * s),
        (tilt * 3.8 * s, -18.0 * s, 4.7 * s),
        (tilt * 6.8 * s, -18.6 * s, 3.3 * s),
        (tilt * 9.5 * s, -16.8 * s, 2.0 * s),
    ];
    for i in 0..pts.len() - 1 {
        let (x0, y0, r0) = pts[i];
        let (x1, y1, r1) = pts[i + 1];
        let (a0x, a0y) = rh(x0, y0);
        let (a1x, a1y) = rh(x1, y1);
        let r_mid = (r0 + r1) * 0.5;
        canvas.draw_capsule(a0x, a0y + 0.5 * s, a1x, a1y + 0.5 * s, r_mid + 0.5 * s, red_deep);
        canvas.draw_capsule(a0x, a0y, a1x, a1y, r_mid, red_main);
    }
    // Delicate velvet top highlight along the curve
    let (h0x, h0y) = rh(tilt * 0.4 * s, -16.6 * s);
    let (h1x, h1y) = rh(tilt * 5.2 * s, -19.2 * s);
    canvas.draw_capsule(h0x, h0y, h1x, h1y, 1.15 * s, red_hi);

    // Smooth continuous white fur cuff resting cleanly on the crown
    let (clx, cly) = rh(-8.4 * s, -12.2 * s);
    let (crx, cry) = rh(8.4 * s, -12.2 * s);
    canvas.draw_capsule(clx, cly + 0.65 * s, crx, cry + 0.65 * s, 2.65 * s, cuff_sh);
    canvas.draw_capsule(clx, cly, crx, cry, 2.25 * s, cuff_hi);

    // Dainty round pom-pom dangling softly at the curved tip
    let (px, py) = rh(tilt * 10.6 * s, -15.6 * s);
    canvas.fill_circle(px, py + 0.5 * s, 2.85 * s, cuff_sh);
    canvas.fill_circle(px, py, 2.35 * s, cuff_hi);
}

/// Gentle drifting festive snowflakes around Laila (zero extra memory allocation!).
pub fn draw_snowfall(canvas: &mut Canvas, cx: f32, foot_y: f32, s: f32, t: f32) {
    let flake_count = 14;
    for i in 0..flake_count {
        let fi = i as f32;
        // Spread evenly horizontally around Laila (-58..+58 scaled units)
        let seed_x = ((fi * 37.0).sin() * 0.5) * 116.0 * s;
        let speed = 0.22 + (i % 4) as f32 * 0.06;
        let phase = (t * speed + fi * 0.19).fract();
        let sway = (t * (1.2 + (i % 3) as f32 * 0.35) + fi * 1.7).sin() * (5.5 * s);
        let fx = cx + seed_x + sway;
        let fy = (foot_y - 96.0 * s) + phase * (98.0 * s);
        let fade = (phase * std::f32::consts::PI).sin().clamp(0.0, 1.0);
        let r = (1.35 + (i % 3) as f32 * 0.65) * s;
        let alpha = (fade * 215.0) as u8;
        let col = if i % 3 == 0 {
            Color::rgba(208, 236, 255, alpha)
        } else {
            Color::rgba(255, 255, 255, alpha)
        };
        canvas.fill_circle(fx, fy, r, col);
        if i % 4 == 0 && r > 1.7 * s {
            let arm = r * 1.45;
            let sc = Color::rgba(232, 246, 255, (fade * 175.0) as u8);
            canvas.draw_capsule(fx - arm, fy, fx + arm, fy, 0.45 * s, sc);
            canvas.draw_capsule(fx, fy - arm, fx, fy + arm, 0.45 * s, sc);
        }
    }
}

/// Funny true taskbar peek: pure snow-white head, wide plump ear-nubs,
/// tiny gripping paws, and sparkling icy sky-cyan eyes peeking UP over the taskbar!
#[allow(clippy::too_many_arguments)]
fn draw_taskbar_peek(
    canvas: &mut Canvas,
    cx: f32,
    foot_y: f32,
    s: f32,
    t: f32,
    blink: bool,
    eye_look: (f32, f32),
    pal: &Palette,
) {
    let peek_lift = ((t * 1.8).sin() * 0.5 + 0.5) * 2.5 * s;
    let head_cy = foot_y - 4.0 * s - peek_lift;
    let head_rx = 21.6 * s;
    let head_ry = 15.8 * s;

    for side in [-1.0_f32, 1.0_f32] {
        let e0x = cx + side * 11.4 * s;
        let e0y = head_cy - 9.2 * s;
        let e1x = cx + side * 11.6 * s;
        let e1y = head_cy - 16.8 * s;
        let e2x = cx + side * 8.4 * s;
        let e2y = head_cy - 18.5 * s;
        canvas.draw_capsule(e0x, e0y, e1x, e1y, 4.8 * s, pal.body_lo);
        canvas.draw_capsule(e1x, e1y, e2x, e2y, 4.1 * s, pal.body_lo);
        canvas.fill_circle(e2x, e2y, 4.1 * s, pal.body_lo);
        canvas.draw_capsule(e0x, e0y - 0.5 * s, e1x, e1y - 0.4 * s, 3.9 * s, pal.body);
        canvas.draw_capsule(e1x, e1y - 0.4 * s, e2x, e2y - 0.3 * s, 3.3 * s, pal.body);
        canvas.fill_circle(e2x, e2y - 0.3 * s, 3.3 * s, pal.body);

        let c0x = cx + side * 18.0 * s;
        let c0y = head_cy - 4.6 * s;
        let c1x = cx + side * 22.6 * s;
        let c1y = head_cy - 8.2 * s;
        canvas.draw_capsule(c0x, c0y, c1x, c1y, 3.1 * s, pal.body_lo);
        canvas.fill_circle(c1x, c1y, 3.1 * s, pal.body_lo);
        canvas.draw_capsule(c0x, c0y - 0.4 * s, c1x, c1y - 0.3 * s, 2.4 * s, pal.body);
        canvas.fill_circle(c1x, c1y - 0.3 * s, 2.4 * s, pal.body);
    }

    canvas.fill_ellipse(cx, head_cy, head_rx + 0.85 * s, head_ry + 0.85 * s, pal.body_lo);
    canvas.fill_ellipse_3d(cx, head_cy, head_rx, head_ry, pal.body, pal.body_hi, pal.body_lo);

    draw_lightfury_eyes(
        canvas,
        cx,
        head_cy - 4.0 * s,
        s,
        CompanionState::Idle,
        blink,
        eye_look,
        0.0,
        pal,
    );

    for side in [-1.0_f32, 1.0_f32] {
        let px = cx + side * 13.5 * s;
        let py = foot_y - 1.5 * s;
        canvas.fill_ellipse(px, py, 4.7 * s, 2.9 * s, pal.body_lo);
        canvas.fill_ellipse_3d(px, py - 0.3 * s, 3.8 * s, 2.2 * s, pal.body, pal.body_hi, pal.body_lo);
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_lightfury_eyes(
    canvas: &mut Canvas,
    cx: f32,
    eye_y: f32,
    s: f32,
    state: CompanionState,
    blink: bool,
    eye_look: (f32, f32),
    slit_pupil: f32,
    pal: &Palette,
) {
    let eye_dx = 9.4 * s;
    if state == CompanionState::Sleeping || state == CompanionState::Yawning || blink {
        for side in [-1.0_f32, 1.0_f32] {
            let ex = cx + side * eye_dx;
            canvas.draw_capsule(ex - 4.6 * s, eye_y, ex, eye_y + 1.5 * s, 1.05 * s, pal.outline);
            canvas.draw_capsule(ex, eye_y + 1.5 * s, ex + 4.6 * s, eye_y, 1.05 * s, pal.outline);
        }
    } else if matches!(
        state,
        CompanionState::Reacting | CompanionState::Headpat | CompanionState::Tickle
    ) {
        for side in [-1.0_f32, 1.0_f32] {
            let ex = cx + side * eye_dx;
            canvas.draw_capsule(ex - 4.6 * s, eye_y + 1.6 * s, ex, eye_y - 2.4 * s, 1.25 * s, pal.eye_outer);
            canvas.draw_capsule(ex, eye_y - 2.4 * s, ex + 4.6 * s, eye_y + 1.6 * s, 1.25 * s, pal.eye_outer);
        }
    } else {
        let lx = eye_look.0.clamp(-1.0, 1.0) * 1.4 * s;
        let ly = eye_look.1.clamp(-1.0, 1.0) * 0.9 * s;
        // Smoothly morph pupil from huge adorable round (0.0) to fierce vertical dragon slit (1.0)!
        let pupil_rx = (3.85 - slit_pupil * 2.45) * s;
        let pupil_ry = (4.25 + slit_pupil * 0.55) * s;
        for side in [-1.0_f32, 1.0_f32] {
            let ex = cx + side * eye_dx;
            canvas.fill_ellipse(ex, eye_y, 6.5 * s, 6.3 * s, pal.body_lo);
            canvas.fill_ellipse_3d(
                ex,
                eye_y,
                5.8 * s,
                5.6 * s,
                pal.eye_outer,
                pal.eye_inner,
                Color::rgb(34, 132, 210),
            );
            canvas.fill_ellipse(ex + lx, eye_y + ly + 0.1 * s, pupil_rx, pupil_ry, pal.pupil);
            canvas.fill_circle(ex + lx - 1.6 * s, eye_y + ly - 1.7 * s, 1.9 * s, pal.shine);
            canvas.fill_circle(
                ex + lx + 1.4 * s,
                eye_y + ly + 1.5 * s,
                0.9 * s,
                Color::rgba(255, 255, 255, 240),
            );
            // Fierce angled brows when Angry or Biting!
            if matches!(state, CompanionState::Angry | CompanionState::Biting) {
                canvas.draw_capsule(
                    ex - side * 5.2 * s,
                    eye_y - 4.2 * s,
                    ex + side * 4.8 * s,
                    eye_y - 6.8 * s,
                    1.0 * s,
                    pal.outline,
                );
            }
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

/// Draws a sleek, unobtrusive floating mic dot centered at `(cx, cy)` with radius `r`.
pub fn draw_mic_button(
    canvas: &mut Canvas,
    cx: f32,
    cy: f32,
    r: f32,
    state: MicVisual,
    t: f32,
    level: f32,
) {
    let s = r / 14.5;

    if state == MicVisual::Recording {
        let base_pulse = ((t * 4.5).sin() * 0.5 + 0.5) * 2.8 * s;
        let audio_boost = level.clamp(0.0, 1.0) * 10.5 * s;
        canvas.fill_circle(cx, cy, r + base_pulse + audio_boost, Color::rgba(232, 92, 102, 72));
    }

    let shadow_a = if state == MicVisual::Idle { 22 } else { 46 };
    canvas.fill_circle(cx, cy + 1.3 * s, r + 0.3 * s, Color::rgba(52, 68, 98, shadow_a));

    let bg = match state {
        MicVisual::Idle => Color::rgba(82, 168, 232, 168),
        MicVisual::Recording => Color::rgba(228, 82, 92, 245),
        MicVisual::Busy => Color::rgba(110, 148, 204, 225),
    };
    let ring = match state {
        MicVisual::Idle => Color::rgba(255, 255, 255, 190),
        _ => Color::rgba(255, 255, 255, 238),
    };
    canvas.fill_circle(cx, cy, r, ring);
    canvas.fill_circle(cx, cy, r - 1.4 * s, bg);

    let fg = match state {
        MicVisual::Idle => Color::rgba(255, 255, 255, 235),
        _ => Color::rgb(255, 255, 255),
    };
    if state == MicVisual::Recording {
        canvas.fill_rounded_rect(cx - 4.6 * s, cy - 4.6 * s, 9.2 * s, 9.2 * s, 2.0 * s, fg);
    } else if state == MicVisual::Busy {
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
        canvas.fill_rounded_rect(cx - 3.2 * s, cy - 6.8 * s, 6.4 * s, 9.6 * s, 3.2 * s, fg);
        canvas.draw_capsule(cx - 5.2 * s, cy - 0.5 * s, cx - 3.6 * s, cy + 3.4 * s, 0.95 * s, fg);
        canvas.draw_capsule(cx + 5.2 * s, cy - 0.5 * s, cx + 3.6 * s, cy + 3.4 * s, 0.95 * s, fg);
        canvas.draw_capsule(cx - 3.6 * s, cy + 3.4 * s, cx + 3.6 * s, cy + 3.4 * s, 0.95 * s, fg);
        canvas.draw_capsule(cx, cy + 3.8 * s, cx, cy + 6.9 * s, 0.95 * s, fg);
        canvas.draw_capsule(cx - 3.2 * s, cy + 7.1 * s, cx + 3.2 * s, cy + 7.1 * s, 0.95 * s, fg);
    }
}
