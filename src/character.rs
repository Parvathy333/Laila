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
    Headpat,
    Tickle,
    Dancing,
    Flying,
}

/// Pearlescent white dragon palette (inspired by the Light Fury).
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
    pub crest_tint: Color,
}

impl Default for Palette {
    fn default() -> Self {
        Self {
            // Soft cool slate-blue outline (delicate porcelain look, never harsh black)
            outline: Color::rgb(96, 114, 146),
            // Pearlescent snow-white body
            body: Color::rgb(245, 248, 254),
            body_hi: Color::rgb(255, 255, 255),
            body_lo: Color::rgb(200, 214, 236),
            // Soft ice-white belly
            belly: Color::rgb(228, 238, 252),
            // Shimmering pale iridescent wings (blue-pink pearl tint)
            wing: Color::rgb(232, 238, 252),
            wing_sheen: Color::rgb(238, 224, 248),
            // Iconic sparkling icy sky-blue eyes
            eye_outer: Color::rgb(58, 166, 244),
            eye_inner: Color::rgb(174, 232, 255),
            pupil: Color::rgb(22, 42, 68),
            shine: Color::rgb(255, 255, 255),
            blush: Color::rgba(248, 164, 188, 130),
            // Subtle pearl-blue accent on inner crests & tail fin
            crest_tint: Color::rgb(214, 228, 250),
        }
    }
}

/// Draws Laila as a cute miniature pearlescent white dragon (Light Fury style).
/// Anchored around `cx` with feet resting on `foot_y`.
#[allow(clippy::too_many_arguments)] // Drawing primitive with explicit coordinates.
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

    // TRUE TASKBAR PEEK: Only the top of her pearlescent head, sleek white nubs,
    // tiny paws, and two big glowing icy-blue eyes peeking UP over the taskbar edge!
    if state == CompanionState::Peeking {
        draw_taskbar_peek(canvas, cx, foot_y, s, t, blink, eye_look, pal);
        return;
    }

    let breath = (t * 2.2).sin();

    let (bob, sway, squash, step, wing_lift, mouth_open) = match state {
        CompanionState::Idle => (
            breath * -0.7 * s,
            0.0,
            breath * 0.015,
            0.0,
            (t * 1.4).sin() * 1.4 * s,
            0.0,
        ),
        CompanionState::Walking => {
            let st = (t * 10.5).sin();
            (
                st.abs() * -4.6 * s,
                dir * 1.8 * s,
                (st.abs() - 0.5) * 0.09,
                st * dir,
                st.abs() * 4.0 * s,
                0.0,
            )
        }
        CompanionState::Talking => (
            (t * 7.5).sin().abs() * -1.8 * s,
            (t * 3.0).sin() * 0.8 * s,
            (t * 7.5).sin().abs() * 0.025,
            0.0,
            (t * 6.0).sin().abs() * 2.8 * s,
            ((t * 11.0).sin() * 0.5 + 0.5) * 0.78,
        ),
        CompanionState::Thinking => (
            -(t * 2.2).sin() * s,
            -1.4 * s,
            0.0,
            0.0,
            (t * 1.6).sin() * 1.2 * s,
            0.1,
        ),
        CompanionState::Reacting => (
            (t * 11.0).sin().abs() * -6.8 * s,
            (t * 5.5).sin() * 2.0 * s,
            (t * 11.0).sin() * 0.04,
            0.0,
            (t * 16.0).sin().abs() * 8.5 * s,
            0.88,
        ),
        CompanionState::Sleeping => (breath * 0.8 * s, 1.5 * s, breath * 0.02, 0.0, -1.8 * s, 0.0),
        CompanionState::Stretching => (
            ((t * 2.6).sin() * 0.5 + 0.5) * -4.8 * s,
            (t * 1.3).sin() * 2.0 * s,
            0.06,
            0.0,
            8.0 * s,
            0.22,
        ),
        CompanionState::Exercising => {
            let hop = (t * 9.5).sin();
            (
                hop.abs() * -8.5 * s,
                hop * 1.8 * s,
                (hop.abs() - 0.5) * 0.1,
                hop * 0.8,
                hop.abs() * 9.5 * s,
                0.5,
            )
        }
        CompanionState::Singing => (
            (t * 4.5).sin().abs() * -3.2 * s,
            (t * 2.25).sin() * 2.6 * s,
            0.02,
            0.0,
            (t * 6.5).sin().abs() * 5.5 * s,
            (t * 7.0).sin() * 0.35 + 0.5,
        ),
        CompanionState::Headpat => (
            (t * 4.5).sin().abs() * -1.3 * s,
            (t * 4.5).sin() * 2.0 * s,
            -0.06,
            0.0,
            (t * 8.0).sin().abs() * 4.5 * s,
            0.18,
        ),
        CompanionState::Tickle => {
            let wig = (t * 14.0).sin();
            (
                wig.abs() * -4.2 * s,
                wig * 3.4 * s,
                wig * 0.06,
                wig * 0.5,
                wig.abs() * 9.5 * s,
                0.9,
            )
        }
        CompanionState::Dancing => {
            let beat = (t * 9.0).sin();
            (
                beat.abs() * -6.8 * s,
                (t * 4.5).sin() * 4.8 * s,
                beat * 0.065,
                beat * 1.1,
                beat.abs() * 10.5 * s,
                0.65,
            )
        }
        CompanionState::Flying => {
            let flap = (t * 16.0).sin();
            let hover = (t * 2.8).sin() * 4.5 * s;
            (
                -16.0 * s + hover,
                (t * 2.1).sin() * 4.2 * s,
                flap * 0.03,
                0.0,
                flap * 12.0 * s + 6.0 * s,
                0.35,
            )
        }
        CompanionState::Peeking => (0.0, 0.0, 0.0, 0.0, 0.0, 0.0),
    };

    // Soft grounded shadow
    let shadow_rx = (19.5 * s + bob * 0.4).max(12.5 * s);
    canvas.fill_ellipse(
        cx,
        foot_y - 2.0 * s,
        shadow_rx,
        3.8 * s,
        Color::rgba(52, 68, 98, 42),
    );

    let body_cx = cx + sway;
    let body_cy = foot_y - 21.0 * s + bob;

    // --- 1. Graceful white curling tail with split heart-shaped fin tip ---
    let tail_sway = (t * 2.6).sin() * 3.2 * s;
    let tail_dir = -dir;
    let t1x = body_cx + tail_dir * 13.0 * s;
    let t1y = body_cy + 11.5 * s;
    let t2x = body_cx + tail_dir * 25.0 * s;
    let t2y = body_cy + 8.5 * s + tail_sway * 0.5;
    let t3x = body_cx + tail_dir * 32.0 * s;
    let t3y = body_cy + 1.0 * s + tail_sway;
    canvas.draw_capsule(t1x, t1y, t2x, t2y, 4.3 * s, pal.outline);
    canvas.draw_capsule(t2x, t2y, t3x, t3y, 3.1 * s, pal.outline);
    canvas.draw_capsule(t1x, t1y, t2x, t2y, 3.1 * s, pal.body);
    canvas.draw_capsule(t2x, t2y, t3x, t3y, 2.0 * s, pal.body);
    // Seamless heart-shaped pearlescent tail fin (single flowing silhouette)
    let fx = t3x + tail_dir * 3.0 * s;
    let fy = t3y - 0.8 * s;
    canvas.fill_triangle(
        t3x - tail_dir * 2.0 * s,
        t3y,
        fx + tail_dir * 6.0 * s,
        fy - 4.8 * s,
        fx + tail_dir * 4.5 * s,
        fy + 4.8 * s,
        pal.outline,
    );
    canvas.fill_circle(fx + tail_dir * 4.5 * s, fy - 2.6 * s, 3.0 * s, pal.outline);
    canvas.fill_circle(fx + tail_dir * 3.8 * s, fy + 2.4 * s, 2.8 * s, pal.outline);
    canvas.fill_triangle(
        t3x - tail_dir * 0.8 * s,
        t3y,
        fx + tail_dir * 4.8 * s,
        fy - 3.6 * s,
        fx + tail_dir * 3.5 * s,
        fy + 3.6 * s,
        pal.body_hi,
    );
    canvas.fill_circle(fx + tail_dir * 4.1 * s, fy - 2.2 * s, 2.1 * s, pal.body_hi);
    canvas.fill_circle(
        fx + tail_dir * 3.4 * s,
        fy + 2.1 * s,
        1.9 * s,
        pal.crest_tint,
    );

    // --- 2. Bigger, fluffier, expressive lifted pearlescent wings ---
    for side in [-1.0_f32, 1.0_f32] {
        let wx = body_cx + side * 10.5 * s;
        let wy = body_cy + 1.0 * s;
        let tip_x = body_cx + side * (31.5 * s + wing_lift * 0.65);
        let tip_y = body_cy - 11.5 * s - wing_lift * 0.9;
        let mid_x = body_cx + side * 26.0 * s;
        let mid_y = body_cy + 2.5 * s - wing_lift * 0.4;
        let low_x = body_cx + side * 20.5 * s;
        let low_y = body_cy + 9.2 * s - wing_lift * 0.2;
        canvas.fill_triangle(wx, wy, tip_x, tip_y, mid_x, mid_y, pal.outline);
        canvas.fill_triangle(wx, wy, mid_x, mid_y, low_x, low_y, pal.outline);
        canvas.fill_circle(
            tip_x - side * 1.2 * s,
            tip_y + 1.2 * s,
            3.1 * s,
            pal.outline,
        );
        canvas.fill_triangle(
            wx + side * 0.8 * s,
            wy + 0.5 * s,
            tip_x - side * 1.6 * s,
            tip_y + 1.8 * s,
            mid_x - side * 1.2 * s,
            mid_y - 0.5 * s,
            pal.wing,
        );
        canvas.fill_triangle(
            wx + side * 0.8 * s,
            wy + 0.8 * s,
            mid_x - side * 1.2 * s,
            mid_y - 0.3 * s,
            low_x - side * 1.0 * s,
            low_y - 1.2 * s,
            pal.wing_sheen,
        );
        canvas.draw_capsule(
            wx,
            wy,
            tip_x - side * 1.0 * s,
            tip_y + 1.0 * s,
            2.0 * s,
            pal.outline,
        );
        canvas.draw_capsule(
            wx,
            wy,
            tip_x - side * 1.0 * s,
            tip_y + 1.0 * s,
            1.05 * s,
            pal.body_hi,
        );
    }

    // --- 3. Cute rounded white dragon paws ---
    let foot_y_base = foot_y - 4.8 * s + bob * 0.25;
    let l_off = step * 4.2 * s;
    let r_off = -step * 4.2 * s;
    for (fx, lift) in [
        (body_cx - 7.4 * s + l_off, (-step).max(0.0) * 1.8 * s),
        (body_cx + 7.4 * s + r_off, step.max(0.0) * 1.8 * s),
    ] {
        canvas.fill_ellipse(fx, foot_y_base - lift, 6.0 * s, 4.3 * s, pal.outline);
        canvas.fill_ellipse_3d(
            fx,
            foot_y_base - lift - 0.4 * s,
            4.8 * s,
            3.2 * s,
            pal.body,
            pal.body_hi,
            pal.body_lo,
        );
    }

    // --- 4. Sleek, plump porcelain-white dragon body ---
    let body_rx = 15.2 * s * (1.0 + squash * 0.55);
    let body_ry = 13.8 * s * (1.0 - squash * 0.45);
    canvas.fill_ellipse(
        body_cx,
        body_cy + 7.0 * s,
        body_rx + 1.4 * s,
        body_ry + 1.4 * s,
        pal.outline,
    );
    canvas.fill_ellipse_3d(
        body_cx,
        body_cy + 7.0 * s,
        body_rx,
        body_ry,
        pal.body,
        pal.body_hi,
        pal.body_lo,
    );
    canvas.fill_ellipse_3d(
        body_cx,
        body_cy + 8.6 * s,
        8.8 * s,
        8.2 * s,
        pal.belly,
        pal.body_hi,
        pal.body_lo,
    );

    // Cute tiny front paws resting gently on tummy
    for side in [-1.0_f32, 1.0_f32] {
        let ax0 = body_cx + side * 11.4 * s;
        let ay0 = body_cy + 2.5 * s;
        let ax1 = body_cx + side * 9.5 * s;
        let ay1 = if state == CompanionState::Stretching {
            body_cy - 5.5 * s
        } else {
            body_cy + 9.4 * s
        };
        canvas.draw_capsule(ax0, ay0, ax1, ay1, 3.6 * s, pal.outline);
        canvas.draw_capsule(ax0, ay0, ax1, ay1, 2.5 * s, pal.body);
    }

    // --- 5. Smooth iconic Light Fury head (sleek rounded ear-nubs, glowing sky-blue eyes!) ---
    let head_cy = body_cy - 17.5 * s;
    let head_rx = 22.0 * s * (1.0 - squash * 0.25);
    let head_ry = 16.8 * s * (1.0 + squash * 0.25);

    // Sleek tapered swept-back Light Fury ear-crests (graceful, never pill-tubey!)
    for side in [-1.0_f32, 1.0_f32] {
        // Upper flowing swept-back ear-fin
        let h_bx = body_cx + side * 9.0 * s;
        let h_by = head_cy - 11.2 * s;
        let h_tx = body_cx + side * 22.8 * s;
        let h_ty = head_cy - 17.8 * s;
        let h_mx = body_cx + side * 15.5 * s;
        let h_my = head_cy - 8.2 * s;
        canvas.fill_triangle(h_bx, h_by, h_tx, h_ty, h_mx, h_my, pal.outline);
        canvas.fill_circle(h_tx - side * 1.2 * s, h_ty + 0.6 * s, 2.3 * s, pal.outline);
        canvas.fill_triangle(
            h_bx + side * 1.0 * s,
            h_by + 0.3 * s,
            h_tx - side * 1.5 * s,
            h_ty + 0.9 * s,
            h_mx - side * 0.5 * s,
            h_my - 0.8 * s,
            pal.body,
        );
        canvas.draw_capsule(
            h_bx + side * 1.2 * s,
            h_by - 0.2 * s,
            h_tx - side * 1.6 * s,
            h_ty + 0.7 * s,
            1.0 * s,
            pal.body_hi,
        );

        // Smaller lower cheek-fin
        let c_bx = body_cx + side * 17.5 * s;
        let c_by = head_cy - 3.6 * s;
        let c_tx = body_cx + side * 25.0 * s;
        let c_ty = head_cy - 6.8 * s;
        let c_mx = body_cx + side * 20.0 * s;
        let c_my = head_cy - 0.2 * s;
        canvas.fill_triangle(c_bx, c_by, c_tx, c_ty, c_mx, c_my, pal.outline);
        canvas.fill_triangle(
            c_bx + side * 0.6 * s,
            c_by + 0.3 * s,
            c_tx - side * 1.2 * s,
            c_ty + 0.6 * s,
            c_mx - side * 0.4 * s,
            c_my - 0.7 * s,
            pal.crest_tint,
        );
    }

    // Main smooth pearlescent head
    canvas.fill_ellipse(
        body_cx,
        head_cy,
        head_rx + 1.4 * s,
        head_ry + 1.4 * s,
        pal.outline,
    );
    canvas.fill_ellipse_3d(
        body_cx,
        head_cy,
        head_rx,
        head_ry,
        pal.body,
        pal.body_hi,
        pal.body_lo,
    );

    // Subtle iridescent white crown sheen
    canvas.fill_ellipse(
        body_cx - 4.0 * s,
        head_cy - 10.5 * s,
        9.5 * s,
        2.8 * s,
        Color::rgba(255, 255, 255, 210),
    );

    // Delicate blush (brighter during Headpat / Tickle)
    let blush_col = if matches!(state, CompanionState::Headpat | CompanionState::Tickle) {
        Color::rgba(250, 146, 174, 200)
    } else {
        pal.blush
    };
    canvas.fill_ellipse(
        body_cx - 13.8 * s,
        head_cy + 5.2 * s,
        3.9 * s,
        2.0 * s,
        blush_col,
    );
    canvas.fill_ellipse(
        body_cx + 13.8 * s,
        head_cy + 5.2 * s,
        3.9 * s,
        2.0 * s,
        blush_col,
    );

    // Big iconic Light Fury icy sky-blue eyes with cursor tracking!
    draw_lightfury_eyes(
        canvas,
        body_cx,
        head_cy - 0.8 * s,
        s,
        state,
        blink,
        eye_look,
        pal,
    );

    // Tiny delicate nostrils
    canvas.fill_circle(body_cx - 2.2 * s, head_cy + 5.6 * s, 0.85 * s, pal.outline);
    canvas.fill_circle(body_cx + 2.2 * s, head_cy + 5.6 * s, 0.85 * s, pal.outline);

    // Sweet wide smile
    let my = head_cy + 9.2 * s;
    if mouth_open > 0.25 {
        canvas.fill_ellipse(
            body_cx,
            my + 0.5 * s,
            4.8 * s,
            (1.5 + mouth_open * 2.3) * s,
            pal.outline,
        );
        canvas.fill_ellipse(
            body_cx,
            my + 0.8 * s,
            3.4 * s,
            (0.9 + mouth_open * 1.5) * s,
            Color::rgb(240, 146, 168),
        );
    } else if state == CompanionState::Thinking {
        canvas.fill_circle(body_cx + 1.4 * s, my + 0.2 * s, 1.4 * s, pal.outline);
    } else {
        canvas.draw_capsule(
            body_cx - 4.8 * s,
            my - 0.6 * s,
            body_cx,
            my + 1.4 * s,
            0.9 * s,
            pal.outline,
        );
        canvas.draw_capsule(
            body_cx,
            my + 1.4 * s,
            body_cx + 4.8 * s,
            my - 0.6 * s,
            0.9 * s,
            pal.outline,
        );
    }

    // --- 6. Playful floating state accents ---
    match state {
        CompanionState::Headpat => {
            let lift = (t * 2.2).sin().abs() * 5.0 * s;
            let hx = body_cx + 16.0 * s;
            let hy = head_cy - 19.0 * s - lift;
            let hc = Color::rgba(246, 128, 158, 240);
            canvas.fill_circle(hx - 2.3 * s, hy, 2.6 * s, hc);
            canvas.fill_circle(hx + 2.3 * s, hy, 2.6 * s, hc);
            canvas.fill_triangle(
                hx - 4.7 * s,
                hy + 0.8 * s,
                hx + 4.7 * s,
                hy + 0.8 * s,
                hx,
                hy + 6.0 * s,
                hc,
            );
        }
        CompanionState::Tickle => {
            for (ox, oy) in [(-24.0, -7.0), (25.0, -10.0), (21.0, 11.0)] {
                let pulse = ((t * 9.0 + ox).sin() * 0.5 + 0.5) * 2.2 * s;
                canvas.fill_circle(
                    body_cx + ox * s,
                    head_cy + oy * s,
                    1.4 * s + pulse,
                    pal.eye_inner,
                );
            }
        }
        CompanionState::Thinking => {
            for i in 0..3 {
                let phase = ((t * 3.5 + i as f32 * 0.8).sin() * 0.5 + 0.5).clamp(0.25, 1.0);
                canvas.fill_circle(
                    body_cx + (20.0 + i as f32 * 6.0) * s,
                    head_cy - (16.0 + i as f32 * 4.5) * s,
                    (2.0 + i as f32 * 1.0) * s,
                    Color::rgba(74, 178, 246, (phase * 230.0) as u8),
                );
            }
        }
        CompanionState::Singing => {
            let nc = pal.eye_outer;
            for i in 0..2 {
                let phase = (t * 1.6 + i as f32 * 0.5).fract();
                let nx =
                    body_cx + (19.0 + i as f32 * 10.0) * s + (t * 3.0 + i as f32).sin() * 3.2 * s;
                let ny = head_cy - 10.0 * s - phase * 22.0 * s;
                canvas.fill_circle(nx, ny, 2.5 * s, nc);
                canvas.draw_capsule(nx + 2.0 * s, ny, nx + 2.0 * s, ny - 8.0 * s, 0.85 * s, nc);
                canvas.draw_capsule(
                    nx + 2.0 * s,
                    ny - 8.0 * s,
                    nx + 6.0 * s,
                    ny - 5.5 * s,
                    0.85 * s,
                    nc,
                );
            }
        }
        CompanionState::Sleeping => {
            let lift = (t * 1.5).sin() * 3.0 * s;
            let zx = body_cx + 19.0 * s;
            let zy = head_cy - 18.0 * s - lift;
            let zc = pal.eye_outer;
            canvas.draw_capsule(zx, zy, zx + 6.5 * s, zy, 1.05 * s, zc);
            canvas.draw_capsule(zx + 6.5 * s, zy, zx, zy + 6.5 * s, 1.05 * s, zc);
            canvas.draw_capsule(zx, zy + 6.5 * s, zx + 6.5 * s, zy + 6.5 * s, 1.05 * s, zc);
        }
        CompanionState::Dancing => {
            let nc = pal.eye_outer;
            for i in 0..2 {
                let phase = (t * 2.2 + i as f32 * 0.5).fract();
                let side = if i == 0 { -1.0 } else { 1.0 };
                let nx = body_cx + side * (22.0 * s) + (t * 5.0 + i as f32).sin() * 3.0 * s;
                let ny = head_cy - 8.0 * s - phase * 22.0 * s;
                canvas.fill_circle(nx, ny, 2.5 * s, nc);
                canvas.draw_capsule(nx + 2.0 * s, ny, nx + 2.0 * s, ny - 8.0 * s, 0.85 * s, nc);
                canvas.draw_capsule(
                    nx + 2.0 * s,
                    ny - 8.0 * s,
                    nx + 6.0 * s,
                    ny - 5.5 * s,
                    0.85 * s,
                    nc,
                );
            }
            for (ox, oy) in [(-24.0, 6.0), (25.0, 4.0)] {
                let pulse = ((t * 10.0 + ox).sin() * 0.5 + 0.5) * 2.0 * s;
                canvas.fill_circle(
                    body_cx + ox * s,
                    head_cy + oy * s,
                    1.2 * s + pulse,
                    pal.eye_inner,
                );
            }
        }
        CompanionState::Flying => {
            // Soft breezy cloud puffs trailing underneath while soaring!
            for (ox, oy) in [(-12.0, 22.0), (0.0, 24.0), (12.0, 21.0)] {
                let drift = ((t * 4.0 + ox).sin() * 0.5 + 0.5) * 3.0 * s;
                canvas.fill_circle(
                    body_cx + ox * s,
                    foot_y - 6.0 * s - drift + (oy - 22.0) * s,
                    3.2 * s,
                    Color::rgba(220, 238, 255, 130),
                );
            }
        }
        _ => {}
    }
}

/// Funny true taskbar peek: ONLY the top of her pearlescent white head, sleek nubs,
/// tiny gripping paws, and two big glowing icy sky-blue eyes peeking UP over the taskbar!
#[allow(clippy::too_many_arguments)] // Drawing primitive with explicit coordinates.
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
    let head_rx = 22.0 * s;
    let head_ry = 16.8 * s;

    for side in [-1.0_f32, 1.0_f32] {
        let h0x = cx + side * 10.0 * s;
        let h0y = head_cy - 10.5 * s;
        let h1x = cx + side * 21.0 * s;
        let h1y = head_cy - 18.0 * s;
        canvas.draw_capsule(h0x, h0y, h1x, h1y, 5.1 * s, pal.outline);
        canvas.draw_capsule(h0x, h0y, h1x, h1y, 3.9 * s, pal.body);
        canvas.draw_capsule(
            h0x + side * 1.4 * s,
            h0y - 1.2 * s,
            h1x - side * 1.2 * s,
            h1y + 0.8 * s,
            1.4 * s,
            pal.body_hi,
        );
    }

    canvas.fill_ellipse(
        cx,
        head_cy,
        head_rx + 1.4 * s,
        head_ry + 1.4 * s,
        pal.outline,
    );
    canvas.fill_ellipse_3d(
        cx,
        head_cy,
        head_rx,
        head_ry,
        pal.body,
        pal.body_hi,
        pal.body_lo,
    );

    draw_lightfury_eyes(
        canvas,
        cx,
        head_cy - 4.2 * s,
        s,
        CompanionState::Idle,
        blink,
        eye_look,
        pal,
    );

    for side in [-1.0_f32, 1.0_f32] {
        let px = cx + side * 13.5 * s;
        let py = foot_y - 1.5 * s;
        canvas.fill_ellipse(px, py, 4.5 * s, 2.9 * s, pal.outline);
        canvas.fill_ellipse(px, py, 3.4 * s, 2.0 * s, pal.body);
    }
}

#[allow(clippy::too_many_arguments)] // Drawing primitive with explicit coordinates.
fn draw_lightfury_eyes(
    canvas: &mut Canvas,
    cx: f32,
    eye_y: f32,
    s: f32,
    state: CompanionState,
    blink: bool,
    eye_look: (f32, f32),
    pal: &Palette,
) {
    let eye_dx = 8.8 * s;
    if state == CompanionState::Sleeping || blink {
        for side in [-1.0_f32, 1.0_f32] {
            let ex = cx + side * eye_dx;
            canvas.draw_capsule(
                ex - 4.4 * s,
                eye_y,
                ex,
                eye_y + 1.5 * s,
                1.15 * s,
                pal.outline,
            );
            canvas.draw_capsule(
                ex,
                eye_y + 1.5 * s,
                ex + 4.4 * s,
                eye_y,
                1.15 * s,
                pal.outline,
            );
        }
    } else if matches!(
        state,
        CompanionState::Reacting | CompanionState::Headpat | CompanionState::Tickle
    ) {
        for side in [-1.0_f32, 1.0_f32] {
            let ex = cx + side * eye_dx;
            canvas.draw_capsule(
                ex - 4.5 * s,
                eye_y + 1.6 * s,
                ex,
                eye_y - 2.3 * s,
                1.35 * s,
                pal.eye_outer,
            );
            canvas.draw_capsule(
                ex,
                eye_y - 2.3 * s,
                ex + 4.5 * s,
                eye_y + 1.6 * s,
                1.35 * s,
                pal.eye_outer,
            );
        }
    } else {
        let lx = eye_look.0.clamp(-1.0, 1.0) * 1.5 * s;
        let ly = eye_look.1.clamp(-1.0, 1.0) * 1.1 * s;
        for side in [-1.0_f32, 1.0_f32] {
            let ex = cx + side * eye_dx;
            canvas.fill_ellipse(ex, eye_y, 5.5 * s, 5.8 * s, pal.outline);
            canvas.fill_ellipse_3d(
                ex,
                eye_y,
                4.6 * s,
                4.9 * s,
                pal.eye_outer,
                pal.eye_inner,
                pal.eye_outer,
            );
            canvas.fill_ellipse(ex + lx, eye_y + ly, 2.9 * s, 3.4 * s, pal.pupil);
            canvas.fill_circle(ex + lx - 1.2 * s, eye_y + ly - 1.4 * s, 1.6 * s, pal.shine);
            canvas.fill_circle(
                ex + lx + 1.2 * s,
                eye_y + ly + 1.5 * s,
                0.8 * s,
                Color::rgba(255, 255, 255, 220),
            );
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
        canvas.fill_circle(
            cx,
            cy,
            r + base_pulse + audio_boost,
            Color::rgba(232, 92, 102, 72),
        );
    }

    let shadow_a = if state == MicVisual::Idle { 22 } else { 46 };
    canvas.fill_circle(
        cx,
        cy + 1.3 * s,
        r + 0.3 * s,
        Color::rgba(52, 68, 98, shadow_a),
    );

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
        canvas.fill_rounded_rect(cx - 2.6 * s, cy - 6.6 * s, 5.2 * s, 8.2 * s, 2.6 * s, fg);
        canvas.draw_capsule(
            cx - 4.8 * s,
            cy - 0.5 * s,
            cx - 4.8 * s,
            cy + 1.6 * s,
            0.95 * s,
            fg,
        );
        canvas.draw_capsule(
            cx + 4.8 * s,
            cy - 0.5 * s,
            cx + 4.8 * s,
            cy + 1.6 * s,
            0.95 * s,
            fg,
        );
        canvas.draw_capsule(cx - 4.8 * s, cy + 1.6 * s, cx, cy + 3.8 * s, 0.95 * s, fg);
        canvas.draw_capsule(cx + 4.8 * s, cy + 1.6 * s, cx, cy + 3.8 * s, 0.95 * s, fg);
        canvas.draw_capsule(cx, cy + 3.8 * s, cx, cy + 6.8 * s, 0.95 * s, fg);
        canvas.draw_capsule(
            cx - 3.2 * s,
            cy + 6.8 * s,
            cx + 3.2 * s,
            cy + 6.8 * s,
            0.95 * s,
            fg,
        );
    }
}
