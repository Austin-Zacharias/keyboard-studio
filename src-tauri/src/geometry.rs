use crate::frame::LAMP_COUNT;

pub const PITCH: f64 = 19.05;
pub const X_MIN_MM: f64 = 6.4;
pub const X_MAX_MM: f64 = 292.2;
pub const Y_MIN_MM: f64 = 2.9;
pub const Y_MAX_MM: f64 = 98.2;
pub const WIDTH_MM: f64 = X_MAX_MM - X_MIN_MM;
pub const HEIGHT_MM: f64 = Y_MAX_MM - Y_MIN_MM;
pub const WIDTH_PITCH: f64 = WIDTH_MM / PITCH;
pub const HEIGHT_PITCH: f64 = HEIGHT_MM / PITCH;
pub const GRID_COLUMNS: usize = 16;
pub const GRID_ROWS: usize = 6;

/// Exact physical coordinates (mm) for all 84 K510 Mini Pro lamps (indexed by lamp_id 0..83)
pub const LAMP_COORDS_MM: [(f64, f64); LAMP_COUNT] = [
    (6.4, 2.9), (25.5, 2.9), (44.5, 2.9), (63.6, 2.9),
    (82.6, 2.9), (101.7, 2.9), (120.7, 2.9), (139.8, 2.9),
    (158.8, 2.9), (177.9, 2.9), (196.9, 2.9), (216.0, 2.9),
    (235.0, 2.9), (254.1, 2.9), (273.1, 2.9), (292.2, 2.9),
    (292.2, 22.0), (263.6, 22.0), (235.0, 22.0), (216.0, 22.0),
    (196.9, 22.0), (177.9, 22.0), (158.8, 22.0), (139.8, 22.0),
    (120.7, 22.0), (101.7, 22.0), (82.6, 22.0), (63.6, 22.0),
    (44.5, 22.0), (25.5, 22.0), (6.4, 22.0), (11.2, 41.0),
    (35.0, 41.0), (54.0, 41.0), (73.1, 41.0), (92.2, 41.0),
    (111.2, 41.0), (130.2, 41.0), (149.3, 41.0), (168.3, 41.0),
    (187.4, 41.0), (206.4, 41.0), (225.5, 41.0), (244.6, 41.0),
    (268.4, 41.0), (292.2, 41.0), (292.2, 60.1), (261.2, 60.1),
    (230.3, 60.1), (211.2, 60.1), (192.2, 60.1), (173.1, 60.1),
    (154.1, 60.1), (135.0, 60.1), (116.0, 60.1), (96.9, 60.1),
    (77.9, 60.1), (58.8, 60.1), (39.8, 60.1), (13.6, 60.1),
    (8.8, 78.1), (49.3, 78.1), (68.3, 78.1), (87.4, 78.1),
    (106.4, 78.1), (125.5, 78.1), (144.5, 78.1), (163.6, 78.1),
    (182.6, 78.1), (201.7, 78.1), (220.0, 78.1), (247.0, 78.1),
    (273.1, 78.1), (292.2, 78.1), (292.2, 98.2), (273.1, 98.2),
    (254.1, 98.2), (235.0, 98.2), (216.0, 98.2), (196.9, 98.2),
    (127.9, 98.2), (56.4, 98.2), (32.3, 98.2), (8.8, 98.2),
];

#[inline]
pub fn key_x(cell: usize) -> f64 {
    (LAMP_COORDS_MM[cell].0 - X_MIN_MM) / PITCH
}

#[inline]
pub fn key_y(cell: usize) -> f64 {
    (LAMP_COORDS_MM[cell].1 - Y_MIN_MM) / PITCH
}

#[inline]
pub fn key_u(cell: usize) -> f64 {
    ((LAMP_COORDS_MM[cell].0 - X_MIN_MM) / WIDTH_MM).clamp(0.0, 1.0)
}

#[inline]
pub fn key_v(cell: usize) -> f64 {
    ((LAMP_COORDS_MM[cell].1 - Y_MIN_MM) / HEIGHT_MM).clamp(0.0, 1.0)
}

#[inline]
pub fn key_col(cell: usize) -> usize {
    ((key_u(cell) * GRID_COLUMNS as f64) as usize).min(GRID_COLUMNS - 1)
}

#[inline]
pub fn key_row(cell: usize) -> usize {
    ((key_v(cell) * (GRID_ROWS - 1) as f64).round() as usize).min(GRID_ROWS - 1)
}

#[inline]
pub fn key_dist(cell: usize, x: f64, y: f64) -> f64 {
    (key_x(cell) - x).hypot(key_y(cell) - y)
}
