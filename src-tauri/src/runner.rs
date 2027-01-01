use crate::audio::{AudioEngine, AudioSettings};
use crate::effects::*;
use crate::frame::{Frame, Rgb, BLACK, LAMP_COUNT};
use crate::geometry::key_u;
use crate::hardware::K510Hardware;
use crate::input_hook::{drain_input, start_global_hook, HookAction};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SavedProfile {
    pub effect_id: String,
    pub overlay_id: String,
    pub color: String,
    pub color2: String,
    pub speed: f64,
    pub brightness: f64,
    pub auto_color: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SavedAnimation {
    pub frames: Vec<AnimFrameData>,
    pub music_reaction: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct EngineStateDto {
    pub version: u64,
    pub active_id: String,
    pub active_name: String,
    pub active_category: String,
    pub overlay_id: String,
    pub color: String,
    pub color2: String,
    pub speed: f64,
    pub brightness: f64,
    pub auto_color: bool,
    pub demo_fallback: bool,
    pub audio_settings: AudioSettings,
    pub hardware_enabled: bool,
    pub hardware_connected: bool,
    pub device_name: String,
    pub device_lamp_count: u16,
    pub is_k510: bool,
    pub lamp_positions: Vec<[f64; 2]>,
    pub audio_device: String,
    pub render_fps: f64,
    pub send_fps: f64,
    pub showcase_active: bool,
    pub showcase_idx: usize,
    pub showcase_total: usize,
    pub profiles: Vec<String>,
    pub favourites: Vec<String>,
    pub animations: Vec<String>,
    pub audio_presets: HashMap<String, AudioSettings>,
}

#[derive(Clone, Serialize)]
struct StreamPayload {
    frame: Vec<[u8; 3]>,
    audio: AudioTelemetry,
    #[serde(skip_serializing_if = "Option::is_none")]
    state: Option<EngineStateDto>,
}

#[derive(Clone, Serialize)]
struct AudioTelemetry {
    level: f64,
    bass: f64,
}

pub struct EngineState {
    pub hardware: K510Hardware,
    pub audio: AudioEngine,
    pub settings: EffectSettings,
    pub active_effect: Box<dyn Effect>,
    pub overlay_effect: Option<Box<dyn Effect>>,
    pub painted: PaintedEffect,
    pub animation: AnimationEffect,
    pub hardware_enabled: bool,
    pub current_frame: Frame,
    pub state_version: u64,
    pub showcase_active: bool,
    pub showcase_interval: f64,
    pub showcase_last_switch: Instant,
    pub showcase_list: Vec<String>,
    pub showcase_idx: usize,
    pub before_showcase_id: Option<String>,
    pub render_fps: f64,
    pub send_fps: f64,
    pub profiles: HashMap<String, SavedProfile>,
    pub animations: HashMap<String, SavedAnimation>,
    pub audio_presets: HashMap<String, AudioSettings>,
    pub favourites: Vec<String>,
    pub data_dir: PathBuf,
}

impl EngineState {
    pub fn new(data_dir: PathBuf) -> Self {
        let _ = fs::create_dir_all(&data_dir);
        let mut s = Self {
            hardware: K510Hardware::new(),
            audio: AudioEngine::new(),
            settings: EffectSettings::default(),
            active_effect: create_effect("k510-soundwave").unwrap(),
            overlay_effect: None,
            painted: PaintedEffect::new(),
            animation: AnimationEffect::new(),
            hardware_enabled: true,
            current_frame: Frame::default(),
            state_version: 1,
            showcase_active: false,
            showcase_interval: 8.0,
            showcase_last_switch: Instant::now(),
            showcase_list: Vec::new(),
            showcase_idx: 0,
            before_showcase_id: None,
            render_fps: 60.0,
            send_fps: 30.0,
            profiles: HashMap::new(),
            animations: HashMap::new(),
            audio_presets: HashMap::new(),
            favourites: vec![
                "k510-soundwave".into(),
                "k510-rain".into(),
                "k510-pacman".into(),
                "k510-angled-bounce".into(),
                "mus-spectrum".into(),
                "mus-vu".into(),
                "pat-plasma".into(),
                "amb-candle".into(),
                "spc-galaxy".into(),
                "wave-rainbow".into(),
            ],
            data_dir,
        };
        s.load_persistence();
        s
    }

    fn load_persistence(&mut self) {
        if let Ok(txt) = fs::read_to_string(self.data_dir.join("profiles.json")) {
            if let Ok(p) = serde_json::from_str(&txt) { self.profiles = p; }
        }
        if let Ok(txt) = fs::read_to_string(self.data_dir.join("favourites.json")) {
            if let Ok(f) = serde_json::from_str(&txt) { self.favourites = f; }
        }
        if let Ok(txt) = fs::read_to_string(self.data_dir.join("audio_settings.json")) {
            if let Ok(a) = serde_json::from_str(&txt) { self.audio.cfg = a; }
        }
        if let Ok(txt) = fs::read_to_string(self.data_dir.join("animations.json")) {
            if let Ok(a) = serde_json::from_str(&txt) { self.animations = a; }
        }
        if let Ok(txt) = fs::read_to_string(self.data_dir.join("audio_presets.json")) {
            if let Ok(ap) = serde_json::from_str(&txt) { self.audio_presets = ap; }
        }
        if let Ok(txt) = fs::read_to_string(self.data_dir.join("last_session.json")) {
            if let Ok(val) = serde_json::from_str::<serde_json::Value>(&txt) {
                if let Some(s) = val.get("settings").and_then(|x| serde_json::from_value(x.clone()).ok()) {
                    self.settings = s;
                }
                if let Some(ov) = val.get("overlay_id").and_then(|x| x.as_str()) {
                    if ov != "none" && !ov.is_empty() {
                        self.overlay_effect = create_effect(ov);
                    }
                }
                if let Some(eid) = val.get("effect_id").and_then(|x| x.as_str()) {
                    let _ = self.set_effect(eid, false);
                }
            }
        }
        if self.animations.is_empty() {
            let mut frames = Vec::new();
            for step in 0..8 {
                let mut cells = HashMap::new();
                for c in 0..LAMP_COUNT {
                    cells.insert(c.to_string(), Rgb::from_hsv((key_u(c) * 300.0 + step as f64 * 45.0) % 360.0, 1.0, 1.0).to_hex());
                }
                frames.push(AnimFrameData { cells, hold: 0.12, fade: 0.18 });
            }
            self.animations.insert("Rainbow Sweep".into(), SavedAnimation { frames, music_reaction: "none".into() });
            self.save_animations();
        }
    }

    pub fn save_profiles(&self) {
        if let Ok(txt) = serde_json::to_string_pretty(&self.profiles) {
            let _ = fs::write(self.data_dir.join("profiles.json"), txt);
        }
    }

    pub fn save_favourites(&self) {
        if let Ok(txt) = serde_json::to_string_pretty(&self.favourites) {
            let _ = fs::write(self.data_dir.join("favourites.json"), txt);
        }
    }

    pub fn save_audio_settings(&self) {
        if let Ok(txt) = serde_json::to_string_pretty(&self.audio.cfg) {
            let _ = fs::write(self.data_dir.join("audio_settings.json"), txt);
        }
    }

    pub fn save_audio_presets(&self) {
        if let Ok(txt) = serde_json::to_string_pretty(&self.audio_presets) {
            let _ = fs::write(self.data_dir.join("audio_presets.json"), txt);
        }
    }

    pub fn save_animations(&self) {
        if let Ok(txt) = serde_json::to_string_pretty(&self.animations) {
            let _ = fs::write(self.data_dir.join("animations.json"), txt);
        }
    }

    pub fn save_last_session(&self) {
        let ov = self.overlay_effect.as_ref().map(|o| o.meta().id).unwrap_or("none");
        let payload = serde_json::json!({
            "effect_id": self.active_effect.meta().id,
            "overlay_id": ov,
            "settings": self.settings,
        });
        if let Ok(txt) = serde_json::to_string_pretty(&payload) {
            let _ = fs::write(self.data_dir.join("last_session.json"), txt);
        }
    }

    pub fn set_effect(&mut self, id: &str, stop_showcase: bool) -> bool {
        if stop_showcase && self.showcase_active {
            self.showcase_active = false;
            self.audio.demo_fallback = false;
            self.before_showcase_id = None;
        }
        if id == "custom" {
            let mut eff = PaintedEffect::new();
            eff.cells = self.painted.cells;
            self.active_effect = Box::new(eff);
            self.state_version += 1;
            self.save_last_session();
            return true;
        }
        if id == "animation" {
            if self.animation.frames.is_empty() {
                if let Some((_, first)) = self.animations.iter().next() {
                    self.animation.set_data(&first.frames, &first.music_reaction);
                }
            }
            let mut eff = AnimationEffect::new();
            eff.frames = self.animation.frames.clone();
            eff.music_reaction = self.animation.music_reaction.clone();
            self.active_effect = Box::new(eff);
            self.state_version += 1;
            self.save_last_session();
            return true;
        }
        if let Some(mut eff) = create_effect(id) {
            eff.reset();
            self.active_effect = eff;
            self.state_version += 1;
            if stop_showcase { self.save_last_session(); }
            return true;
        }
        false
    }

    pub fn step_effect(&mut self, delta: isize) {
        let meta = all_metadata();
        if meta.is_empty() { return; }
        let cur = self.active_effect.meta().id;
        let idx = meta.iter().position(|m| m.id == cur).unwrap_or(0) as isize;
        let next_idx = (idx + delta).rem_euclid(meta.len() as isize) as usize;
        let next_id = meta[next_idx].id;
        self.set_effect(next_id, true);
    }

    pub fn to_dto(&self) -> EngineStateDto {
        let m = self.active_effect.meta();
        EngineStateDto {
            version: self.state_version,
            active_id: m.id.into(),
            active_name: m.name.into(),
            active_category: m.category.into(),
            overlay_id: self.overlay_effect.as_ref().map(|o| o.meta().id.to_string()).unwrap_or_else(|| "none".into()),
            color: self.settings.color.to_hex(),
            color2: self.settings.color2.to_hex(),
            speed: self.settings.speed,
            brightness: self.settings.brightness,
            auto_color: self.settings.auto_color,
            demo_fallback: self.audio.demo_fallback,
            audio_settings: self.audio.cfg.clone(),
            hardware_enabled: self.hardware_enabled,
            hardware_connected: self.hardware.connected,
            device_name: self.hardware.device_name.clone(),
            device_lamp_count: self.hardware.lamp_count,
            is_k510: self.hardware.is_k510,
            lamp_positions: if self.hardware.is_k510 {
                Vec::new()
            } else {
                self.hardware.lamp_positions.iter().map(|&(u, v)| [u, v]).collect()
            },
            audio_device: self.audio.device_name.clone(),
            render_fps: self.render_fps,
            send_fps: self.send_fps,
            showcase_active: self.showcase_active,
            showcase_idx: self.showcase_idx + 1,
            showcase_total: self.showcase_list.len(),
            profiles: self.profiles.keys().cloned().collect(),
            favourites: self.favourites.clone(),
            animations: self.animations.keys().cloned().collect(),
            audio_presets: self.audio_presets.clone(),
        }
    }
}

pub fn start_engine_loop(state: Arc<Mutex<EngineState>>, app: AppHandle) {
    start_global_hook();
    {
        let mut st = state.lock().unwrap();
        st.audio.start();
    }

    thread::spawn(move || {
        {
            let mut st = state.lock().unwrap();
            st.hardware.open();
            st.state_version += 1;
        }
        let start = Instant::now();
        let mut last = Instant::now();
        let mut scaled_time = 0.0f64;
        let mut last_ver = 0u64;
        let mut last_emit = Instant::now() - Duration::from_millis(50);
        let mut fps_timer = Instant::now();
        let mut renders = 0u32;

        loop {
            let now = Instant::now();
            let dt = now.duration_since(last).as_secs_f64();
            last = now;
            let real_time = now.duration_since(start).as_secs_f64();

            let (presses, actions) = drain_input();
            let payload_opt: Option<StreamPayload>;

            {
                let mut st = state.lock().unwrap();
                for act in actions {
                    match act {
                        HookAction::NextMode => st.step_effect(1),
                        HookAction::PrevMode => st.step_effect(-1),
                        HookAction::JumpSlot(slot) => {
                            if let Some(eid) = st.favourites.get(slot).cloned() {
                                st.set_effect(&eid, true);
                            }
                        }
                    }
                }

                if st.showcase_active && !st.showcase_list.is_empty() {
                    if st.showcase_last_switch.elapsed().as_secs_f64() >= st.showcase_interval {
                        st.showcase_last_switch = Instant::now();
                        st.showcase_idx = (st.showcase_idx + 1) % st.showcase_list.len();
                        let eid = st.showcase_list[st.showcase_idx].clone();
                        st.set_effect(&eid, false);
                    }
                }

                st.audio.update();
                let spd = st.settings.speed;
                scaled_time += dt * spd;

                let settings_copy = st.settings.clone();
                let mut frame = Frame::default();

                // Render active effect
                {
                    let st_ref = &mut *st;
                    let mut ctx = EffectContext {
                        time: scaled_time,
                        real_time,
                        dt,
                        settings: &settings_copy,
                        audio: &mut st_ref.audio,
                        presses: &presses,
                    };
                    st_ref.active_effect.render(&mut frame, &mut ctx);
                    if let Some(ov) = &mut st_ref.overlay_effect {
                        let mut ov_frame = Frame::default();
                        ov.render(&mut ov_frame, &mut ctx);
                        for c in 0..LAMP_COUNT {
                            if ov_frame.cells[c] != BLACK {
                                frame.cells[c] = Rgb::max(frame.cells[c], ov_frame.cells[c]);
                            }
                        }
                    }
                }

                // Boost contrast & hue vividness (deeper blacks + punchier colors)
                for cell in &mut frame.cells {
                    let max_v = cell.r.max(cell.g).max(cell.b) as f64 / 255.0;
                    if max_v <= 0.025 {
                        *cell = BLACK;
                    } else {
                        let min_v = cell.r.min(cell.g).min(cell.b) as f64 / 255.0;
                        let target_v = max_v.powf(1.22).min(1.0);
                        let sat_boost = 0.84; // pull channels slightly away from gray for richer hues
                        let adj = |ch: u8| -> u8 {
                            let n = ch as f64 / 255.0;
                            let d = if max_v > min_v {
                                let sat = min_v * sat_boost + (n - min_v) * ((max_v - min_v * sat_boost) / (max_v - min_v));
                                sat * (target_v / max_v)
                            } else {
                                n * (target_v / max_v)
                            };
                            (d.clamp(0.0, 1.0) * 255.0).round() as u8
                        };
                        cell.r = adj(cell.r);
                        cell.g = adj(cell.g);
                        cell.b = adj(cell.b);
                    }
                }

                st.current_frame = frame.clone();
                if st.hardware_enabled {
                    let b = st.settings.brightness;
                    st.hardware.update_frame(&frame, b);
                }

                renders += 1;
                if fps_timer.elapsed() >= Duration::from_secs(1) {
                    let secs = fps_timer.elapsed().as_secs_f64();
                    st.render_fps = (renders as f64 / secs).round();
                    st.send_fps = if st.hardware.connected { 30.0 } else { 0.0 };
                    renders = 0;
                    fps_timer = Instant::now();
                }

                let state_changed = st.state_version != last_ver;
                let state_dto = if state_changed {
                    last_ver = st.state_version;
                    Some(st.to_dto())
                } else {
                    None
                };

                if state_changed || last_emit.elapsed() >= Duration::from_millis(42) {
                    last_emit = Instant::now();
                    payload_opt = Some(StreamPayload {
                        frame: frame.cells.iter().map(|c| c.to_tuple()).collect(),
                        audio: AudioTelemetry {
                            level: (st.audio.level * 1000.0).round() / 1000.0,
                            bass: (st.audio.bass * 1000.0).round() / 1000.0,
                        },
                        state: state_dto,
                    });
                } else {
                    payload_opt = None;
                }
            }

            if let Some(payload) = payload_opt {
                if app.get_webview_window("main").is_some() {
                    let _ = app.emit("frame-update", payload);
                }
            }

            let elapsed = now.elapsed();
            let target = Duration::from_micros(16_667);
            if elapsed < target {
                thread::sleep(target - elapsed);
            }
        }
    });
}
