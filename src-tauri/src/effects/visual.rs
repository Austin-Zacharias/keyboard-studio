use super::{shader, Effect, EffectContext, EffectMeta};
use crate::frame::{fire_color, palette, Frame, Rgb, BLACK, LAMP_COUNT, WHITE};
use crate::geometry::*;
use crate::math_util::*;
use rand::Rng;
use std::collections::VecDeque;

// ── Stateful Visual Effects ─────────────────────────────────────────────────
struct MatrixRain { heads: [f64; 16], speeds: [f64; 16] }
impl MatrixRain {
    fn new() -> Self {
        let mut rng = rand::thread_rng();
        let mut heads = [0.0; 16];
        let mut speeds = [0.0; 16];
        for i in 0..16 { heads[i] = rng.gen_range(-6.0..0.0); speeds[i] = rng.gen_range(4.0..9.0); }
        Self { heads, speeds }
    }
}
impl Effect for MatrixRain {
    fn meta(&self) -> EffectMeta { EffectMeta { id: "matrix-rain", name: "Matrix Rain", category: "Animated", uses_audio: false, uses_keys: false, works_as_overlay: false } }
    fn reset(&mut self) { *self = Self::new(); }
    fn render(&mut self, frame: &mut Frame, ctx: &mut EffectContext) {
        let dt = ctx.dt.clamp(0.0, 0.1) * ctx.settings.speed;
        let mut rng = rand::thread_rng();
        for c in 0..16 {
            self.heads[c] += self.speeds[c] * dt;
            if self.heads[c] > 10.0 { self.heads[c] = rng.gen_range(-4.0..-1.0); self.speeds[c] = rng.gen_range(4.0..9.0); }
        }
        frame.clear();
        for c in 0..LAMP_COUNT {
            let db = self.heads[key_col(c)] - key_row(c) as f64;
            if (0.0..=4.5).contains(&db) {
                frame.cells[c] = if db < 0.6 { WHITE } else { Rgb::new(0, 255, 50).scale(1.0 - db / 4.5) };
            }
        }
    }
}

struct SnowEffect { flakes: Vec<(f64, f64, f64)>, spawn: f64 }
impl Effect for SnowEffect {
    fn meta(&self) -> EffectMeta { EffectMeta { id: "snow", name: "Snowfall", category: "Animated", uses_audio: false, uses_keys: false, works_as_overlay: false } }
    fn reset(&mut self) { self.flakes.clear(); self.spawn = 0.0; }
    fn render(&mut self, frame: &mut Frame, ctx: &mut EffectContext) {
        let dt = ctx.dt.clamp(0.0, 0.1) * ctx.settings.speed;
        let mut rng = rand::thread_rng();
        self.spawn += dt * 14.0;
        while self.spawn >= 1.0 { self.spawn -= 1.0; self.flakes.push((rng.gen_range(0.0..WIDTH_PITCH), -0.5, rng.gen_range(1.2..2.8))); }
        for f in &mut self.flakes { f.0 += (f.1 * 2.0).sin() * 0.4 * dt; f.1 += f.2 * dt; }
        self.flakes.retain(|f| f.1 <= HEIGHT_PITCH + 0.5);
        for c in 0..LAMP_COUNT {
            let mut col = Rgb::new(2, 4, 12);
            for &(fx, fy, _) in &self.flakes {
                let lvl = 1.0 - key_dist(c, fx, fy) / 0.6;
                if lvl > 0.0 { col = Rgb::max(col, WHITE.scale(lvl)); }
            }
            frame.cells[c] = col;
        }
    }
}

struct FallingLeavesEffect { leaves: Vec<(f64, f64, f64, f64, usize, f64)>, spawn: f64 }
impl Effect for FallingLeavesEffect {
    fn meta(&self) -> EffectMeta { EffectMeta { id: "nat-leaves", name: "Falling Leaves", category: "Nature", uses_audio: false, uses_keys: false, works_as_overlay: false } }
    fn reset(&mut self) { self.leaves.clear(); }
    fn render(&mut self, frame: &mut Frame, ctx: &mut EffectContext) {
        let dt = ctx.dt.clamp(0.0, 0.1) * ctx.settings.speed;
        let mut rng = rand::thread_rng();
        let cols = [Rgb::new(220, 80, 10), Rgb::new(255, 160, 20), Rgb::new(180, 40, 10), Rgb::new(240, 200, 30)];
        self.spawn += dt * 6.0;
        while self.spawn >= 1.0 { self.spawn -= 1.0; self.leaves.push((rng.gen_range(-2.0..WIDTH_PITCH + 2.0), -0.5, rng.gen_range(0.5..1.5), rng.gen_range(1.2..2.5), rng.gen_range(0..4), rng.gen_range(0.0..10.0))); }
        for lf in &mut self.leaves { lf.5 += dt * 3.0; lf.0 += (lf.2 + lf.5.sin() * 1.5) * dt; lf.1 += lf.3 * dt; }
        self.leaves.retain(|lf| lf.1 <= HEIGHT_PITCH + 1.0);
        frame.fill(Rgb::new(10, 8, 5));
        for c in 0..LAMP_COUNT {
            for lf in &self.leaves {
                let lvl = 1.0 - key_dist(c, lf.0, lf.1) / 0.8;
                if lvl > 0.0 { frame.cells[c] = Rgb::max(frame.cells[c], cols[lf.4].scale(lvl)); }
            }
        }
    }
}

struct BubblesEffect { bubbles: Vec<(f64, f64, f64, f64)>, spawn: f64 }
impl Effect for BubblesEffect {
    fn meta(&self) -> EffectMeta { EffectMeta { id: "nat-bubbles", name: "Bubbles", category: "Nature", uses_audio: false, uses_keys: false, works_as_overlay: false } }
    fn reset(&mut self) { self.bubbles.clear(); }
    fn render(&mut self, frame: &mut Frame, ctx: &mut EffectContext) {
        let dt = ctx.dt.clamp(0.0, 0.1) * ctx.settings.speed;
        let mut rng = rand::thread_rng();
        self.spawn += dt * 10.0;
        while self.spawn >= 1.0 { self.spawn -= 1.0; self.bubbles.push((rng.gen_range(0.0..WIDTH_PITCH), HEIGHT_PITCH + 0.5, rng.gen_range(1.5..3.5), rng.gen_range(0.4..0.9))); }
        for b in &mut self.bubbles { b.0 += (b.1 * 2.0).sin() * 0.4 * dt; b.1 -= b.2 * dt; }
        self.bubbles.retain(|b| b.1 >= -0.5);
        for c in 0..LAMP_COUNT {
            let mut col = Rgb::new(2, 20, 50);
            for b in &self.bubbles {
                let ring = glow(key_dist(c, b.0, b.1) - b.3 * 0.5, 0.25);
                if ring > 0.05 { col = Rgb::max(col, Rgb::new(140, 220, 255).scale(ring)); }
            }
            frame.cells[c] = col;
        }
    }
}

struct WarpSpeedEffect { stars: Vec<(f64, f64, f64)>, spawn: f64 }
impl Effect for WarpSpeedEffect {
    fn meta(&self) -> EffectMeta { EffectMeta { id: "spc-warp", name: "Warp Speed", category: "Space", uses_audio: false, uses_keys: false, works_as_overlay: false } }
    fn reset(&mut self) { self.stars.clear(); }
    fn render(&mut self, frame: &mut Frame, ctx: &mut EffectContext) {
        let dt = ctx.dt.clamp(0.0, 0.1) * ctx.settings.speed;
        let mut rng = rand::thread_rng();
        self.spawn += dt * 30.0;
        while self.spawn >= 1.0 { self.spawn -= 1.0; self.stars.push((rng.gen_range(0.0..2.0 * std::f64::consts::PI), rng.gen_range(0.3..1.3), rng.gen_range(0.0..360.0))); }
        for s in &mut self.stars { s.1 += dt * (1.0 + s.1 * 1.6); }
        self.stars.retain(|s| s.1 <= 13.0);
        let cx = WIDTH_PITCH / 2.0; let cy = HEIGHT_PITCH / 2.0;
        for c in 0..LAMP_COUNT {
            let x = key_x(c); let y = key_y(c);
            let mut col = BLACK;
            for &(ang, r, hue) in &self.stars {
                let ca = ang.cos(); let sa = ang.sin() * 0.45;
                let tail = (r * 0.25).max(0.2);
                let d = to_segment(x, y, cx + ca * r, cy + sa * r, cx + ca * (r - tail), cy + sa * (r - tail));
                let lvl = (1.0 - d / 0.5) * (r / 4.0).min(1.0);
                if lvl > 0.0 {
                    let tint = if ctx.settings.auto_color { Rgb::from_hsv(hue, 1.0, 1.0) } else { Rgb::lerp(WHITE, ctx.settings.color, 0.35) };
                    col = Rgb::max(col, tint.scale(lvl));
                }
            }
            frame.cells[c] = col;
        }
    }
}

struct ShootingStarsEffect { meteors: Vec<(f64, f64, f64)>, next: f64, time: f64 }
impl Effect for ShootingStarsEffect {
    fn meta(&self) -> EffectMeta { EffectMeta { id: "spc-shooting-stars", name: "Shooting Stars", category: "Space", uses_audio: false, uses_keys: false, works_as_overlay: false } }
    fn reset(&mut self) { self.meteors.clear(); self.next = 0.0; self.time = 0.0; }
    fn render(&mut self, frame: &mut Frame, ctx: &mut EffectContext) {
        let dt = ctx.dt.clamp(0.0, 0.1) * ctx.settings.speed;
        self.time += dt;
        let mut rng = rand::thread_rng();
        if self.time >= self.next {
            self.meteors.push((rng.gen_range(-2.0..WIDTH_PITCH * 0.7), rng.gen_range(-0.5..1.0), 0.0));
            self.next = self.time + rng.gen_range(0.6..2.0);
        }
        for m in &mut self.meteors { m.2 += dt; }
        self.meteors.retain(|m| m.2 <= 1.3);
        for c in 0..LAMP_COUNT {
            let x = key_x(c); let y = key_y(c);
            let mut col = if hash_int(c as i64 + 4321) <= 0.35 {
                Rgb::new(200, 210, 255).scale(0.18 * (0.25 + 0.75 * wave(self.time * (0.6 + hash_int(c as i64 + 7) * 1.4) + c as f64)))
            } else { BLACK };
            for &(mx, my, age) in &self.meteors {
                let hx = mx + age * 13.0; let hy = my + age * 4.5;
                let d = to_segment(x, y, hx, hy, hx - 3.6, hy - 1.25);
                let along = ((x - hx).hypot(y - hy) / 3.8).clamp(0.0, 1.0);
                let lvl = (1.0 - d / 0.55) * (1.0 - along) * (1.0 - age / 1.3);
                if lvl > 0.0 {
                    let tint = if ctx.settings.auto_color { Rgb::from_hsv(mx * 30.0, 1.0, 1.0) } else { Rgb::lerp(WHITE, ctx.settings.color, along) };
                    col = Rgb::max(col, tint.scale(lvl));
                }
            }
            frame.cells[c] = col;
        }
    }
}

struct GameOfLifeEffect { alive: [[bool; 6]; 16], shown: [[f64; 6]; 16], history: VecDeque<u32>, clock: f64, gen: u32, started: bool }
impl GameOfLifeEffect {
    fn new() -> Self { Self { alive: [[false; 6]; 16], shown: [[0.0; 6]; 16], history: VecDeque::new(), clock: 0.0, gen: 0, started: false } }
    fn seed(&mut self) {
        let mut rng = rand::thread_rng();
        for c in 0..16 { for r in 0..6 { self.alive[c][r] = rng.gen::<f64>() < 0.38; } }
        self.gen = 0; self.history.clear(); self.started = true;
    }
}
impl Effect for GameOfLifeEffect {
    fn meta(&self) -> EffectMeta { EffectMeta { id: "ret-life", name: "Game of Life", category: "Retro", uses_audio: false, uses_keys: false, works_as_overlay: false } }
    fn reset(&mut self) { self.started = false; self.clock = 0.0; }
    fn render(&mut self, frame: &mut Frame, ctx: &mut EffectContext) {
        if !self.started { self.seed(); }
        let dt = ctx.dt.clamp(0.0, 0.1) * ctx.settings.speed;
        self.clock += dt;
        while self.clock >= 0.32 {
            self.clock -= 0.32;
            let mut next = [[false; 6]; 16];
            let mut pop = 0u32; let mut sig = 17u32;
            for c in 0..16usize {
                for r in 0..6usize {
                    let mut n = 0;
                    for dc in [15, 0, 1] { for dr in [5, 0, 1] { if (dc != 0 || dr != 0) && self.alive[(c + dc) % 16][(r + dr) % 6] { n += 1; } } }
                    let live = if self.alive[c][r] { n == 2 || n == 3 } else { n == 3 };
                    next[c][r] = live;
                    if live { pop += 1; sig = sig.wrapping_mul(31).wrapping_add(c as u32 * 7 + r as u32); }
                }
            }
            self.alive = next; self.gen += 1;
            let rep = self.history.contains(&sig);
            self.history.push_back(sig); if self.history.len() > 7 { self.history.pop_front(); }
            if pop < 4 || rep || self.gen > 90 { self.seed(); }
        }
        let fade = dt / 0.20;
        for c in 0..16 { for r in 0..6 {
            self.shown[c][r] = if self.alive[c][r] { (self.shown[c][r] + fade).min(1.0) } else { (self.shown[c][r] - fade * 0.6).max(0.0) };
        }}
        for c in 0..LAMP_COUNT {
            let col = if ctx.settings.auto_color { Rgb::from_hsv(key_col(c) as f64 * 18.0 + ctx.time * 20.0, 1.0, 1.0) } else { ctx.settings.color };
            frame.cells[c] = Rgb::max(ctx.secondary(0.5).scale(0.05), col.scale(self.shown[key_col(c)][key_row(c)]));
        }
    }
}

struct FallingBlocksEffect { board: [[f64; 6]; 16], col: i32, row: f64, tone: f64, wipe: f64 }
impl FallingBlocksEffect {
    fn new() -> Self { Self { board: [[0.0; 6]; 16], col: -1, row: 0.0, tone: 0.0, wipe: 0.0 } }
}
impl Effect for FallingBlocksEffect {
    fn meta(&self) -> EffectMeta { EffectMeta { id: "ret-blocks", name: "Falling Blocks", category: "Retro", uses_audio: false, uses_keys: false, works_as_overlay: false } }
    fn reset(&mut self) { *self = Self::new(); }
    fn render(&mut self, frame: &mut Frame, ctx: &mut EffectContext) {
        let dt = ctx.dt.clamp(0.0, 0.1) * ctx.settings.speed;
        let mut rng = rand::thread_rng();
        if self.wipe > 0.0 {
            self.wipe -= dt;
            if self.wipe <= 0.0 { *self = Self::new(); }
        } else {
            if self.col < 0 {
                let heights: Vec<usize> = (0..16).map(|c| { let mut h = 0; while h < 6 && self.board[c][5 - h] > 0.0 { h += 1; } h }).collect();
                let choices: Vec<usize> = (0..16).filter(|&c| heights[c] < 6).collect();
                if choices.is_empty() {
                    self.wipe = 1.0;
                } else {
                    self.col = choices[rng.gen_range(0..choices.len())] as i32;
                    self.row = -1.0;
                    self.tone = rng.gen::<f64>();
                }
            }
            if self.col >= 0 {
                self.row += dt * 14.0;
                let below = self.row.floor() as i32 + 1;
                if below >= 6 || (below >= 0 && self.board[self.col as usize][below as usize] > 0.0) {
                    let landed = (below - 1).max(0) as usize;
                    self.board[self.col as usize][landed] = 1.0 + self.tone;
                    self.col = -1;
                    if landed == 0 { self.wipe = 0.8; }
                }
            }
        }
        for c in 0..LAMP_COUNT {
            let cc = key_col(c); let rr = key_row(c);
            let mut val = self.board[cc][rr];
            if cc as i32 == self.col && self.row.floor() as i32 == rr as i32 { val = 1.0 + self.tone; }
            frame.cells[c] = if val > 0.0 {
                if ctx.settings.auto_color { Rgb::from_hsv((val - 1.0) * 360.0, 1.0, 1.0) } else { ctx.blend(val - 1.0, key_u(c)) }
            } else { ctx.secondary(0.5).scale(0.04) };
        }
    }
}

struct BouncingBallEffect { px: f64, py: f64, vx: f64, vy: f64 }
impl BouncingBallEffect { fn new() -> Self { Self { px: WIDTH_PITCH / 2.0, py: HEIGHT_PITCH / 2.0, vx: 7.0, vy: 4.0 } } }
impl Effect for BouncingBallEffect {
    fn meta(&self) -> EffectMeta { EffectMeta { id: "ret-ball", name: "Bouncing Ball", category: "Retro", uses_audio: false, uses_keys: false, works_as_overlay: false } }
    fn reset(&mut self) { *self = Self::new(); }
    fn render(&mut self, frame: &mut Frame, ctx: &mut EffectContext) {
        let dt = ctx.dt.clamp(0.0, 0.1) * ctx.settings.speed;
        self.px += self.vx * dt; self.py += self.vy * dt;
        if self.px < 0.5 { self.px = 0.5; self.vx = self.vx.abs(); } else if self.px > WIDTH_PITCH - 0.5 { self.px = WIDTH_PITCH - 0.5; self.vx = -self.vx.abs(); }
        if self.py < 0.5 { self.py = 0.5; self.vy = self.vy.abs(); } else if self.py > HEIGHT_PITCH - 0.5 { self.py = HEIGHT_PITCH - 0.5; self.vy = -self.vy.abs(); }
        let ball_col = ctx.primary(self.px / WIDTH_PITCH);
        for c in 0..LAMP_COUNT {
            let blvl = (1.0 - key_dist(c, self.px, self.py) / 0.85).clamp(0.0, 1.0);
            frame.cells[c] = if blvl > 0.0 { Rgb::lerp(ball_col, WHITE, (blvl - 0.5).max(0.0) * 1.6).scale(blvl) } else { BLACK };
        }
    }
}

struct PaddleRallyEffect { bx: f64, by: f64, bvx: f64, bvy: f64, p1: f64, p2: f64 }
impl PaddleRallyEffect { fn new() -> Self { Self { bx: WIDTH_PITCH / 2.0, by: HEIGHT_PITCH / 2.0, bvx: 8.0, bvy: 3.5, p1: HEIGHT_PITCH / 2.0, p2: HEIGHT_PITCH / 2.0 } } }
impl Effect for PaddleRallyEffect {
    fn meta(&self) -> EffectMeta { EffectMeta { id: "ret-paddle", name: "Paddle Rally", category: "Retro", uses_audio: false, uses_keys: false, works_as_overlay: false } }
    fn reset(&mut self) { *self = Self::new(); }
    fn render(&mut self, frame: &mut Frame, ctx: &mut EffectContext) {
        let dt = ctx.dt.clamp(0.0, 0.1) * ctx.settings.speed;
        self.bx += self.bvx * dt; self.by += self.bvy * dt;
        self.p1 += (self.by - self.p1) * 4.0 * dt; self.p2 += (self.by - self.p2) * 4.0 * dt;
        if self.bx <= 1.0 { self.bx = 1.0; self.bvx = self.bvx.abs(); } else if self.bx >= WIDTH_PITCH - 1.0 { self.bx = WIDTH_PITCH - 1.0; self.bvx = -self.bvx.abs(); }
        if self.by <= 0.5 { self.by = 0.5; self.bvy = self.bvy.abs(); } else if self.by >= HEIGHT_PITCH - 0.5 { self.by = HEIGHT_PITCH - 0.5; self.bvy = -self.bvy.abs(); }
        for c in 0..LAMP_COUNT {
            let x = key_x(c); let y = key_y(c);
            frame.cells[c] = if x < 1.5 && (y - self.p1).abs() < 1.2 { ctx.primary(0.1) }
                else if x > WIDTH_PITCH - 1.5 && (y - self.p2).abs() < 1.2 { ctx.secondary(0.9) }
                else if key_dist(c, self.bx, self.by) < 0.8 { WHITE } else { BLACK };
        }
    }
}

struct SnakeHuntEffect { body: Vec<(usize, usize)>, dir: (i32, i32), food: (usize, usize), clock: f64 }
impl SnakeHuntEffect { fn new() -> Self { Self { body: vec![(5, 2), (4, 2), (3, 2)], dir: (1, 0), food: (10, 3), clock: 0.0 } } }
impl Effect for SnakeHuntEffect {
    fn meta(&self) -> EffectMeta { EffectMeta { id: "ret-snake-hunt", name: "Snake Hunt", category: "Retro", uses_audio: false, uses_keys: false, works_as_overlay: false } }
    fn reset(&mut self) { *self = Self::new(); }
    fn render(&mut self, frame: &mut Frame, ctx: &mut EffectContext) {
        let dt = ctx.dt.clamp(0.0, 0.1) * ctx.settings.speed;
        self.clock += dt;
        if self.clock >= 0.18 {
            self.clock -= 0.18;
            let (hx, hy) = self.body[0]; let (fx, fy) = self.food;
            if hx < fx && self.dir != (-1, 0) { self.dir = (1, 0); }
            else if hx > fx && self.dir != (1, 0) { self.dir = (-1, 0); }
            else if hy < fy && self.dir != (0, -1) { self.dir = (0, 1); }
            else if hy > fy && self.dir != (0, 1) { self.dir = (0, -1); }
            let nh = (((hx as i32 + self.dir.0).rem_euclid(16)) as usize, ((hy as i32 + self.dir.1).rem_euclid(6)) as usize);
            self.body.insert(0, nh);
            if nh == self.food {
                let mut rng = rand::thread_rng();
                self.food = (rng.gen_range(0..16), rng.gen_range(0..6));
            } else { self.body.pop(); }
        }
        frame.clear();
        for c in 0..LAMP_COUNT {
            let pos = (key_col(c), key_row(c));
            if pos == self.food { frame.cells[c] = Rgb::new(255, 30, 30); }
            else if let Some(idx) = self.body.iter().position(|&p| p == pos) {
                frame.cells[c] = Rgb::new(50, 255, 50).scale(1.0 - idx as f64 / self.body.len() as f64 * 0.6);
            }
        }
    }
}

struct SortingEffect { values: [usize; 16], clock: f64, i: usize, j: usize }
impl SortingEffect {
    fn new() -> Self {
        let mut s = Self { values: [0; 16], clock: 0.0, i: 0, j: 0 };
        s.shuffle();
        s
    }
    fn shuffle(&mut self) {
        use rand::seq::SliceRandom;
        let mut v: Vec<usize> = (0..16).collect();
        v.shuffle(&mut rand::thread_rng());
        self.values.copy_from_slice(&v);
        self.i = 0; self.j = 0;
    }
}
impl Effect for SortingEffect {
    fn meta(&self) -> EffectMeta { EffectMeta { id: "ret-sort", name: "Sorting Algorithm", category: "Retro", uses_audio: false, uses_keys: false, works_as_overlay: false } }
    fn reset(&mut self) { self.shuffle(); }
    fn render(&mut self, frame: &mut Frame, ctx: &mut EffectContext) {
        let dt = ctx.dt.clamp(0.0, 0.1) * ctx.settings.speed;
        self.clock += dt;
        if self.clock >= 0.08 {
            self.clock -= 0.08;
            if self.j < 15 - self.i {
                if self.values[self.j] > self.values[self.j + 1] { self.values.swap(self.j, self.j + 1); }
                self.j += 1;
            } else {
                self.j = 0; self.i += 1;
                if self.i >= 15 { self.shuffle(); }
            }
        }
        frame.clear();
        for c in 0..LAMP_COUNT {
            let col = key_col(c); let row = key_row(c);
            if 5 - row <= (self.values[col] * 6) / 16 {
                frame.cells[c] = if col == self.j { WHITE } else { ctx.primary(col as f64 / 16.0) };
            }
        }
    }
}

struct GlitchEffect { shift_row: i32, offset: i32, dur: f64 }
impl Effect for GlitchEffect {
    fn meta(&self) -> EffectMeta { EffectMeta { id: "sci-glitch", name: "Glitch", category: "Sci-fi", uses_audio: false, uses_keys: false, works_as_overlay: false } }
    fn reset(&mut self) { self.shift_row = -1; self.dur = 0.0; }
    fn render(&mut self, frame: &mut Frame, ctx: &mut EffectContext) {
        let dt = ctx.dt.clamp(0.0, 0.1) * ctx.settings.speed;
        let mut rng = rand::thread_rng();
        if self.dur > 0.0 { self.dur -= dt; }
        else if rng.gen::<f64>() < 0.15 {
            self.shift_row = rng.gen_range(0..6);
            self.offset = rng.gen_range(-3..=3);
            self.dur = rng.gen_range(0.05..0.25);
        } else { self.shift_row = -1; }
        for c in 0..LAMP_COUNT {
            let r = key_row(c) as i32; let col = key_col(c) as i32; let u = key_u(c);
            frame.cells[c] = if r == self.shift_row {
                Rgb::from_hsv(((col + self.offset).rem_euclid(16)) as f64 * 25.0 + ctx.time * 100.0, 1.0, 1.0)
            } else { ctx.blend(wave(ctx.time * 2.0 + u * 4.0), u).scale(0.3) };
        }
    }
}

struct FireworksEffect { bursts: Vec<(f64, f64, f64, f64)>, next: f64, time: f64 }
impl Effect for FireworksEffect {
    fn meta(&self) -> EffectMeta { EffectMeta { id: "cel-fireworks", name: "Fireworks", category: "Celebrations", uses_audio: false, uses_keys: false, works_as_overlay: false } }
    fn reset(&mut self) { self.bursts.clear(); self.next = 0.0; self.time = 0.0; }
    fn render(&mut self, frame: &mut Frame, ctx: &mut EffectContext) {
        let dt = ctx.dt.clamp(0.0, 0.1) * ctx.settings.speed;
        self.time += dt;
        let mut rng = rand::thread_rng();
        if self.time >= self.next {
            self.bursts.push((rng.gen_range(2.0..WIDTH_PITCH - 2.0), rng.gen_range(1.0..HEIGHT_PITCH - 1.0), 0.0, rng.gen_range(0.0..360.0)));
            self.next = self.time + rng.gen_range(0.4..0.9);
        }
        for b in &mut self.bursts { b.2 += dt; }
        self.bursts.retain(|b| b.2 <= 1.2);
        frame.clear();
        for c in 0..LAMP_COUNT {
            let x = key_x(c); let y = key_y(c);
            let mut col = BLACK;
            for &(bx, by, age, hue) in &self.bursts {
                let ring = glow((x - bx).hypot((y - by) * 1.3) - age * 4.5, 0.4) * (1.0 - age / 1.2);
                if ring > 0.05 { col = Rgb::max(col, Rgb::from_hsv(hue, 1.0, 1.0).scale(ring)); }
            }
            frame.cells[c] = col;
        }
    }
}

fn letter_to_lamp(ch: char) -> Option<usize> {
    match ch.to_ascii_uppercase() {
        'A' => Some(58), 'B' => Some(65), 'C' => Some(63), 'D' => Some(56), 'E' => Some(34),
        'F' => Some(55), 'G' => Some(54), 'H' => Some(53), 'I' => Some(39), 'J' => Some(52),
        'K' => Some(51), 'L' => Some(50), 'M' => Some(67), 'N' => Some(66), 'O' => Some(40),
        'P' => Some(41), 'Q' => Some(32), 'R' => Some(35), 'S' => Some(57), 'T' => Some(36),
        'U' => Some(38), 'V' => Some(64), 'W' => Some(33), 'X' => Some(62), 'Y' => Some(37),
        'Z' => Some(61), _ => None,
    }
}

fn num_to_word_list(n: u16) -> Vec<&'static str> {
    const ONES: [&str; 20] = [
        "ZERO", "ONE", "TWO", "THREE", "FOUR", "FIVE", "SIX", "SEVEN", "EIGHT", "NINE",
        "TEN", "ELEVEN", "TWELVE", "THIRTEEN", "FOURTEEN", "FIFTEEN", "SIXTEEN", "SEVENTEEN", "EIGHTEEN", "NINETEEN",
    ];
    const TENS: [&str; 6] = ["", "", "TWENTY", "THIRTY", "FORTY", "FIFTY"];
    if n < 20 {
        vec![ONES[n as usize]]
    } else {
        let t = (n / 10) as usize;
        let o = (n % 10) as usize;
        if o == 0 { vec![TENS[t]] } else { vec![TENS[t], ONES[o]] }
    }
}

struct WordClockEffect;
impl Effect for WordClockEffect {
    fn meta(&self) -> EffectMeta { EffectMeta { id: "ret-loading", name: "Word Clock", category: "Handy", uses_audio: false, uses_keys: false, works_as_overlay: false } }
    fn render(&mut self, frame: &mut Frame, ctx: &mut EffectContext) {
        let st = unsafe {
            let mut t = std::mem::zeroed();
            windows_sys::Win32::System::SystemInformation::GetLocalTime(&mut t);
            t
        };
        frame.clear();

        // Seconds on number row 1..0 (lamps 29..=20): light 1..9 one by one, disappear on 0
        const NUM_ROW: [usize; 10] = [29, 28, 27, 26, 25, 24, 23, 22, 21, 20];
        let sec_mod = (st.wSecond as usize) % 10;
        if sec_mod > 0 {
            for i in 0..sec_mod {
                frame.cells[NUM_ROW[i]] = ctx.secondary(i as f64 / 9.0);
            }
        }

        // Words: Hour -> Minute (1 or 2 words) -> AM/PM, one word at a time with long fade
        let h12 = match st.wHour % 12 { 0 => 12, x => x };
        let mut words: Vec<(&str, Rgb)> = Vec::new();
        for w in num_to_word_list(h12) {
            words.push((w, Rgb::new(0, 220, 255)));
        }
        if st.wMinute == 0 {
            words.push(("OCLOCK", Rgb::new(255, 200, 40)));
        } else if st.wMinute < 10 {
            words.push(("OH", Rgb::new(255, 200, 40)));
            for w in num_to_word_list(st.wMinute) {
                words.push((w, Rgb::new(255, 200, 40)));
            }
        } else {
            for w in num_to_word_list(st.wMinute) {
                words.push((w, Rgb::new(255, 200, 40)));
            }
        }
        words.push((if st.wHour < 12 { "AM" } else { "PM" }, Rgb::new(255, 60, 160)));

        const WORD_SLOT: f64 = 2.4;
        let total = words.len() as f64 * WORD_SLOT + 0.8;
        let cyc = ctx.real_time % total;
        let idx = (cyc / WORD_SLOT) as usize;
        if let Some(&(word, col)) = words.get(idx) {
            let t = cyc - idx as f64 * WORD_SLOT;
            // Smooth fade-in (0..0.18s), hold (0.18..0.90s), long fade-out (0.90..2.25s), brief dark (2.25..2.40s)
            let bright = if t < 0.18 {
                t / 0.18
            } else if t < 0.90 {
                1.0
            } else if t < 2.25 {
                1.0 - (t - 0.90) / 1.35
            } else {
                0.0
            };
            if bright > 0.01 {
                let c = col.scale(bright);
                for ch in word.chars() {
                    if let Some(lamp) = letter_to_lamp(ch) {
                        frame.cells[lamp] = Rgb::max(frame.cells[lamp], c);
                    }
                }
            }
        }
    }
}

pub fn create_visual(id: &str) -> Option<Box<dyn Effect>> {
    Some(match id {
        "static" => shader("static", "Static Colour", "Common", |c, _, _, ctx| {
            if ctx.settings.auto_color { Rgb::from_hsv(key_u(c) * 300.0, 1.0, 1.0) } else { ctx.settings.color }
        }),
        "gradient" => shader("gradient", "Gradient", "Basic", |c, _, _, ctx| ctx.blend(key_u(c), key_u(c))),
        "breathing" => shader("breathing", "Breathing 1", "Common", |c, _, _, ctx| {
            ctx.primary(key_u(c)).scale(0.5 - 0.5 * (ctx.time * 2.0 * std::f64::consts::PI / 3.0).cos())
        }),
        "wave-rainbow" => shader("wave-rainbow", "Rainbow Wave", "Common", |c, _, _, ctx| Rgb::from_hsv(key_u(c) * 360.0 - ctx.time * 90.0, 1.0, 1.0)),
        "siren" => shader("siren", "Siren", "Common", |c, _, _, ctx| {
            let u = key_u(c);
            let sweep = (ctx.time * 4.5).sin();
            let left = (1.0 - u) * (0.5 + 0.5 * sweep);
            let right = u * (0.5 - 0.5 * sweep);
            let red = Rgb::new(255, 20, 30).scale((left * 1.45).min(1.0));
            let blue = Rgb::new(20, 110, 255).scale((right * 1.45).min(1.0));
            Rgb::max(red, blue)
        }),
        "neon" => shader("neon", "Neon Cycle", "Common", |_, _, _, ctx| Rgb::from_hsv(ctx.time * 45.0, 1.0, 1.0)),
        "snake" => shader("snake", "Snake", "Animated", |c, _, _, ctx| {
            let r = key_row(c); let col = key_col(c);
            let idx = (r * 16 + if r % 2 == 0 { col } else { 15 - col }) as f64;
            let head = (ctx.time * 14.0).rem_euclid(84.0);
            let behind = (head - idx).rem_euclid(84.0);
            if behind > 12.0 { ctx.secondary(0.5).scale(0.04) }
            else { let lvl = 1.0 - behind / 12.0; ctx.primary(1.0 - behind / 84.0).scale(lvl * lvl) }
        }),
        "radar" => shader("radar", "Radar Sweep", "Animated", |_, x, y, ctx| {
            let beam = (ctx.time * std::f64::consts::PI).rem_euclid(2.0 * std::f64::consts::PI);
            let angle = (y - HEIGHT_PITCH / 2.0).atan2(x - WIDTH_PITCH / 2.0);
            let lvl = (-(beam - angle).rem_euclid(2.0 * std::f64::consts::PI) * 2.2).exp();
            Rgb::max(ctx.primary(angle / (2.0 * std::f64::consts::PI) + 0.5).scale(lvl), ctx.settings.color2.scale(0.04))
        }),
        "spotlight" => shader("spotlight", "Spotlight", "Animated", |c, _, _, ctx| {
            let sx = WIDTH_PITCH * (0.5 + 0.42 * (ctx.time * 0.9).sin());
            let sy = HEIGHT_PITCH * (0.5 + 0.38 * (ctx.time * 1.7 + 1.0).sin());
            ctx.primary(key_u(c)).scale(glow(key_dist(c, sx, sy) / 3.2, 1.0))
        }),
        "heartbeat" => shader("heartbeat", "Heartbeat", "Animated", |_, _, _, ctx| {
            let t = fract(ctx.time * 1.2);
            let thump = (-t * 15.0).exp() + if t > 0.22 { (-(t - 0.22) * 15.0).exp() } else { 0.0 };
            ctx.primary(0.5).scale(thump.min(1.0))
        }),
        "aurora-classic" => shader("aurora-classic", "Aurora 1", "Animated", |c, x, y, ctx| {
            let curtain = (x * 0.45 + ctx.time * 1.1).sin() * 1.2 + HEIGHT_PITCH * 0.5;
            Rgb::lerp(Rgb::new(0, 255, 140), Rgb::new(0, 120, 255), wave(key_u(c) * 2.0 + ctx.time * 0.5)).scale(glow(y - curtain, 1.4))
        }),
        "matrix-rain" => Box::new(MatrixRain::new()),
        "snow" => Box::new(SnowEffect { flakes: Vec::new(), spawn: 0.0 }),
        "amb-candle" => shader("amb-candle", "Candlelight", "Ambient", |c, x, _, ctx| {
            let fl = 0.55 + 0.30 * noise(x * 0.45, ctx.time * 1.4) + 0.15 * noise(c as f64 * 1.7, ctx.time * 3.5);
            palette(fl, &[Rgb::new(150, 40, 0), Rgb::new(255, 120, 20), Rgb::new(255, 190, 90)]).scale(0.35 + 0.65 * fl)
        }),
        "amb-tide" => shader("amb-tide", "Tide", "Ambient", |c, x, y, ctx| {
            let h = HEIGHT_PITCH * (0.5 + 0.32 * (ctx.time * 2.0 * std::f64::consts::PI / 9.0).sin());
            let surf = HEIGHT_PITCH - h + 0.3 * (x * 0.8 + ctx.time * 1.6).sin();
            let u = key_u(c);
            let water = ctx.primary(u).scale(1.0 - 0.55 * ((y - surf) / HEIGHT_PITCH).clamp(0.0, 1.0));
            Rgb::lerp(ctx.secondary(u).scale(0.08), water, smooth(surf - 0.4, surf + 0.4, y))
        }),
        "amb-clouds" => shader("amb-clouds", "Drifting Clouds", "Ambient", |c, x, y, ctx| {
            let cl = smooth(0.45, 0.78, cloud(x * 0.22 - ctx.time * 0.25, y * 0.35 + 3.0));
            let u = key_u(c);
            Rgb::lerp(ctx.primary(u).scale(0.30), Rgb::lerp(WHITE, ctx.secondary(u), 0.15).scale(0.85), cl)
        }),
        "amb-sunset" => shader("amb-sunset", "Sunset Glow", "Ambient", |c, x, _, ctx| {
            let t = key_v(c) + 0.12 * (x * 0.35 + ctx.time * 0.5).sin() + 0.06 * (ctx.time * 0.21).sin();
            palette(t, &[Rgb::new(40, 0, 90), Rgb::new(170, 0, 120), Rgb::new(255, 40, 60), Rgb::new(255, 120, 0), Rgb::new(255, 200, 60)])
        }),
        "amb-fireflies" => shader("amb-fireflies", "Fireflies", "Ambient", |_, x, y, ctx| {
            let mut col = Rgb::new(0, 10, 3);
            for i in 0..11i64 {
                let a = hash_int(i * 3 + 1); let b = hash_int(i * 3 + 2); let c = hash_int(i * 3 + 3);
                let fx = WIDTH_PITCH * (0.5 + 0.47 * (ctx.time * (0.13 + 0.12 * a) + a * 20.0).sin());
                let fy = HEIGHT_PITCH * (0.5 + 0.45 * (ctx.time * (0.17 + 0.15 * b) + b * 20.0).sin());
                let lvl = wave(ctx.time * (1.2 + c) + c * 30.0).powi(3) * glow((x - fx).hypot(y - fy), 0.9);
                if lvl >= 0.02 { col = Rgb::max(col, Rgb::new(190, 255, 60).scale(lvl)); }
            }
            col
        }),
        "amb-breath-wave" => shader("amb-breath-wave", "Breathing 2 (Wave)", "Ambient", |c, _, _, ctx| {
            let u = key_u(c);
            ctx.blend(u, u).scale(0.08 + 0.92 * (0.5 - 0.5 * (2.0 * std::f64::consts::PI * (ctx.time / 4.5 - u * 0.7)).cos()))
        }),
        "amb-zen" => shader("amb-zen", "Zen Garden", "Ambient", |_, x, y, ctx| {
            let d = (x - WIDTH_PITCH * 0.35).hypot((y - HEIGHT_PITCH * 0.5) * 1.5);
            let sand = Rgb::lerp(Rgb::new(60, 55, 45), Rgb::new(200, 190, 160), 0.4 + 0.6 * wave(d * 1.8 - ctx.time * 0.25));
            Rgb::lerp(sand, Rgb::new(80, 140, 50), smooth(1.6, 0.9, (x - WIDTH_PITCH * 0.75).hypot((y - HEIGHT_PITCH * 0.4) * 1.8)))
        }),
        "amb-moonlight" => shader("amb-moonlight", "Moonlight", "Ambient", |_, x, y, ctx| {
            let g = glow((x - WIDTH_PITCH * 0.8).hypot(y - 0.5), 4.5);
            let beam = smooth(0.3, 0.8, noise(x * 0.3 - ctx.time * 0.1, y * 0.2));
            Rgb::lerp(Rgb::new(4, 6, 20), Rgb::new(215, 230, 255), g * 0.75 + beam * 0.15)
        }),
        "amb-lava-blobs" => shader("amb-lava-blobs", "Lava 1 (Blobs)", "Ambient", |_, x, y, ctx| {
            let n = cloud(x * 0.35, y * 0.45 - ctx.time * 0.3);
            palette(smooth(0.48, 0.75, n), &[Rgb::new(30, 5, 2), Rgb::new(255, 60, 0), Rgb::new(255, 180, 10)]).scale(0.2 + 0.8 * smooth(0.35, 0.65, n))
        }),
        "pat-plasma" => shader("pat-plasma", "Plasma", "Patterns", |c, x, y, ctx| {
            let t = ctx.time * 0.8;
            let v = (x * 0.55 + t).sin() + (y * 0.9 - t * 1.3).sin() + ((x + y) * 0.35 + t * 0.7).sin() + ((x - WIDTH_PITCH / 2.0).hypot((y - HEIGHT_PITCH / 2.0) * 1.414) * 0.75 - t * 1.1).sin();
            if ctx.settings.auto_color { Rgb::from_hsv(v * 50.0 + ctx.time * 25.0, 1.0, 1.0) } else { ctx.blend(wave(v * std::f64::consts::FRAC_PI_2), key_u(c)) }
        }),
        "pat-kaleido" => shader("pat-kaleido", "Kaleidoscope", "Patterns", |_, x, y, ctx| {
            let slice = std::f64::consts::FRAC_PI_3;
            let dx = x - WIDTH_PITCH / 2.0; let dy = (y - HEIGHT_PITCH / 2.0) * 1.6;
            let r = dx.hypot(dy); let folded = ((dy.atan2(dx) + ctx.time * 0.25).rem_euclid(slice) - slice / 2.0).abs();
            let v = noise(folded * 4.0 + 3.0, r * 0.45 - ctx.time * 0.6);
            let col = if ctx.settings.auto_color { Rgb::from_hsv(v * 260.0 + r * 12.0 + ctx.time * 30.0, 1.0, 1.0) } else { ctx.blend(v, folded / (slice / 2.0)) };
            col.scale(0.25 + 0.75 * smooth(0.25, 0.75, v))
        }),
        "pat-spiral" => shader("pat-spiral", "Spiral", "Patterns", |_, x, y, ctx| {
            let dx = x - WIDTH_PITCH / 2.0; let dy = (y - HEIGHT_PITCH / 2.0) * 1.5; let r = dx.hypot(dy);
            let s = dy.atan2(dx) / (2.0 * std::f64::consts::PI) * 3.0 + r * 0.28 - ctx.time * 0.5;
            let col = if ctx.settings.auto_color { Rgb::from_hsv(s * 120.0, 1.0, 1.0) } else { ctx.blend(if fract(s * 0.5) < 0.5 { 0.0 } else { 1.0 }, r / 9.0) };
            col.scale(0.06 + 0.94 * wave(2.0 * std::f64::consts::PI * s).powi(2))
        }),
        "pat-tunnel" => shader("pat-tunnel", "Tunnel", "Patterns", |_, x, y, ctx| {
            let r = (x - WIDTH_PITCH / 2.0).hypot((y - HEIGHT_PITCH / 2.0) * 2.2);
            let depth = (r + 0.6).ln() * 3.0 - ctx.time * 1.4;
            let ring = depth.floor() as i32;
            let col = if ctx.settings.auto_color { Rgb::from_hsv(ring as f64 * 40.0, 1.0, 1.0) } else { ctx.blend(if (ring & 1) == 0 { 0.0 } else { 1.0 }, 0.5) };
            col.scale((r / 7.0).clamp(0.15, 1.0) * (0.35 + 0.65 * smooth(0.0, 0.25, fract(depth)) * smooth(1.0, 0.75, fract(depth))))
        }),
        "pat-checker" => shader("pat-checker", "Checkerboard", "Patterns", |c, x, _, ctx| {
            let even = ((key_col(c) + key_row(c)) & 1) == 0;
            let swap = smooth(-0.6, 0.6, (2.0 * std::f64::consts::PI * (ctx.time / 4.0 - x / 25.0)).sin());
            ctx.blend(if even { swap } else { 1.0 - swap }, key_u(c))
        }),
        "pat-stripes" => shader("pat-stripes", "Diagonal Stripes", "Patterns", |c, x, y, ctx| {
            ctx.blend(smooth(0.35, 0.65, wave(2.0 * std::f64::consts::PI * ((x + y * 0.9) * 0.3 - ctx.time * 0.55))), key_u(c))
        }),
        "pat-moire" => shader("pat-moire", "Moiré", "Patterns", |c, x, y, ctx| {
            let cx = WIDTH_PITCH / 2.0; let cy = HEIGHT_PITCH / 2.0;
            let ra = (x - (cx + 5.0 * (ctx.time * 0.31).sin())).hypot((y - (cy + 2.0 * (ctx.time * 0.43).cos())) * 1.5);
            let rb = (x - (cx - 5.0 * (ctx.time * 0.27 + 1.0).sin())).hypot((y - (cy - 2.0 * (ctx.time * 0.37 + 2.0).cos())) * 1.5);
            let v = wave(ra * 1.8) * wave(rb * 1.8);
            ctx.blend(v, key_u(c)).scale(0.1 + 0.9 * v)
        }),
        "pat-cells" => shader("pat-cells", "Living Cells", "Patterns", |c, x, y, ctx| {
            let n1 = noise(x * 0.4 + ctx.time * 0.3, y * 0.6);
            let n2 = noise(x * 0.4 - ctx.time * 0.25 + 15.0, y * 0.6 + 8.0);
            ctx.blend(wave(((n1 * std::f64::consts::PI * 3.0).sin() * (n2 * std::f64::consts::PI * 3.0).cos()) * 2.0), key_u(c))
        }),
        "pat-chevrons" => shader("pat-chevrons", "Chevrons", "Patterns", |c, x, y, ctx| {
            ctx.blend(smooth(0.35, 0.65, wave(((x - WIDTH_PITCH / 2.0).abs() * 0.8 - y * 0.9) - ctx.time * 1.8)), key_u(c))
        }),
        "pat-diamonds" => shader("pat-diamonds", "Diamonds", "Patterns", |c, x, y, ctx| {
            ctx.blend(wave(((x - WIDTH_PITCH / 2.0).abs() + (y - HEIGHT_PITCH / 2.0).abs() * 1.6) * 0.6 - ctx.time * 1.5), key_u(c))
        }),
        "pat-interference" => shader("pat-interference", "Interference", "Patterns", |c, x, y, ctx| {
            let s = (x * 0.8 + ctx.time * 1.4).sin() + (y * 1.6 - ctx.time * 1.1).sin() + ((x * 0.7 - y * 0.8) + ctx.time * 0.9).sin();
            ctx.blend(wave(s * 1.5), key_u(c))
        }),
        "pat-dissolve" => shader("pat-dissolve", "Dissolve", "Patterns", |c, x, y, ctx| {
            let th = noise(x * 0.8, y * 1.2);
            ctx.blend(smooth(th - 0.15, th + 0.15, wave(ctx.time * std::f64::consts::FRAC_PI_2)), key_u(c))
        }),
        "pat-turn-gradient" => shader("pat-turn-gradient", "Turning Gradient", "Patterns", |c, x, y, ctx| {
            let a = ctx.time * 0.6;
            let proj = (x - WIDTH_PITCH / 2.0) * a.cos() + (y - HEIGHT_PITCH / 2.0) * a.sin() * 2.0;
            ctx.blend(wave(proj / (WIDTH_PITCH * 0.5) * std::f64::consts::PI), key_u(c))
        }),
        "pat-ribbons" => shader("pat-ribbons", "Ribbons", "Patterns", |c, x, y, ctx| {
            let y1 = (x * 0.35 + ctx.time * 1.2).sin() * 1.2 + HEIGHT_PITCH * 0.35;
            let y2 = (x * 0.40 - ctx.time * 0.9).cos() * 1.4 + HEIGHT_PITCH * 0.65;
            Rgb::add(ctx.primary(key_u(c)).scale(glow(y - y1, 0.7)), ctx.secondary(key_u(c)).scale(glow(y - y2, 0.7)))
        }),
        "nat-ocean" => shader("nat-ocean", "Ocean Waves", "Nature", |_, x, y, ctx| {
            let sw = wave(y * 1.05 - ctx.time * 1.3 + 0.5 * (x * 0.28 + ctx.time * 0.3).sin());
            let crest = sw.powi(8) * (0.6 + 0.4 * noise(x * 0.9, ctx.time));
            Rgb::lerp(Rgb::lerp(Rgb::new(0, 30, 90), Rgb::new(0, 130, 190), sw), Rgb::new(220, 245, 255), crest)
        }),
        "nat-sunrise" => shader("nat-sunrise", "Sunrise", "Nature", |c, x, y, ctx| {
            let t = fract(ctx.time / 24.0);
            let h = (std::f64::consts::PI * t).sin();
            let sx = WIDTH_PITCH * (0.1 + 0.8 * t);
            let sy = HEIGHT_PITCH + 1.2 - (HEIGHT_PITCH + 0.6) * h;
            let sky = if h < 0.4 { Rgb::lerp(Rgb::new(3, 4, 22), Rgb::new(255, 80, 40), h / 0.4) } else { Rgb::lerp(Rgb::new(255, 80, 40), Rgb::new(70, 160, 255), (h - 0.4) / 0.6) };
            let sky = Rgb::lerp(sky, Rgb::new(255, 80, 40), key_v(c) * (1.0 - h) * 0.5).scale(0.35 + 0.65 * h.max(0.15));
            Rgb::lerp(sky, Rgb::new(255, 220, 120), glow((x - sx).hypot(y - sy), 1.6))
        }),
        "nat-forest" => shader("nat-forest", "Forest Canopy", "Nature", |_, x, y, ctx| {
            let leaves = Rgb::lerp(Rgb::new(0, 35, 5), Rgb::new(30, 140, 20), cloud(x * 0.4, y * 0.45 + ctx.time * 0.08));
            Rgb::lerp(leaves, Rgb::new(210, 255, 120), smooth(0.62, 0.85, noise(x * 0.55 + ctx.time * 0.3, y * 0.6 - ctx.time * 0.1)) * 0.8)
        }),
        "nat-waterfall" => shader("nat-waterfall", "Waterfall", "Nature", |_, x, y, ctx| {
            let lane = (x * 1.4).floor() as i64;
            let streak = wave(2.0 * std::f64::consts::PI * (y * 0.45 - ctx.time * (2.2 + 1.6 * hash_int(lane)) * 0.5 + hash_int(lane + 50) * 10.0)).powi(3);
            let foam = smooth(4.3, 5.3, y) * (0.5 + 0.5 * noise(x * 1.5, ctx.time * 4.0));
            Rgb::lerp(Rgb::lerp(Rgb::new(0, 25, 60), Rgb::new(60, 170, 255), 0.25 + 0.75 * streak), Rgb::new(230, 250, 255), foam)
        }),
        "nat-lava-flow" => shader("nat-lava-flow", "Lava 2 (Flow)", "Nature", |_, x, y, ctx| {
            let n = cloud(x * 0.32 - ctx.time * 0.18, y * 0.5 + ctx.time * 0.05);
            fire_color((0.12 + 0.85 * (1.0 - (n - 0.5).abs() * 7.0).max(0.0) + 0.10 * noise(x, ctx.time * 2.0)) * 0.92)
        }),
        "nat-leaves" => Box::new(FallingLeavesEffect { leaves: Vec::new(), spawn: 0.0 }),
        "nat-bubbles" => Box::new(BubblesEffect { bubbles: Vec::new(), spawn: 0.0 }),
        "nat-coral" => shader("nat-coral", "Coral Reef", "Nature", |c, x, y, ctx| {
            let corals = [Rgb::new(255, 60, 110), Rgb::new(255, 140, 40), Rgb::new(50, 220, 160), Rgb::new(160, 50, 240)];
            let sway = (x * 0.5 + ctx.time * 1.5 + y).sin() * 0.3;
            Rgb::max(Rgb::new(0, 15, 35), palette(fract(key_col(c) as f64 * 0.23), &corals).scale((0.3 + 0.7 * (1.0 - key_v(c) * 0.5)) * (0.8 + 0.2 * sway)))
        }),
        "nat-frost" => shader("nat-frost", "Frost", "Nature", |_, x, y, ctx| {
            Rgb::lerp(Rgb::new(2, 10, 30), Rgb::new(180, 225, 255), smooth(0.4, 0.75, noise(x * 1.2, y * 1.5)) + noise(x * 3.0 + ctx.time * 0.2, y * 3.0).powi(4) * 0.4)
        }),
        "nat-meadow" => shader("nat-meadow", "Meadow", "Nature", |c, x, y, ctx| {
            let grass = Rgb::lerp(Rgb::new(20, 90, 15), Rgb::new(60, 160, 30), wave((x * 0.4 - ctx.time * 2.0 + y * 0.3).sin()));
            if hash_int(c as i64 * 43) > 0.82 { Rgb::lerp(grass, Rgb::new(255, 200, 40), 0.7 + 0.3 * wave(ctx.time * 2.0 + c as f64)) } else { grass }
        }),
        "spc-warp" => Box::new(WarpSpeedEffect { stars: Vec::new(), spawn: 0.0 }),
        "spc-galaxy" => shader("spc-galaxy", "Galaxy", "Space", |_, x, y, ctx| {
            let dx = x - WIDTH_PITCH / 2.0; let dy = (y - HEIGHT_PITCH / 2.0) * 2.4; let r = dx.hypot(dy) + 0.01;
            let arms = wave(2.0 * (dy.atan2(dx) - r.ln() * 2.2 + ctx.time * 0.35)).powi(3) * (-r / 6.0).exp();
            Rgb::max(Rgb::lerp(Rgb::new(90, 120, 255), Rgb::new(180, 60, 220), wave(r * 0.6)).scale((arms * 1.6).min(1.0)), Rgb::new(255, 230, 170).scale(glow(r, 1.4)))
        }),
        "spc-nebula" => shader("spc-nebula", "Nebula", "Space", |_, x, y, ctx| {
            let a = cloud(x * 0.2 + ctx.time * 0.06, y * 0.3); let b = cloud(x * 0.25 - ctx.time * 0.05 + 20.0, y * 0.35 + 9.0);
            Rgb::add(Rgb::new(255, 40, 160).scale(smooth(0.45, 0.8, a) * 0.8), Rgb::new(40, 180, 220).scale(smooth(0.5, 0.85, b) * 0.7))
        }),
        "spc-shooting-stars" => Box::new(ShootingStarsEffect { meteors: Vec::new(), next: 0.0, time: 0.0 }),
        "spc-orbits" => shader("spc-orbits", "Orbits", "Space", |_, x, y, ctx| {
            let cx = WIDTH_PITCH / 2.0; let cy = HEIGHT_PITCH / 2.0;
            let mut col = Rgb::new(255, 210, 100).scale(glow((x - cx).hypot(y - cy), 1.1));
            for (r, spd, pc) in [(2.6, 0.90, Rgb::new(255, 140, 60)), (4.6, 0.55, Rgb::new(60, 160, 255)), (7.2, 0.32, Rgb::new(200, 90, 255))] {
                col = Rgb::max(col, pc.scale(glow((x - cx).hypot((y - cy) * 1.5) - r, 0.15) * 0.18));
                let a = ctx.time * spd;
                col = Rgb::max(col, pc.scale(glow((x - (cx + r * a.cos())).hypot(y - (cy + r / 1.5 * a.sin())), 0.6)));
            }
            col
        }),
        "spc-blackhole" => shader("spc-blackhole", "Black Hole", "Space", |_, x, y, ctx| {
            let dx = x - WIDTH_PITCH / 2.0; let dy = (y - HEIGHT_PITCH / 2.0) * 2.0; let r = dx.hypot(dy);
            if r < 1.0 { BLACK } else { Rgb::lerp(Rgb::new(120, 200, 255), Rgb::new(255, 140, 20), ((r - 1.0) / 2.0).min(1.0)).scale(glow(r - 2.5, 1.2) * (0.8 + 0.2 * (dy.atan2(dx) * 3.0 - ctx.time * 2.5).sin())) }
        }),
        "spc-pulsar" => shader("spc-pulsar", "Pulsar", "Space", |_, x, y, ctx| {
            let dx = x - WIDTH_PITCH / 2.0; let dy = y - HEIGHT_PITCH / 2.0;
            let diff = ((dy.atan2(dx) - ctx.time * 4.0 + std::f64::consts::PI).rem_euclid(2.0 * std::f64::consts::PI)) - std::f64::consts::PI;
            Rgb::max(Rgb::new(100, 220, 255).scale((-diff * diff * 30.0).exp()), WHITE.scale(glow(dx.hypot(dy), 1.2)))
        }),
        "spc-eclipse" => shader("spc-eclipse", "Eclipse", "Space", |_, x, y, ctx| {
            let d = (x - WIDTH_PITCH / 2.0).hypot((y - HEIGHT_PITCH / 2.0) * 1.5);
            if d < 2.4 { Rgb::new(0, 0, 8) } else { Rgb::new(255, 230, 180).scale(glow(d - 2.4, 1.8) * (0.7 + 0.3 * wave((y - HEIGHT_PITCH / 2.0).atan2(x - WIDTH_PITCH / 2.0) * 6.0 + ctx.time * 0.5))) }
        }),
        "spc-constellations" => shader("spc-constellations", "Constellations", "Space", |c, _, _, ctx| {
            if hash_int(c as i64 + 999) > 0.88 { Rgb::new(120, 180, 255).scale(0.6 + 0.4 * wave(ctx.time * 1.5 + c as f64)) }
            else if hash_int(c as i64 + 4321) <= 0.4 { Rgb::new(200, 210, 255).scale(0.18 * (0.25 + 0.75 * wave(ctx.time * (0.6 + hash_int(c as i64 + 7) * 1.4) + c as f64))) }
            else { BLACK }
        }),
        "spc-solar" => shader("spc-solar", "Solar Surface", "Space", |_, x, y, ctx| {
            let n = cloud(x * 0.5 + ctx.time * 0.15, y * 0.7 - ctx.time * 0.2);
            fire_color((0.55 + 0.35 * n + 0.20 * cloud(x * 0.3 - ctx.time * 0.4, y * 0.5).powi(3)).min(1.0))
        }),
        "ret-life" => Box::new(GameOfLifeEffect::new()),
        "ret-blocks" => Box::new(FallingBlocksEffect::new()),
        "ret-ball" => Box::new(BouncingBallEffect::new()),
        "ret-paddle" => Box::new(PaddleRallyEffect::new()),
        "ret-snake-hunt" => Box::new(SnakeHuntEffect::new()),
        "ret-sort" => Box::new(SortingEffect::new()),
        "ret-loading" => Box::new(WordClockEffect),
        "ret-8bit" => shader("ret-8bit", "8-Bit Rainbow", "Retro", |c, _, _, ctx| Rgb::from_hsv(((key_col(c) as f64 - ctx.time * 6.0).floor().rem_euclid(8.0)) * 45.0, 1.0, 1.0)),
        "sci-circuit" => shader("sci-circuit", "Circuit Board", "Sci-fi", |c, _, _, ctx| {
            let r = key_row(c) as i64; let col = key_col(c) as i64;
            let pulse = fract(col as f64 / 16.0 - ctx.time * (0.4 + 0.15 * (r % 3) as f64) + hash_int(r + 3));
            if pulse < 0.25 { Rgb::lerp(ctx.primary(key_u(c)), WHITE, 0.3).scale(1.0 - pulse / 0.25) } else { ctx.secondary(key_u(c)).scale(0.15) }
        }),
        "sci-scan-beam" => shader("sci-scan-beam", "Scan Beam", "Sci-fi", |c, x, _, ctx| {
            let t = fract(ctx.time / 2.8) * 2.0;
            let pos = (0.5 - 0.5 * (std::f64::consts::PI * if t < 1.0 { t } else { 2.0 - t }).cos()) * WIDTH_PITCH;
            let behind = (pos - x) * if t < 1.0 { 1.0 } else { -1.0 };
            Rgb::max(ctx.secondary(key_u(c)).scale(0.05), ctx.primary(key_u(c)).scale(if behind < 0.0 { glow(behind, 0.5) } else { (-behind / 2.2).exp() }))
        }),
        "sci-hologram" => shader("sci-hologram", "Hologram", "Sci-fi", |c, _, y, ctx| {
            let band = glow(y - (HEIGHT_PITCH + 1.0 - fract(ctx.time * 0.35) * (HEIGHT_PITCH + 2.5)), 0.7);
            let lines = if key_row(c) % 2 == 0 { 1.0 } else { 0.75 };
            let tint = if ctx.settings.auto_color { Rgb::from_hsv(180.0 + ctx.time * 15.0, 1.0, 1.0) } else { ctx.settings.color };
            Rgb::lerp(tint, WHITE, band * 0.4).scale((0.3 + 0.6 * band) * lines)
        }),
        "sci-data-stream" => shader("sci-data-stream", "Data Stream", "Sci-fi", |c, x, _, ctx| {
            let row = key_row(c) as i64;
            let pos = x * 1.3 + ctx.time * (2.0 + 4.0 * hash_int(row + 11)) * if row % 2 == 0 { 1.0 } else { -1.0 };
            let bit = pos.floor() as i64; let edge = fract(pos);
            let on = if hash_int(bit * 31 + row * 1013) > 0.5 { smooth(0.0, 0.15, edge) * smooth(1.0, 0.85, edge) } else { 0.0 };
            Rgb::max(ctx.secondary(key_u(c)).scale(0.05), ctx.primary(key_u(c)).scale(on * (0.4 + 0.6 * hash_int(bit * 7 + row))))
        }),
        "sci-hud-rings" => shader("sci-hud-rings", "HUD Rings", "Sci-fi", |c, x, y, ctx| {
            let dx = x - WIDTH_PITCH / 2.0; let dy = (y - HEIGHT_PITCH / 2.0) * 1.6;
            let r = dx.hypot(dy); let ang = dy.atan2(dx);
            let r1 = glow(r - 2.5, 0.2) * (0.5 + 0.5 * (ang * 4.0 + ctx.time * 2.0).sin());
            let r2 = glow(r - 5.0, 0.25) * (0.5 + 0.5 * (ang * 6.0 - ctx.time * 1.5).sin());
            ctx.primary(key_u(c)).scale(r1.max(r2).max(glow(r, 0.8)))
        }),
        "sci-glitch" => Box::new(GlitchEffect { shift_row: -1, offset: 0, dur: 0.0 }),
        "sci-reactor" => shader("sci-reactor", "Reactor Core", "Sci-fi", |_, x, y, ctx| {
            let d = (x - WIDTH_PITCH / 2.0).hypot((y - HEIGHT_PITCH / 2.0) * 1.5);
            let core = glow(d, 1.8 + wave(ctx.time * 3.5) * 0.6);
            Rgb::lerp(Rgb::new(0, 180, 255), WHITE, core).scale(core.max(wave(d * 2.0 - ctx.time * 4.0) * glow(d, 5.0) * 0.6))
        }),
        "sci-dna" => shader("sci-dna", "DNA Helix", "Sci-fi", |_, x, y, ctx| {
            let cy = HEIGHT_PITCH / 2.0; let w1 = cy + (x * 0.6 + ctx.time * 2.0).sin() * 1.8; let w2 = cy - (x * 0.6 + ctx.time * 2.0).sin() * 1.8;
            Rgb::max(ctx.primary(0.2).scale(glow(y - w1, 0.45)), ctx.secondary(0.8).scale(glow(y - w2, 0.45)))
        }),
        "sci-terminal" => shader("sci-terminal", "Terminal", "Sci-fi", |c, _, _, ctx| {
            let on = hash_int(key_col(c) as i64 * 17 + key_row(c) as i64 * 91 + (ctx.time * 5.0) as i64) > 0.65;
            (if on { Rgb::new(40, 255, 60) } else { Rgb::new(0, 30, 10) }).scale(if key_row(c) % 2 == 0 { 0.85 } else { 0.6 })
        }),
        "sci-charging" => shader("sci-charging", "Charging", "Sci-fi", |c, _, _, ctx| {
            let u = key_u(c); let ct = fract(ctx.time / 3.0);
            if u <= ct { Rgb::lerp(Rgb::new(0, 150, 255), Rgb::new(0, 255, 180), u) } else { WHITE.scale(glow(u - ct, 0.04) * 0.8) }
        }),
        "cel-fireworks" => Box::new(FireworksEffect { bursts: Vec::new(), next: 0.0, time: 0.0 }),
        "cel-festive" => shader("cel-festive", "Festive Lights", "Celebrations", |c, _, _, ctx| {
            [Rgb::new(255, 30, 30), Rgb::new(40, 255, 50), Rgb::new(30, 100, 255), Rgb::new(255, 200, 20), Rgb::new(255, 50, 200)][c % 5].scale(0.2 + 0.8 * wave(ctx.time * 3.0 + (c % 5) as f64 * 1.5))
        }),
        "cel-diyas" => shader("cel-diyas", "Diyas (Festival of Lights)", "Celebrations", |c, _, _, ctx| {
            palette(key_u(c), &[Rgb::new(255, 170, 20), Rgb::new(255, 80, 10), Rgb::new(255, 170, 20)]).scale(0.7 + 0.3 * wave(ctx.time * 4.0 + c as f64 * 3.7))
        }),
        "cel-holi" => shader("cel-holi", "Colour Festival (Holi)", "Celebrations", |_, x, y, ctx| {
            Rgb::from_hsv((x * 20.0 + ctx.time * 40.0 + y * 30.0 - ctx.time * 30.0).rem_euclid(360.0), 0.9, 1.0)
        }),
        "cel-candycane" => shader("cel-candycane", "Candy Cane", "Celebrations", |_, x, y, ctx| {
            if fract((x + y * 1.2) * 0.35 - ctx.time * 0.4) < 0.5 { Rgb::new(240, 20, 20) } else { WHITE }
        }),
        "cel-hearts" => shader("cel-hearts", "Hearts (Valentine)", "Celebrations", |_, x, y, ctx| {
            let dx = (x - WIDTH_PITCH / 2.0) * 0.7; let dy = (y - HEIGHT_PITCH / 2.0) * 0.9;
            Rgb::lerp(Rgb::new(255, 60, 150), Rgb::new(230, 20, 50), wave(ctx.time * 2.0)).scale(glow(dx.hypot(dy) - 0.5 * (dy.atan2(dx) * 2.0).sin() - 0.15 * (ctx.time * 4.0).sin(), 1.8))
        }),
        "hnd-clock" => shader("hnd-clock", "Live Clock", "Handy", |_c, x, _, ctx| {
            let sec = (ctx.real_time % 60.0) / 60.0 * WIDTH_PITCH;
            if (x - sec).abs() < 0.6 { Rgb::new(0, 220, 255) } else { Rgb::new(18, 28, 52) }
        }),
        "hnd-gaming" => shader("hnd-gaming", "Gaming Keys (WASD + Arrows)", "Handy", |c, _, _, _| match c {
            33 | 58 | 57 | 56 => Rgb::new(255, 60, 0),
            72 | 74 | 75 | 76 => Rgb::new(0, 180, 255),
            80 | 60 | 83 => Rgb::new(180, 0, 255),
            _ => Rgb::new(12, 12, 16),
        }),
        "hnd-typing-guide" => shader("hnd-typing-guide", "Touch Typing Guide", "Handy", |c, _, _, _| {
            let zones = [Rgb::new(255, 80, 80), Rgb::new(255, 180, 50), Rgb::new(255, 255, 50), Rgb::new(80, 255, 80), Rgb::new(80, 255, 80), Rgb::new(80, 200, 255), Rgb::new(150, 100, 255), Rgb::new(255, 100, 200)];
            zones[(key_col(c) / 2).min(7)]
        }),
        "hnd-focus" => shader("hnd-focus", "Focus Timer (Pomodoro)", "Handy", |c, _, _, ctx| {
            if key_u(c) <= (ctx.real_time % 1500.0) / 1500.0 { Rgb::new(30, 220, 80) } else { Rgb::new(20, 30, 25) }
        }),
        "hnd-shortcuts" => shader("hnd-shortcuts", "Shortcut Keys", "Handy", |c, _, _, _| match c {
            83 | 82 | 81 | 79 | 78 | 77 | 60 | 71 => Rgb::new(255, 200, 30),
            63 | 64 | 62 | 61 | 57 | 58 => Rgb::new(0, 200, 255),
            _ => Rgb::new(15, 15, 20),
        }),
        "hnd-nightlight" => shader("hnd-nightlight", "Warm Night Light", "Handy", |_, _, _, _| Rgb::new(255, 130, 30).scale(0.35)),
        _ => return None,
    })
}
