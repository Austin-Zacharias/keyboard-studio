use super::{Effect, EffectContext, EffectMeta};
use crate::audio::BeatDetector;
use crate::frame::{fire_color, palette, Frame, Rgb, BLACK, LAMP_COUNT, WHITE};
use crate::geometry::*;
use crate::math_util::{glow, noise, smooth};
use rand::Rng;

fn band_at(bands: &[f64], pos: f64) -> f64 {
    if bands.is_empty() { return 0.0; }
    if bands.len() == 1 { return bands[0]; }
    let f = pos.clamp(0.0, 1.0) * (bands.len() - 1) as f64;
    let i = (f as usize).min(bands.len() - 2);
    bands[i] + (bands[i + 1] - bands[i]) * (f - i as f64)
}

// ── Music Base Helper ───────────────────────────────────────────────────────
struct MusicWrapper<F>
where
    F: FnMut(&mut Frame, &EffectContext, &[f64], bool, f64, f64, f64, f64) + Send,
{
    meta: EffectMeta,
    band_count: usize,
    beat_det: BeatDetector,
    smooth_level: f64,
    smooth_bass: f64,
    draw_fn: F,
}

impl<F> Effect for MusicWrapper<F>
where
    F: FnMut(&mut Frame, &EffectContext, &[f64], bool, f64, f64, f64, f64) + Send,
{
    fn meta(&self) -> EffectMeta { self.meta.clone() }
    fn reset(&mut self) { self.beat_det.reset(); self.smooth_level = 0.0; self.smooth_bass = 0.0; }
    fn render(&mut self, frame: &mut Frame, ctx: &mut EffectContext) {
        let bands = ctx.audio.get_bands(self.band_count);
        let real = ctx.dt.clamp(0.0, 0.1);
        let dt = real * ctx.settings.speed;
        self.smooth_level += (ctx.audio.level - self.smooth_level) * (1.0 - (-real / 0.35).exp());
        self.smooth_bass += (ctx.audio.bass - self.smooth_bass) * (1.0 - (-real / 0.08).exp());
        let beat = self.beat_det.update(ctx.audio.bass, real, &ctx.audio.cfg);
        (self.draw_fn)(frame, ctx, &bands, beat, dt, real, self.smooth_level, self.smooth_bass);
    }
}

fn music_fx<F>(id: &'static str, name: &'static str, cat: &'static str, band_count: usize, draw_fn: F) -> Box<dyn Effect>
where
    F: FnMut(&mut Frame, &EffectContext, &[f64], bool, f64, f64, f64, f64) + Send + 'static,
{
    Box::new(MusicWrapper {
        meta: EffectMeta { id, name, category: cat, uses_audio: true, uses_keys: false, works_as_overlay: false },
        band_count,
        beat_det: BeatDetector::new(),
        smooth_level: 0.0,
        smooth_bass: 0.0,
        draw_fn,
    })
}

pub fn create_audio_fx(id: &str) -> Option<Box<dyn Effect>> {
    Some(match id {
        // ── RaptorSense Music Collection (14) ──
        "mus-spectrum" => music_fx("mus-spectrum", "Equalizer 2 (Classic)", "Music", GRID_COLUMNS, |frame, ctx, bands, _, _, _, _, _| {
            frame.clear();
            for c in 0..LAMP_COUNT {
                let lit = (bands[key_col(c)] * GRID_ROWS as f64 - (GRID_ROWS - 1 - key_row(c)) as f64).clamp(0.0, 1.0);
                if lit > 0.0 { frame.cells[c] = ctx.blend((GRID_ROWS - 1 - key_row(c)) as f64 / 5.0, key_u(c)).scale(lit); }
            }
        }),
        "mus-bass-pulse" => music_fx("mus-bass-pulse", "Bass Pulse", "Music", 16, |frame, ctx, _, _, _, _, _, bass| {
            frame.fill(ctx.blend(bass, 0.5).scale(0.12 + 0.88 * bass));
        }),
        "mus-vu" => {
            let mut peak = 0.0f64;
            music_fx("mus-vu", "VU Meter", "Music", 16, move |frame, ctx, _, _, _, real, level, bass| {
                let lvl = (bass * 0.6 + level * 0.6).clamp(0.0, 1.0);
                peak = lvl.max(peak - real * 0.4);
                let half = WIDTH_PITCH / 2.0;
                let stops = [Rgb::new(0, 220, 60), Rgb::new(255, 220, 0), Rgb::new(255, 30, 0)];
                for c in 0..LAMP_COUNT {
                    let from = (key_x(c) - half).abs() / half;
                    let col = if ctx.settings.auto_color { Rgb::from_hsv(from * 240.0 + ctx.time * 30.0, 1.0, 1.0) } else { palette(from, &stops) };
                    frame.cells[c] = Rgb::max(col.scale(smooth(lvl + 0.03, lvl - 0.03, from)), WHITE.scale(glow(from - peak, 0.04) * 0.8));
                }
            })
        }
        "mus-mirror" => music_fx("mus-mirror", "Equalizer 3 (Mirrored)", "Music", 16, |frame, ctx, bands, _, _, _, _, _| {
            let mid = HEIGHT_PITCH / 2.0;
            for c in 0..LAMP_COUNT {
                let u = key_u(c); let fm = (key_y(c) - mid).abs();
                frame.cells[c] = ctx.blend(fm / mid, u).scale((band_at(bands, u) * mid * 1.15 - fm + 0.5).clamp(0.0, 1.0));
            }
        }),
        "mus-spectrogram" => {
            let mut hist = [[0.0f64; 6]; 16];
            let mut clock = 0.0f64;
            music_fx("mus-spectrogram", "Spectrogram", "Music", 16, move |frame, ctx, bands, _, _, real, _, _| {
                clock += real;
                while clock >= 0.06 {
                    clock -= 0.06;
                    for c in 0..16 { for r in (1..6).rev() { hist[c][r] = hist[c][r - 1]; } hist[c][0] = bands[c]; }
                }
                for c in 0..LAMP_COUNT {
                    let v = hist[key_col(c)][key_row(c)];
                    frame.cells[c] = if ctx.settings.auto_color { Rgb::from_hsv(240.0 - v * 240.0, 1.0, 1.0).scale((v * 1.5).min(1.0)) } else { fire_color(v * 1.1) };
                }
            })
        }
        "mus-beat-rings" => {
            let mut rings: Vec<(f64, f64)> = Vec::new();
            let mut t = 0.0f64; let mut hue = 0.0f64;
            music_fx("mus-beat-rings", "Beat Rings", "Music", 16, move |frame, ctx, _, beat, _, real, level, _| {
                t += real;
                if beat { rings.push((t, hue)); hue += 47.0; }
                rings.retain(|r| t - r.0 <= 1.2);
                let base = ctx.primary(0.5).scale(0.05 + 0.1 * level);
                for c in 0..LAMP_COUNT {
                    let d = (key_x(c) - WIDTH_PITCH / 2.0).hypot((key_y(c) - HEIGHT_PITCH / 2.0) * 1.6);
                    let mut col = base;
                    for &(st, h) in &rings {
                        let age = t - st;
                        let ring = glow(d - age * 9.0, 0.9) * (1.0 - age / 1.2);
                        let tint = if ctx.settings.auto_color { Rgb::from_hsv(h, 1.0, 1.0) } else if ((h / 47.0) as i32) % 2 == 0 { ctx.settings.color } else { ctx.settings.color2 };
                        col = Rgb::max(col, tint.scale(ring));
                    }
                    frame.cells[c] = col;
                }
            })
        }
        "mus-fire" => {
            let mut t = 0.0f64;
            music_fx("mus-fire", "Music Fire", "Music", 16, move |frame, ctx, bands, _, dt, _, level, _| {
                t += dt;
                for c in 0..LAMP_COUNT {
                    let u = key_u(c); let v = key_v(c);
                    let reach = 0.25 + 0.75 * (band_at(bands, u) * 0.6 + level * 0.5).clamp(0.0, 1.0);
                    let fl = noise(key_x(c) * 0.7, key_y(c) * 0.9 + t * 3.2);
                    let heat = ((v - (1.0 - reach)) / reach).clamp(0.0, 1.0) * (0.6 + 0.7 * fl);
                    frame.cells[c] = if ctx.settings.auto_color { Rgb::from_hsv(260.0 + heat * 100.0, 1.0, 1.0).scale(heat.min(1.0)) } else { fire_color(heat) };
                }
            })
        }
        "mus-bass-wave" => {
            let mut t = 0.0f64;
            music_fx("mus-bass-wave", "Bass Wave", "Music", 16, move |frame, ctx, _, _, dt, _, _, bass| {
                t += dt; let amp = 0.3 + 2.4 * bass;
                for c in 0..LAMP_COUNT {
                    let u = key_u(c);
                    let curve = HEIGHT_PITCH / 2.0 + amp * (key_x(c) * 0.55 - t * 3.0).sin();
                    frame.cells[c] = Rgb::max(ctx.secondary(u).scale(0.04), ctx.blend(bass, u).scale(glow(key_y(c) - curve, 0.55 + 0.3 * bass)));
                }
            })
        }
        "mus-treble" => {
            let mut sparks: Vec<(usize, f64, f64)> = Vec::new();
            let mut t = 0.0f64; let mut debt = 0.0f64;
            music_fx("mus-treble", "Treble Sparkle", "Music", 16, move |frame, ctx, bands, _, _, real, _, _| {
                t += real;
                let treble = bands[10..].iter().sum::<f64>() / 6.0;
                debt += real * treble * 90.0;
                let mut rng = rand::thread_rng();
                while debt >= 1.0 { debt -= 1.0; sparks.push((rng.gen_range(0..LAMP_COUNT), t, rng.gen_range(0.0..360.0))); }
                sparks.retain(|s| t - s.1 <= 0.5);
                for c in 0..LAMP_COUNT { frame.cells[c] = ctx.primary(key_u(c)).scale(0.07); }
                for &(cell, st, hue) in &sparks {
                    let age = (t - st) / 0.5;
                    let lvl = if age < 0.15 { age / 0.15 } else { 1.0 - (age - 0.15) / 0.85 };
                    let tint = if ctx.settings.auto_color { Rgb::from_hsv(hue, 1.0, 1.0) } else { Rgb::lerp(ctx.settings.color2, WHITE, 0.4) };
                    frame.cells[cell] = Rgb::max(frame.cells[cell], tint.scale(lvl));
                }
            })
        }
        "mus-disco" => {
            let mut from_c = [BLACK; 21]; let mut to_c = [BLACK; 21]; let mut blend = 1.0f64;
            music_fx("mus-disco", "Disco Floor", "Music", 16, move |frame, ctx, _, beat, _, real, level, _| {
                let mut rng = rand::thread_rng();
                if beat || to_c[0] == BLACK {
                    for i in 0..21 {
                        from_c[i] = Rgb::lerp(from_c[i], to_c[i], blend);
                        to_c[i] = if ctx.settings.auto_color || rng.gen::<f64>() < 0.5 { Rgb::from_hsv(rng.gen_range(0.0..360.0), 0.9, 1.0) } else if rng.gen_bool(0.5) { ctx.settings.color } else { ctx.settings.color2 };
                    }
                    blend = 0.0;
                }
                blend = (blend + real / 0.25).min(1.0);
                for c in 0..LAMP_COUNT {
                    let idx = ((key_v(c) * 3.0) as usize).min(2) * 7 + ((key_u(c) * 7.0) as usize).min(6);
                    frame.cells[c] = Rgb::lerp(from_c[idx], to_c[idx], blend).scale(0.55 + 0.35 * level);
                }
            })
        }
        "mus-aurora" => {
            let mut phase = 0.0f64;
            music_fx("mus-aurora", "Aurora 2 (Music)", "Music", 16, move |frame, ctx, _, _, dt, _, level, _| {
                phase += dt * (0.4 + 2.2 * level);
                for c in 0..LAMP_COUNT {
                    let mix = noise(key_x(c) * 0.22 + phase * 0.35, key_y(c) * 0.3 - phase * 0.15);
                    let g = (0.2 + 0.8 * noise(key_x(c) * 0.4 - phase * 0.5, key_y(c) * 0.5 + 17.0)) * (0.3 + 0.7 * level);
                    let col = if ctx.settings.auto_color { Rgb::from_hsv(120.0 + mix * 200.0, 1.0, 1.0) } else { Rgb::lerp(ctx.settings.color, ctx.settings.color2, mix) };
                    frame.cells[c] = col.scale((g * 1.3).min(1.0));
                }
            })
        }
        "mus-mood" => {
            let mut hue = 200.0f64; let mut t = 0.0f64;
            music_fx("mus-mood", "Frequency Hue (Bass→Treble)", "Music", 16, move |frame, _, bands, _, _, real, level, _| {
                t += real;
                let total: f64 = bands.iter().sum();
                let w: f64 = bands.iter().enumerate().map(|(i, b)| b * i as f64).sum();
                let ctr = if total > 0.01 { w / total / 15.0 } else { 0.5 };
                hue += (10.0 + ctr * 250.0 - hue) * (1.0 - (-real / 0.8).exp());
                for c in 0..LAMP_COUNT {
                    frame.cells[c] = Rgb::from_hsv(hue + (key_u(c) - 0.5) * 40.0 + (t * 0.5).sin() * 10.0, 1.0, 0.3 + 0.7 * level);
                }
            })
        }
        "mus-row-eq" => music_fx("mus-row-eq", "Row Equaliser", "Music", GRID_ROWS, |frame, ctx, bands, _, _, _, _, _| {
            for c in 0..LAMP_COUNT {
                let lvl = bands[5 - key_row(c)]; let u = key_u(c);
                frame.cells[c] = ctx.blend(u, u).scale(smooth(lvl + 0.04, lvl - 0.04, u));
            }
        }),
        "mus-circ-spec" => music_fx("mus-circ-spec", "Circular Spectrum", "Music", 16, |frame, ctx, bands, _, _, _, _, _| {
            let cx = WIDTH_PITCH / 2.0; let cy = HEIGHT_PITCH / 2.0;
            for c in 0..LAMP_COUNT {
                let dx = key_x(c) - cx; let dy = (key_y(c) - cy) * 3.0;
                let r = dx.hypot(dy); let b = dy.atan2(dx.abs()).abs() / std::f64::consts::FRAC_PI_2;
                let lit = (1.0 + band_at(bands, b) * 8.0 - r).clamp(0.0, 1.0);
                let col = if ctx.settings.auto_color { Rgb::from_hsv(b * 240.0 + ctx.time * 20.0, 1.0, 1.0) } else { ctx.blend(r / 9.0, b) };
                frame.cells[c] = col.scale(lit);
            }
        }),

        // ── K510 Custom Audio Modes (11) ──
        "k510-soundwave" => {
            let bxs: Vec<f64> = (0..24).map(|i| 0.04 + 0.92 * i as f64 / 23.0).collect();
            let weights: Vec<Vec<f64>> = (0..LAMP_COUNT).map(|c| {
                let u = key_u(c);
                let ws: Vec<f64> = bxs.iter().map(|bx| (-((u - bx) / 0.08).powi(2)).exp()).collect();
                let s: f64 = ws.iter().sum::<f64>().max(1e-6);
                ws.into_iter().map(|w| w / s).collect()
            }).collect();
            let mut flash = 0.0f64;
            music_fx("k510-soundwave", "Soundwave (Bezier Line)", "K510 Custom", 24, move |frame, _, bands, beat, _, real, _, _| {
                if beat { flash = 1.0; } else { flash *= (-real / 0.14).exp(); }
                for c in 0..LAMP_COUNT {
                    let h: f64 = weights[c].iter().zip(bands.iter()).map(|(w, b)| w * b).sum::<f64>() * 0.52;
                    let d = (key_v(c) - (0.62 - h)).abs();
                    let val = ((-(d / 0.11).powi(2)).exp() + (-(d / 0.24).powi(2)).exp() * 0.25 + if beat { flash * 0.25 } else { 0.0 }).clamp(0.02, 1.0);
                    frame.cells[c] = WHITE.scale(val);
                }
            })
        }
        "k510-rain" => {
            let mut rng = rand::thread_rng();
            let mut drops: Vec<(usize, f64, f64)> = [1, 4, 7, 10, 13].iter().map(|&l| (l, rng.gen_range(-0.5..0.9), rng.gen_range(0.18..0.25))).collect();
            let mut flash = 0.0f64; let mut boost = 0.0f64;
            music_fx("k510-rain", "Rain (Bass Reactive)", "K510 Custom", 16, move |frame, _, _, beat, _, real, _, bass| {
                if beat { flash = 1.0; } else { flash *= (-real / 0.14).exp(); }
                let bp = bass.powf(1.3);
                boost = (boost * (-real / 0.10).exp()).max((if beat { 1.5 } else { 0.0 }) + flash + bp);
                let mult = 1.0 + boost * 1.25;
                let mut rng = rand::thread_rng();
                let lanes: Vec<usize> = drops.iter().map(|d| d.0).collect();
                for i in 0..drops.len() {
                    drops[i].1 += drops[i].2 * mult * real;
                    if drops[i].1 > 1.15 {
                        drops[i].1 = -rng.gen_range(0.10..0.35); drops[i].2 = rng.gen_range(0.18..0.25);
                        let avail: Vec<usize> = (0..15).filter(|&l| !lanes.iter().enumerate().any(|(j, &ol)| j != i && (l as i32 - ol as i32).abs() < 3)).collect();
                        drops[i].0 = if avail.is_empty() { rng.gen_range(0..15) } else { avail[rng.gen_range(0..avail.len())] };
                    }
                }
                let bright = (0.12 + 0.88 * bp + 0.65 * flash).clamp(0.12, 1.0);
                frame.clear();
                for &(lane, dy_y, _) in &drops {
                    let lx = lane as f64 / 14.0;
                    for c in 0..LAMP_COUNT {
                        if (key_u(c) - lx).abs() < 0.038 {
                            let dy = dy_y - key_v(c);
                            let v = if dy.abs() < 0.085 { 1.0 } else if (0.085..0.21).contains(&dy) { 0.25 } else { 0.0 };
                            if v > 0.0 { frame.cells[c] = Rgb::max(frame.cells[c], WHITE.scale(v * bright)); }
                        }
                    }
                }
            })
        }
        "k510-pacman" => {
            let mut progress = 0.0f64; let mut row_idx = 0usize; let mut swapped = false;
            let mut ca = WHITE; let mut cb = WHITE; let mut first = true;
            music_fx("k510-pacman", "Pac-Man (Color Exchange)", "K510 Custom", 16, move |frame, _, _, beat, dt, _, _, bass| {
                let mut rng = rand::thread_rng();
                if first || progress >= 1.0 {
                    first = false; progress = 0.0; row_idx = (row_idx + 1) % 6; swapped = false;
                    let h1 = rng.gen_range(0.0..360.0); let h2 = (h1 + [120.0, 180.0, 240.0][rng.gen_range(0..3)]) % 360.0;
                    ca = Rgb::from_hsv(h1, 1.0, 1.0); cb = Rgb::from_hsv(h2, 1.0, 1.0);
                }
                if beat { swapped = !swapped; }
                progress += 0.80 * (1.0 + 0.6 * bass) * dt;
                let ry = row_idx as f64 * 0.20;
                let x1 = progress * 0.50; let x2 = 0.50 + progress * 0.50;
                let k1 = (0..LAMP_COUNT).min_by(|&a, &b| (key_u(a) - x1).hypot((key_v(a) - ry) * 2.5).partial_cmp(&(key_u(b) - x1).hypot((key_v(b) - ry) * 2.5)).unwrap()).unwrap();
                let k2 = (0..LAMP_COUNT).min_by(|&a, &b| (key_u(a) - x2).hypot((key_v(a) - ry) * 2.5).partial_cmp(&(key_u(b) - x2).hypot((key_v(b) - ry) * 2.5)).unwrap()).unwrap();
                let br = (0.65 + 0.35 * bass).clamp(0.65, 1.0);
                frame.clear();
                frame.cells[k1] = (if swapped { cb } else { ca }).scale(br);
                frame.cells[k2] = (if swapped { ca } else { cb }).scale(br);
            })
        }
        "k510-angled-bounce" => {
            let mut dir = 1.0f64; let mut rects: Vec<(f64, f64, f64)> = Vec::new();
            let mut hue = 180.0f64; let mut t = 0.0f64; let mut last_flip = -1.0f64;
            music_fx("k510-angled-bounce", "Angled Sweep (Beat Flip)", "K510 Custom", 16, move |frame, _, _, beat, dt, real, _, bass| {
                t += real;
                if beat { hue = (hue + 25.0) % 360.0; }
                if beat && bass > 0.55 && t - last_flip > 0.35 && !rects.is_empty() {
                    last_flip = t; dir = -dir; for r in &mut rects { r.1 = dir; }
                }
                if beat {
                    let sx = if dir > 0.0 { -0.20 } else { 1.20 };
                    if !rects.iter().any(|r| (r.0 - sx).abs() < 0.26) { rects.push((sx, dir, hue)); }
                }
                for r in &mut rects { r.0 += r.1 * 0.85 * dt; }
                rects.retain(|r| !((r.1 > 0.0 && r.0 - 0.20 > 1.25) || (r.1 < 0.0 && r.0 + 0.20 < -0.25)));
                frame.clear();
                for &(rx, _, rh) in &rects {
                    let base = Rgb::from_hsv(rh, 0.90, 1.0);
                    for c in 0..LAMP_COUNT {
                        let val = (1.0 - ((key_u(c) - (rx + 0.20 * (key_v(c) - 0.5))).abs() / 0.18).powi(2)).clamp(0.0, 1.0);
                        if val > 0.0 { frame.cells[c] = Rgb::max(frame.cells[c], Rgb::add(base.scale(val), WHITE.scale(((val - 0.70) * 3.3).clamp(0.0, 1.0) * 0.45))); }
                    }
                }
            })
        }
        "k510-angled-stream" => {
            let mut t = 0.0f64; let mut last_spawn = -0.65f64; let mut rects: Vec<(f64, f64)> = Vec::new(); let mut hue = 180.0f64; let mut flash = 0.0f64;
            music_fx("k510-angled-stream", "Angled Stream", "K510 Custom", 16, move |frame, _, _, beat, dt, real, _, bass| {
                t += dt; if beat { hue = (hue + 25.0) % 360.0; flash = 1.0; } else { flash *= (-real / 0.14).exp(); }
                if t - last_spawn >= 0.65 { last_spawn = t; rects.push((1.20, hue)); }
                let spd = 0.55 * (1.0 + 1.2 * bass + if beat { 0.8 } else { 0.0 });
                for r in &mut rects { r.0 -= spd * dt; }
                rects.retain(|r| r.0 >= -0.35);
                let bright = (0.35 + 0.65 * bass + 0.45 * flash).clamp(0.25, 1.0);
                frame.clear();
                for &(rx, rh) in &rects {
                    let base = Rgb::from_hsv(rh, 0.90, 1.0);
                    for c in 0..LAMP_COUNT {
                        let val = (1.0 - ((key_u(c) - (rx - 0.20 * (key_v(c) - 0.5))).abs() / 0.18).powi(2)).clamp(0.0, 1.0) * bright;
                        if val > 0.0 { frame.cells[c] = Rgb::max(frame.cells[c], Rgb::add(base.scale(val), WHITE.scale(((val - 0.70) * 3.3).clamp(0.0, 1.0) * 0.40))); }
                    }
                }
            })
        }
        "k510-bars" => {
            let mut hue = 180.0f64; let mut flash = 0.0f64;
            music_fx("k510-bars", "Equalizer 1 (Studio)", "K510 Custom", 24, move |frame, ctx, bands, beat, _, real, _, _| {
                if beat { hue = (hue + 25.0) % 360.0; flash = 1.0; } else { flash *= (-real / 0.14).exp(); }
                for c in 0..LAMP_COUNT {
                    let u = key_u(c);
                    let bar = ((band_at(bands, u) * 1.05 - (1.0 - key_v(c))) * 4.5).clamp(0.0, 1.0);
                    let val = bar.max(flash * 0.35).clamp(0.0, 1.0);
                    let sat = (1.0 - 0.30 * flash - 0.45 * ((bar - 0.85) * 4.0).clamp(0.0, 1.0)).clamp(0.15, 1.0);
                    let h = if ctx.settings.auto_color { hue + u * 90.0 } else { hue + u * 60.0 };
                    frame.cells[c] = Rgb::from_hsv(h, sat, val);
                }
            })
        }
        "k510-ripples" => {
            let mut rings: Vec<(f64, f64, f64, f64)> = Vec::new(); let mut t = 0.0f64; let mut hue = 180.0f64;
            music_fx("k510-ripples", "Water Ripples (Beat)", "K510 Custom", 16, move |frame, _, _, beat, _, real, _, _| {
                t += real;
                if beat {
                    hue = (hue + 25.0) % 360.0;
                    let cell = rand::thread_rng().gen_range(0..LAMP_COUNT);
                    let (ox, oy) = LAMP_COORDS_MM[cell];
                    rings.push((t, ox, oy, hue));
                    if rings.len() > 8 { rings.remove(0); }
                }
                rings.retain(|r| t - r.0 < 1.6);
                let idle = Rgb::from_hsv(hue, 1.0, 0.02);
                for c in 0..LAMP_COUNT {
                    let (xmm, ymm) = LAMP_COORDS_MM[c]; let mut col = idle;
                    for &(t0, ox, oy, h) in &rings {
                        let age = t - t0;
                        let val = (-(((xmm - ox).hypot(ymm - oy) - 380.0 * age) / 35.0).powi(2)).exp() * (1.0 - age / 1.6);
                        if val > 0.01 { col = Rgb::add(col, Rgb::from_hsv(h, 1.0, val)); }
                    }
                    frame.cells[c] = col;
                }
            })
        }
        "k510-center-split" => {
            let mut hue = 180.0f64; let mut flash = 0.0f64;
            music_fx("k510-center-split", "Equalizer 4 (Center Split)", "K510 Custom", 24, move |frame, _, bands, beat, _, real, _, _| {
                if beat { hue = (hue + 25.0) % 360.0; flash = 1.0; } else { flash *= (-real / 0.14).exp(); }
                for c in 0..LAMP_COUNT {
                    let dc = (key_u(c) - 0.5).abs() * 2.0;
                    let active = ((band_at(bands, dc) * 0.95 - (1.0 - key_v(c))) * 4.0).clamp(0.0, 1.0);
                    frame.cells[c] = Rgb::from_hsv((hue + dc * 126.0) % 360.0, 0.95, (active + flash * 0.4).clamp(0.02, 1.0));
                }
            })
        }
        "k510-supernova" => {
            let mut t = 0.0f64; let mut last_boom = -1.0f64;
            music_fx("k510-supernova", "Supernova Blast", "K510 Custom", 16, move |frame, _, _, beat, _, real, _, _| {
                t += real; if beat && t - last_boom > 0.4 { last_boom = t; }
                let age = (t - last_boom).max(0.0);
                let br = age * 2.4; let core_v = (1.0 - age / 0.35).max(0.0);
                let sat = ((age - 0.1) * 2.5).clamp(0.0, 1.0); let hue = (288.0 - age * 90.0).rem_euclid(360.0);
                for c in 0..LAMP_COUNT {
                    let d = ((key_u(c) - 0.5) * 2.2).hypot(key_v(c) - 0.5);
                    let ring = (-((d - br) / 0.14).powi(2)).exp() * (1.0 - age / 0.9).max(0.0);
                    frame.cells[c] = Rgb::from_hsv(hue, sat, (ring * 1.3 + if d < 0.25 { core_v } else { 0.0 } + 0.02).clamp(0.0, 1.0));
                }
            })
        }
        "k510-neon-pulse" => {
            let mut waves: Vec<(f64, f64)> = Vec::new(); let mut t = 0.0f64; let mut hue = 180.0f64;
            music_fx("k510-neon-pulse", "Neon Pulse Shockwave", "K510 Custom", 16, move |frame, _, _, beat, _, real, _, _| {
                t += real;
                if beat { hue = (hue + 25.0) % 360.0; waves.push((t, hue)); if waves.len() > 6 { waves.remove(0); } }
                waves.retain(|w| t - w.0 < 1.4);
                for c in 0..LAMP_COUNT {
                    let d = ((key_u(c) - 0.5) * 2.2).hypot(key_v(c) - 0.5);
                    let mut col = Rgb::new(13, 0, 20);
                    for &(t0, h) in &waves {
                        let age = t - t0;
                        let w = (-((d - age * 1.6) / 0.18).powi(2)).exp() * (1.0 - age / 1.4);
                        if w > 0.01 { col = Rgb::add(col, Rgb::from_hsv((h + if age > 0.4 { 126.0 } else { 0.0 }) % 360.0, 0.95, w)); }
                    }
                    frame.cells[c] = col;
                }
            })
        }
        "k510-laser" => {
            let mut pos = 0.0f64; let mut trail = [0.0f64; LAMP_COUNT]; let mut hue = 180.0f64; let mut flash = 0.0f64;
            music_fx("k510-laser", "Laser Sweep", "K510 Custom", 24, move |frame, _, bands, beat, dt, real, level, _| {
                if beat { hue = (hue + 25.0) % 360.0; flash = 1.0; } else { flash *= (-real / 0.14).exp(); }
                pos = (pos + dt * (1.2 + 2.0 * level)) % 2.0;
                let bx = if pos <= 1.0 { pos } else { 2.0 - pos };
                let treble = bands[8..].iter().sum::<f64>() / 16.0;
                for c in 0..LAMP_COUNT {
                    let laser = (-((key_u(c) - bx).abs() / 0.05).powi(2)).exp();
                    trail[c] = (trail[c] * (-real / 0.18).exp()).max(laser);
                    let val = (trail[c] * (0.6 + 0.4 * treble) + flash * 0.3).clamp(0.02, 1.0);
                    frame.cells[c] = Rgb::from_hsv(if laser > 0.4 { 0.0 } else { (hue + key_v(c) * 72.0) % 360.0 }, if laser > 0.4 { 0.4 } else { 0.95 }, val);
                }
            })
        }
        _ => return None,
    })
}
