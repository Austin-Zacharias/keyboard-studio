use crate::audio::AudioEngine;
use crate::frame::{Frame, Rgb, ACCENT_PINK, BLACK, LAMP_COUNT, PREDATOR_TEAL};
use crate::geometry::*;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

pub mod audio_fx;
pub mod typing;
pub mod visual;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct EffectSettings {
    pub color: Rgb,
    pub color2: Rgb,
    pub speed: f64,
    pub brightness: f64,
    pub auto_color: bool,
}

impl Default for EffectSettings {
    fn default() -> Self {
        Self {
            color: PREDATOR_TEAL,
            color2: ACCENT_PINK,
            speed: 1.0,
            brightness: 1.0,
            auto_color: false,
        }
    }
}

pub struct EffectContext<'a> {
    pub time: f64,
    pub real_time: f64,
    pub dt: f64,
    pub settings: &'a EffectSettings,
    pub audio: &'a mut AudioEngine,
    pub presses: &'a [usize],
}

impl<'a> EffectContext<'a> {
    pub fn primary(&self, u: f64) -> Rgb {
        if self.settings.auto_color {
            Rgb::from_hsv(u * 300.0 + self.time * 60.0, 1.0, 1.0)
        } else {
            self.settings.color
        }
    }

    pub fn secondary(&self, u: f64) -> Rgb {
        if self.settings.auto_color {
            Rgb::from_hsv(u * 300.0 + self.time * 60.0 + 180.0, 1.0, 1.0)
        } else {
            self.settings.color2
        }
    }

    pub fn accent(&self, hue: f64) -> Rgb {
        if self.settings.auto_color {
            Rgb::from_hsv(hue, 1.0, 1.0)
        } else {
            self.settings.color2
        }
    }

    pub fn blend(&self, t: f64, u: f64) -> Rgb {
        Rgb::lerp(self.primary(u), self.secondary(u), t)
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct EffectMeta {
    pub id: &'static str,
    pub name: &'static str,
    pub category: &'static str,
    pub uses_audio: bool,
    pub uses_keys: bool,
    pub works_as_overlay: bool,
}

pub trait Effect: Send {
    fn meta(&self) -> EffectMeta;
    fn render(&mut self, frame: &mut Frame, ctx: &mut EffectContext);
    fn reset(&mut self) {}
}

// ── Shared User-Authored Effects ────────────────────────────────────────────
pub struct PaintedEffect {
    pub cells: [Rgb; LAMP_COUNT],
}

impl PaintedEffect {
    pub fn new() -> Self {
        Self { cells: [BLACK; LAMP_COUNT] }
    }
}

impl Effect for PaintedEffect {
    fn meta(&self) -> EffectMeta {
        EffectMeta { id: "custom", name: "Custom (Paint Keys)", category: "Basic", uses_audio: false, uses_keys: false, works_as_overlay: false }
    }
    fn render(&mut self, frame: &mut Frame, _ctx: &mut EffectContext) {
        frame.cells = self.cells;
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AnimFrameData {
    pub cells: HashMap<String, String>,
    pub hold: f64,
    pub fade: f64,
}

pub struct AnimationEffect {
    pub frames: Vec<([Rgb; LAMP_COUNT], f64, f64)>,
    pub music_reaction: String,
    idx: usize,
    elapsed: f64,
    beat_det: crate::audio::BeatDetector,
}

impl AnimationEffect {
    pub fn new() -> Self {
        Self { frames: Vec::new(), music_reaction: "none".into(), idx: 0, elapsed: 0.0, beat_det: crate::audio::BeatDetector::new() }
    }

    pub fn set_data(&mut self, raw: &[AnimFrameData], reaction: &str) {
        self.frames = raw
            .iter()
            .map(|f| {
                let mut arr = [BLACK; LAMP_COUNT];
                for (k, v) in &f.cells {
                    if let Ok(cid) = k.parse::<usize>() {
                        if cid < LAMP_COUNT { arr[cid] = Rgb::parse(v); }
                    }
                }
                (arr, f.hold.max(0.02), f.fade.max(0.0))
            })
            .collect();
        self.music_reaction = reaction.to_string();
        self.idx = 0;
        self.elapsed = 0.0;
    }
}

impl Effect for AnimationEffect {
    fn meta(&self) -> EffectMeta {
        EffectMeta { id: "animation", name: "Your Animation", category: "Basic", uses_audio: self.music_reaction != "none", uses_keys: false, works_as_overlay: false }
    }
    fn reset(&mut self) { self.idx = 0; self.elapsed = 0.0; self.beat_det.reset(); }
    fn render(&mut self, frame: &mut Frame, ctx: &mut EffectContext) {
        if self.frames.is_empty() { return; }
        if self.frames.len() == 1 { frame.cells = self.frames[0].0; return; }
        let dt = ctx.dt.clamp(0.0, 0.1);
        let mut speed_mult = ctx.settings.speed;
        let mut pulse = 1.0;
        let mut beat_step = false;
        if self.music_reaction != "none" {
            let _ = ctx.audio.get_bands(16);
            beat_step = self.beat_det.update(ctx.audio.bass, dt, &ctx.audio.cfg);
            if self.music_reaction == "speed" { speed_mult *= 0.3 + 2.2 * ctx.audio.level; }
            else if self.music_reaction == "pulse" { pulse = 0.25 + 0.75 * ctx.audio.bass; }
        }
        if self.music_reaction == "beat" {
            if beat_step { self.idx = (self.idx + 1) % self.frames.len(); self.elapsed = 0.0; }
            else { self.elapsed += dt * speed_mult; }
            let prev = (self.idx + self.frames.len() - 1) % self.frames.len();
            let fade = self.frames[self.idx].2;
            let t = if fade > 0.0 { (self.elapsed / fade).min(1.0) } else { 1.0 };
            for c in 0..LAMP_COUNT { frame.cells[c] = Rgb::lerp(self.frames[prev].0[c], self.frames[self.idx].0[c], t).scale(pulse); }
            return;
        }
        self.elapsed += dt * speed_mult;
        loop {
            let dur = self.frames[self.idx].1 + self.frames[self.idx].2;
            if self.elapsed < dur || dur <= 0.0 { break; }
            self.elapsed -= dur;
            self.idx = (self.idx + 1) % self.frames.len();
        }
        let cur = &self.frames[self.idx];
        let nxt = &self.frames[(self.idx + 1) % self.frames.len()];
        let t = if self.elapsed <= cur.1 || cur.2 <= 0.0 { 0.0 } else { ((self.elapsed - cur.1) / cur.2).min(1.0) };
        for c in 0..LAMP_COUNT { frame.cells[c] = Rgb::lerp(cur.0[c], nxt.0[c], t).scale(pulse); }
    }
}

pub struct ShaderEffect<F: Fn(usize, f64, f64, &EffectContext) -> Rgb + Send> {
    pub meta: EffectMeta,
    pub func: F,
}

impl<F: Fn(usize, f64, f64, &EffectContext) -> Rgb + Send> Effect for ShaderEffect<F> {
    fn meta(&self) -> EffectMeta { self.meta.clone() }
    fn render(&mut self, frame: &mut Frame, ctx: &mut EffectContext) {
        for c in 0..LAMP_COUNT {
            frame.cells[c] = (self.func)(c, key_x(c), key_y(c), ctx);
        }
    }
}

pub fn shader<F>(id: &'static str, name: &'static str, category: &'static str, f: F) -> Box<dyn Effect>
where
    F: Fn(usize, f64, f64, &EffectContext) -> Rgb + Send + 'static,
{
    Box::new(ShaderEffect {
        meta: EffectMeta { id, name, category, uses_audio: false, uses_keys: false, works_as_overlay: false },
        func: f,
    })
}

pub fn all_metadata() -> Vec<EffectMeta> {
    let ids = [
        // Common (Lenovo Legion K510 classic modes)
        "static", "breathing", "wave-rainbow", "neon", "siren",
        // Basic (3)
        "gradient", "custom", "animation",
        // Animated (7)
        "snake", "radar", "spotlight", "heartbeat", "aurora-classic", "matrix-rain", "snow",
        // Ambient (10)
        "amb-candle", "amb-tide", "amb-clouds", "amb-sunset", "amb-fireflies", "amb-breath-wave", "amb-deep-sea", "amb-zen", "amb-moonlight", "amb-lava-blobs",
        // Patterns (14)
        "pat-plasma", "pat-kaleido", "pat-spiral", "pat-tunnel", "pat-checker", "pat-stripes", "pat-moire", "pat-cells", "pat-chevrons", "pat-diamonds", "pat-interference", "pat-dissolve", "pat-turn-gradient", "pat-ribbons",
        // Nature (12)
        "nat-ocean", "nat-sunrise", "nat-forest", "nat-waterfall", "nat-lava-flow", "nat-rainstorm", "nat-leaves", "nat-bubbles", "nat-coral", "nat-volcano", "nat-frost", "nat-meadow",
        // Space (10)
        "spc-warp", "spc-galaxy", "spc-nebula", "spc-shooting-stars", "spc-orbits", "spc-blackhole", "spc-pulsar", "spc-eclipse", "spc-constellations", "spc-solar",
        // Retro (8)
        "ret-life", "ret-blocks", "ret-ball", "ret-paddle", "ret-snake-hunt", "ret-sort", "ret-loading", "ret-8bit",
        // Sci-fi (10)
        "sci-circuit", "sci-scan-beam", "sci-hologram", "sci-data-stream", "sci-hud-rings", "sci-glitch", "sci-reactor", "sci-dna", "sci-terminal", "sci-charging",
        // Celebrations (6)
        "cel-fireworks", "cel-festive", "cel-diyas", "cel-holi", "cel-candycane", "cel-hearts",
        // Handy (6)
        "hnd-clock", "hnd-gaming", "hnd-typing-guide", "hnd-focus", "hnd-shortcuts", "hnd-nightlight",
        // Music (14)
        "mus-spectrum", "mus-bass-pulse", "mus-vu", "mus-mirror", "mus-spectrogram", "mus-beat-rings", "mus-fire", "mus-bass-wave", "mus-treble", "mus-disco", "mus-aurora", "mus-mood", "mus-row-eq", "mus-circ-spec",
        // Typing (13)
        "typ-reactive", "typ-ripple", "typ-rainbow", "typ-trail", "typ-column", "typ-row-sweep", "typ-fireworks", "typ-frost", "typ-bloom", "typ-electric", "typ-splash", "typ-crosshair", "typ-heatmap",
        // K510 Custom (11)
        "k510-soundwave", "k510-rain", "k510-pacman", "k510-angled-bounce", "k510-angled-stream", "k510-bars", "k510-ripples", "k510-center-split", "k510-supernova", "k510-neon-pulse", "k510-laser",
    ];
    ids.into_iter().filter_map(create_effect).map(|e| e.meta()).collect()
}

pub fn create_effect(id: &str) -> Option<Box<dyn Effect>> {
    if id == "custom" { return Some(Box::new(PaintedEffect::new())); }
    if id == "animation" { return Some(Box::new(AnimationEffect::new())); }
    visual::create_visual(id)
        .or_else(|| audio_fx::create_audio_fx(id))
        .or_else(|| typing::create_typing(id))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn all_129_effects_instantiate_and_render() {
        let metas = all_metadata();
        assert_eq!(metas.len(), 129, "expected 129 effects, got {}", metas.len());
        let unique: HashSet<&str> = metas.iter().map(|m| m.id).collect();
        assert_eq!(unique.len(), 129, "duplicate effect IDs found");

        let mut audio = AudioEngine::new();
        let settings = EffectSettings::default();
        let keys = vec![];
        let mut frame = Frame::default();

        for m in &metas {
            let mut fx = create_effect(m.id).unwrap_or_else(|| panic!("missing effect: {}", m.id));
            let mut ctx = EffectContext {
                time: 1.5,
                dt: 0.03,
                real_time: 10.0,
                settings: &settings,
                audio: &mut audio,
                presses: &keys,
            };
            fx.render(&mut frame, &mut ctx);
        }
    }
}
