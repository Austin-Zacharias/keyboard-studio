# Keyboard Studio

A lightweight, full-stack Rust + Tauri v2 desktop lighting & audio-reactive RGB controller for the **Lenovo Legion K510 Mini Pro** (84-key HID LampArray).

> **Project Origin:** Keyboard Studio is the continuation and full-fledged desktop application implementation of [`Austin-Zacharias/legion-k510-audio-visualizer`](https://github.com/Austin-Zacharias/legion-k510-audio-visualizer), rebuilt from the ground up in Rust for native performance, low idle footprint, and zero Python/PowerShell runtime dependencies.

---

## Features

- **Direct USB HID LampArray Control (60 FPS):** Streams 64-byte HID Feature Reports directly to the K510 Mini Pro (`VID 0x17EF · PID 0x619A`) over `hidapi` without fighting Windows Dynamic Lighting.
- **129 Lighting Effects across 13 Categories:**
  - *Common*, *Basic*, *Animated*, *Ambient*, *Patterns*, *Nature*, *Space*, *Retro*, *Sci-fi*, *Celebrations*, *Handy*, *Music*, *Typing*, and *K510 Custom*.
  - Includes **Live Effect Gallery** previews, **Showcase ("Play them all")** cycling, **Favourites**, and **Hardware Profiles**.
- **Real-Time WASAPI Loopback Audio Visualizer:**
  - Captures system playback audio via `cpal` + `rustfft` (`FFT_SIZE = 2048`), automatically switching when your Windows default playback device changes.
  - Built-in **Settings & Audio Visualizer** panel with live Level/Bass meters, 12 tunable parameters + `?` guide, custom named presets, and **Import / Export JSON** (with native Windows Save-As dialog).
- **Typing Reactive Overlays & Global Hotkeys:**
  - Global `WH_KEYBOARD_LL` hook for per-key reactive typing overlays and system-wide shortcuts.
- **Animation Studio & Per-Key Painting:**
  - Paint individual keys on a 16.00u × 6-row double-shot keycap preview, or build multi-frame key animations with hold/fade timing and music reaction.
- **System Tray Mode:** Minimizes to the Windows system tray and cleanly restores autonomous keyboard lighting on quit.

---

## Global Shortcuts

| Shortcut | Action |
|---|---|
| `Ctrl + Alt + Right` / `Up` | Next lighting effect |
| `Ctrl + Alt + Left` / `Down` | Previous lighting effect |
| `Ctrl + Alt + 1..9, 0` | Jump to Favourites 1–10 |

---

## Download & Run (Windows 10/11)

1. Download `keyboard-studio-v2.0.0-win64.zip` from the [Releases](https://github.com/Austin-Zacharias/keyboard-studio/releases) page.
2. Extract both `keyboard-studio.exe` and `WebView2Loader.dll` into the same folder.
3. In Windows **Settings → Personalization → Dynamic Lighting**, turn **OFF** *"Use Dynamic Lighting on my devices"* so Windows does not override HID updates.
4. Run `keyboard-studio.exe`.

---

## Build from Source

### Prerequisites
- [Rust](https://rustup.rs/) (`stable-x86_64-pc-windows-gnu` or `msvc`)
- Windows 10/11 (Edge WebView2 runtime is pre-installed on Windows 11 and modern Windows 10)

### Build
```powershell
cd src-tauri
cargo build --release
```
The compiled binary and `WebView2Loader.dll` will be in `src-tauri/target/release/`.

---

## Acknowledgments

- Built as the continuation of [`Austin-Zacharias/legion-k510-audio-visualizer`](https://github.com/Austin-Zacharias/legion-k510-audio-visualizer).
- Audio visualizer tuning, effect concepts, UI layout, and Acer Predator/Nitro lighting protocol references (`AcerGamingFunction` WMI 4-zone, Chicony `Ph16Keyboard`, ENE `KB5130`) inspired by and adapted from [**RaptorSense**](https://github.com/aaronparayil/RaptorSense) by Aaron Parayil, alongside **Windows Dynamic Lighting**.

---

## License

Released under the [MIT License](LICENSE).
