use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use rustfft::{num_complex::Complex, FftPlanner};
use serde::{Deserialize, Serialize};
use std::sync::{Arc, Mutex};
use std::time::Instant;

pub const FFT_SIZE: usize = 2048;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AudioSettings {
    pub min_hz: f64,
    pub max_hz: f64,
    pub bass_max_hz: f64,
    pub bass_floor: f64,
    pub treble_tilt: f64,
    pub attack: f64,
    pub release: f64,
    pub agc_decay: f64,
    pub silence_ms: u64,
    pub beat_rise: f64,
    pub beat_rearm: f64,
    pub beat_min_gap: f64,
    pub beat_floor: f64,
}

impl Default for AudioSettings {
    fn default() -> Self {
        Self {
            min_hz: 40.0,
            max_hz: 20000.0,
            bass_max_hz: 135.0,
            bass_floor: 0.32,
            treble_tilt: 0.50,
            attack: 0.82,
            release: 0.54,
            agc_decay: 0.999,
            silence_ms: 1000,
            beat_rise: 0.09,
            beat_rearm: 0.06,
            beat_min_gap: 0.16,
            beat_floor: 0.05,
        }
    }
}

impl AudioSettings {
    pub fn preset(_name: &str) -> Self {
        Self::default()
    }
}

pub struct BeatDetector {
    average: f64,
    since_beat: f64,
    armed: bool,
}

impl BeatDetector {
    pub fn new() -> Self {
        Self {
            average: 0.0,
            since_beat: 0.20,
            armed: true,
        }
    }

    pub fn reset(&mut self) {
        self.average = 0.0;
        self.since_beat = 0.20;
        self.armed = true;
    }

    pub fn update(&mut self, level: f64, dt: f64, cfg: &AudioSettings) -> bool {
        if !level.is_finite() || !dt.is_finite() || dt < 0.0 {
            return false;
        }
        self.since_beat += dt;
        let beat = self.armed
            && self.since_beat >= cfg.beat_min_gap
            && level >= cfg.beat_floor
            && level > self.average + cfg.beat_rise;
        if beat {
            self.since_beat = 0.0;
            self.armed = false;
        } else if level < self.average + cfg.beat_rearm {
            self.armed = true;
        }
        self.average += (level - self.average) * (1.0 - (-dt / 1.0).exp());
        beat
    }
}

pub struct SpectrumAnalyzer {
    sample_rate: u32,
    ring: Vec<f32>,
    ring_pos: usize,
    window: Vec<f32>,
    fft: Arc<dyn rustfft::Fft<f32>>,
    smoothed: Vec<f64>,
    peak: f64,
    bass_peak: f64,
    pub bass: f64,
    pub level: f64,
}

impl SpectrumAnalyzer {
    pub fn new(sample_rate: u32) -> Self {
        let mut planner = FftPlanner::<f32>::new();
        let fft = planner.plan_fft_forward(FFT_SIZE);
        let window: Vec<f32> = (0..FFT_SIZE)
            .map(|i| 0.5 - 0.5 * (2.0 * std::f32::consts::PI * i as f32 / (FFT_SIZE - 1) as f32).cos())
            .collect();
        Self {
            sample_rate: sample_rate.max(8000),
            ring: vec![0.0; FFT_SIZE],
            ring_pos: 0,
            window,
            fft,
            smoothed: Vec::new(),
            peak: 1e-6,
            bass_peak: 1e-6,
            bass: 0.0,
            level: 0.0,
        }
    }

    pub fn add(&mut self, samples: &[f32]) {
        for &s in samples {
            self.ring[self.ring_pos] = s;
            self.ring_pos = (self.ring_pos + 1) % FFT_SIZE;
        }
    }

    fn follow(current: f64, target: f64, cfg: &AudioSettings) -> f64 {
        if target > current {
            let a = cfg.attack.clamp(0.05, 1.0);
            current * (1.0 - a) + target * a
        } else {
            let r = cfg.release.clamp(0.02, 0.95);
            current * (1.0 - r) + target * r
        }
    }

    pub fn get_bands(&mut self, count: usize, silent: bool, cfg: &AudioSettings) -> Vec<f64> {
        if count == 0 {
            return Vec::new();
        }
        if self.smoothed.len() != count {
            self.smoothed = vec![0.0; count];
        }

        let mut raw = vec![0.0; count];
        let mut raw_bass = 0.0f64;

        if !silent {
            let mut buf: Vec<Complex<f32>> = (0..FFT_SIZE)
                .map(|i| Complex::new(self.ring[(self.ring_pos + i) % FFT_SIZE] * self.window[i], 0.0))
                .collect();
            self.fft.process(&mut buf);

            let half_n = FFT_SIZE / 2 - 1;
            let bin_hz = self.sample_rate as f64 / FFT_SIZE as f64;
            let min_hz = cfg.min_hz.max(20.0);
            let max_hz = cfg.max_hz.max(min_hz + 500.0);
            let bass_max = cfg.bass_max_hz.max(min_hz + 20.0);

            let first_bass = ((min_hz / bin_hz) as usize).max(1);
            let last_bass = ((bass_max / bin_hz) as usize).clamp(first_bass, half_n);
            for bin in first_bass..=last_bass {
                raw_bass = raw_bass.max(buf[bin].norm() as f64);
            }

            let ratio = max_hz / min_hz;
            for band in 0..count {
                let lo = min_hz * ratio.powf(band as f64 / count as f64);
                let hi = min_hz * ratio.powf((band + 1) as f64 / count as f64);
                let first = ((lo / bin_hz) as usize).max(1);
                let last = ((hi / bin_hz) as usize).clamp(first, half_n);
                let mut mx = 0.0f64;
                for bin in first..=last {
                    mx = mx.max(buf[bin].norm() as f64);
                }
                raw[band] = mx * (1.0 + cfg.treble_tilt.max(0.0) * band as f64 / count as f64);
            }
        }

        let loudest = raw.iter().copied().fold(0.0f64, f64::max);
        let agc = cfg.agc_decay.clamp(0.95, 0.9999);
        self.peak = (self.peak * agc).max(loudest);

        let mut sum = 0.0;
        for band in 0..count {
            let target = if self.peak < 1e-4 {
                0.0
            } else {
                (raw[band] / self.peak).clamp(0.0, 1.0).sqrt()
            };
            let v = Self::follow(self.smoothed[band], target, cfg);
            self.smoothed[band] = v;
            sum += v;
        }
        self.level = sum / count as f64;

        self.bass_peak = (self.bass_peak * agc).max(raw_bass);
        let bass_gain = self.bass_peak.max(self.peak * cfg.bass_floor.clamp(0.0, 0.5));
        let bass_target = if bass_gain < 1e-4 {
            0.0
        } else {
            (raw_bass / bass_gain).clamp(0.0, 1.0).sqrt()
        };
        self.bass = Self::follow(self.bass, bass_target, cfg);

        self.smoothed.clone()
    }
}

pub struct DemoAudio {
    pub time: f64,
    pub bass: f64,
    pub level: f64,
}

impl DemoAudio {
    pub fn new() -> Self {
        Self { time: 0.0, bass: 0.0, level: 0.0 }
    }

    pub fn get_bands(&mut self, count: usize) -> Vec<f64> {
        let mut bands = vec![0.0; count];
        let beat = self.time / 0.5;
        let since_kick = (beat - beat.floor()) * 0.5;
        let kick = (-since_kick / 0.12).exp();
        let since_hat = ((beat + 0.5) - (beat + 0.5).floor()) * 0.5;
        let hat = (-since_hat / 0.05).exp();
        let melody = 0.5 + 0.5 * (self.time * 1.3).sin();

        for i in 0..count {
            let f = if count <= 1 { 0.0 } else { i as f64 / (count - 1) as f64 };
            let low = kick * (-f * 6.0).exp();
            let mid = 0.45 * (-((f - 0.25 - 0.35 * melody) / 0.18).powi(2)).exp() * (0.75 + 0.25 * (self.time * 7.0 + i as f64).sin());
            let high = hat * 0.6 * (f - 0.55).max(0.0) / 0.45;
            let floor = 0.06 + 0.04 * (self.time * 3.1 + i as f64 * 1.7).sin();
            bands[i] = (low + mid + high + floor).clamp(0.0, 1.0);
        }
        self.bass = (kick * 0.95 + 0.05).clamp(0.0, 1.0);
        self.level = (0.35 + 0.4 * kick + 0.15 * melody).clamp(0.0, 1.0);
        bands
    }
}

pub struct AudioEngine {
    pub cfg: AudioSettings,
    analyzer: Arc<Mutex<SpectrumAnalyzer>>,
    last_data: Arc<Mutex<Instant>>,
    shared_running: Arc<Mutex<bool>>,
    shared_device_name: Arc<Mutex<String>>,
    pub running: bool,
    pub device_name: String,
    pub demo_fallback: bool,
    demo: DemoAudio,
    start_instant: Instant,
    last_heard: f64,
    using_real: bool,
    pub bass: f64,
    pub level: f64,
    cached_16: Vec<f64>,
}

impl AudioEngine {
    pub fn new() -> Self {
        Self {
            cfg: AudioSettings::default(),
            analyzer: Arc::new(Mutex::new(SpectrumAnalyzer::new(48000))),
            last_data: Arc::new(Mutex::new(Instant::now() - std::time::Duration::from_secs(5))),
            shared_running: Arc::new(Mutex::new(false)),
            shared_device_name: Arc::new(Mutex::new("Not started".into())),
            running: false,
            device_name: "Not started".into(),
            demo_fallback: false,
            demo: DemoAudio::new(),
            start_instant: Instant::now(),
            last_heard: f64::NEG_INFINITY,
            using_real: false,
            bass: 0.0,
            level: 0.0,
            cached_16: vec![0.0; 16],
        }
    }

    fn open_loopback(
        dev: &cpal::Device,
        analyzer_ref: &Arc<Mutex<SpectrumAnalyzer>>,
        last_ref: &Arc<Mutex<Instant>>,
    ) -> Option<(cpal::Stream, String)> {
        let cfg = dev.default_output_config().ok()?;
        let name = dev.name().unwrap_or_else(|_| "WASAPI Loopback".into());
        let rate = cfg.sample_rate().0;
        let channels = cfg.channels() as usize;
        *analyzer_ref.lock().unwrap() = SpectrumAnalyzer::new(rate);

        let a_ref = Arc::clone(analyzer_ref);
        let l_ref = Arc::clone(last_ref);
        let err_fn = |_| {};

        let stream = match cfg.sample_format() {
            cpal::SampleFormat::F32 => dev.build_input_stream(
                &cfg.into(),
                move |data: &[f32], _| {
                    let mut mono = Vec::with_capacity(data.len() / channels.max(1));
                    let mut mx = 0.0f32;
                    for frame in data.chunks(channels.max(1)) {
                        let sum: f32 = frame.iter().sum();
                        let v = sum / frame.len() as f32;
                        mx = mx.max(v.abs());
                        mono.push(v);
                    }
                    if let Ok(mut an) = a_ref.lock() { an.add(&mono); }
                    if mx > 1e-6 {
                        if let Ok(mut ld) = l_ref.lock() { *ld = Instant::now(); }
                    }
                },
                err_fn,
                None,
            ),
            cpal::SampleFormat::I16 => dev.build_input_stream(
                &cfg.into(),
                move |data: &[i16], _| {
                    let mut mono = Vec::with_capacity(data.len() / channels.max(1));
                    let mut mx = 0.0f32;
                    for frame in data.chunks(channels.max(1)) {
                        let sum: f32 = frame.iter().map(|&s| s as f32 / 32768.0).sum();
                        let v = sum / frame.len() as f32;
                        mx = mx.max(v.abs());
                        mono.push(v);
                    }
                    if let Ok(mut an) = a_ref.lock() { an.add(&mono); }
                    if mx > 1e-6 {
                        if let Ok(mut ld) = l_ref.lock() { *ld = Instant::now(); }
                    }
                },
                err_fn,
                None,
            ),
            cpal::SampleFormat::I32 => dev.build_input_stream(
                &cfg.into(),
                move |data: &[i32], _| {
                    let mut mono = Vec::with_capacity(data.len() / channels.max(1));
                    let mut mx = 0.0f32;
                    for frame in data.chunks(channels.max(1)) {
                        let sum: f32 = frame.iter().map(|&s| s as f32 / 2147483648.0).sum();
                        let v = sum / frame.len() as f32;
                        mx = mx.max(v.abs());
                        mono.push(v);
                    }
                    if let Ok(mut an) = a_ref.lock() { an.add(&mono); }
                    if mx > 1e-6 {
                        if let Ok(mut ld) = l_ref.lock() { *ld = Instant::now(); }
                    }
                },
                err_fn,
                None,
            ),
            cpal::SampleFormat::U16 => dev.build_input_stream(
                &cfg.into(),
                move |data: &[u16], _| {
                    let mut mono = Vec::with_capacity(data.len() / channels.max(1));
                    let mut mx = 0.0f32;
                    for frame in data.chunks(channels.max(1)) {
                        let sum: f32 = frame.iter().map(|&s| (s as f32 - 32768.0) / 32768.0).sum();
                        let v = sum / frame.len() as f32;
                        mx = mx.max(v.abs());
                        mono.push(v);
                    }
                    if let Ok(mut an) = a_ref.lock() { an.add(&mono); }
                    if mx > 1e-6 {
                        if let Ok(mut ld) = l_ref.lock() { *ld = Instant::now(); }
                    }
                },
                err_fn,
                None,
            ),
            _ => return None,
        };

        if let Ok(s) = stream {
            if s.play().is_ok() {
                return Some((s, name));
            }
        }
        None
    }

    pub fn start(&mut self) -> bool {
        let analyzer_ref = Arc::clone(&self.analyzer);
        let last_ref = Arc::clone(&self.last_data);
        let run_ref = Arc::clone(&self.shared_running);
        let dev_ref = Arc::clone(&self.shared_device_name);
        let (tx, rx) = std::sync::mpsc::channel::<Option<String>>();

        std::thread::spawn(move || {
            let mut active_stream: Option<cpal::Stream> = None;
            let mut active_name = String::new();
            let mut tx_opt = Some(tx);

            loop {
                let host = cpal::default_host();
                let default_dev = host.default_output_device();
                let target_name = default_dev
                    .as_ref()
                    .and_then(|d| d.name().ok())
                    .unwrap_or_default();

                if active_stream.is_none() || (!target_name.is_empty() && target_name != active_name) {
                    active_stream = None;
                    if let Some(dev) = default_dev {
                        if let Some((stream, name)) = Self::open_loopback(&dev, &analyzer_ref, &last_ref) {
                            active_name = name.clone();
                            active_stream = Some(stream);
                            *run_ref.lock().unwrap() = true;
                            *dev_ref.lock().unwrap() = name.clone();
                            if let Some(t) = tx_opt.take() {
                                let _ = t.send(Some(name));
                            }
                        } else {
                            *run_ref.lock().unwrap() = false;
                            *dev_ref.lock().unwrap() = "No loopback stream".into();
                            if let Some(t) = tx_opt.take() {
                                let _ = t.send(None);
                            }
                        }
                    } else {
                        *run_ref.lock().unwrap() = false;
                        *dev_ref.lock().unwrap() = "No output device".into();
                        if let Some(t) = tx_opt.take() {
                            let _ = t.send(None);
                        }
                    }
                }

                std::thread::sleep(std::time::Duration::from_millis(1500));
            }
        });

        if let Ok(Some(name)) = rx.recv_timeout(std::time::Duration::from_secs(2)) {
            self.device_name = name;
            self.running = true;
            return true;
        }
        false
    }

    pub fn update(&mut self) {
        if let Ok(r) = self.shared_running.lock() {
            self.running = *r;
        }
        if let Ok(d) = self.shared_device_name.lock() {
            self.device_name = d.clone();
        }
        let silent = !self.running
            || self.last_data.lock().map(|d| d.elapsed().as_millis() as u64 > self.cfg.silence_ms).unwrap_or(true);
        if let Ok(mut an) = self.analyzer.lock() {
            self.cached_16 = an.get_bands(16, silent, &self.cfg);
            self.bass = an.bass;
            self.level = an.level;
        }
        if self.demo_fallback {
            let now = self.start_instant.elapsed().as_secs_f64();
            if self.level > 0.03 {
                self.last_heard = now;
            }
            self.using_real = (now - self.last_heard) < 1.5;
            if !self.using_real {
                self.demo.time = now;
                let _ = self.demo.get_bands(16);
                self.bass = self.demo.bass;
                self.level = self.demo.level;
            }
        }
    }

    pub fn get_bands(&mut self, count: usize) -> Vec<f64> {
        if self.demo_fallback && !self.using_real {
            self.demo.time = self.start_instant.elapsed().as_secs_f64();
            return self.demo.get_bands(count);
        }
        if count == 16 {
            return self.cached_16.clone();
        }
        let silent = !self.running
            || self.last_data.lock().map(|d| d.elapsed().as_millis() as u64 > self.cfg.silence_ms).unwrap_or(true);
        if let Ok(mut an) = self.analyzer.lock() {
            return an.get_bands(count, silent, &self.cfg);
        }
        vec![0.0; count]
    }
}
