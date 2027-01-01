# Keyboard Studio

A lightweight, full-stack Rust + Tauri v2 desktop lighting & audio-reactive RGB controller for **HID LampArray keyboards**, **Acer Predator/Nitro laptop keyboards**, and the **Lenovo Legion K510 Mini Pro**.

> **Project Origin:** Keyboard Studio started as the continuation and desktop application implementation of [`Austin-Zacharias/legion-k510-audio-visualizer`](https://github.com/Austin-Zacharias/legion-k510-audio-visualizer), and has expanded into a universal Rust-based RGB controller with native performance, low idle footprint, and zero Python/PowerShell runtime dependencies.

---

## Supported Keyboards

| Keyboard / Protocol | Type | Notes |
|---|---|---|
| **Lenovo Legion K510 Mini Pro** (`0x17EF:0x619A`) | 84-key Per-Key RGB | Direct USB HID LampArray (`0x59:0x01`) |
| **Any HID LampArray Keyboard** (`0x59:0x01`) | Per-Key RGB | Auto-probed `(x, y)` coordinates + dynamic preview |
| **Acer Predator / Nitro Laptops** (`AcerGamingFunction` WMI) | 4-Zone RGB | Requires running as Administrator; auto wakes EC after reboot |
| **Acer Predator Chicony `Ph16Keyboard`** (`0x04F2:0x0117/011A/0119`) | Per-Key RGB | Usage Page `0xFF02` HID |
| **Acer ENE `KB5130`** (`0x0CF2:0x5130`) | 4-Zone RGB | I2C HID (no Admin required) |

---

## Features

- **Universal Dynamic Preview & Effect Filtering:**
  - Automatically adapts the header subtitle and canvas layout to the connected keyboard (`84-Key Per-Key Lighting`, dynamic `(x, y)` tiles, or `4-Zone Lighting` bars).
  - On zone-based keyboards (`<= 8` zones), hides unsuitable per-key/2D/Celebrations effects while keeping waves, gradients, ambient, music visualizers, and typing effects.
- **Built-in Keyboard Probe Tool:** Click the status badge in the top bar to scan connected keyboards, inspect lighting mode/interfaces, and test-flash supported devices.
- **125 Lighting Effects across 13 Categories:**
  - *Common*, *Basic*, *Ambient*, *Patterns*, *Nature*, *Space*, *Retro*, *Sci-fi*, *Celebrations*, *Handy*, *Music*, *Typing*, and *K510 Custom*.
  - Includes **Live Effect Gallery** previews, **Showcase ("Play them all")** cycling, **Favourites**, and **Hardware Profiles**.
- **Real-Time WASAPI Loopback Audio Visualizer:**
  - Captures system playback audio via `cpal` + `rustfft` (`FFT_SIZE = 2048`), automatically switching when your Windows default playback device changes.
  - Built-in **Settings & Audio Visualizer** panel with live Level/Bass meters, 12 tunable parameters + `?` guide, custom named presets, and **Import / Export JSON** (with native Windows Save-As dialog).
- **Typing Reactive Overlays & Global Hotkeys:**
  - Global `WH_KEYBOARD_LL` hook for reactive typing overlays and system-wide shortcuts.
- **Animation Studio & Per-Key Painting:**
  - Paint individual keys on a double-shot keycap preview, or build multi-frame animations with hold/fade timing and music reaction.
- **System Tray Mode:** Minimizes to the Windows system tray and closes the WebView to save RAM while keeping lighting active.

---

## Global Shortcuts

| Shortcut | Action |
|---|---|
| `Ctrl + Alt + Right` / `Up` | Next lighting effect |
| `Ctrl + Alt + Left` / `Down` | Previous lighting effect |
| `Ctrl + Alt + 1..9, 0` | Jump to Favourites 1–10 |

---

## Download & Run (Windows 10/11)

1. Download `Keyboard Studio_2.2.0_x64-setup.exe` from the [Releases](https://github.com/Austin-Zacharias/keyboard-studio/releases) page and run the installer.
2. For **USB HID LampArray keyboards**: in Windows **Settings → Personalization → Dynamic Lighting**, turn **OFF** *"Use Dynamic Lighting on my devices"* so Windows does not override HID updates.
3. For **Acer Predator/Nitro 4-Zone WMI laptop keyboards**: right-click **Keyboard Studio** → **Run as administrator** (required by Windows for `root\wmi:AcerGamingFunction`).

---

## Build from Source

### Prerequisites
- [Rust](https://rustup.rs/) (`stable-x86_64-pc-windows-msvc` or `gnu`)
- [Tauri CLI](https://v2.tauri.app/) (`cargo install tauri-cli`)
- Windows 10/11 (Edge WebView2 runtime is pre-installed on Windows 11 and modern Windows 10)

### Build Installer
```powershell
cargo tauri build --bundles nsis
```
The compiled executable will be in `src-tauri/target/release/keyboard-studio.exe` and the installer in `src-tauri/target/release/bundle/nsis/`.

---

## Acknowledgments

- Built as the continuation of [`Austin-Zacharias/legion-k510-audio-visualizer`](https://github.com/Austin-Zacharias/legion-k510-audio-visualizer).
- Audio visualizer tuning, effect concepts, UI layout, and Acer Predator/Nitro lighting protocol references (`AcerGamingFunction` WMI 4-zone, Chicony `Ph16Keyboard`, ENE `KB5130`) inspired by and adapted from [**RaptorSense**](https://github.com/aaronparayil/RaptorSense) by Aaron Parayil, alongside **Windows Dynamic Lighting**.

---

## License

Released under the [MIT License](LICENSE).
