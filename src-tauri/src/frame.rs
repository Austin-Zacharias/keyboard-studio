use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Rgb {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

pub const BLACK: Rgb = Rgb { r: 0, g: 0, b: 0 };
pub const WHITE: Rgb = Rgb { r: 255, g: 255, b: 255 };
pub const PREDATOR_TEAL: Rgb = Rgb { r: 0, g: 174, b: 199 };
pub const ACCENT_PINK: Rgb = Rgb { r: 255, g: 0, b: 128 };

impl Rgb {
    pub const fn new(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b }
    }

    pub fn to_tuple(self) -> [u8; 3] {
        [self.r, self.g, self.b]
    }

    pub fn to_hex(self) -> String {
        format!("#{:02x}{:02x}{:02x}", self.r, self.g, self.b)
    }

    pub fn parse(hex: &str) -> Self {
        let s = hex.trim().trim_start_matches('#');
        if s.len() == 6 {
            if let Ok(v) = u32::from_str_radix(s, 16) {
                return Self::new(((v >> 16) & 0xFF) as u8, ((v >> 8) & 0xFF) as u8, (v & 0xFF) as u8);
            }
        }
        BLACK
    }

    pub fn scale(self, factor: f64) -> Self {
        if factor <= 0.0 {
            return BLACK;
        }
        let f = factor.min(1.0);
        Self {
            r: (self.r as f64 * f).round().clamp(0.0, 255.0) as u8,
            g: (self.g as f64 * f).round().clamp(0.0, 255.0) as u8,
            b: (self.b as f64 * f).round().clamp(0.0, 255.0) as u8,
        }
    }

    pub fn from_hsv(hue: f64, sat: f64, val: f64) -> Self {
        let h = ((hue % 360.0) + 360.0) % 360.0;
        let s = sat.clamp(0.0, 1.0);
        let v = val.clamp(0.0, 1.0);
        let c = v * s;
        let x = c * (1.0 - (((h / 60.0) % 2.0) - 1.0).abs());
        let m = v - c;
        let (r, g, b) = match (h / 60.0) as i32 {
            0 => (c, x, 0.0),
            1 => (x, c, 0.0),
            2 => (0.0, c, x),
            3 => (0.0, x, c),
            4 => (x, 0.0, c),
            _ => (c, 0.0, x),
        };
        Self {
            r: ((r + m) * 255.0).round().clamp(0.0, 255.0) as u8,
            g: ((g + m) * 255.0).round().clamp(0.0, 255.0) as u8,
            b: ((b + m) * 255.0).round().clamp(0.0, 255.0) as u8,
        }
    }

    pub fn lerp(a: Self, b: Self, t: f64) -> Self {
        let t = t.clamp(0.0, 1.0);
        Self {
            r: (a.r as f64 + (b.r as f64 - a.r as f64) * t).round() as u8,
            g: (a.g as f64 + (b.g as f64 - a.g as f64) * t).round() as u8,
            b: (a.b as f64 + (b.b as f64 - a.b as f64) * t).round() as u8,
        }
    }

    pub fn max(a: Self, b: Self) -> Self {
        Self {
            r: a.r.max(b.r),
            g: a.g.max(b.g),
            b: a.b.max(b.b),
        }
    }

    pub fn add(a: Self, b: Self) -> Self {
        Self {
            r: a.r.saturating_add(b.r),
            g: a.g.saturating_add(b.g),
            b: a.b.saturating_add(b.b),
        }
    }
}

pub fn fire_color(heat: f64) -> Rgb {
    let h = heat.clamp(0.0, 1.0);
    if h < 0.35 {
        Rgb::lerp(BLACK, Rgb::new(200, 10, 0), h / 0.35)
    } else if h < 0.65 {
        Rgb::lerp(Rgb::new(200, 10, 0), Rgb::new(255, 110, 0), (h - 0.35) / 0.30)
    } else if h < 0.90 {
        Rgb::lerp(Rgb::new(255, 110, 0), Rgb::new(255, 220, 40), (h - 0.65) / 0.25)
    } else {
        Rgb::lerp(Rgb::new(255, 220, 40), WHITE, (h - 0.90) / 0.10)
    }
}

pub fn palette(t: f64, stops: &[Rgb]) -> Rgb {
    if stops.is_empty() {
        return BLACK;
    }
    if stops.len() == 1 {
        return stops[0];
    }
    let scaled = t.clamp(0.0, 1.0) * (stops.len() - 1) as f64;
    let i = (scaled as usize).min(stops.len() - 2);
    Rgb::lerp(stops[i], stops[i + 1], scaled - i as f64)
}

pub const LAMP_COUNT: usize = 84;

#[derive(Clone)]
pub struct Frame {
    pub cells: [Rgb; LAMP_COUNT],
}

impl Default for Frame {
    fn default() -> Self {
        Self { cells: [BLACK; LAMP_COUNT] }
    }
}

impl Frame {
    pub fn clear(&mut self) {
        self.cells.fill(BLACK);
    }

    pub fn fill(&mut self, c: Rgb) {
        self.cells.fill(c);
    }
}
