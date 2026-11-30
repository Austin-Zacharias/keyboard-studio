mod audio;
mod effects;
mod frame;
mod geometry;
mod hardware;
mod input_hook;
mod math_util;
mod runner;

use audio::AudioSettings;
use effects::{all_metadata, create_effect, AnimFrameData, EffectContext, EffectMeta};
use frame::{Frame, Rgb, BLACK, LAMP_COUNT};
use runner::{start_engine_loop, EngineState, EngineStateDto, SavedAnimation, SavedProfile};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use tauri::{
    menu::{Menu, MenuItem},
    tray::{MouseButton, TrayIconBuilder, TrayIconEvent},
    Manager, State,
};

struct AppState(Arc<Mutex<EngineState>>);

#[derive(Serialize)]
struct CategoryDto {
    name: &'static str,
    description: &'static str,
    count: usize,
}

#[derive(Serialize)]
struct CatalogDto {
    catalog: Vec<EffectMeta>,
    categories: Vec<CategoryDto>,
    overlays: Vec<EffectMeta>,
}

#[tauri::command]
fn get_catalog() -> CatalogDto {
    let catalog = all_metadata();
    let overlays = catalog.iter().filter(|m| m.works_as_overlay).cloned().collect();
    let order = [
        ("Common", "Classic Lenovo Legion & K510 stock lighting modes."),
        ("Basic", "Gradients, key painting, and your custom animations."),
        ("Animated", "Classic moving effects."),
        ("Ambient", "Slow and calm, for working or the evening."),
        ("Patterns", "Shapes and colour fields in motion."),
        ("Nature", "Water, fire, weather and growing things."),
        ("Space", "Stars, planets and things far away."),
        ("Retro", "Pixel-era looks that play themselves."),
        ("Sci-fi", "Screens, scanners and energy."),
        ("Celebrations", "Festive lights for special days."),
        ("Handy", "Useful layouts and gaming keys."),
        ("Music", "Follow what your computer is playing."),
        ("Typing", "React to the keys you press."),
        ("K510 Custom", "Hand-crafted Legion K510 Mini Pro audio modes."),
    ];
    let categories = order
        .into_iter()
        .filter_map(|(name, desc)| {
            let count = catalog.iter().filter(|m| m.category == name).count();
            if count > 0 { Some(CategoryDto { name, description: desc, count }) } else { None }
        })
        .collect();
    CatalogDto { catalog, categories, overlays }
}

#[tauri::command]
fn get_state(state: State<AppState>) -> EngineStateDto {
    state.0.lock().unwrap().to_dto()
}

#[tauri::command]
fn set_effect(id: String, stop_showcase: Option<bool>, state: State<AppState>) -> EngineStateDto {
    let mut st = state.0.lock().unwrap();
    st.set_effect(&id, stop_showcase.unwrap_or(true));
    st.to_dto()
}

#[tauri::command]
fn set_overlay(id: String, state: State<AppState>) -> EngineStateDto {
    let mut st = state.0.lock().unwrap();
    st.overlay_effect = if id == "none" || id.is_empty() { None } else { create_effect(&id) };
    st.save_last_session();
    st.state_version += 1;
    st.to_dto()
}

#[derive(Deserialize)]
struct SettingsPatch {
    color: Option<String>,
    color2: Option<String>,
    speed: Option<f64>,
    brightness: Option<f64>,
    auto_color: Option<bool>,
    demo_fallback: Option<bool>,
}

#[tauri::command]
fn update_settings(patch: SettingsPatch, state: State<AppState>) -> EngineStateDto {
    let mut st = state.0.lock().unwrap();
    if let Some(c) = patch.color { st.settings.color = Rgb::parse(&c); }
    if let Some(c2) = patch.color2 { st.settings.color2 = Rgb::parse(&c2); }
    if let Some(s) = patch.speed { st.settings.speed = s; }
    if let Some(b) = patch.brightness { st.settings.brightness = b; }
    if let Some(a) = patch.auto_color { st.settings.auto_color = a; }
    if let Some(d) = patch.demo_fallback { st.audio.demo_fallback = d; }
    st.save_last_session();
    st.state_version += 1;
    st.to_dto()
}

#[tauri::command]
fn update_audio_settings(patch: serde_json::Value, state: State<AppState>) -> EngineStateDto {
    let mut st = state.0.lock().unwrap();
    if patch.get("reset").and_then(|v| v.as_bool()) == Some(true) {
        st.audio.cfg = AudioSettings::default();
    } else if let Some(preset) = patch.get("preset").and_then(|v| v.as_str()) {
        st.audio.cfg = AudioSettings::preset(preset);
    } else if let Ok(mut cur) = serde_json::to_value(&st.audio.cfg) {
        if let (Some(obj), Some(pobj)) = (cur.as_object_mut(), patch.as_object()) {
            for (k, v) in pobj { obj.insert(k.clone(), v.clone()); }
        }
        if let Ok(new_cfg) = serde_json::from_value(cur) {
            st.audio.cfg = new_cfg;
        }
    }
    st.save_audio_settings();
    st.state_version += 1;
    st.to_dto()
}

#[tauri::command]
fn audio_preset_action(action: String, name: String, state: State<AppState>) -> EngineStateDto {
    let mut st = state.0.lock().unwrap();
    let trimmed = name.trim().to_string();
    match action.as_str() {
        "save" if !trimmed.is_empty() => {
            let cfg = st.audio.cfg.clone();
            st.audio_presets.insert(trimmed, cfg);
            st.save_audio_presets();
        }
        "load" => {
            if let Some(cfg) = st.audio_presets.get(&trimmed).cloned() {
                st.audio.cfg = cfg;
                st.save_audio_settings();
            }
        }
        "delete" => {
            if st.audio_presets.remove(&trimmed).is_some() {
                st.save_audio_presets();
            }
        }
        _ => {}
    }
    st.state_version += 1;
    st.to_dto()
}

#[repr(C)]
struct OpenFileNameW {
    l_struct_size: u32,
    hwnd_owner: usize,
    h_instance: usize,
    lpstr_filter: *const u16,
    lpstr_custom_filter: *mut u16,
    n_max_custom_filter: u32,
    n_filter_index: u32,
    lpstr_file: *mut u16,
    n_max_file: u32,
    lpstr_file_title: *mut u16,
    n_max_file_title: u32,
    lpstr_initial_dir: *const u16,
    lpstr_title: *const u16,
    flags: u32,
    n_file_offset: u16,
    n_file_extension: u16,
    lpstr_def_ext: *const u16,
    l_cust_data: usize,
    lpfn_hook: usize,
    lp_template_name: *const u16,
    pv_reserved: usize,
    dw_reserved: u32,
    flags_ex: u32,
}

#[link(name = "comdlg32")]
extern "system" {
    fn GetSaveFileNameW(lpofn: *mut OpenFileNameW) -> i32;
}

#[tauri::command]
fn export_audio_settings_dialog(json: String) -> Result<Option<String>, String> {
    let filter: Vec<u16> = "JSON Files (*.json)\0*.json\0All Files (*.*)\0*.*\0\0"
        .encode_utf16()
        .collect();
    let title: Vec<u16> = "Export Audio Visualizer Settings\0".encode_utf16().collect();
    let def_ext: Vec<u16> = "json\0".encode_utf16().collect();
    let mut file_buf = vec![0u16; 1024];
    let default_name: Vec<u16> = "keyboard-studio-audio-settings.json".encode_utf16().collect();
    file_buf[..default_name.len()].copy_from_slice(&default_name);

    let mut ofn = OpenFileNameW {
        l_struct_size: std::mem::size_of::<OpenFileNameW>() as u32,
        hwnd_owner: 0,
        h_instance: 0,
        lpstr_filter: filter.as_ptr(),
        lpstr_custom_filter: std::ptr::null_mut(),
        n_max_custom_filter: 0,
        n_filter_index: 1,
        lpstr_file: file_buf.as_mut_ptr(),
        n_max_file: file_buf.len() as u32,
        lpstr_file_title: std::ptr::null_mut(),
        n_max_file_title: 0,
        lpstr_initial_dir: std::ptr::null(),
        lpstr_title: title.as_ptr(),
        flags: 0x0000_0002 | 0x0000_0800 | 0x0000_0008, // OVERWRITEPROMPT | PATHMUSTEXIST | NOCHANGEDIR
        n_file_offset: 0,
        n_file_extension: 0,
        lpstr_def_ext: def_ext.as_ptr(),
        l_cust_data: 0,
        lpfn_hook: 0,
        lp_template_name: std::ptr::null(),
        pv_reserved: 0,
        dw_reserved: 0,
        flags_ex: 0,
    };

    let ok = unsafe { GetSaveFileNameW(&mut ofn) };
    if ok == 0 {
        return Ok(None);
    }
    let end = file_buf.iter().position(|&c| c == 0).unwrap_or(file_buf.len());
    let path = String::from_utf16_lossy(&file_buf[..end]);
    std::fs::write(&path, json).map_err(|e| e.to_string())?;
    Ok(Some(path))
}

#[derive(Serialize)]
struct UpdateInfo {
    current_version: String,
    latest_version: String,
    update_available: bool,
    release_notes: String,
    download_url: Option<String>,
    html_url: String,
}

fn parse_semver(v: &str) -> (u64, u64, u64) {
    let clean = v.trim().trim_start_matches(['v', 'V']);
    let mut parts = clean.split(['.', '-']);
    let maj = parts.next().and_then(|s| s.parse().ok()).unwrap_or(0);
    let min = parts.next().and_then(|s| s.parse().ok()).unwrap_or(0);
    let pat = parts.next().and_then(|s| s.parse().ok()).unwrap_or(0);
    (maj, min, pat)
}

#[tauri::command]
fn check_for_updates() -> Result<UpdateInfo, String> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;

    let out = std::process::Command::new("curl.exe")
        .args([
            "-fsSL",
            "-H",
            "User-Agent: Keyboard-Studio",
            "-H",
            "Accept: application/vnd.github+json",
            "https://api.github.com/repos/Austin-Zacharias/keyboard-studio/releases/latest",
        ])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map_err(|e| format!("Failed to run curl.exe: {e}"))?;

    if !out.status.success() {
        return Err("No published release found or network unavailable.".into());
    }

    let v: serde_json::Value =
        serde_json::from_slice(&out.stdout).map_err(|e| format!("Invalid GitHub response: {e}"))?;
    let current = env!("CARGO_PKG_VERSION").to_string();
    let tag = v.get("tag_name").and_then(|x| x.as_str()).unwrap_or(&current);
    let latest = tag.trim_start_matches(['v', 'V']).to_string();
    let notes = v.get("body").and_then(|x| x.as_str()).unwrap_or("").to_string();
    let html_url = v
        .get("html_url")
        .and_then(|x| x.as_str())
        .unwrap_or("https://github.com/Austin-Zacharias/keyboard-studio/releases")
        .to_string();

    let mut exe_url: Option<String> = None;
    if let Some(assets) = v.get("assets").and_then(|x| x.as_array()) {
        for a in assets {
            let name = a.get("name").and_then(|x| x.as_str()).unwrap_or("").to_lowercase();
            let url = a.get("browser_download_url").and_then(|x| x.as_str()).map(String::from);
            if name.ends_with(".exe") {
                if name.contains("setup") {
                    exe_url = url;
                    break;
                }
                if exe_url.is_none() {
                    exe_url = url;
                }
            }
        }
    }

    let update_available = parse_semver(&latest) > parse_semver(&current);
    Ok(UpdateInfo {
        current_version: current,
        latest_version: latest,
        update_available,
        release_notes: notes,
        download_url: exe_url,
        html_url,
    })
}

#[tauri::command]
fn install_update(download_url: String, state: State<AppState>, app: tauri::AppHandle) -> Result<(), String> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;

    if !download_url.starts_with("https://github.com/") && !download_url.starts_with("https://objects.githubusercontent.com/") {
        return Err("Untrusted update download URL".into());
    }

    let dest = std::env::temp_dir().join("keyboard-studio-update-setup.exe");
    let dest_str = dest.to_string_lossy().to_string();

    let status = std::process::Command::new("curl.exe")
        .args(["-fsSL", "-L", "-o", &dest_str, &download_url])
        .creation_flags(CREATE_NO_WINDOW)
        .status()
        .map_err(|e| format!("Failed to download update: {e}"))?;

    if !status.success() {
        return Err("Failed to download installer from GitHub Releases.".into());
    }
    let meta = std::fs::metadata(&dest).map_err(|e| e.to_string())?;
    if meta.len() < 100_000 {
        return Err("Downloaded installer looks incomplete.".into());
    }

    std::process::Command::new(&dest)
        .spawn()
        .map_err(|e| format!("Failed to launch installer: {e}"))?;

    state.0.lock().unwrap().hardware.close();
    ALLOW_EXIT.store(true, std::sync::atomic::Ordering::Relaxed);
    app.exit(0);
    Ok(())
}

#[tauri::command]
fn get_autostart() -> bool {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    std::process::Command::new("reg.exe")
        .args(["query", r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run", "/v", "KeyboardStudio"])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}

#[tauri::command]
fn set_autostart(enabled: bool) -> Result<bool, String> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    if enabled {
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        let val = format!("\"{}\" --minimized", exe.to_string_lossy());
        let status = std::process::Command::new("reg.exe")
            .args([
                "add",
                r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run",
                "/v",
                "KeyboardStudio",
                "/t",
                "REG_SZ",
                "/d",
                &val,
                "/f",
            ])
            .creation_flags(CREATE_NO_WINDOW)
            .status()
            .map_err(|e| e.to_string())?;
        if !status.success() {
            return Err("Failed to enable startup registry entry.".into());
        }
    } else {
        let _ = std::process::Command::new("reg.exe")
            .args(["delete", r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run", "/v", "KeyboardStudio", "/f"])
            .creation_flags(CREATE_NO_WINDOW)
            .status();
    }
    Ok(enabled)
}

#[tauri::command]
fn push_key_press(vk_code: u32) {
    input_hook::push_vk(vk_code);
}

#[tauri::command]
fn probe_keyboards() -> hardware::ProbeReport {
    hardware::scan_and_probe_keyboards()
}

#[tauri::command]
fn test_probe_flash() -> Result<String, String> {
    hardware::probe_test_flash()
}

#[tauri::command]
fn set_hardware(enabled: bool, state: State<AppState>) -> EngineStateDto {
    let mut st = state.0.lock().unwrap();
    st.hardware_enabled = enabled;
    st.hardware.set_autonomous(!enabled);
    st.state_version += 1;
    st.to_dto()
}

#[tauri::command]
fn showcase_action(action: String, ids: Option<Vec<String>>, interval: Option<f64>, keep: Option<bool>, state: State<AppState>) -> EngineStateDto {
    let mut st = state.0.lock().unwrap();
    match action.as_str() {
        "start" => {
            let list: Vec<String> = ids.unwrap_or_default().into_iter().filter(|id| id != "custom" && id != "animation").collect();
            if !list.is_empty() {
                if !st.showcase_active {
                    st.before_showcase_id = Some(st.active_effect.meta().id.to_string());
                }
                st.showcase_list = list;
                st.showcase_interval = interval.unwrap_or(8.0).max(3.0);
                st.showcase_idx = 0;
                st.showcase_active = true;
                st.showcase_last_switch = std::time::Instant::now();
                st.audio.demo_fallback = true;
                let first = st.showcase_list[0].clone();
                st.set_effect(&first, false);
            }
        }
        "next" | "prev" => {
            if st.showcase_active && !st.showcase_list.is_empty() {
                let len = st.showcase_list.len() as isize;
                let delta = if action == "next" { 1 } else { -1 };
                st.showcase_idx = ((st.showcase_idx as isize + delta).rem_euclid(len)) as usize;
                st.showcase_last_switch = std::time::Instant::now();
                let eid = st.showcase_list[st.showcase_idx].clone();
                st.set_effect(&eid, false);
            }
        }
        _ => {
            st.showcase_active = false;
            st.audio.demo_fallback = false;
            let restore = st.before_showcase_id.take();
            if !keep.unwrap_or(true) {
                if let Some(eid) = restore { st.set_effect(&eid, false); }
            } else {
                st.state_version += 1;
            }
        }
    }
    st.to_dto()
}

#[tauri::command]
fn toggle_favourite(id: String, state: State<AppState>) -> EngineStateDto {
    let mut st = state.0.lock().unwrap();
    if let Some(pos) = st.favourites.iter().position(|x| x == &id) {
        st.favourites.remove(pos);
    } else {
        st.favourites.push(id);
    }
    st.save_favourites();
    st.state_version += 1;
    st.to_dto()
}

#[tauri::command]
fn paint_action(action: String, cell: Option<usize>, color: Option<String>, state: State<AppState>) -> EngineStateDto {
    let mut st = state.0.lock().unwrap();
    let rgb = color.map(|c| Rgb::parse(&c)).unwrap_or(st.settings.color);
    match action.as_str() {
        "fill" => st.painted.cells.fill(rgb),
        "clear" => st.painted.cells.fill(BLACK),
        _ => {
            if let Some(cid) = cell {
                if cid < LAMP_COUNT { st.painted.cells[cid] = rgb; }
            }
        }
    }
    st.set_effect("custom", true);
    st.to_dto()
}

#[tauri::command]
fn profile_action(action: String, name: String, state: State<AppState>) -> EngineStateDto {
    let mut st = state.0.lock().unwrap();
    match action.as_str() {
        "save" => {
            let prof = SavedProfile {
                effect_id: st.active_effect.meta().id.to_string(),
                overlay_id: st.overlay_effect.as_ref().map(|o| o.meta().id.to_string()).unwrap_or_else(|| "none".into()),
                color: st.settings.color.to_hex(),
                color2: st.settings.color2.to_hex(),
                speed: st.settings.speed,
                brightness: st.settings.brightness,
                auto_color: st.settings.auto_color,
            };
            st.profiles.insert(name, prof);
            st.save_profiles();
        }
        "load" => {
            if let Some(p) = st.profiles.get(&name).cloned() {
                st.settings.color = Rgb::parse(&p.color);
                st.settings.color2 = Rgb::parse(&p.color2);
                st.settings.speed = p.speed;
                st.settings.brightness = p.brightness;
                st.settings.auto_color = p.auto_color;
                st.overlay_effect = if p.overlay_id == "none" { None } else { create_effect(&p.overlay_id) };
                st.set_effect(&p.effect_id, true);
            }
        }
        "delete" => {
            st.profiles.remove(&name);
            st.save_profiles();
        }
        _ => {}
    }
    st.state_version += 1;
    st.to_dto()
}

#[tauri::command]
fn get_animations(state: State<AppState>) -> HashMap<String, SavedAnimation> {
    state.0.lock().unwrap().animations.clone()
}

#[tauri::command]
fn animation_action(action: String, name: Option<String>, frames: Option<Vec<AnimFrameData>>, music_reaction: Option<String>, state: State<AppState>) -> (HashMap<String, SavedAnimation>, EngineStateDto) {
    let mut st = state.0.lock().unwrap();
    let react = music_reaction.unwrap_or_else(|| "none".into());
    match action.as_str() {
        "save" => {
            if let (Some(n), Some(f)) = (name, frames) {
                st.animations.insert(n, SavedAnimation { frames: f, music_reaction: react });
                st.save_animations();
            }
        }
        "play" => {
            if let Some(f) = frames {
                st.animation.set_data(&f, &react);
            } else if let Some(n) = name {
                if let Some(a) = st.animations.get(&n).cloned() {
                    st.animation.set_data(&a.frames, &a.music_reaction);
                }
            }
            st.set_effect("animation", true);
        }
        "delete" => {
            if let Some(n) = name {
                st.animations.remove(&n);
                st.save_animations();
            }
        }
        _ => {}
    }
    st.state_version += 1;
    (st.animations.clone(), st.to_dto())
}

#[tauri::command]
fn gallery_thumbs(ids: Vec<String>, state: State<AppState>) -> HashMap<String, Vec<[u8; 3]>> {
    let st = state.0.lock().unwrap();
    let settings = st.settings.clone();
    let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_secs_f64() % 1000.0;
    let mut out = HashMap::new();
    let mut frame = Frame::default();
    let mut demo = audio::AudioEngine::new();
    demo.demo_fallback = true;
    demo.update();
    let mut ctx = EffectContext {
        time: t * settings.speed,
        real_time: t,
        dt: 0.066,
        settings: &settings,
        audio: &mut demo,
        presses: &[],
    };
    for id in ids.into_iter().take(32) {
        if id == st.active_effect.meta().id {
            out.insert(id, st.current_frame.cells.iter().map(|c| c.to_tuple()).collect());
        } else if let Some(mut eff) = create_effect(&id) {
            frame.clear();
            eff.render(&mut frame, &mut ctx);
            out.insert(id, frame.cells.iter().map(|c| c.to_tuple()).collect());
        }
    }
    out
}

static ALLOW_EXIT: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

fn show_or_recreate_main(app: &tauri::AppHandle) {
    if let Some(win) = app.get_webview_window("main") {
        let _ = win.show();
        let _ = win.set_focus();
    } else if let Some(cfg) = app.config().app.windows.first() {
        if let Ok(win) = tauri::WebviewWindowBuilder::from_config(app, cfg).and_then(|b| b.build()) {
            let _ = win.set_focus();
        }
    }
}

pub fn run() {
    let app = tauri::Builder::default()
        .setup(|app| {
            let data_dir = app.path().app_data_dir().unwrap_or_else(|_| std::env::temp_dir().join("keyboard-studio"));
            let engine = Arc::new(Mutex::new(EngineState::new(data_dir)));
            app.manage(AppState(Arc::clone(&engine)));

            // System Tray Menu
            let show_i = MenuItem::with_id(app, "show", "Open Keyboard Studio", true, None::<&str>)?;
            let next_i = MenuItem::with_id(app, "next", "Next Lighting Effect", true, None::<&str>)?;
            let quit_i = MenuItem::with_id(app, "quit", "Quit (Restore Keyboard)", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&show_i, &next_i, &quit_i])?;

            let engine_tray = Arc::clone(&engine);
            let mut tray_builder = TrayIconBuilder::new()
                .menu(&menu)
                .tooltip("Keyboard Studio — K510 Mini Pro");
            if let Some(icon) = app.default_window_icon() {
                tray_builder = tray_builder.icon(icon.clone());
            }
            tray_builder
                .on_menu_event(move |app, event| match event.id.as_ref() {
                    "show" => show_or_recreate_main(app),
                    "next" => engine_tray.lock().unwrap().step_effect(1),
                    "quit" => {
                        engine_tray.lock().unwrap().hardware.close();
                        ALLOW_EXIT.store(true, std::sync::atomic::Ordering::Relaxed);
                        app.exit(0);
                    }
                    _ => {}
                })
                .on_tray_icon_event(|tray, event| {
                    if let TrayIconEvent::Click { button: MouseButton::Left, .. } = event {
                        show_or_recreate_main(tray.app_handle());
                    }
                })
                .build(app)?;

            start_engine_loop(engine, app.handle().clone());
            if std::env::args().any(|a| a == "--minimized") {
                if let Some(win) = app.get_webview_window("main") {
                    let _ = win.close();
                }
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_catalog,
            get_state,
            set_effect,
            set_overlay,
            update_settings,
            update_audio_settings,
            audio_preset_action,
            export_audio_settings_dialog,
            check_for_updates,
            install_update,
            probe_keyboards,
            test_probe_flash,
            push_key_press,
            get_autostart,
            set_autostart,
            set_hardware,
            showcase_action,
            toggle_favourite,
            paint_action,
            profile_action,
            get_animations,
            animation_action,
            gallery_thumbs,
        ])
        .build(tauri::generate_context!())
        .expect("error while building Keyboard Studio");

    app.run(|_app, event| {
        if let tauri::RunEvent::ExitRequested { api, .. } = event {
            if !ALLOW_EXIT.load(std::sync::atomic::Ordering::Relaxed) {
                api.prevent_exit();
            }
        }
    });
}
