use keyboard_studio::frame::{Frame, Rgb, LAMP_COUNT};
use keyboard_studio::hardware::K510Hardware;
use std::{thread, time::Duration};

fn hsv_to_rgb(h: f64) -> Rgb {
    let h6 = (h.fract() + 1.0).fract() * 6.0;
    let x = (1.0 - (h6 % 2.0 - 1.0).abs()) * 255.0;
    let (r, g, b) = match h6 as u32 {
        0 => (255.0, x, 0.0),
        1 => (x, 255.0, 0.0),
        2 => (0.0, 255.0, x),
        3 => (0.0, x, 255.0),
        4 => (x, 0.0, 255.0),
        _ => (255.0, 0.0, x),
    };
    Rgb { r: r.round() as u8, g: g.round() as u8, b: b.round() as u8 }
}

fn main() {
    let mut hw = K510Hardware::new();
    let ok = hw.open();
    println!("K510Hardware::open() => {}, connected={}, name={:?}, lamps={}, min_interval={:?}",
        ok, hw.connected, hw.device_name, hw.lamp_count, hw.min_interval);
    if !ok {
        return;
    }

    println!("Streaming 50 frames through K510Hardware::update_frame() at 65ms...");
    for step in 0..50 {
        let mut frame = Frame::default();
        let base = step as f64 / 50.0;
        for c in 0..LAMP_COUNT {
            // Sweep rainbow across the 84 cells
            frame.cells[c] = hsv_to_rgb(base + (c as f64 / LAMP_COUNT as f64));
        }
        hw.update_frame(&frame, 1.0);
        thread::sleep(Duration::from_millis(65));
    }

    println!("Testing Siren flash (Red/Blue)...");
    for step in 0..10 {
        let mut frame = Frame::default();
        let col = if step % 2 == 0 { Rgb { r: 255, g: 0, b: 0 } } else { Rgb { r: 0, g: 80, b: 255 } };
        for c in 0..LAMP_COUNT {
            frame.cells[c] = col;
        }
        hw.update_frame(&frame, 1.0);
        thread::sleep(Duration::from_millis(120));
    }

    println!("Done!");
}
