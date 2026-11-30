use super::{Effect, EffectContext, EffectMeta};
use crate::frame::{fire_color, Frame, Rgb, LAMP_COUNT, WHITE};
use crate::geometry::*;
use crate::math_util::{glow, to_segment};
use rand::Rng;

struct PressFx<T, FSpawn, FDraw>
where
    T: Send,
    FSpawn: FnMut(usize) -> T + Send,
    FDraw: FnMut(&mut Frame, &EffectContext, &T, f64, Rgb) + Send,
{
    meta: EffectMeta,
    lifetime: f64,
    max_active: usize,
    active: Vec<(f64, T)>,
    spawn_fn: FSpawn,
    draw_fn: FDraw,
}

impl<T, FSpawn, FDraw> Effect for PressFx<T, FSpawn, FDraw>
where
    T: Send,
    FSpawn: FnMut(usize) -> T + Send,
    FDraw: FnMut(&mut Frame, &EffectContext, &T, f64, Rgb) + Send,
{
    fn meta(&self) -> EffectMeta { self.meta.clone() }
    fn reset(&mut self) { self.active.clear(); }
    fn render(&mut self, frame: &mut Frame, ctx: &mut EffectContext) {
        for &k in ctx.presses {
            if k < LAMP_COUNT {
                let item = (self.spawn_fn)(k);
                self.active.push((ctx.real_time, item));
                if self.active.len() > self.max_active { self.active.remove(0); }
            }
        }
        frame.clear();
        let now = ctx.real_time;
        self.active.retain(|a| now - a.0 < self.lifetime);
        for (birth, item) in &self.active {
            let age = now - birth;
            let col = ctx.accent((birth * 180.0) % 360.0);
            (self.draw_fn)(frame, ctx, item, age, col);
        }
    }
}

fn light(frame: &mut Frame, c: usize, color: Rgb, lvl: f64) {
    if lvl > 0.0 && c < LAMP_COUNT {
        frame.cells[c] = Rgb::max(frame.cells[c], color.scale(lvl.min(1.0)));
    }
}

fn press_fx<T, FSpawn, FDraw>(
    id: &'static str, name: &'static str, lifetime: f64, max_active: usize,
    spawn_fn: FSpawn, draw_fn: FDraw,
) -> Box<dyn Effect>
where
    T: Send + 'static,
    FSpawn: FnMut(usize) -> T + Send + 'static,
    FDraw: FnMut(&mut Frame, &EffectContext, &T, f64, Rgb) + Send + 'static,
{
    Box::new(PressFx {
        meta: EffectMeta { id, name, category: "Typing", uses_audio: false, uses_keys: true, works_as_overlay: true },
        lifetime, max_active, active: Vec::new(), spawn_fn, draw_fn,
    })
}

struct HeatmapEffect { heat: [f64; LAMP_COUNT] }
impl Effect for HeatmapEffect {
    fn meta(&self) -> EffectMeta { EffectMeta { id: "typ-heatmap", name: "Typing Heatmap", category: "Typing", uses_audio: false, uses_keys: true, works_as_overlay: false } }
    fn reset(&mut self) { self.heat = [0.0; LAMP_COUNT]; }
    fn render(&mut self, frame: &mut Frame, ctx: &mut EffectContext) {
        for i in 0..LAMP_COUNT { self.heat[i] = (self.heat[i] - ctx.dt * 0.15).max(0.0); }
        for &c in ctx.presses { if c < LAMP_COUNT { self.heat[c] = (self.heat[c] + 0.4).min(1.0); } }
        for c in 0..LAMP_COUNT { frame.cells[c] = fire_color(self.heat[c]); }
    }
}

pub fn create_typing(id: &str) -> Option<Box<dyn Effect>> {
    Some(match id {
        "typ-reactive" => press_fx("typ-reactive", "Reactive Keys", 0.8, 32, |c| c, |frame, _, &cell, age, col| {
            let lvl = 1.0 - age / 0.8; light(frame, cell, col, lvl * lvl);
        }),
        "typ-ripple" => press_fx("typ-ripple", "Keypress Ripple", 1.2, 16, |c| (key_x(c), key_y(c)), |frame, _, &(ox, oy), age, col| {
            let fade = 1.0 - age / 1.2;
            for c in 0..LAMP_COUNT { light(frame, c, col, glow((key_x(c) - ox).hypot((key_y(c) - oy) * 1.5) - age * 12.0, 0.5) * fade); }
        }),
        "typ-rainbow" => {
            let mut h = 0.0f64;
            press_fx("typ-rainbow", "Rainbow Keys", 1.2, 40, move |c| { h = (h + 31.0) % 360.0; (c, h) }, |frame, _, &(c, hue), age, _| {
                let lvl = 1.0 - age / 1.2; light(frame, c, Rgb::from_hsv(hue, 1.0, 1.0), lvl * lvl);
            })
        }
        "typ-trail" => {
            let mut lx = f64::NAN; let mut ly = 0.0f64;
            press_fx("typ-trail", "Light Trail", 0.9, 24, move |c| {
                let x = key_x(c); let y = key_y(c);
                let line = if lx.is_nan() { (x, y, x, y) } else { (lx, ly, x, y) };
                lx = x; ly = y; line
            }, |frame, _, &(x0, y0, x1, y1), age, col| {
                let fade = 1.0 - age / 0.9;
                for c in 0..LAMP_COUNT { light(frame, c, col, (1.0 - to_segment(key_x(c), key_y(c), x0, y0, x1, y1) / 0.55) * fade); }
            })
        }
        "typ-column" => press_fx("typ-column", "Column Beam", 0.7, 24, |c| (key_x(c), key_y(c)), |frame, _, &(ax, ay), age, col| {
            let front = ay - age * 16.0; let fade = 1.0 - age / 0.7;
            for c in 0..LAMP_COUNT {
                let x = key_x(c); let y = key_y(c);
                if (x - ax).abs() <= 0.75 && y <= ay + 0.2 && y >= front - 0.3 {
                    let head = glow(y - front, 0.6);
                    light(frame, c, Rgb::lerp(col, WHITE, head * 0.5), (0.45 + 0.55 * head) * fade * (1.0 - (x - ax).abs() / 0.9));
                }
            }
        }),
        "typ-row-sweep" => press_fx("typ-row-sweep", "Row Sweep", 0.9, 24, |c| (key_x(c), key_row(c)), |frame, _, &(ax, ar), age, col| {
            let fade = 1.0 - age / 0.9;
            for c in 0..LAMP_COUNT {
                if key_row(c) == ar {
                    let d = (key_x(c) - ax).abs();
                    light(frame, c, col, (1.0 - (d - age * 18.0).abs() / 1.3).max(if d < 0.6 { 1.0 - age * 3.0 } else { 0.0 }) * fade);
                }
            }
        }),
        "typ-fireworks" => press_fx("typ-fireworks", "Key Fireworks", 1.0, 12, |c| {
            let mut rng = rand::thread_rng();
            let bh = rng.gen_range(0.0..360.0);
            let sparks: Vec<(f64, f64, f64)> = (0..9).map(|i| {
                let a = i as f64 * std::f64::consts::TAU / 9.0 + rng.gen_range(0.0..0.4);
                let spd = rng.gen_range(3.0..5.5);
                (a.cos() * spd, a.sin() * spd * 0.7 - 1.5, bh + rng.gen_range(0.0..40.0))
            }).collect();
            (key_x(c), key_y(c), sparks)
        }, |frame, ctx, (bx, by, sparks), age, col| {
            let fade = 1.0 - age / 1.0;
            for &(vx, vy, hue) in sparks {
                let sx = bx + vx * age; let sy = by + vy * age + 4.0 * age * age;
                let tint = if ctx.settings.auto_color { Rgb::from_hsv(hue, 1.0, 1.0) } else { Rgb::lerp(col, Rgb::from_hsv(hue, 1.0, 1.0), 0.3) };
                for c in 0..LAMP_COUNT { let lvl = 1.0 - key_dist(c, sx, sy) / 0.6; if lvl > 0.0 { light(frame, c, tint, lvl * fade * fade); } }
            }
        }),
        "typ-frost" => press_fx("typ-frost", "Frost Keys", 1.4, 24, |c| (key_x(c), key_y(c)), |frame, _, &(ox, oy), age, _| {
            let fade = 1.0 - age / 1.4;
            for c in 0..LAMP_COUNT { light(frame, c, Rgb::new(200, 235, 255), glow(key_dist(c, ox, oy), 0.8) * fade); }
        }),
        "typ-bloom" => press_fx("typ-bloom", "Bloom", 1.0, 24, |c| (key_x(c), key_y(c)), |frame, _, &(ox, oy), age, col| {
            let fade = 1.0 - age / 1.0;
            for c in 0..LAMP_COUNT { light(frame, c, col, glow(key_dist(c, ox, oy), age * 3.5 + 0.1) * fade); }
        }),
        "typ-electric" => press_fx("typ-electric", "Electric Arc", 0.5, 20, |c| (key_x(c), key_y(c)), |frame, _, &(ox, oy), age, _| {
            let fade = 1.0 - age / 0.5;
            for c in 0..LAMP_COUNT {
                if key_dist(c, ox, oy) < 3.0 && ((c * 19 + (age * 50.0) as usize) % 100) > 40 {
                    light(frame, c, Rgb::new(120, 220, 255), fade);
                }
            }
        }),
        "typ-splash" => press_fx("typ-splash", "Splash", 0.8, 24, |c| (key_x(c), key_y(c)), |frame, _, &(ox, oy), age, _| {
            let fade = 1.0 - age / 0.8;
            for c in 0..LAMP_COUNT { light(frame, c, Rgb::new(0, 180, 255), (1.0 - key_dist(c, ox, oy) / 1.5) * fade); }
        }),
        "typ-crosshair" => press_fx("typ-crosshair", "Crosshair", 0.6, 16, |c| (key_x(c), key_y(c)), |frame, _, &(ox, oy), age, col| {
            let fade = 1.0 - age / 0.6;
            for c in 0..LAMP_COUNT { if (key_x(c) - ox).abs() < 0.6 || (key_y(c) - oy).abs() < 0.4 { light(frame, c, col, fade); } }
        }),
        "typ-heatmap" => Box::new(HeatmapEffect { heat: [0.0; LAMP_COUNT] }),
        _ => return None,
    })
}
