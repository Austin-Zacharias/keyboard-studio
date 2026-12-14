use crate::frame::{Frame, LAMP_COUNT};
use crate::geometry::{key_u, key_v};
use hidapi::{HidApi, HidDevice};
use serde::Serialize;
use std::collections::BTreeMap;
use std::time::{Duration, Instant};

const LENOVO_VID: u16 = 0x17EF;
const K510_PID: u16 = 0x619A;
const REPORT_ATTRIBUTES: u8 = 1;
const REPORT_REQUEST: u8 = 2;
const REPORT_RESPONSE: u8 = 3;
const REPORT_MULTI_UPDATE: u8 = 4;
const REPORT_CONTROL: u8 = 6;

pub struct K510Hardware {
    device: Option<HidDevice>,
    pub lamp_count: u16,
    pub min_interval: Duration,
    pub connected: bool,
    pub is_k510: bool,
    pub device_name: String,
    pub lamp_positions: Vec<(f64, f64)>,
    last_send: Instant,
    last_keepalive: Instant,
    last_sent_bytes: Option<Vec<[u8; 3]>>,
}

impl K510Hardware {
    pub fn new() -> Self {
        let past = Instant::now() - Duration::from_secs(10);
        Self {
            device: None,
            lamp_count: LAMP_COUNT as u16,
            min_interval: Duration::from_millis(33),
            connected: false,
            is_k510: true,
            device_name: "Lenovo Legion K510 Mini Pro".into(),
            lamp_positions: (0..LAMP_COUNT).map(|c| (key_u(c), key_v(c))).collect(),
            last_send: past,
            last_keepalive: past,
            last_sent_bytes: None,
        }
    }

    pub fn open(&mut self) -> bool {
        let Ok(api) = HidApi::new() else {
            return false;
        };

        let mut cands: Vec<_> = api
            .device_list()
            .filter(|d| d.usage_page() == 0x0059 && d.usage() == 0x0001)
            .collect();
        if cands.is_empty() {
            self.connected = false;
            return false;
        }
        cands.sort_by_key(|d| d.vendor_id() != LENOVO_VID);
        let target = cands[0];
        let vid = target.vendor_id();
        let pid = target.product_id();
        let is_k510 = vid == LENOVO_VID && pid == K510_PID;
        let dev_name = target
            .product_string()
            .filter(|s| !s.is_empty())
            .unwrap_or("USB LampArray Keyboard")
            .to_string();

        match target.open_device(&api) {
            Ok(dev) => {
                let mut buf = [0u8; 64];
                buf[0] = REPORT_ATTRIBUTES;
                let mut bbox_w = 310_000.0f64;
                let mut bbox_h = 120_000.0f64;
                if let Ok(len) = dev.get_feature_report(&mut buf) {
                    if len >= 23 {
                        self.lamp_count = u16::from_le_bytes([buf[1], buf[2]]).clamp(1, 512);
                        let w = u32::from_le_bytes([buf[3], buf[4], buf[5], buf[6]]) as f64;
                        let h = u32::from_le_bytes([buf[7], buf[8], buf[9], buf[10]]) as f64;
                        if w > 1000.0 { bbox_w = w; }
                        if h > 1000.0 { bbox_h = h; }
                        let interval_us = u32::from_le_bytes([buf[19], buf[20], buf[21], buf[22]]);
                        self.min_interval = Duration::from_micros((interval_us as u64).max(16_000));
                    }
                }
                self.is_k510 = is_k510;
                self.device_name = dev_name;
                if is_k510 && self.lamp_count as usize == LAMP_COUNT {
                    self.lamp_positions = (0..LAMP_COUNT).map(|c| (key_u(c), key_v(c))).collect();
                } else {
                    // Dynamically probe (x, y) positions for any HID LampArray keyboard
                    let mut pos = Vec::with_capacity(self.lamp_count as usize);
                    for lid in 0..self.lamp_count {
                        let id_b = lid.to_le_bytes();
                        let _ = dev.send_feature_report(&[REPORT_REQUEST, id_b[0], id_b[1]]);
                        let mut r = [0u8; 64];
                        r[0] = REPORT_RESPONSE;
                        if let Ok(rlen) = dev.get_feature_report(&mut r) {
                            if rlen >= 15 {
                                let x = u32::from_le_bytes([r[3], r[4], r[5], r[6]]) as f64;
                                let y = u32::from_le_bytes([r[7], r[8], r[9], r[10]]) as f64;
                                pos.push(((x / bbox_w).clamp(0.0, 1.0), (y / bbox_h).clamp(0.0, 1.0)));
                                continue;
                            }
                        }
                        let cols = 16usize;
                        let rows = ((self.lamp_count as usize) + cols - 1) / cols;
                        pos.push((
                            (lid as usize % cols) as f64 / (cols - 1).max(1) as f64,
                            (lid as usize / cols) as f64 / (rows - 1).max(1) as f64,
                        ));
                    }
                    self.lamp_positions = pos;
                }
                self.device = Some(dev);
                self.connected = true;
                self.last_sent_bytes = None;
                self.set_autonomous(false);
                true
            }
            Err(_) => {
                self.connected = false;
                false
            }
        }
    }

    pub fn set_autonomous(&self, on: bool) {
        if let Some(dev) = &self.device {
            let _ = dev.send_feature_report(&[REPORT_CONTROL, if on { 1 } else { 0 }]);
        }
    }

    pub fn update_frame(&mut self, frame: &Frame, brightness: f64) {
        if !self.connected || self.device.is_none() {
            return;
        }
        let now = Instant::now();
        if now.duration_since(self.last_send) < self.min_interval.mul_f64(0.90) {
            return;
        }

        let b = brightness.clamp(0.0, 1.0);
        let total = self.lamp_count as usize;
        let items: Vec<[u8; 3]> = if self.is_k510 && total == LAMP_COUNT {
            frame
                .cells
                .iter()
                .map(|c| {
                    [
                        (c.r as f64 * b).round() as u8,
                        (c.g as f64 * b).round() as u8,
                        (c.b as f64 * b).round() as u8,
                    ]
                })
                .collect()
        } else {
            self.lamp_positions
                .iter()
                .map(|&(u, v)| {
                    let mut best = 0usize;
                    let mut best_d = f64::MAX;
                    for c in 0..LAMP_COUNT {
                        let du = key_u(c) - u;
                        let dv = key_v(c) - v;
                        let d = du * du + dv * dv;
                        if d < best_d {
                            best_d = d;
                            best = c;
                        }
                    }
                    let col = frame.cells[best];
                    [
                        (col.r as f64 * b).round() as u8,
                        (col.g as f64 * b).round() as u8,
                        (col.b as f64 * b).round() as u8,
                    ]
                })
                .collect()
        };

        if self.last_sent_bytes.as_ref() == Some(&items)
            && now.duration_since(self.last_keepalive) < Duration::from_secs(1)
        {
            return;
        }

        self.last_send = now;
        self.last_keepalive = now;
        self.last_sent_bytes = Some(items.clone());

        let Some(dev) = &self.device else { return };
        for chunk_start in (0..total).step_by(8) {
            let chunk_end = (chunk_start + 8).min(total);
            let n = (chunk_end - chunk_start) as u8;
            let last = chunk_end >= total;
            let mut pkt = [0u8; 64];
            pkt[0] = REPORT_MULTI_UPDATE;
            pkt[1] = n;
            pkt[2] = if last { 1 } else { 0 };
            for (idx, lid) in (chunk_start..chunk_end).enumerate() {
                let id_bytes = (lid as u16).to_le_bytes();
                pkt[3 + idx * 2] = id_bytes[0];
                pkt[3 + idx * 2 + 1] = id_bytes[1];
                let rgb = items[lid];
                let off = 19 + idx * 4;
                pkt[off] = rgb[0];
                pkt[off + 1] = rgb[1];
                pkt[off + 2] = rgb[2];
                pkt[off + 3] = 255;
            }
            if dev.send_feature_report(&pkt).is_err() {
                self.connected = false;
                self.device = None;
                break;
            }
        }
    }

    pub fn close(&mut self) {
        if self.device.is_some() {
            self.set_autonomous(true);
            self.device = None;
            self.connected = false;
        }
    }
}

#[derive(Clone, Serialize)]
pub struct ProbedKeyboard {
    pub vid: String,
    pub pid: String,
    pub product: String,
    pub manufacturer: String,
    pub lighting_mode: String,
    pub lamp_count: Option<u16>,
    pub min_interval_ms: Option<u64>,
    pub interfaces: Vec<String>,
    pub supported_now: bool,
}

#[derive(Clone, Serialize)]
pub struct ProbeReport {
    pub keyboards: Vec<ProbedKeyboard>,
    pub raw_summary: String,
}

pub fn scan_and_probe_keyboards() -> ProbeReport {
    let Ok(api) = HidApi::new() else {
        return ProbeReport {
            keyboards: Vec::new(),
            raw_summary: "Failed to initialize HidApi.".into(),
        };
    };

    struct DevGroup {
        product: String,
        manufacturer: String,
        has_kbd: bool,
        has_lamparray: bool,
        has_vendor: bool,
        lamp_count: Option<u16>,
        min_interval_ms: Option<u64>,
        interfaces: Vec<String>,
    }

    let mut groups: BTreeMap<(u16, u16), DevGroup> = BTreeMap::new();
    for d in api.device_list() {
        let up = d.usage_page();
        let u = d.usage();
        let key = (d.vendor_id(), d.product_id());
        let g = groups.entry(key).or_insert_with(|| DevGroup {
            product: d.product_string().unwrap_or("Unknown HID Device").to_string(),
            manufacturer: d.manufacturer_string().unwrap_or("Unknown").to_string(),
            has_kbd: false,
            has_lamparray: false,
            has_vendor: false,
            lamp_count: None,
            min_interval_ms: None,
            interfaces: Vec::new(),
        });

        if g.product == "Unknown HID Device" {
            if let Some(p) = d.product_string() {
                if !p.is_empty() { g.product = p.to_string(); }
            }
        }
        if up == 0x0001 && u == 0x0006 { g.has_kbd = true; }
        if up == 0x0059 && u == 0x0001 {
            g.has_lamparray = true;
            if let Ok(dev) = d.open_device(&api) {
                let mut buf = [0u8; 64];
                buf[0] = REPORT_ATTRIBUTES;
                if let Ok(len) = dev.get_feature_report(&mut buf) {
                    if len >= 23 {
                        g.lamp_count = Some(u16::from_le_bytes([buf[1], buf[2]]));
                        let iv = u32::from_le_bytes([buf[19], buf[20], buf[21], buf[22]]) as u64;
                        g.min_interval_ms = Some((iv / 1000).max(1));
                    }
                }
            }
        }
        if up >= 0xFF00 { g.has_vendor = true; }
        let iface_str = format!("UP=0x{:04X} U=0x{:04X} IF={}", up, u, d.interface_number());
        if !g.interfaces.contains(&iface_str) {
            g.interfaces.push(iface_str);
        }
    }

    let mut keyboards = Vec::new();
    let mut lines = vec![format!("OS: Windows ({})", std::env::consts::ARCH)];
    for ((vid, pid), g) in groups {
        if !g.has_kbd && !g.has_lamparray {
            continue;
        }
        let lighting_mode = if g.has_lamparray {
            "Per-Key RGB (HID LampArray)".to_string()
        } else if g.has_vendor {
            "Vendor / Rainbow RGB (Unsupported Protocol)".to_string()
        } else {
            "Hardware-Only (No USB Lighting Interface)".to_string()
        };
        let supported_now = g.has_lamparray;
        let vid_s = format!("0x{:04X}", vid);
        let pid_s = format!("0x{:04X}", pid);
        lines.push(format!(
            "- {} {} ({}:{}) | Mode: {} | Lamps: {:?} | Interfaces: [{}]",
            g.manufacturer,
            g.product,
            vid_s,
            pid_s,
            lighting_mode,
            g.lamp_count,
            g.interfaces.join(", ")
        ));
        keyboards.push(ProbedKeyboard {
            vid: vid_s,
            pid: pid_s,
            product: g.product,
            manufacturer: g.manufacturer,
            lighting_mode,
            lamp_count: g.lamp_count,
            min_interval_ms: g.min_interval_ms,
            interfaces: g.interfaces,
            supported_now,
        });
    }

    ProbeReport {
        keyboards,
        raw_summary: lines.join("\n"),
    }
}

pub fn probe_test_flash() -> Result<String, String> {
    let api = HidApi::new().map_err(|e| e.to_string())?;
    let dev_info = api
        .device_list()
        .find(|d| d.usage_page() == 0x0059 && d.usage() == 0x0001)
        .ok_or_else(|| "No HID LampArray (0x59:0x01) keyboard found to flash.".to_string())?;
    let dev = dev_info.open_device(&api).map_err(|e| e.to_string())?;
    let mut buf = [0u8; 64];
    buf[0] = REPORT_ATTRIBUTES;
    let mut lamp_count = LAMP_COUNT as u16;
    if let Ok(len) = dev.get_feature_report(&mut buf) {
        if len >= 3 {
            lamp_count = u16::from_le_bytes([buf[1], buf[2]]).clamp(1, 512);
        }
    }
    let _ = dev.send_feature_report(&[REPORT_CONTROL, 0]);
    for rgb in [[255u8, 0, 0], [0, 255, 0], [0, 120, 255]] {
        for chunk_start in (0..lamp_count as usize).step_by(8) {
            let chunk_end = (chunk_start + 8).min(lamp_count as usize);
            let n = (chunk_end - chunk_start) as u8;
            let last = chunk_end >= lamp_count as usize;
            let mut pkt = [0u8; 64];
            pkt[0] = REPORT_MULTI_UPDATE;
            pkt[1] = n;
            pkt[2] = if last { 1 } else { 0 };
            for (idx, lid) in (chunk_start..chunk_end).enumerate() {
                let id_bytes = (lid as u16).to_le_bytes();
                pkt[3 + idx * 2] = id_bytes[0];
                pkt[3 + idx * 2 + 1] = id_bytes[1];
                let off = 19 + idx * 4;
                pkt[off] = rgb[0];
                pkt[off + 1] = rgb[1];
                pkt[off + 2] = rgb[2];
                pkt[off + 3] = 255;
            }
            let _ = dev.send_feature_report(&pkt);
        }
        std::thread::sleep(Duration::from_millis(260));
    }
    let _ = dev.send_feature_report(&[REPORT_CONTROL, 1]);
    Ok(format!("Flashed {} LampArray LEDs (Red → Green → Blue).", lamp_count))
}

impl Drop for K510Hardware {
    fn drop(&mut self) {
        self.close();
    }
}
