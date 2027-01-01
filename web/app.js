// ── Tauri v2 Native IPC Bridge (transparently routes /api/* & SSE) ─────────
if (window.__TAURI__) {
  const { invoke } = window.__TAURI__.core;
  const { listen } = window.__TAURI__.event;
  const origFetch = window.fetch.bind(window);
  window.fetch = async (url, opts = {}) => {
    if (typeof url === "string" && url.startsWith("/api/")) {
      const body = opts.body ? JSON.parse(opts.body) : {};
      let res;
      if (url === "/api/catalog") res = await invoke("get_catalog");
      else if (url === "/api/state") res = await invoke("get_state");
      else if (url === "/api/effect") res = await invoke("set_effect", { id: body.id, stopShowcase: body.stop_showcase });
      else if (url === "/api/overlay") res = await invoke("set_overlay", { id: body.id });
      else if (url === "/api/settings") res = await invoke("update_settings", { patch: body });
      else if (url === "/api/audio_settings") res = await invoke("update_audio_settings", { patch: body });
      else if (url === "/api/audio_preset") res = await invoke("audio_preset_action", { action: body.action, name: body.name });
      else if (url === "/api/export_audio_settings") res = { path: await invoke("export_audio_settings_dialog", { json: body.json }) };
      else if (url === "/api/check_updates") res = await invoke("check_for_updates");
      else if (url === "/api/install_update") res = await invoke("install_update", { downloadUrl: body.download_url });
      else if (url === "/api/probe_keyboards") res = await invoke("probe_keyboards");
      else if (url === "/api/probe_flash") res = await invoke("test_probe_flash");
      else if (url === "/api/autostart" && (!opts.method || opts.method === "GET")) res = { enabled: await invoke("get_autostart") };
      else if (url === "/api/autostart") res = { enabled: await invoke("set_autostart", { enabled: body.enabled }) };
      else if (url === "/api/hardware") res = await invoke("set_hardware", { enabled: body.enabled });
      else if (url === "/api/showcase") res = await invoke("showcase_action", { action: body.action, ids: body.ids, interval: body.interval, keep: body.keep });
      else if (url === "/api/favourite") res = { state: await invoke("toggle_favourite", { id: body.id }) };
      else if (url === "/api/paint") res = await invoke("paint_action", { action: body.action, cell: body.cell, color: body.color });
      else if (url === "/api/profile") res = await invoke("profile_action", { action: body.action, name: body.name });
      else if (url === "/api/animations" && (!opts.method || opts.method === "GET")) res = { animations: await invoke("get_animations") };
      else if (url === "/api/animations") {
        const [animations, state] = await invoke("animation_action", { action: body.action, name: body.name, frames: body.frames, musicReaction: body.music_reaction });
        res = { animations, state };
      } else if (url === "/api/gallery_thumbs") {
        res = { frames: await invoke("gallery_thumbs", { ids: body.ids || [] }) };
      }
      return { json: async () => res };
    }
    return origFetch(url, opts);
  };
  window.EventSource = class {
    constructor() {
      this.onmessage = null;
      this.onerror = null;
      listen("frame-update", (ev) => {
        if (this.onmessage) this.onmessage({ data: JSON.stringify(ev.payload) });
      });
    }
    close() {}
  };
}

/**
 * Legion Lighting Studio (RaptorSense Engine) — Frontend Application Script
 * Precision 16.00u x 6-row ANSI 75% K510 Mini Pro geometry, double-shot keycap rendering,
 * live gallery previews, Showcase, Key Painting, Profiles, Animations, and Theme Switcher.
 */

// ── State ───────────────────────────────────────────────────────────────────
let catalog = [];
let categories = [];
let overlays = [];
let favourites = [];
let activeFilter = "All";
let activeEffectId = "k510-soundwave";
let currentFrameColors = [];
let lastState = {};
let activeTab = "lighting";

// Animations state
let savedAnimations = {};
let animFrames = [{ cells: {}, hold: 0.25, fade: 0.15 }];
let animSelectedIdx = 0;
let animMusicReaction = "none";

// ── Precision 16.00u × 6-Row ANSI 75% K510 Geometry (84 Lamps) ─────────────
// Built directly in unit coordinates so Left Shift, RShift, Spacebar, and every row
// align flush from u=0.00 to u=16.00 with zero overhang or misalignment.
const K510_LAYOUT_ROWS = [
  // Row 0 (F-Row, 16 keys = 16.00u)
  [
    { id: 0, w: 1, label: "Esc" }, { id: 1, w: 1, label: "F1" }, { id: 2, w: 1, label: "F2" }, { id: 3, w: 1, label: "F3" },
    { id: 4, w: 1, label: "F4" }, { id: 5, w: 1, label: "F5" }, { id: 6, w: 1, label: "F6" }, { id: 7, w: 1, label: "F7" },
    { id: 8, w: 1, label: "F8" }, { id: 9, w: 1, label: "F9" }, { id: 10, w: 1, label: "F10" }, { id: 11, w: 1, label: "F11" },
    { id: 12, w: 1, label: "F12" }, { id: 13, w: 1, label: "PrtSc" }, { id: 14, w: 1, label: "ScrLk" }, { id: 15, w: 1, label: "Del" },
  ],
  // Row 1 (Numbers, 15 keys = 16.00u)
  [
    { id: 30, w: 1, label: "~" }, { id: 29, w: 1, label: "1" }, { id: 28, w: 1, label: "2" }, { id: 27, w: 1, label: "3" },
    { id: 26, w: 1, label: "4" }, { id: 25, w: 1, label: "5" }, { id: 24, w: 1, label: "6" }, { id: 23, w: 1, label: "7" },
    { id: 22, w: 1, label: "8" }, { id: 21, w: 1, label: "9" }, { id: 20, w: 1, label: "0" }, { id: 19, w: 1, label: "-" },
    { id: 18, w: 1, label: "=" }, { id: 17, w: 2.0, label: "Bksp" }, { id: 16, w: 1, label: "Home" },
  ],
  // Row 2 (QWERTY, 15 keys = 16.00u)
  [
    { id: 31, w: 1.5, label: "Tab" }, { id: 32, w: 1, label: "Q" }, { id: 33, w: 1, label: "W" }, { id: 34, w: 1, label: "E" },
    { id: 35, w: 1, label: "R" }, { id: 36, w: 1, label: "T" }, { id: 37, w: 1, label: "Y" }, { id: 38, w: 1, label: "U" },
    { id: 39, w: 1, label: "I" }, { id: 40, w: 1, label: "O" }, { id: 41, w: 1, label: "P" }, { id: 42, w: 1, label: "[" },
    { id: 43, w: 1, label: "]" }, { id: 44, w: 1.5, label: "\\" }, { id: 45, w: 1, label: "PgUp" },
  ],
  // Row 3 (ASDF, 14 keys = 16.00u)
  [
    { id: 59, w: 1.75, label: "Caps" }, { id: 58, w: 1, label: "A" }, { id: 57, w: 1, label: "S" }, { id: 56, w: 1, label: "D" },
    { id: 55, w: 1, label: "F" }, { id: 54, w: 1, label: "G" }, { id: 53, w: 1, label: "H" }, { id: 52, w: 1, label: "J" },
    { id: 51, w: 1, label: "K" }, { id: 50, w: 1, label: "L" }, { id: 49, w: 1, label: ";" }, { id: 48, w: 1, label: "'" },
    { id: 47, w: 2.25, label: "Enter" }, { id: 46, w: 1, label: "PgDn" },
  ],
  // Row 4 (ZXCV, 14 keys = 16.00u -> Left Shift properly sits at u=0..2.25)
  [
    { id: 60, w: 2.25, label: "Shift" }, { id: 61, w: 1, label: "Z" }, { id: 62, w: 1, label: "X" }, { id: 63, w: 1, label: "C" },
    { id: 64, w: 1, label: "V" }, { id: 65, w: 1, label: "B" }, { id: 66, w: 1, label: "N" }, { id: 67, w: 1, label: "M" },
    { id: 68, w: 1, label: "," }, { id: 69, w: 1, label: "." }, { id: 70, w: 1, label: "/" }, { id: 71, w: 1.75, label: "Shift" },
    { id: 72, w: 1, label: "▲" }, { id: 73, w: 1, label: "End" },
  ],
  // Row 5 (Bottom Row, 10 keys = 16.00u)
  [
    { id: 83, w: 1.25, label: "Ctrl" }, { id: 82, w: 1.25, label: "Win" }, { id: 81, w: 1.25, label: "Alt" },
    { id: 80, w: 6.25, label: "" },
    { id: 79, w: 1, label: "Alt" }, { id: 78, w: 1, label: "Fn" }, { id: 77, w: 1, label: "Ctrl" },
    { id: 76, w: 1, label: "◀" }, { id: 75, w: 1, label: "▼" }, { id: 74, w: 1, label: "▶" },
  ],
];

// Flatten to K510_KEYS with exact normalized unit positions (u0..u1, row 0..5)
const K510_KEYS = [];
K510_LAYOUT_ROWS.forEach((rowKeys, rowIdx) => {
  let u = 0;
  rowKeys.forEach((k) => {
    K510_KEYS.push({ id: k.id, row: rowIdx, u0: u, w: k.w, label: k.label });
    u += k.w;
  });
});

// Backend cells order is sorted by lamp ID 0..83
const SORTED_IDS = K510_KEYS.map(k => k.id).sort((a, b) => a - b);
const ID_TO_ARRAY_IDX = {};
SORTED_IDS.forEach((id, idx) => { ID_TO_ARRAY_IDX[id] = idx; });

let dynamicLampLayout = null;
let wasZoneDevice = false;
const UNSUITABLE_4ZONE_IDS = new Set([
  "custom", "animation",
  "ret-loading", "hnd-gaming", "hnd-typing-guide",
  "ret-life", "ret-blocks", "ret-ball", "ret-paddle", "ret-snake-hunt", "ret-sort", "snake",
  "k510-pacman", "k510-angled-bounce",
  "matrix-rain", "snow", "nat-leaves", "nat-bubbles",
  "spc-warp", "spc-shooting-stars",
  "mus-row-eq", "mus-spectrogram", "mus-circ-spec", "mus-fire",
  "sci-glitch",
]);

function isZoneDevice() {
  return !!(lastState && lastState.hardware_connected && (lastState.device_lamp_count || 84) <= 8);
}

function getVisibleCatalog() {
  if (!isZoneDevice()) return catalog;
  return catalog.filter(e => e.category !== "Celebrations" && !UNSUITABLE_4ZONE_IDS.has(e.id));
}

function updateCatalogSubtitle() {
  const sub = document.getElementById("gallerySubtitle");
  if (!sub) return;
  const vis = getVisibleCatalog();
  sub.textContent = isZoneDevice()
    ? `${vis.length} effects tuned for your ${lastState.device_lamp_count}-zone keyboard (per-key effects hidden).`
    : `${vis.length} effects running live on K510 miniatures. Click any card to apply to your keyboard.`;
}

function buildDynamicLampLayout(positions) {
  const sig = `${positions.length}:${positions[0][0].toFixed(3)},${positions[0][1].toFixed(3)}:${positions[positions.length - 1][0].toFixed(3)},${positions[positions.length - 1][1].toFixed(3)}`;
  if (dynamicLampLayout && dynamicLampLayout.sig === sig) return dynamicLampLayout;

  const lamps = positions.map(([u, v]) => {
    let bestIdx = 0;
    let bestD = Infinity;
    for (const k of K510_KEYS) {
      const ku = (k.u0 + k.w * 0.5) / 16.0;
      const kv = (k.row + 0.5) / 6.0;
      const d = (ku - u) * (ku - u) + (kv - v) * (kv - v);
      if (d < bestD) {
        bestD = d;
        bestIdx = ID_TO_ARRAY_IDX[k.id] ?? 0;
      }
    }
    return { u, v, cellIdx: bestIdx };
  });

  // Estimate tile size from nearest-neighbor spacing along X and Y
  let minDx = 1, minDy = 1;
  for (let i = 0; i < lamps.length; i++) {
    for (let j = i + 1; j < lamps.length; j++) {
      const dx = Math.abs(lamps[i].u - lamps[j].u);
      const dy = Math.abs(lamps[i].v - lamps[j].v);
      if (dy < 0.04 && dx > 0.02 && dx < minDx) minDx = dx;
      if (dx < 0.04 && dy > 0.04 && dy < minDy) minDy = dy;
    }
  }
  const isZoneLayout = lamps.length <= 8;
  const tileW = isZoneLayout
    ? Math.min(0.24, Math.max(0.08, minDx < 0.9 ? minDx * 0.92 : 0.22))
    : Math.min(0.085, Math.max(0.032, minDx < 0.9 ? minDx * 0.94 : 1.0 / Math.max(6, Math.ceil(Math.sqrt(lamps.length * 2.5)))));
  const tileH = isZoneLayout
    ? Math.min(0.76, Math.max(0.16, minDy < 0.9 ? minDy * 0.9 : 0.76))
    : Math.min(0.18, Math.max(0.075, minDy < 0.9 ? minDy * 0.9 : 1.0 / 6.0));
  dynamicLampLayout = { sig, lamps, tileW, tileH, isZoneLayout };
  return dynamicLampLayout;
}

function getDynamicLampRect(lamp, dyn, canvasW, canvasH, padX, padY, gap) {
  const innerW = canvasW - padX * 2;
  const innerH = canvasH - padY * 2;
  const w = Math.max(10, dyn.tileW * innerW - gap);
  const h = Math.max(10, dyn.tileH * innerH - gap);
  const cx = padX + lamp.u * innerW;
  const cy = padY + lamp.v * innerH;
  const x = Math.max(padX, Math.min(canvasW - padX - w, cx - w * 0.5));
  const y = Math.max(padY, Math.min(canvasH - padY - h, cy - h * 0.5));
  return { x, y, w, h, cx: x + w * 0.5, cy: y + h * 0.5 };
}

// ── DOM Elements ────────────────────────────────────────────────────────────
const keyboardCanvas = document.getElementById("keyboardCanvas");
const kbCtx = keyboardCanvas.getContext("2d");
const animCanvas = document.getElementById("animCanvas");
const animCtx = animCanvas.getContext("2d");

const tabs = document.querySelectorAll(".tab-btn");
const views = document.querySelectorAll(".view");
const hwBadge = document.getElementById("hwBadge");

const activeEffectName = document.getElementById("activeEffectName");
const activeCategoryPill = document.getElementById("activeCategoryPill");
const activeStarBtn = document.getElementById("activeStarBtn");

const primaryColorPicker = document.getElementById("primaryColorPicker");
const secondaryColorPicker = document.getElementById("secondaryColorPicker");
const primaryColorTrigger = document.getElementById("primaryColorTrigger");
const secondaryColorTrigger = document.getElementById("secondaryColorTrigger");
const modeQuickSelect = document.getElementById("modeQuickSelect");
const colorPopover = document.getElementById("colorPopover");
const colorPopoverTitle = document.getElementById("colorPopoverTitle");
const colorGridPalette = document.getElementById("colorGridPalette");
const allColorRainbowBtn = document.getElementById("allColorRainbowBtn");
const customHexPlusBtn = document.getElementById("customHexPlusBtn");
const customHexEditBtn = document.getElementById("customHexEditBtn");
const closeColorPopoverBtn = document.getElementById("closeColorPopoverBtn");
const speedSlider = document.getElementById("speedSlider");
const speedVal = document.getElementById("speedVal");
const brightnessSlider = document.getElementById("brightnessSlider");
const brightnessVal = document.getElementById("brightnessVal");
const overlaySelect = document.getElementById("overlaySelect");
const hardwareToggle = document.getElementById("hardwareToggle");
const demoAudioToggle = document.getElementById("demoAudioToggle");

const profileSelect = document.getElementById("profileSelect");
const profileNameInput = document.getElementById("profileNameInput");

const prevEffectBtn = document.getElementById("prevEffectBtn");
const nextEffectBtn = document.getElementById("nextEffectBtn");
const browseEffectsBtn = document.getElementById("browseEffectsBtn");
const deviceAlert = document.getElementById("deviceAlert");
const galleryEmptyState = document.getElementById("galleryEmptyState");

const gallerySearch = document.getElementById("gallerySearch");
const galleryChips = document.getElementById("galleryChips");
const galleryCardsGrid = document.getElementById("galleryCardsGrid");
const playAllBtn = document.getElementById("playAllBtn");
const showcaseIntervalSelect = document.getElementById("showcaseIntervalSelect");
const showcaseBanner = document.getElementById("showcaseBanner");
const showcaseTitle = document.getElementById("showcaseTitle");
const showcaseNote = document.getElementById("showcaseNote");

const infoBtn = document.getElementById("infoBtn");
const infoModal = document.getElementById("infoModal");
const infoStats = document.getElementById("infoStats");
const closeInfoBtn = document.getElementById("closeInfoBtn");
const toast = document.getElementById("toast");

let galleryCardList = [];

// ── Init ────────────────────────────────────────────────────────────────────
async function initApp() {
  setupThemeSwitcher();
  setupTabs();
  setupControls();
  setupCanvasPainting(keyboardCanvas, (keyId, erase) => {
    const color = erase ? "#000000" : primaryColorPicker.value;
    fetch("/api/paint", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ action: "key", cell: keyId, color })
    });
  });
  setupAnimationsStudio();

  await fetchCatalog();
  await fetchState();
  await fetchAnimations();
  initSSE();
  setupUpdater();
  setupProbeModal();
  setupAutostart();
  window.addEventListener("keydown", (e) => {
    if (!e.repeat && window.__TAURI__ && e.keyCode) {
      window.__TAURI__.core.invoke("push_key_press", { vkCode: e.keyCode }).catch(() => {});
    }
  });
  setInterval(tickGalleryThumbnails, 100);
}

function setupThemeSwitcher() {
  const savedTheme = localStorage.getItem("rs_pro_theme") || "legion";
  document.body.dataset.theme = savedTheme;
  document.querySelectorAll(".theme-dot").forEach(dot => {
    dot.classList.toggle("active", dot.dataset.theme === savedTheme);
    dot.addEventListener("click", () => {
      const t = dot.dataset.theme;
      document.body.dataset.theme = t;
      localStorage.setItem("rs_pro_theme", t);
      document.querySelectorAll(".theme-dot").forEach(d => d.classList.toggle("active", d.dataset.theme === t));
    });
  });
}

function setupTabs() {
  tabs.forEach(btn => {
    btn.addEventListener("click", () => {
      tabs.forEach(b => b.classList.remove("active"));
      views.forEach(v => v.classList.remove("active"));
      btn.classList.add("active");
      activeTab = btn.dataset.tab;
      const target = document.getElementById(`view-${activeTab}`);
      if (target) target.classList.add("active");
      if (activeTab === "animations") drawAnimCanvas();
    });
  });

  infoBtn.addEventListener("click", () => {
    renderInfoStats();
    infoModal.style.display = "flex";
  });
  closeInfoBtn.addEventListener("click", () => infoModal.style.display = "none");

  const settingsModal = document.getElementById("settingsModal");
  document.getElementById("settingsBtn").addEventListener("click", () => {
    if (lastState.audio_settings) syncAudioSettingsUI(lastState.audio_settings);
    settingsModal.style.display = "flex";
  });
  document.getElementById("closeSettingsBtn").addEventListener("click", () => settingsModal.style.display = "none");
  const audioHelpToggleBtn = document.getElementById("audioHelpToggleBtn");
  const audioHelpBox = document.getElementById("audioHelpBox");
  if (audioHelpToggleBtn && audioHelpBox) {
    audioHelpToggleBtn.addEventListener("click", () => {
      const open = audioHelpBox.style.display === "block";
      audioHelpBox.style.display = open ? "none" : "block";
      audioHelpToggleBtn.classList.toggle("active", !open);
    });
  }
  document.getElementById("doneAudioSettingsBtn").addEventListener("click", async () => {
    const patch = {};
    document.querySelectorAll(".audio-cfg-slider").forEach(sl => {
      patch[sl.dataset.key] = parseFloat(sl.value);
    });
    try {
      const r = await fetch("/api/audio_settings", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify(patch)
      });
      const st = await r.json();
      if (st) applyState(st);
      showToast("Audio & visualizer settings saved");
    } catch (e) {}
    settingsModal.style.display = "none";
  });

  window.addEventListener("click", (e) => {
    if (e.target === infoModal) infoModal.style.display = "none";
    if (e.target === settingsModal) settingsModal.style.display = "none";
  });

  // Wire audio settings sliders & presets
  document.querySelectorAll(".audio-cfg-slider").forEach(sl => {
    sl.addEventListener("input", () => {
      const key = sl.dataset.key;
      const val = parseFloat(sl.value);
      const lbl = document.getElementById(`val-${key}`);
      if (lbl) lbl.textContent = formatAudioVal(key, val);
      updateAudioPresetHighlight(readAudioCfgFromUI());
      fetch("/api/audio_settings", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ [key]: val })
      });
    });
  });

  document.querySelectorAll("[data-audio-preset]").forEach(btn => {
    btn.addEventListener("click", () => {
      fetch("/api/audio_settings", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ preset: btn.dataset.audioPreset })
      }).then(r => r.json()).then(st => {
        applyState(st);
        showToast(`Audio preset: ${btn.textContent}`);
      });
    });
  });

  document.getElementById("resetAudioSettingsBtn").addEventListener("click", () => {
    fetch("/api/audio_settings", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ reset: true })
    }).then(r => r.json()).then(st => {
      applyState(st);
      showToast("Audio settings reset to defaults");
    });
  });

  const importFileInput = document.getElementById("importAudioFile");
  document.getElementById("importAudioSettingsBtn").addEventListener("click", () => {
    importFileInput.value = "";
    importFileInput.click();
  });

  importFileInput.addEventListener("change", async (e) => {
    const file = e.target.files && e.target.files[0];
    if (!file) return;
    try {
      const text = await file.text();
      let parsed = JSON.parse(text);
      if (parsed && typeof parsed === "object" && parsed.audio_settings && typeof parsed.audio_settings === "object") {
        parsed = parsed.audio_settings;
      }
      if (!parsed || typeof parsed !== "object" || Array.isArray(parsed)) {
        showToast("Invalid audio settings JSON file");
        return;
      }
      const allowedKeys = [
        "min_hz", "max_hz", "bass_max_hz", "bass_floor", "treble_tilt",
        "attack", "release", "agc_decay", "silence_ms",
        "beat_rise", "beat_rearm", "beat_min_gap", "beat_floor"
      ];
      const patch = {};
      for (const k of allowedKeys) {
        if (typeof parsed[k] === "number" && Number.isFinite(parsed[k])) {
          patch[k] = k === "silence_ms" ? Math.max(0, Math.round(parsed[k])) : parsed[k];
        }
      }
      if (Object.keys(patch).length === 0) {
        showToast("No valid audio visualizer settings found in JSON");
        return;
      }
      const r = await fetch("/api/audio_settings", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify(patch)
      });
      const st = await r.json();
      if (st) applyState(st);
      showToast(`Imported audio settings from ${file.name}`);
    } catch (err) {
      showToast("Failed to parse JSON file");
    }
  });

  document.getElementById("exportAudioSettingsBtn").addEventListener("click", async () => {
    const cfg = {};
    if (lastState.audio_settings) Object.assign(cfg, lastState.audio_settings);
    document.querySelectorAll(".audio-cfg-slider").forEach(sl => {
      const k = sl.dataset.key;
      const v = parseFloat(sl.value);
      cfg[k] = k === "silence_ms" ? Math.round(v) : v;
    });
    try {
      const res = await fetch("/api/export_audio_settings", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ json: JSON.stringify(cfg, null, 2) })
      });
      const data = await res.json();
      if (data && data.path) showToast(`Exported to ${data.path}`);
    } catch (e) {
      showToast("Failed to export JSON");
    }
  });

  document.getElementById("saveAudioPresetBtn").addEventListener("click", async () => {
    const inp = document.getElementById("audioPresetNameInput");
    const name = inp.value.trim();
    if (!name) { showToast("Enter a preset name first"); return; }
    // Ensure backend has latest slider values before saving
    const patch = readAudioCfgFromUI();
    await fetch("/api/audio_settings", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify(patch)
    });
    const r = await fetch("/api/audio_preset", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ action: "save", name })
    });
    const st = await r.json();
    if (st) applyState(st);
    inp.value = "";
    showToast(`Saved audio preset '${name}'`);
  });
}

let _pendingUpdateUrl = null;
async function checkForUpdates(silent = false) {
  const txt = document.getElementById("updateStatusText");
  const row = document.getElementById("updateInstallRow");
  const topBtn = document.getElementById("topUpdateBtn");
  const checkBtn = document.getElementById("checkUpdatesBtn");
  if (!silent && txt) txt.textContent = "Checking GitHub Releases...";
  if (checkBtn) checkBtn.disabled = true;
  try {
    const r = await fetch("/api/check_updates");
    const info = await r.json();
    if (info && info.update_available) {
      _pendingUpdateUrl = info.download_url || null;
      if (topBtn) {
        topBtn.textContent = `↑ v${info.latest_version}`;
        topBtn.style.display = "inline-flex";
      }
      if (txt) {
        txt.innerHTML = `<strong>v${info.latest_version} available</strong> (you have v${info.current_version}).`;
      }
      if (row) row.style.display = _pendingUpdateUrl ? "flex" : "none";
      if (!silent) showToast(`Update v${info.latest_version} available!`);
    } else if (info) {
      if (topBtn) topBtn.style.display = "none";
      if (row) row.style.display = "none";
      if (txt) txt.textContent = `You are on the latest version (v${info.current_version}).`;
      if (!silent) showToast("You are up to date!");
    }
  } catch (e) {
    if (!silent && txt) txt.textContent = "Could not check for updates (offline or no release yet).";
  } finally {
    if (checkBtn) checkBtn.disabled = false;
  }
}

function setupUpdater() {
  const topBtn = document.getElementById("topUpdateBtn");
  const checkBtn = document.getElementById("checkUpdatesBtn");
  const installBtn = document.getElementById("installUpdateBtn");
  if (topBtn) {
    topBtn.addEventListener("click", () => {
      renderInfoStats();
      infoModal.style.display = "flex";
    });
  }
  if (checkBtn) checkBtn.addEventListener("click", () => checkForUpdates(false));
  if (installBtn) {
    installBtn.addEventListener("click", async () => {
      if (!_pendingUpdateUrl) return;
      installBtn.disabled = true;
      installBtn.textContent = "Downloading installer...";
      try {
        await fetch("/api/install_update", {
          method: "POST",
          headers: { "Content-Type": "application/json" },
          body: JSON.stringify({ download_url: _pendingUpdateUrl })
        });
      } catch (e) {
        installBtn.disabled = false;
        installBtn.textContent = "Download & Install Update";
        showToast("Failed to download update");
      }
    });
  }
  setTimeout(() => checkForUpdates(true), 3000);
}

function setupAutostart() {
  const el = document.getElementById("autostartToggle");
  if (!el) return;
  fetch("/api/autostart").then(r => r.json()).then(d => {
    if (d && typeof d.enabled === "boolean") el.checked = d.enabled;
  }).catch(() => {});
  el.addEventListener("change", () => {
    fetch("/api/autostart", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ enabled: el.checked })
    }).then(r => r.json()).then(d => {
      showToast(d.enabled ? "Will start with Windows (in tray)" : "Removed from Windows startup");
    }).catch(() => showToast("Failed to update startup setting"));
  });
}

function setupProbeModal() {
  const probeModal = document.getElementById("probeModal");
  const openBtn = document.getElementById("openProbeBtn");
  const closeBtn = document.getElementById("closeProbeBtn");
  const rescanBtn = document.getElementById("rescanProbeBtn");
  const flashBtn = document.getElementById("flashProbeBtn");
  const copyBtn = document.getElementById("copyProbeBtn");
  const submitBtn = document.getElementById("submitGithubProbeBtn");
  const listEl = document.getElementById("probeDevicesList");
  const rawEl = document.getElementById("probeRawOutput");

  let lastProbeRaw = "";

  const runScan = async () => {
    if (rawEl) rawEl.textContent = "Scanning USB HID keyboards...";
    try {
      const r = await fetch("/api/probe_keyboards");
      const rep = await r.json();
      lastProbeRaw = rep.raw_summary || "No output";
      if (rawEl) rawEl.textContent = lastProbeRaw;
      if (listEl) {
        listEl.innerHTML = "";
        if (!rep.keyboards || rep.keyboards.length === 0) {
          listEl.innerHTML = `<div class="probe-dev-card"><span>No USB HID keyboards detected.</span></div>`;
        } else {
          rep.keyboards.forEach(kb => {
            const card = document.createElement("div");
            card.className = "probe-dev-card";
            card.innerHTML = `
              <div>
                <div style="font-weight: 700; color: var(--text-primary);">${kb.manufacturer} ${kb.product}</div>
                <div style="font-size: 12px; color: var(--text-muted);">${kb.vid}:${kb.pid} · ${kb.lamp_count ? kb.lamp_count + " lamps" : "No LampArray"}</div>
              </div>
              <span class="probe-mode-badge ${kb.supported_now ? "" : "warn"}">${kb.lighting_mode}</span>
            `;
            listEl.appendChild(card);
          });
        }
      }
    } catch (e) {
      if (rawEl) rawEl.textContent = "Probe failed: " + e;
    }
  };

  const openProbe = () => {
    if (infoModal) infoModal.style.display = "none";
    if (probeModal) probeModal.style.display = "flex";
    runScan();
  };

  if (hwBadge) hwBadge.addEventListener("click", openProbe);
  if (openBtn) openBtn.addEventListener("click", openProbe);
  if (closeBtn) closeBtn.addEventListener("click", () => { probeModal.style.display = "none"; });
  if (rescanBtn) rescanBtn.addEventListener("click", runScan);
  window.addEventListener("click", (e) => { if (e.target === probeModal) probeModal.style.display = "none"; });

  if (flashBtn) {
    flashBtn.addEventListener("click", async () => {
      try {
        const r = await fetch("/api/probe_flash", { method: "POST" });
        const msg = await r.json();
        showToast(typeof msg === "string" ? msg : "Flash test finished");
      } catch (e) {
        showToast("Flash test failed: " + e);
      }
    });
  }

  const buildReportText = () => {
    const model = (document.getElementById("reqBrandModel")?.value || "").trim() || "Unknown Keyboard";
    const layout = document.getElementById("reqLayout")?.value || "Unknown";
    const ltype = document.getElementById("reqLightingType")?.value || "Unknown";
    const notes = (document.getElementById("reqNotes")?.value || "").trim() || "N/A";
    return `### Keyboard Support Request\n- **Brand & Model:** ${model}\n- **Layout:** ${layout}\n- **Lighting Type:** ${ltype}\n- **Notes:** ${notes}\n\n### HID Probe Output\n\`\`\`\n${lastProbeRaw}\n\`\`\``;
  };

  if (copyBtn) {
    copyBtn.addEventListener("click", async () => {
      try {
        await navigator.clipboard.writeText(buildReportText());
        showToast("Probe report copied to clipboard!");
      } catch (e) {}
    });
  }

  if (submitBtn) {
    submitBtn.addEventListener("click", async () => {
      const model = (document.getElementById("reqBrandModel")?.value || "").trim() || "New Keyboard";
      const body = buildReportText();
      try { await navigator.clipboard.writeText(body); } catch (e) {}
      const url = `https://github.com/Austin-Zacharias/keyboard-studio/issues/new?title=${encodeURIComponent("[Keyboard Support] " + model)}&body=${encodeURIComponent(body)}`;
      window.open(url, "_blank");
      showToast("Opened GitHub Issue form (report also copied!)");
    });
  }
}

function formatAudioVal(key, v) {
  if (key === "agc_decay") return Number(v).toFixed(3);
  if (key === "bass_max_hz" || key === "max_hz" || key === "silence_ms") return String(Math.round(v));
  return Number(v).toFixed(2);
}

const AUDIO_PRESETS = {
  default: { max_hz: 20000, bass_max_hz: 135, bass_floor: 0.32, treble_tilt: 0.50, attack: 0.82, release: 0.54, agc_decay: 0.999, silence_ms: 1000, beat_rise: 0.09, beat_rearm: 0.06, beat_min_gap: 0.16, beat_floor: 0.05 },
};

function readAudioCfgFromUI() {
  const cfg = {};
  document.querySelectorAll(".audio-cfg-slider").forEach(sl => {
    const k = sl.dataset.key;
    const v = parseFloat(sl.value);
    cfg[k] = k === "silence_ms" ? Math.round(v) : v;
  });
  return cfg;
}

function renderCustomAudioPresets(presetsMap) {
  const container = document.getElementById("customAudioPresets");
  if (!container) return;
  container.innerHTML = "";
  Object.keys(presetsMap || {}).sort().forEach(name => {
    const wrap = document.createElement("span");
    wrap.className = "preset-chip-wrap";
    const btn = document.createElement("button");
    btn.className = "pill-btn";
    btn.dataset.customAudioPreset = name;
    btn.textContent = name;
    btn.addEventListener("click", async () => {
      const r = await fetch("/api/audio_preset", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ action: "load", name })
      });
      const st = await r.json();
      if (st) applyState(st);
      showToast(`Loaded preset '${name}'`);
    });
    const del = document.createElement("button");
    del.className = "preset-del-btn";
    del.title = `Delete preset '${name}'`;
    del.textContent = "×";
    del.addEventListener("click", async () => {
      const r = await fetch("/api/audio_preset", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ action: "delete", name })
      });
      const st = await r.json();
      if (st) applyState(st);
      showToast(`Deleted preset '${name}'`);
    });
    wrap.appendChild(btn);
    wrap.appendChild(del);
    container.appendChild(wrap);
  });
}

function updateAudioPresetHighlight(cfg) {
  const matchesCfg = (p) => Object.keys(AUDIO_PRESETS.default).every(
    k => cfg[k] !== undefined && p[k] !== undefined && Math.abs(Number(cfg[k]) - Number(p[k])) < 0.002
  );
  const isDefault = matchesCfg(AUDIO_PRESETS.default);
  let matchedCustom = null;
  if (!isDefault && lastState.audio_presets) {
    for (const [name, p] of Object.entries(lastState.audio_presets)) {
      if (matchesCfg(p)) { matchedCustom = name; break; }
    }
  }
  document.querySelectorAll("[data-audio-preset]").forEach(btn => {
    btn.classList.toggle("active", isDefault && btn.dataset.audioPreset === "default");
  });
  document.querySelectorAll("[data-custom-audio-preset]").forEach(btn => {
    btn.classList.toggle("active", !isDefault && btn.dataset.customAudioPreset === matchedCustom);
  });
  const customChip = document.getElementById("customPresetChip");
  if (customChip) customChip.classList.toggle("active", !isDefault && matchedCustom === null);
}

function syncAudioSettingsUI(cfg) {
  document.querySelectorAll(".audio-cfg-slider").forEach(sl => {
    const k = sl.dataset.key;
    if (cfg[k] !== undefined) {
      sl.value = cfg[k];
      const lbl = document.getElementById(`val-${k}`);
      if (lbl) lbl.textContent = formatAudioVal(k, cfg[k]);
    }
  });
  updateAudioPresetHighlight(cfg);
}

function renderInfoStats() {
  const s = lastState;
  infoStats.innerHTML = `
    <div><strong>Keyboard:</strong> ${s.device_name || "Lenovo Legion K510 Mini Pro"} (${s.device_lamp_count || 84} lamps)</div>
    <div><strong>Connection:</strong> ${s.hardware_connected ? "USB HID LampArray Connected" : "Preview Only / Disconnected"}</div>
    <div><strong>Framerate:</strong> ${s.render_fps || 60} fps rendered · ${s.send_fps || 0} fps USB sent</div>
    <div><strong>Audio Source:</strong> ${s.audio_device || "WASAPI Loopback"}</div>
  `;
}

// ── API Fetching & State Sync ───────────────────────────────────────────────
async function fetchCatalog() {
  try {
    const res = await fetch("/api/catalog");
    const data = await res.json();
    catalog = data.catalog || [];
    categories = data.categories || [];
    overlays = data.overlays || [];
    updateCatalogSubtitle();
    renderOverlaySelect();
    renderModeQuickSelect();
    renderGalleryChips(categories);
    renderGalleryGrid();
  } catch (err) {
    console.error("Failed to load catalog:", err);
  }
}

async function fetchState() {
  try {
    const res = await fetch("/api/state");
    const state = await res.json();
    applyState(state);
  } catch (err) {
    console.error("Failed to load state:", err);
  }
}

function applyState(state) {
  lastState = state;
  const nowZone = isZoneDevice();
  if (nowZone !== wasZoneDevice) {
    wasZoneDevice = nowZone;
    if (catalog.length > 0) {
      const visIds = new Set(getVisibleCatalog().map(e => e.id));
      if (activeFilter !== "All" && activeFilter !== "Favourites" && !getVisibleCatalog().some(e => e.category === activeFilter || (activeFilter === "Music" && e.uses_audio))) {
        activeFilter = "All";
      }
      updateCatalogSubtitle();
      renderModeQuickSelect();
      renderGalleryChips(categories);
      renderGalleryGrid();
      if (nowZone && state.active_id && !visIds.has(state.active_id) && visIds.size > 0) {
        // Keep current effect if user explicitly chose it; only UI lists are filtered
      }
    }
  }
  if (Array.isArray(state.favourites)) {
    const changed = JSON.stringify(favourites) !== JSON.stringify(state.favourites);
    favourites = state.favourites;
    if (changed) renderGalleryChips(categories);
  }

  if (state.active_id) {
    const effectChanged = state.active_id !== activeEffectId;
    activeEffectId = state.active_id;
    activeEffectName.textContent = state.active_name || state.active_id;
    activeCategoryPill.textContent = state.active_category || "Basic";
    if (modeQuickSelect) modeQuickSelect.value = activeEffectId;
    updateActiveStar();
    galleryCardList.forEach(item => {
      const isPlaying = item.effect.id === activeEffectId;
      item.card.classList.toggle("playing", isPlaying);
      if (isPlaying && effectChanged && state.showcase_active && activeTab === "gallery") {
        item.card.scrollIntoView({ behavior: "smooth", block: "nearest" });
      }
    });
  }

  if (state.color) {
    primaryColorPicker.value = state.color;
    if (primaryColorTrigger && !state.auto_color) {
      primaryColorTrigger.style.background = state.color;
    }
  }
  if (state.color2) {
    secondaryColorPicker.value = state.color2;
    if (secondaryColorTrigger) secondaryColorTrigger.style.background = state.color2;
  }
  if (state.speed !== undefined) {
    speedSlider.value = state.speed;
    speedVal.textContent = `${parseFloat(state.speed).toFixed(1)}x`;
  }
  if (state.brightness !== undefined) {
    brightnessSlider.value = Math.round(state.brightness * 100);
    brightnessVal.textContent = `${Math.round(state.brightness * 100)}%`;
  }
  if (state.auto_color !== undefined) {
    if (primaryColorTrigger) {
      primaryColorTrigger.classList.toggle("rainbow", !!state.auto_color);
      if (!state.auto_color) primaryColorTrigger.style.background = primaryColorPicker.value;
    }
    if (allColorRainbowBtn) allColorRainbowBtn.classList.toggle("active", !!state.auto_color);
  }
  if (state.hardware_enabled !== undefined) hardwareToggle.checked = state.hardware_enabled;
  if (state.demo_fallback !== undefined) demoAudioToggle.checked = state.demo_fallback;
  if (state.audio_presets) renderCustomAudioPresets(state.audio_presets);
  if (state.audio_settings) syncAudioSettingsUI(state.audio_settings);
  if (state.overlay_id) overlaySelect.value = state.overlay_id;

  if (state.is_k510 === false && Array.isArray(state.lamp_positions) && state.lamp_positions.length > 0) {
    buildDynamicLampLayout(state.lamp_positions);
  } else {
    dynamicLampLayout = null;
  }

  const brandSubtitle = document.getElementById("brandSubtitle");
  if (brandSubtitle) {
    if (state.hardware_connected) {
      const count = state.device_lamp_count || 0;
      if (count > 0 && count <= 8) {
        brandSubtitle.textContent = `${count}-Zone Lighting`;
      } else if (count > 8) {
        brandSubtitle.textContent = `${count}-Key Per-Key Lighting`;
      } else {
        brandSubtitle.textContent = "Universal RGB Lighting";
      }
    } else if ((state.device_name || "").includes("Run as Admin")) {
      brandSubtitle.textContent = "4-Zone Lighting · Run as Admin";
    } else {
      brandSubtitle.textContent = "Universal RGB Lighting Engine";
    }
  }

  if (state.hardware_connected && state.hardware_enabled) {
    const shortName = (state.device_name || "K510").includes("K510") ? "K510" : (state.device_name || "USB RGB").split(" ").slice(0, 2).join(" ");
    hwBadge.textContent = `${shortName} Active`;
    hwBadge.classList.remove("offline");
    if (deviceAlert) deviceAlert.style.display = "none";
  } else if (state.hardware_connected) {
    hwBadge.textContent = "Preview Only";
    hwBadge.classList.add("offline");
    if (deviceAlert) deviceAlert.style.display = "none";
  } else {
    hwBadge.textContent = (state.device_name || "").includes("Run as Admin")
      ? "Run as Admin (Acer)"
      : "No USB Keyboard";
    hwBadge.classList.add("offline");
    if (deviceAlert) deviceAlert.style.display = "block";
  }

  if (Array.isArray(state.profiles)) {
    const prev = profileSelect.value;
    profileSelect.innerHTML = `<option value="">Saved profiles...</option>`;
    state.profiles.forEach(name => {
      const opt = document.createElement("option");
      opt.value = name;
      opt.textContent = name;
      profileSelect.appendChild(opt);
    });
    if (state.profiles.includes(prev)) profileSelect.value = prev;
  }

  if (state.showcase_active) {
    showcaseBanner.classList.add("active");
    playAllBtn.disabled = true;
    showcaseTitle.textContent = state.active_name || "";
    showcaseNote.textContent = `Showcase: ${state.showcase_idx} of ${state.showcase_total} · ${state.active_category || ""}`;
  } else {
    showcaseBanner.classList.remove("active");
    playAllBtn.disabled = false;
  }

  if (infoModal.style.display === "flex") renderInfoStats();
}

// ── Controls Setup ──────────────────────────────────────────────────────────
function setupControls() {
  const sendSettings = (patch) => {
    return fetch("/api/settings", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify(patch)
    }).then(r => r.json()).then(st => {
      if (st) applyState(st);
    }).catch(() => {});
  };

  let activeColorTarget = "primary";
  const POPOVER_PALETTE = [
    "#ffd1d1", "#fff2c2", "#c8f7c5", "#c4f7ff", "#c8e4ff", "#dcd4ff", "#ffc8fb",
    "#ff7b7b", "#fff066", "#7dff7a", "#66f3ff", "#6ec1ff", "#9b8cff", "#ff66f5",
    "#ff0000", "#ffff00", "#00ff00", "#00ffff", "#008cff", "#001eff", "#ff00ff",
    "#990000", "#999900", "#009900", "#009988", "#005599", "#000c88", "#880088",
    "#4d0000", "#4d4d00", "#004d00", "#004d46", "#002a4d", "#000644", "#440044"
  ];

  const renderPopoverGrid = () => {
    if (!colorGridPalette) return;
    colorGridPalette.innerHTML = "";
    const curHex = (activeColorTarget === "primary" ? primaryColorPicker.value : secondaryColorPicker.value).toLowerCase();
    const isRainbow = activeColorTarget === "primary" && lastState.auto_color;
    POPOVER_PALETTE.forEach(hex => {
      const sw = document.createElement("button");
      sw.type = "button";
      sw.className = `pop-swatch ${!isRainbow && curHex === hex ? "active" : ""}`;
      sw.style.background = hex;
      sw.title = hex;
      sw.addEventListener("click", () => {
        if (activeColorTarget === "primary") {
          primaryColorPicker.value = hex;
          primaryColorTrigger.classList.remove("rainbow");
          primaryColorTrigger.style.background = hex;
          sendSettings({ color: hex, auto_color: false });
        } else {
          secondaryColorPicker.value = hex;
          secondaryColorTrigger.style.background = hex;
          sendSettings({ color2: hex });
        }
        renderPopoverGrid();
      });
      colorGridPalette.appendChild(sw);
    });
  };

  const openColorPopover = (target) => {
    activeColorTarget = target;
    colorPopoverTitle.textContent = target === "primary" ? "Color" : "Secondary Color";
    allColorRainbowBtn.style.display = target === "primary" ? "inline-block" : "none";
    renderPopoverGrid();
    colorPopover.style.display = "flex";
  };

  if (primaryColorTrigger) {
    primaryColorTrigger.addEventListener("click", (e) => {
      e.stopPropagation();
      if (colorPopover.style.display === "flex" && activeColorTarget === "primary") {
        colorPopover.style.display = "none";
      } else {
        openColorPopover("primary");
      }
    });
  }
  if (secondaryColorTrigger) {
    secondaryColorTrigger.addEventListener("click", (e) => {
      e.stopPropagation();
      if (colorPopover.style.display === "flex" && activeColorTarget === "secondary") {
        colorPopover.style.display = "none";
      } else {
        openColorPopover("secondary");
      }
    });
  }
  if (closeColorPopoverBtn) {
    closeColorPopoverBtn.addEventListener("click", () => { colorPopover.style.display = "none"; });
  }
  if (allColorRainbowBtn) {
    allColorRainbowBtn.addEventListener("click", () => {
      const next = !lastState.auto_color;
      lastState.auto_color = next;
      sendSettings({ auto_color: next });
      primaryColorTrigger.classList.toggle("rainbow", next);
      if (!next) primaryColorTrigger.style.background = primaryColorPicker.value;
      allColorRainbowBtn.classList.toggle("active", next);
      renderPopoverGrid();
      showToast(next ? "All-Colour Rainbow enabled" : "Solid / Custom Colour mode");
    });
  }
  const triggerNativePicker = () => {
    if (activeColorTarget === "primary") primaryColorPicker.click();
    else secondaryColorPicker.click();
  };
  if (customHexPlusBtn) customHexPlusBtn.addEventListener("click", triggerNativePicker);
  if (customHexEditBtn) customHexEditBtn.addEventListener("click", triggerNativePicker);

  document.addEventListener("click", (e) => {
    if (colorPopover && colorPopover.style.display === "flex" && !colorPopover.contains(e.target) && e.target !== primaryColorTrigger && e.target !== secondaryColorTrigger) {
      colorPopover.style.display = "none";
    }
  });

  primaryColorPicker.addEventListener("input", () => {
    primaryColorTrigger.classList.remove("rainbow");
    primaryColorTrigger.style.background = primaryColorPicker.value;
    sendSettings({ color: primaryColorPicker.value, auto_color: false });
  });
  secondaryColorPicker.addEventListener("input", () => {
    secondaryColorTrigger.style.background = secondaryColorPicker.value;
    sendSettings({ color2: secondaryColorPicker.value });
  });

  if (modeQuickSelect) {
    modeQuickSelect.addEventListener("change", () => {
      if (modeQuickSelect.value) selectEffect(modeQuickSelect.value);
    });
  }

  document.getElementById("fillKeysBtn").addEventListener("click", () => {
    fetch("/api/paint", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ action: "fill", color: primaryColorPicker.value })
    }).then(r => r.json()).then(applyState);
  });

  document.getElementById("clearKeysBtn").addEventListener("click", () => {
    fetch("/api/paint", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ action: "clear" })
    }).then(r => r.json()).then(applyState);
  });

  speedSlider.addEventListener("input", () => {
    const spd = parseFloat(speedSlider.value);
    speedVal.textContent = `${spd.toFixed(1)}x`;
    sendSettings({ speed: spd });
  });

  brightnessSlider.addEventListener("input", () => {
    const b = parseInt(brightnessSlider.value);
    brightnessVal.textContent = `${b}%`;
    sendSettings({ brightness: b / 100.0 });
  });

  demoAudioToggle.addEventListener("change", () => sendSettings({ demo_fallback: demoAudioToggle.checked }));

  overlaySelect.addEventListener("change", () => {
    fetch("/api/overlay", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ id: overlaySelect.value })
    });
  });

  hardwareToggle.addEventListener("change", () => {
    fetch("/api/hardware", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ enabled: hardwareToggle.checked })
    }).then(r => r.json()).then(applyState);
    showToast(hardwareToggle.checked ? "USB Direct Control Enabled" : "Preview Mode Only");
  });

  document.getElementById("saveProfileBtn").addEventListener("click", () => {
    const name = profileNameInput.value.trim();
    if (!name) { showToast("Enter a profile name first."); return; }
    fetch("/api/profile", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ action: "save", name })
    }).then(r => r.json()).then(st => {
      applyState(st);
      profileSelect.value = name;
      showToast(`Saved profile '${name}'`);
    });
  });

  document.getElementById("loadProfileBtn").addEventListener("click", () => {
    const name = profileSelect.value;
    if (!name) return;
    fetch("/api/profile", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ action: "load", name })
    }).then(r => r.json()).then(st => {
      applyState(st);
      profileNameInput.value = name;
      showToast(`Loaded profile '${name}'`);
    });
  });

  document.getElementById("deleteProfileBtn").addEventListener("click", () => {
    const name = profileSelect.value;
    if (!name) return;
    fetch("/api/profile", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ action: "delete", name })
    }).then(r => r.json()).then(st => {
      applyState(st);
      showToast(`Deleted profile '${name}'`);
    });
  });

  activeStarBtn.addEventListener("click", () => toggleFavourite(activeEffectId));

  playAllBtn.addEventListener("click", () => {
    const ids = galleryCardList.map(c => c.effect.id);
    if (!ids.length) return;
    fetch("/api/showcase", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({
        action: "start",
        ids,
        interval: parseFloat(showcaseIntervalSelect.value),
      })
    }).then(r => r.json()).then(applyState);
  });

  document.getElementById("showcasePrevBtn").addEventListener("click", () => {
    fetch("/api/showcase", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ action: "prev" })
    }).then(r => r.json()).then(applyState);
  });

  document.getElementById("showcaseNextBtn").addEventListener("click", () => {
    fetch("/api/showcase", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ action: "next" })
    }).then(r => r.json()).then(applyState);
  });

  document.getElementById("showcaseKeepBtn").addEventListener("click", () => {
    fetch("/api/showcase", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ action: "stop", keep: true })
    }).then(r => r.json()).then(applyState);
    showToast("Showcase stopped — keeping current effect");
  });

  document.getElementById("showcaseStopBtn").addEventListener("click", () => {
    fetch("/api/showcase", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ action: "stop", keep: false })
    }).then(r => r.json()).then(applyState);
    showToast("Showcase stopped");
  });

  if (prevEffectBtn) {
    prevEffectBtn.addEventListener("click", () => {
      const vis = getVisibleCatalog();
      const idx = vis.findIndex(e => e.id === activeEffectId);
      if (vis.length > 0) {
        const prev = vis[(idx - 1 + vis.length) % vis.length];
        selectEffect(prev.id);
      }
    });
  }
  if (nextEffectBtn) {
    nextEffectBtn.addEventListener("click", () => {
      const vis = getVisibleCatalog();
      const idx = vis.findIndex(e => e.id === activeEffectId);
      if (vis.length > 0) {
        const next = vis[(idx + 1) % vis.length];
        selectEffect(next.id);
      }
    });
  }
  if (browseEffectsBtn) {
    browseEffectsBtn.addEventListener("click", () => {
      const galleryBtn = document.querySelector('.tab-btn[data-tab="gallery"]');
      if (galleryBtn) galleryBtn.click();
    });
  }

  speedVal.addEventListener("click", () => {
    const inp = prompt("Enter Effect Speed (0.1 – 4.0):", parseFloat(speedSlider.value).toFixed(1));
    if (inp === null) return;
    const v = Math.min(4.0, Math.max(0.1, parseFloat(inp) || 1.0));
    speedSlider.value = v;
    speedVal.textContent = `${v.toFixed(1)}x`;
    sendSettings({ speed: v });
  });

  brightnessVal.addEventListener("click", () => {
    const inp = prompt("Enter Hardware Brightness % (0 – 100):", brightnessSlider.value);
    if (inp === null) return;
    const v = Math.round(Math.min(100, Math.max(0, parseFloat(inp) || 100)));
    brightnessSlider.value = v;
    brightnessVal.textContent = `${v}%`;
    sendSettings({ brightness: v / 100.0 });
  });

  gallerySearch.addEventListener("input", () => renderGalleryGrid());
}

function toggleFavourite(effectId) {
  fetch("/api/favourite", {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify({ id: effectId })
  }).then(r => r.json()).then(res => {
    if (res.state) applyState(res.state);
    if (activeFilter === "Favourites") renderGalleryGrid();
    galleryCardList.forEach(c => {
      const star = c.card.querySelector(".star-icon");
      if (star) star.classList.toggle("faved", favourites.includes(c.effect.id));
    });
  });
}

function updateActiveStar() {
  activeStarBtn.classList.toggle("faved", favourites.includes(activeEffectId));
}

function renderOverlaySelect() {
  overlaySelect.innerHTML = `<option value="none">None (Disabled)</option>`;
  overlays.forEach(ov => {
    const opt = document.createElement("option");
    opt.value = ov.id;
    opt.textContent = ov.name;
    overlaySelect.appendChild(opt);
  });
}

function renderModeQuickSelect() {
  if (!modeQuickSelect) return;
  modeQuickSelect.innerHTML = "";
  const byCat = {};
  getVisibleCatalog().forEach(e => {
    byCat[e.category] = byCat[e.category] || [];
    byCat[e.category].push(e);
  });
  Object.keys(byCat).forEach(cat => {
    const grp = document.createElement("optgroup");
    grp.label = cat;
    byCat[cat].forEach(e => {
      const opt = document.createElement("option");
      opt.value = e.id;
      opt.textContent = e.name;
      grp.appendChild(opt);
    });
    modeQuickSelect.appendChild(grp);
  });
  if (activeEffectId) modeQuickSelect.value = activeEffectId;
}

function selectEffect(id) {
  fetch("/api/effect", {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify({ id, stop_showcase: true })
  }).then(res => res.json()).then(state => {
    applyState(state);
    showToast(`Playing: ${state.active_name || id}`);
  });
}

// ── Gallery View & Live Previews ────────────────────────────────────────────
function renderGalleryChips(cats) {
  galleryChips.innerHTML = "";
  const vis = getVisibleCatalog();
  const visIds = new Set(vis.map(e => e.id));
  const favCount = favourites.filter(id => visIds.has(id)).length;
  const makeChip = (key, label) => {
    const chip = document.createElement("button");
    chip.className = `chip-btn ${activeFilter === key ? "active" : ""}`;
    chip.textContent = label;
    chip.addEventListener("click", () => {
      activeFilter = key;
      document.querySelectorAll(".chip-btn").forEach(c => c.classList.remove("active"));
      chip.classList.add("active");
      renderGalleryGrid();
    });
    galleryChips.appendChild(chip);
  };

  makeChip("All", `All (${vis.length})`);
  makeChip("Favourites", `★ Favourites (${favCount})`);
  cats.forEach(c => {
    const cnt = c.name === "Music"
      ? vis.filter(e => e.category === "Music" || e.uses_audio).length
      : vis.filter(e => e.category === c.name).length;
    if (cnt > 0) makeChip(c.name, `${c.name} (${cnt})`);
  });
}

function renderGalleryGrid() {
  galleryCardsGrid.innerHTML = "";
  galleryCardList = [];
  const query = gallerySearch.value.trim().toLowerCase();

  let list = getVisibleCatalog();
  if (activeFilter === "Favourites") list = list.filter(e => favourites.includes(e.id));
  else if (activeFilter === "Music") list = list.filter(e => e.category === "Music" || e.uses_audio);
  else if (activeFilter !== "All") list = list.filter(e => e.category === activeFilter);
  if (query) list = list.filter(e => e.name.toLowerCase().includes(query) || e.category.toLowerCase().includes(query));

  if (galleryEmptyState) {
    galleryEmptyState.style.display = list.length === 0 ? "block" : "none";
  }

  list.forEach(eff => {
    const card = document.createElement("div");
    card.className = `gallery-card ${eff.id === activeEffectId ? "playing" : ""}`;

    const badge = document.createElement("span");
    badge.className = "playing-badge";
    badge.textContent = "Playing";
    card.appendChild(badge);

    const thumbBox = document.createElement("div");
    thumbBox.className = "thumb-canvas-box";
    const thumbCanvas = document.createElement("canvas");
    thumbCanvas.width = 232;
    thumbCanvas.height = 84;
    thumbBox.appendChild(thumbCanvas);
    card.appendChild(thumbBox);

    const sub = eff.uses_audio ? "♪ Music reactive" : (eff.uses_keys ? "⌨ Typing reactive" : eff.category);
    const info = document.createElement("div");
    info.className = "card-info";
    info.innerHTML = `
      <div style="overflow: hidden; flex: 1;">
        <div class="card-title-row">
          <span class="star-icon ${favourites.includes(eff.id) ? "faved" : ""}" title="Toggle Favourite">★</span>
          <div class="card-name">${eff.name}</div>
        </div>
        <div class="card-sub">${sub}</div>
      </div>
      <span class="card-apply-hint">Apply →</span>
    `;
    card.appendChild(info);

    card.addEventListener("click", (e) => {
      if (e.target.classList.contains("star-icon")) {
        toggleFavourite(eff.id);
        return;
      }
      selectEffect(eff.id);
    });

    galleryCardsGrid.appendChild(card);
    galleryCardList.push({ effect: eff, canvas: thumbCanvas, card });
    drawThumbnailFrame(thumbCanvas, null);
  });

  tickGalleryThumbnails();
}

let _thumbBusy = false;
async function tickGalleryThumbnails() {
  if (document.hidden || activeTab !== "gallery" || _thumbBusy || galleryCardList.length === 0) return;

  const vh = window.innerHeight;
  const visible = galleryCardList.filter(item => {
    const rect = item.card.getBoundingClientRect();
    return rect.bottom >= -60 && rect.top <= vh + 60;
  });
  if (visible.length === 0) return;

  _thumbBusy = true;
  try {
    const ids = visible.slice(0, 32).map(v => v.effect.id);
    const res = await fetch("/api/gallery_thumbs", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ ids })
    });
    const data = await res.json();
    const frames = data.frames || {};
    visible.forEach(item => {
      if (frames[item.effect.id]) drawThumbnailFrame(item.canvas, frames[item.effect.id]);
    });
  } catch (e) {
  } finally {
    _thumbBusy = false;
  }
}

// ── Precision Unit-Aligned Key Geometry Helper ──────────────────────────────
function getKeyRect(k, canvasW, canvasH, padX, padY, gap) {
  const deckW = canvasW - padX * 2;
  const deckH = canvasH - padY * 2;
  const unitW = deckW / 16.0;
  const rowH = deckH / 6.0;
  const x = padX + k.u0 * unitW + gap * 0.5;
  const y = padY + k.row * rowH + gap * 0.5;
  const w = k.w * unitW - gap;
  const h = rowH - gap;
  return { x, y, w, h, cx: x + w * 0.5, cy: y + h * 0.5 };
}

function drawThumbnailFrame(canvas, rgbArray) {
  const ctx = canvas.getContext("2d");
  ctx.fillStyle = "#06080b";
  ctx.fillRect(0, 0, canvas.width, canvas.height);

  K510_KEYS.forEach((k) => {
    const rct = getKeyRect(k, canvas.width, canvas.height, 8, 8, 2);
    let r = 24, g = 28, b = 38;
    if (rgbArray) {
      const idx = ID_TO_ARRAY_IDX[k.id];
      if (idx !== undefined && rgbArray[idx]) [r, g, b] = rgbArray[idx];
    }
    ctx.fillStyle = `rgb(${Math.max(20, r)}, ${Math.max(24, g)}, ${Math.max(32, b)})`;
    ctx.beginPath();
    ctx.roundRect(rct.x, rct.y, rct.w, rct.h, 2);
    ctx.fill();
  });
}

// ── Keyboard Canvas Hit-Testing & Painting ──────────────────────────────────
function setupCanvasPainting(canvas, onPaintKey) {
  let painting = false;
  let eraseMode = false;
  let lastPainted = -1;

  const hitTestKey = (ev) => {
    const rect = canvas.getBoundingClientRect();
    const px = (ev.clientX - rect.left) * (canvas.width / rect.width);
    const py = (ev.clientY - rect.top) * (canvas.height / rect.height);

    for (const k of K510_KEYS) {
      const rct = getKeyRect(k, canvas.width, canvas.height, 36, 30, 5);
      if (px >= rct.x && px <= rct.x + rct.w && py >= rct.y && py <= rct.y + rct.h) {
        return k.id;
      }
    }
    return -1;
  };

  canvas.addEventListener("contextmenu", e => e.preventDefault());
  canvas.addEventListener("mousedown", e => {
    painting = true;
    eraseMode = (e.button === 2);
    lastPainted = -1;
    const kid = hitTestKey(e);
    if (kid >= 0) {
      lastPainted = kid;
      onPaintKey(kid, eraseMode);
    }
  });
  window.addEventListener("mousemove", e => {
    if (!painting) return;
    const kid = hitTestKey(e);
    if (kid >= 0 && kid !== lastPainted) {
      lastPainted = kid;
      onPaintKey(kid, eraseMode);
    }
  });
  window.addEventListener("mouseup", () => { painting = false; lastPainted = -1; });
}

// ── Animations Studio ───────────────────────────────────────────────────────
async function fetchAnimations() {
  try {
    const res = await fetch("/api/animations");
    const data = await res.json();
    savedAnimations = data.animations || {};
    renderAnimSelect();
    const first = Object.keys(savedAnimations)[0];
    if (first) loadAnimationIntoEditor(first);
  } catch (e) {}
}

function renderAnimSelect() {
  const sel = document.getElementById("animSelect");
  sel.innerHTML = "";
  Object.keys(savedAnimations).forEach(name => {
    const opt = document.createElement("option");
    opt.value = name;
    opt.textContent = name;
    sel.appendChild(opt);
  });
}

function loadAnimationIntoEditor(name) {
  const anim = savedAnimations[name];
  if (!anim) return;
  document.getElementById("animSelect").value = name;
  document.getElementById("animNameInput").value = name;
  animFrames = JSON.parse(JSON.stringify(anim.frames || [{ cells: {}, hold: 0.25, fade: 0.15 }]));
  if (animFrames.length === 0) animFrames = [{ cells: {}, hold: 0.25, fade: 0.15 }];
  animMusicReaction = anim.music_reaction || "none";
  document.getElementById("animMusicSelect").value = animMusicReaction;
  animSelectedIdx = 0;
  syncFrameInputs();
  renderAnimTimeline();
  drawAnimCanvas();
}

function syncFrameInputs() {
  const f = animFrames[animSelectedIdx] || animFrames[0];
  document.getElementById("frameHoldInput").value = f.hold ?? 0.25;
  document.getElementById("frameFadeInput").value = f.fade ?? 0.15;
}

function setupAnimationsStudio() {
  const brushPicker = document.getElementById("animBrushPicker");

  document.querySelectorAll("#animSwatches .swatch-btn").forEach(btn => {
    btn.addEventListener("click", () => { brushPicker.value = btn.dataset.color; });
  });

  setupCanvasPainting(animCanvas, (keyId, erase) => {
    const frame = animFrames[animSelectedIdx];
    if (!frame) return;
    if (erase) delete frame.cells[String(keyId)];
    else frame.cells[String(keyId)] = brushPicker.value;
    drawAnimCanvas();
    renderAnimTimeline();
  });

  document.getElementById("animSelect").addEventListener("change", (e) => loadAnimationIntoEditor(e.target.value));

  document.getElementById("newAnimBtn").addEventListener("click", () => {
    document.getElementById("animNameInput").value = "My Animation";
    animFrames = [{ cells: {}, hold: 0.25, fade: 0.15 }];
    animSelectedIdx = 0;
    animMusicReaction = "none";
    document.getElementById("animMusicSelect").value = "none";
    syncFrameInputs();
    renderAnimTimeline();
    drawAnimCanvas();
  });

  document.getElementById("addFrameBtn").addEventListener("click", () => {
    animFrames.splice(animSelectedIdx + 1, 0, { cells: {}, hold: 0.25, fade: 0.15 });
    animSelectedIdx++;
    syncFrameInputs();
    renderAnimTimeline();
    drawAnimCanvas();
  });

  document.getElementById("dupFrameBtn").addEventListener("click", () => {
    const copy = JSON.parse(JSON.stringify(animFrames[animSelectedIdx]));
    animFrames.splice(animSelectedIdx + 1, 0, copy);
    animSelectedIdx++;
    syncFrameInputs();
    renderAnimTimeline();
    drawAnimCanvas();
  });

  document.getElementById("delFrameBtn").addEventListener("click", () => {
    if (animFrames.length <= 1) animFrames[0].cells = {};
    else {
      animFrames.splice(animSelectedIdx, 1);
      animSelectedIdx = Math.min(animSelectedIdx, animFrames.length - 1);
    }
    syncFrameInputs();
    renderAnimTimeline();
    drawAnimCanvas();
  });

  document.getElementById("clearCanvasBtn").addEventListener("click", () => {
    animFrames[animSelectedIdx].cells = {};
    renderAnimTimeline();
    drawAnimCanvas();
  });

  document.getElementById("frameHoldInput").addEventListener("change", (e) => {
    animFrames[animSelectedIdx].hold = Math.max(0.02, parseFloat(e.target.value) || 0.25);
  });

  document.getElementById("frameFadeInput").addEventListener("change", (e) => {
    animFrames[animSelectedIdx].fade = Math.max(0.0, parseFloat(e.target.value) || 0.0);
  });

  document.getElementById("animMusicSelect").addEventListener("change", (e) => {
    animMusicReaction = e.target.value;
  });

  document.getElementById("saveAnimBtn").addEventListener("click", () => {
    const name = document.getElementById("animNameInput").value.trim();
    if (!name) { showToast("Enter an animation name first."); return; }
    fetch("/api/animations", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ action: "save", name, frames: animFrames, music_reaction: animMusicReaction })
    }).then(r => r.json()).then(data => {
      savedAnimations = data.animations || {};
      renderAnimSelect();
      document.getElementById("animSelect").value = name;
      showToast(`Saved animation '${name}'`);
    });
  });

  document.getElementById("delAnimBtn").addEventListener("click", () => {
    const name = document.getElementById("animSelect").value;
    if (!name) return;
    if (!confirm(`Delete animation "${name}"? This cannot be undone.`)) return;
    fetch("/api/animations", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ action: "delete", name })
    }).then(r => r.json()).then(data => {
      savedAnimations = data.animations || {};
      renderAnimSelect();
      const first = Object.keys(savedAnimations)[0];
      if (first) loadAnimationIntoEditor(first);
      showToast(`Deleted animation '${name}'`);
    });
  });

  document.getElementById("animPlayBtn").addEventListener("click", () => {
    const name = document.getElementById("animNameInput").value.trim() || "Custom";
    fetch("/api/animations", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ action: "play", name, frames: animFrames, music_reaction: animMusicReaction })
    }).then(r => r.json()).then(data => {
      if (data.state) applyState(data.state);
      showToast("Playing animation on keyboard!");
    });
  });
}

function renderAnimTimeline() {
  const strip = document.getElementById("animTimeline");
  strip.innerHTML = "";
  animFrames.forEach((f, i) => {
    const card = document.createElement("div");
    card.className = `frame-card ${i === animSelectedIdx ? "active" : ""}`;
    const c = document.createElement("canvas");
    c.width = 112;
    c.height = 42;
    const rgbArr = SORTED_IDS.map(kid => hexToRgb(f.cells[String(kid)] || "#0c0e14"));
    drawThumbnailFrame(c, rgbArr);
    const lbl = document.createElement("span");
    lbl.className = "frame-label";
    lbl.textContent = `#${i + 1} · ${f.hold}s`;
    card.appendChild(c);
    card.appendChild(lbl);
    card.addEventListener("click", () => {
      animSelectedIdx = i;
      syncFrameInputs();
      renderAnimTimeline();
      drawAnimCanvas();
    });
    strip.appendChild(card);
  });
}

function drawAnimCanvas() {
  const f = animFrames[animSelectedIdx] || { cells: {} };
  const rgbArr = SORTED_IDS.map(kid => hexToRgb(f.cells[String(kid)] || "#000000"));
  drawKeyboardOnCanvas(animCanvas, animCtx, rgbArr);
}

function hexToRgb(hex) {
  const clean = (hex || "").replace("#", "");
  if (clean.length !== 6) return [0, 0, 0];
  const n = parseInt(clean, 16);
  return [(n >> 16) & 255, (n >> 8) & 255, n & 255];
}

// ── Real-Time Throttled Frame Stream (Direct Tauri IPC + SSE fallback) ─────
function handleFramePayload(data) {
  if (!data) return;
  if (Array.isArray(data.frame)) {
    currentFrameColors = data.frame;
    if (!document.hidden && activeTab === "lighting") {
      drawKeyboardOnCanvas(keyboardCanvas, kbCtx, currentFrameColors);
    }
  }
  if (data.audio) {
    const lvl = Math.round((data.audio.level || 0) * 100);
    const bass = Math.round((data.audio.bass || 0) * 100);
    const lvlBar = document.getElementById("liveLevelBar");
    const bassBar = document.getElementById("liveBassBar");
    if (lvlBar) {
      lvlBar.style.width = `${lvl}%`;
      document.getElementById("liveLevelVal").textContent = `${lvl}%`;
    }
    if (bassBar) {
      bassBar.style.width = `${bass}%`;
      document.getElementById("liveBassVal").textContent = `${bass}%`;
    }
  }
  if (data.state) applyState(data.state);
}

async function initSSE() {
  if (window.__TAURI__ && window.__TAURI__.event) {
    try {
      await window.__TAURI__.event.listen("frame-update", (ev) => {
        handleFramePayload(ev.payload);
      });
      return;
    } catch (e) {
      console.error("Tauri frame-update listen error:", e);
    }
  }
  const sse = new EventSource("/api/stream");
  sse.onmessage = (event) => {
    try { handleFramePayload(JSON.parse(event.data)); } catch (e) {}
  };
  sse.onerror = () => {
    sse.close();
    setTimeout(initSSE, 1000);
  };
}

// ── Cached 2-Pass IRL Double-Shot Hardware Keycap Renderer ──────────────────
const _deckLayersCache = new WeakMap();
function getDeckLayers(w, h, padX, padY, gap, dynLayout) {
  const bg = document.createElement("canvas");
  bg.width = w;
  bg.height = h;
  const bctx = bg.getContext("2d");

  // 1. Anodized Gunmetal Outer Frame
  const frameGrad = bctx.createLinearGradient(0, 0, 0, h);
  frameGrad.addColorStop(0, "#1c212b");
  frameGrad.addColorStop(1, "#0f1218");
  bctx.fillStyle = frameGrad;
  bctx.strokeStyle = "#2c3445";
  bctx.lineWidth = 1.5;
  bctx.beginPath();
  bctx.roundRect(6, 6, w - 12, h - 12, 14);
  bctx.fill();
  bctx.stroke();

  // 2. Recessed Switch Plate Deck
  bctx.fillStyle = "#080a0e";
  bctx.strokeStyle = "#1c212c";
  bctx.lineWidth = 1;
  bctx.beginPath();
  bctx.roundRect(22, 20, w - 44, h - 40, 10);
  bctx.fill();
  bctx.stroke();

  // 3. Pre-rendered Sculpted Keycap Bases & Top Faces (transparent gaps between keys!)
  const caps = document.createElement("canvas");
  caps.width = w;
  caps.height = h;
  const cctx = caps.getContext("2d");
  const keyRects = dynLayout
    ? dynLayout.lamps.map(l => getDynamicLampRect(l, dynLayout, w, h, padX, padY, gap))
    : K510_KEYS.map(k => getKeyRect(k, w, h, padX, padY, gap));

  keyRects.forEach((rct) => {
    cctx.fillStyle = "#0d1017";
    cctx.beginPath();
    cctx.roundRect(rct.x, rct.y, rct.w, rct.h, 6);
    cctx.fill();

    const faceGrad = cctx.createLinearGradient(0, rct.y + 2, 0, rct.y + rct.h - 4);
    faceGrad.addColorStop(0, "#212633");
    faceGrad.addColorStop(1, "#151922");
    cctx.fillStyle = faceGrad;
    cctx.beginPath();
    cctx.roundRect(rct.x + 2, rct.y + 2, rct.w - 4, rct.h - 6, 4);
    cctx.fill();

    cctx.strokeStyle = "rgba(255, 255, 255, 0.08)";
    cctx.lineWidth = 1;
    cctx.beginPath();
    cctx.moveTo(rct.x + 6, rct.y + 2.5);
    cctx.lineTo(rct.x + rct.w - 6, rct.y + 2.5);
    cctx.stroke();
  });

  return { bg, caps, sig: dynLayout ? dynLayout.sig : "k510" };
}

function drawKeyboardOnCanvas(canvas, ctx, colorsArray) {
  const w = canvas.width;
  const h = canvas.height;
  const padX = 36;
  const padY = 30;
  const gap = 5;
  const dynLayout = (canvas === keyboardCanvas) ? dynamicLampLayout : null;
  const layoutSig = dynLayout ? dynLayout.sig : "k510";

  let layers = _deckLayersCache.get(canvas);
  if (!layers || layers.bg.width !== w || layers.bg.height !== h || layers.sig !== layoutSig) {
    layers = getDeckLayers(w, h, padX, padY, gap, dynLayout);
    _deckLayersCache.set(canvas, layers);
  }
  ctx.clearRect(0, 0, w, h);
  ctx.drawImage(layers.bg, 0, 0);

  const items = dynLayout
    ? dynLayout.lamps.map((l, idx) => ({
        rct: getDynamicLampRect(l, dynLayout, w, h, padX, padY, gap),
        idx: l.cellIdx,
        label: dynLayout.isZoneLayout ? `Zone ${idx + 1}` : ""
      }))
    : K510_KEYS.map(k => ({
        rct: getKeyRect(k, w, h, padX, padY, gap),
        idx: ID_TO_ARRAY_IDX[k.id],
        label: k.label
      }));

  // Pass 1: Diffused Under-Glow Switch Halo on Deck Plate (underneath keycaps)
  items.forEach(({ rct, idx }) => {
    const [r, g, b] = (colorsArray && idx !== undefined && colorsArray[idx]) ? colorsArray[idx] : [14, 18, 24];
    if (r > 8 || g > 8 || b > 8) {
      const radius = Math.max(rct.w, rct.h) * 0.72;
      const grad = ctx.createRadialGradient(rct.cx, rct.cy, 2, rct.cx, rct.cy, radius);
      grad.addColorStop(0, `rgba(${r}, ${g}, ${b}, 0.65)`);
      grad.addColorStop(0.6, `rgba(${r}, ${g}, ${b}, 0.16)`);
      grad.addColorStop(1, "rgba(0, 0, 0, 0)");
      ctx.fillStyle = grad;
      ctx.fillRect(rct.cx - radius, rct.cy - radius, radius * 2, radius * 2);
    }
  });

  // Pass 2: Cached Double-Shot Keycap Faces on top of glow + colored rim + legend
  ctx.drawImage(layers.caps, 0, 0);

  items.forEach(({ rct, idx, label }) => {
    const [r, g, b] = (colorsArray && idx !== undefined && colorsArray[idx]) ? colorsArray[idx] : [18, 22, 30];

    ctx.strokeStyle = `rgba(${Math.min(255, r + 35)}, ${Math.min(255, g + 35)}, ${Math.min(255, b + 35)}, 0.55)`;
    ctx.lineWidth = 1.2;
    ctx.beginPath();
    ctx.roundRect(rct.x, rct.y, rct.w, rct.h, 6);
    ctx.stroke();

    if (label) {
      const lum = Math.max(r, g, b);
      const textR = lum > 15 ? Math.min(255, r + 60) : 148;
      const textG = lum > 15 ? Math.min(255, g + 60) : 158;
      const textB = lum > 15 ? Math.min(255, b + 60) : 176;
      ctx.fillStyle = `rgb(${textR}, ${textG}, ${textB})`;
      ctx.font = label.length > 3 ? "600 11px Segoe UI Variable Display, sans-serif" : "600 12.5px Segoe UI Variable Display, sans-serif";
      ctx.textAlign = "center";
      ctx.textBaseline = "middle";
      ctx.fillText(label, rct.cx, rct.cy - 1.5);
    }
  });
}

// ── Toast ───────────────────────────────────────────────────────────────────
let toastTimer = null;
function showToast(msg) {
  clearTimeout(toastTimer);
  toast.textContent = msg;
  toast.style.display = "block";
  toastTimer = setTimeout(() => { toast.style.display = "none"; }, 2400);
}

window.addEventListener("DOMContentLoaded", initApp);
