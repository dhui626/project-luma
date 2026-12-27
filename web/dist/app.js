// Project Luma — Contemporary Local Offline Web UI

const LIGHT_SLIDERS = [
  { key: "exposure", label: "Exposure", min: -4, max: 4, step: 0.05, def: 0, fmt: (v) => `${v >= 0 ? "+" : ""}${v.toFixed(2)} EV` },
  { key: "contrast", label: "Contrast", min: -100, max: 100, step: 1, def: 0 },
  { key: "highlights", label: "Highlights", min: -100, max: 100, step: 1, def: 0 },
  { key: "shadows", label: "Shadows", min: -100, max: 100, step: 1, def: 0 },
  { key: "whites", label: "Whites", min: -100, max: 100, step: 1, def: 0 },
  { key: "blacks", label: "Blacks", min: -100, max: 100, step: 1, def: 0 },
];

const COLOR_SLIDERS = [
  { key: "warmth", label: "Warmth", min: -100, max: 100, step: 1, def: 0 },
  { key: "tint", label: "Tint", min: -100, max: 100, step: 1, def: 0, nullable: true },
  { key: "vibrance", label: "Vibrance", min: -100, max: 100, step: 1, def: 0 },
  { key: "saturation", label: "Saturation", min: -100, max: 100, step: 1, def: 0 },
];

const DETAIL_SLIDERS = [
  { key: "clarity", label: "Clarity", min: -100, max: 100, step: 1, def: 0 },
  { key: "texture", label: "Texture", min: -100, max: 100, step: 1, def: 0 },
  { key: "local_contrast", label: "Local Contrast", min: -100, max: 100, step: 1, def: 0 },
  { key: "dehaze", label: "Dehaze", min: -100, max: 100, step: 1, def: 0 },
  { key: "sharpen", label: "Sharpen", min: 0, max: 100, step: 1, def: -1, autoOpt: true },
  { key: "denoise", label: "Denoise", min: 0, max: 100, step: 1, def: -1, autoOpt: true },
];

function defaultConfig() {
  return {
    mode: "natural",
    quality_mode: "normal",
    auto_enabled: true,
    global_only: false,
    use_resolved_auto: false,
    demosaic: "auto",
    highlight_recovery: "auto",
    denoise_algorithm: "auto",
    tone_map: "auto",
    white_balance: "camera",
    lens_correction: "auto",
    chromatic_aberration: "auto",
    hot_pixel_correction: "auto",
    adjustments: {
      exposure: 0,
      temperature: null,
      tint: null,
      warmth: 0,
      contrast: 0,
      highlights: 0,
      shadows: 0,
      whites: 0,
      blacks: 0,
      saturation: 0,
      vibrance: 0,
      clarity: 0,
      texture: 0,
      local_contrast: 0,
      dehaze: 0,
      sharpen: null,
      denoise: null,
      strength: 100,
    },
    output: {
      format: "jpeg",
      quality: 95,
      depth: "Bit8",
      color_space: "srgb",
      resize: null,
      allow_upscale: false,
      strip_metadata: false,
      strip_location: false,
      embed_icc: true,
    },
  };
}

const state = {
  files: [],
  currentPath: null,
  config: defaultConfig(),
  presets: [],
  history: [],
  historyIdx: -1,
  viewMode: "developed", // developed | split | before | embedded
  splitPos: 0.5,
  zoomMode: "fit", // fit | custom
  zoom: 1,
  panX: 0,
  panY: 0,
  clipHighlight: false,
  clipShadow: false,
  developedImg: null,
  beforeImg: null,
  embeddedImg: null,
  lastCli: "luma photo.dng",
  lastRecipeToml: "",
  abortCtrl: null,
  debounceTimer: null,
};

const $ = (id) => document.getElementById(id);

function showToast(msg) {
  const el = $("toast");
  el.textContent = msg;
  el.hidden = false;
  clearTimeout(showToast._t);
  showToast._t = setTimeout(() => { el.hidden = true; }, 2200);
}

function pushHistory() {
  const snap = JSON.stringify(state.config);
  if (state.history[state.historyIdx] === snap) return;
  state.history = state.history.slice(0, state.historyIdx + 1);
  state.history.push(snap);
  if (state.history.length > 50) state.history.shift();
  state.historyIdx = state.history.length - 1;
  updateUndoButtons();
}

function updateUndoButtons() {
  $("btn-undo").disabled = state.historyIdx <= 0;
  $("btn-redo").disabled = state.historyIdx >= state.history.length - 1;
}

function buildSliders(containerId, specs) {
  const root = $(containerId);
  root.innerHTML = "";
  for (const s of specs) {
    const row = document.createElement("div");
    row.className = "slider-row";
    const head = document.createElement("div");
    head.className = "slider-head";
    const lbl = document.createElement("label");
    lbl.htmlFor = `sl-${s.key}`;
    lbl.textContent = s.label;
    const valBtn = document.createElement("button");
    valBtn.className = "val-btn";
    valBtn.id = `val-${s.key}`;
    valBtn.title = "Click to reset";
    valBtn.textContent = s.autoOpt ? "Auto" : (s.fmt ? s.fmt(s.def) : String(s.def));
    const inp = document.createElement("input");
    inp.type = "range";
    inp.id = `sl-${s.key}`;
    inp.min = String(s.min);
    inp.max = String(s.max);
    inp.step = String(s.step);
    inp.value = String(s.autoOpt ? 20 : s.def);

    inp.addEventListener("input", () => {
      const v = parseFloat(inp.value);
      state.config.adjustments[s.key] = v;
      valBtn.textContent = s.fmt ? s.fmt(v) : (v > 0 && !s.autoOpt ? `+${v}` : String(v));
      schedulePreview();
    });
    inp.addEventListener("change", () => pushHistory());

    valBtn.addEventListener("click", () => {
      if (s.autoOpt || s.nullable) {
        state.config.adjustments[s.key] = null;
        inp.value = String(s.autoOpt ? 20 : 0);
        valBtn.textContent = s.autoOpt ? "Auto" : "0";
      } else {
        state.config.adjustments[s.key] = s.def;
        inp.value = String(s.def);
        valBtn.textContent = s.fmt ? s.fmt(s.def) : String(s.def);
      }
      pushHistory();
      schedulePreview(true);
    });

    head.append(lbl, valBtn);
    row.append(head, inp);
    root.append(row);
  }
}

function syncControlsFromConfig() {
  const c = state.config;
  document.querySelectorAll("#mode-group .seg-btn").forEach((b) => {
    b.classList.toggle("active", b.dataset.mode === c.mode);
  });
  document.querySelectorAll("#quality-group .seg-btn").forEach((b) => {
    b.classList.toggle("active", b.dataset.q === c.quality_mode);
  });
  $("sl-strength").value = String(c.adjustments.strength);
  $("val-strength").textContent = String(Math.round(c.adjustments.strength));
  $("chk-auto").checked = c.auto_enabled;
  $("chk-local").checked = !c.global_only;

  for (const s of [...LIGHT_SLIDERS, ...COLOR_SLIDERS, ...DETAIL_SLIDERS]) {
    const raw = c.adjustments[s.key];
    const inp = $(`sl-${s.key}`);
    const val = $(`val-${s.key}`);
    if (raw === null || raw === undefined) {
      inp.value = String(s.autoOpt ? 20 : 0);
      val.textContent = s.autoOpt ? "Auto" : "0";
    } else {
      inp.value = String(raw);
      val.textContent = s.fmt ? s.fmt(raw) : (raw > 0 && !s.autoOpt ? `+${Math.round(raw)}` : String(Math.round(raw)));
    }
  }

  $("alg-demosaic").value = c.demosaic;
  $("alg-hl").value = c.highlight_recovery;
  $("alg-tm").value = c.tone_map;
  $("alg-wb").value = c.white_balance;
  $("alg-dn").value = c.denoise_algorithm;
}

function schedulePreview(immediate = false) {
  if (!state.currentPath) return;
  clearTimeout(state.debounceTimer);
  state.debounceTimer = setTimeout(fetchPreview, immediate ? 0 : 45);
}

async function fetchPreview() {
  if (!state.currentPath) return;
  if (state.abortCtrl) state.abortCtrl.abort();
  state.abortCtrl = new AbortController();
  $("loading-bar").hidden = false;

  try {
    const t0 = performance.now();
    const res = await fetch("/api/preview", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({
        path: state.currentPath,
        max_edge: state.zoomMode === "custom" && state.zoom >= 0.9 ? 2048 : 1440,
        config: state.config,
      }),
      signal: state.abortCtrl.signal,
    });
    if (!res.ok) throw new Error(await res.text());
    const data = await res.json();
    const dt = Math.round(performance.now() - t0);

    state.lastCli = data.cli_command;
    state.lastRecipeToml = data.recipe_toml;
    $("cli-preview").textContent = data.cli_command;

    const badge = $("render-badge");
    badge.textContent = `${Math.round(data.report.timings.total_ms)} ms (${dt} ms rtt)`;
    badge.hidden = false;

    const img = await loadImage(data.image_data_url);
    state.developedImg = img;
    drawHistogram(data.histogram);
    updateExplain(data.report, data.histogram);
    renderCanvas();
  } catch (err) {
    if (err.name !== "AbortError") {
      showToast(`Preview error: ${err.message}`);
    }
  } finally {
    $("loading-bar").hidden = true;
  }
}

async function fetchBeforeBaseline() {
  if (!state.currentPath) return;
  const baselineCfg = defaultConfig();
  baselineCfg.auto_enabled = false;
  baselineCfg.global_only = true;
  baselineCfg.adjustments.strength = 0;
  try {
    const res = await fetch("/api/preview", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ path: state.currentPath, max_edge: 1440, config: baselineCfg }),
    });
    if (res.ok) {
      const data = await res.json();
      state.beforeImg = await loadImage(data.image_data_url);
      if (state.viewMode !== "developed") renderCanvas();
    }
  } catch (_) {}
}

async function fetchEmbeddedImage() {
  if (!state.currentPath) return;
  try {
    const url = `/api/preview-embedded?path=${encodeURIComponent(state.currentPath)}&max_edge=1440`;
    state.embeddedImg = await loadImage(url);
    if (state.viewMode === "embedded") renderCanvas();
  } catch (_) {}
}

function loadImage(src) {
  return new Promise((resolve, reject) => {
    const img = new Image();
    img.onload = () => resolve(img);
    img.onerror = () => reject(new Error("Image load failed"));
    img.src = src;
  });
}

function drawWithClipping(canvas, img) {
  canvas.width = img.naturalWidth;
  canvas.height = img.naturalHeight;
  const ctx = canvas.getContext("2d", { willReadFrequently: state.clipHighlight || state.clipShadow });
  ctx.drawImage(img, 0, 0);

  if (state.clipHighlight || state.clipShadow) {
    const id = ctx.getImageData(0, 0, canvas.width, canvas.height);
    const d = id.data;
    for (let i = 0; i < d.length; i += 4) {
      const r = d[i], g = d[i + 1], b = d[i + 2];
      if (state.clipHighlight && (r >= 253 || g >= 253 || b >= 253)) {
        d[i] = 235; d[i + 1] = 48; d[i + 2] = 48;
      } else if (state.clipShadow && r <= 2 && g <= 2 && b <= 2) {
        d[i] = 56; d[i + 1] = 142; d[i + 2] = 242;
      }
    }
    ctx.putImageData(id, 0, 0);
  }
}

function renderCanvas() {
  const mainImg = state.viewMode === "before"
    ? (state.beforeImg || state.developedImg)
    : state.viewMode === "embedded"
      ? (state.embeddedImg || state.developedImg)
      : state.developedImg;

  if (!mainImg) return;
  $("empty-state").hidden = true;
  $("viewport").hidden = false;

  const mainCanvas = $("main-canvas");
  drawWithClipping(mainCanvas, mainImg);

  const splitOverlay = $("split-overlay");
  const splitHandle = $("split-handle");
  if (state.viewMode === "split" && state.beforeImg) {
    const cmpCanvas = $("compare-canvas");
    drawWithClipping(cmpCanvas, state.beforeImg);
    cmpCanvas.style.width = `${mainCanvas.width}px`;
    cmpCanvas.style.height = `${mainCanvas.height}px`;
    splitOverlay.hidden = false;
    splitHandle.hidden = false;
    updateSplitGeometry();
  } else {
    splitOverlay.hidden = true;
    splitHandle.hidden = true;
  }

  applyViewportTransform();
}

function applyViewportTransform() {
  const vp = $("viewport");
  const canvas = $("main-canvas");
  if (!canvas.width || !canvas.height) return;

  if (state.zoomMode === "fit") {
    const pad = 28;
    const scale = Math.min((vp.clientWidth - pad) / canvas.width, (vp.clientHeight - pad) / canvas.height, 1.0);
    state.zoom = Math.max(0.05, scale);
    state.panX = 0;
    state.panY = 0;
    $("zoom-readout").textContent = "Fit";
    $("btn-fit").classList.add("active");
    $("btn-100").classList.remove("active");
  } else {
    $("zoom-readout").textContent = `${Math.round(state.zoom * 100)}%`;
    $("btn-fit").classList.remove("active");
    $("btn-100").classList.toggle("active", Math.abs(state.zoom - 1.0) < 0.02);
  }

  $("canvas-transform").style.transform = `translate(${state.panX}px, ${state.panY}px) scale(${state.zoom})`;
  updateSplitGeometry();
}

function updateSplitGeometry() {
  if (state.viewMode !== "split") return;
  const pct = Math.max(0.02, Math.min(0.98, state.splitPos));
  $("split-handle").style.left = `${pct * 100}%`;
  const vpRect = $("viewport").getBoundingClientRect();
  const cRect = $("main-canvas").getBoundingClientRect();
  const dividerX = vpRect.left + vpRect.width * pct;
  const rel = Math.max(0, Math.min(1, (dividerX - cRect.left) / Math.max(1, cRect.width)));
  $("split-overlay").style.clipPath = `inset(0 ${(1 - rel) * 100}% 0 0)`;
}

function drawHistogram(hist) {
  const canvas = $("hist-canvas");
  const ctx = canvas.getContext("2d");
  const w = canvas.width;
  const h = canvas.height;
  ctx.clearRect(0, 0, w, h);

  let maxVal = 1;
  for (let i = 4; i < 252; i++) {
    maxVal = Math.max(maxVal, hist.r[i], hist.g[i], hist.b[i], hist.luma[i]);
  }
  const drawCurve = (bins, stroke, fill) => {
    ctx.beginPath();
    ctx.moveTo(0, h);
    for (let i = 0; i < 256; i++) {
      const x = (i / 255) * w;
      const y = h - Math.min(1, bins[i] / maxVal) * (h - 6);
      ctx.lineTo(x, y);
    }
    ctx.lineTo(w, h);
    ctx.closePath();
    ctx.fillStyle = fill;
    ctx.fill();
    ctx.strokeStyle = stroke;
    ctx.lineWidth = 1;
    ctx.stroke();
  };

  ctx.globalCompositeOperation = "lighter";
  drawCurve(hist.r, "rgba(232,92,92,0.85)", "rgba(232,92,92,0.18)");
  drawCurve(hist.g, "rgba(92,214,122,0.85)", "rgba(92,214,122,0.18)");
  drawCurve(hist.b, "rgba(96,154,242,0.85)", "rgba(96,154,242,0.18)");
  ctx.globalCompositeOperation = "source-over";
  drawCurve(hist.luma, "rgba(235,238,245,0.45)", "rgba(235,238,245,0.06)");
}

function updateExplain(report, hist) {
  $("meta-camera").textContent = report.camera;
  const iso = report.iso ? `ISO ${report.iso}` : "";
  const res = `${report.input_resolution[0]}×${report.input_resolution[1]}`;
  $("meta-exif").textContent = [iso, res].filter(Boolean).join(" · ");
  $("stat-scene").textContent = `${report.analysis.scene_class} · ${Math.round(report.analysis.estimated_cct_k)}K`;
  $("stat-clip").textContent = `Hi ${hist.highlight_clip_pct.toFixed(1)}% · Lo ${hist.shadow_clip_pct.toFixed(1)}%`;

  const rows = [
    ["Sensor", report.sensor_layout],
    ["Format", report.input_format],
    ["Scene", `${report.analysis.scene_class} (${Math.round(report.analysis.scene_confidence * 100)}%)`],
    ["Dynamic Range", `${report.analysis.dynamic_range_ev.toFixed(1)} EV`],
    ["Illuminant", `${Math.round(report.analysis.estimated_cct_k)} K`],
    ["Noise Sigma", report.analysis.estimated_noise_sigma.toFixed(4)],
    ["Auto Exposure", `${report.decisions.exposure_ev >= 0 ? "+" : ""}${report.decisions.exposure_ev.toFixed(2)} EV`],
    ["Local Adapt", report.decisions.local_adaptation_strength.toFixed(2)],
    ["Demosaic", report.decisions.selected_demosaic],
    ["Highlight Rec", report.decisions.selected_highlight_recovery],
    ["Tone Map", report.decisions.selected_tone_map],
    ["Denoise", `${report.decisions.selected_denoise} (${report.decisions.denoise_luma_strength.toFixed(2)}/${report.decisions.denoise_chroma_strength.toFixed(2)})`],
  ];
  const dl = $("explain-list");
  dl.innerHTML = rows.map(([k, v]) => `<dt>${k}</dt><dd>${v}</dd>`).join("");
}

async function selectFile(path) {
  state.currentPath = path;
  state.beforeImg = null;
  state.embeddedImg = null;
  state.zoomMode = "fit";
  const fileObj = state.files.find((f) => f.path === path);
  $("file-title").textContent = fileObj ? fileObj.name : path.split("/").pop();
  document.querySelectorAll(".thumb-item").forEach((el) => {
    el.classList.toggle("active", el.dataset.path === path);
  });
  await fetchPreview();
  fetchBeforeBaseline();
  fetchEmbeddedImage();
}

function renderFilmstrip() {
  const strip = $("filmstrip");
  $("filmstrip-count").textContent = `${state.files.length} ${state.files.length === 1 ? "file" : "files"}`;
  strip.innerHTML = "";
  for (const f of state.files) {
    const item = document.createElement("div");
    item.className = "thumb-item" + (f.path === state.currentPath ? " active" : "");
    item.dataset.path = f.path;
    item.title = `${f.name} (${(f.size_bytes / 1e6).toFixed(1)} MB)`;
    const img = document.createElement("img");
    img.loading = "lazy";
    img.src = `/api/preview-embedded?path=${encodeURIComponent(f.path)}&max_edge=220`;
    const name = document.createElement("span");
    name.className = "thumb-name";
    name.textContent = f.name;
    item.append(img, name);
    item.addEventListener("click", () => selectFile(f.path));
    strip.append(item);
  }
}

async function uploadFiles(fileList) {
  for (const f of fileList) {
    const fd = new FormData();
    fd.append("file", f, f.name);
    $("loading-bar").hidden = false;
    try {
      const res = await fetch("/api/upload", { method: "POST", body: fd });
      if (!res.ok) throw new Error(await res.text());
      const entry = await res.json();
      if (!state.files.some((x) => x.path === entry.path)) {
        state.files.unshift(entry);
      }
      renderFilmstrip();
      await selectFile(entry.path);
      showToast(`Loaded ${entry.name}`);
    } catch (err) {
      showToast(`Upload failed: ${err.message}`);
    } finally {
      $("loading-bar").hidden = true;
    }
  }
}

async function exportFile(path) {
  const cfg = structuredClone(state.config);
  cfg.output.format = $("exp-format").value;
  cfg.output.color_space = $("exp-colorspace").value;
  cfg.output.depth = $("exp-depth").value;
  cfg.output.quality = parseInt($("exp-quality").value, 10);
  cfg.output.strip_location = $("exp-strip-loc").checked;
  cfg.output.strip_metadata = $("exp-strip-meta").checked;

  const res = await fetch("/api/export", {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify({ path, config: cfg }),
  });
  if (!res.ok) throw new Error(await res.text());
  const blob = await res.blob();
  const stem = path.split("/").pop().replace(/\.[^.]+$/, "");
  const ext = cfg.output.format === "jpeg" ? "jpg" : cfg.output.format;
  const a = document.createElement("a");
  a.href = URL.createObjectURL(blob);
  a.download = `${stem}.${ext}`;
  a.click();
  setTimeout(() => URL.revokeObjectURL(a.href), 5000);
}

async function init() {
  buildSliders("sliders-light", LIGHT_SLIDERS);
  buildSliders("sliders-color", COLOR_SLIDERS);
  buildSliders("sliders-detail", DETAIL_SLIDERS);
  pushHistory();

  // Load presets
  try {
    const pr = await fetch("/api/presets");
    state.presets = await pr.json();
    const sel = $("preset-select");
    for (const p of state.presets) {
      const opt = document.createElement("option");
      opt.value = p.name;
      opt.textContent = `${p.name[0].toUpperCase()}${p.name.slice(1)} — ${p.mode}`;
      sel.append(opt);
    }
  } catch (_) {}

  // Load authorized files
  try {
    const res = await fetch("/api/files");
    const data = await res.json();
    state.files = data.files || [];
    renderFilmstrip();
    if (data.initial_file) {
      await selectFile(data.initial_file);
    } else if (state.files.length > 0) {
      await selectFile(state.files[0].path);
    }
  } catch (_) {}

  // Bind topbar view modes
  document.querySelectorAll("[data-view]").forEach((btn) => {
    btn.addEventListener("click", () => {
      state.viewMode = btn.dataset.view;
      document.querySelectorAll("[data-view]").forEach((b) => b.classList.toggle("active", b === btn));
      renderCanvas();
    });
  });

  // Mode & quality toggles
  document.querySelectorAll("#mode-group .seg-btn").forEach((btn) => {
    btn.addEventListener("click", () => {
      state.config.mode = btn.dataset.mode;
      syncControlsFromConfig();
      pushHistory();
      schedulePreview(true);
    });
  });
  document.querySelectorAll("#quality-group .seg-btn").forEach((btn) => {
    btn.addEventListener("click", () => {
      state.config.quality_mode = btn.dataset.q;
      syncControlsFromConfig();
      pushHistory();
      schedulePreview(true);
    });
  });

  $("sl-strength").addEventListener("input", (e) => {
    const v = parseFloat(e.target.value);
    state.config.adjustments.strength = v;
    $("val-strength").textContent = String(Math.round(v));
    schedulePreview();
  });
  $("sl-strength").addEventListener("change", () => pushHistory());
  $("val-strength").addEventListener("click", () => {
    state.config.adjustments.strength = 100;
    syncControlsFromConfig();
    pushHistory();
    schedulePreview(true);
  });

  $("chk-auto").addEventListener("change", (e) => {
    state.config.auto_enabled = e.target.checked;
    pushHistory();
    schedulePreview(true);
  });
  $("chk-local").addEventListener("change", (e) => {
    state.config.global_only = !e.target.checked;
    pushHistory();
    schedulePreview(true);
  });

  $("preset-select").addEventListener("change", (e) => {
    const found = state.presets.find((p) => p.name === e.target.value);
    if (!found) return;
    state.config.mode = found.mode;
    state.config.adjustments = structuredClone(found.adjustments);
    state.config.adjustments.strength = found.strength;
    state.config.global_only = !!found.global_only;
    if (found.tone_map) state.config.tone_map = found.tone_map;
    syncControlsFromConfig();
    pushHistory();
    schedulePreview(true);
    showToast(`Applied preset: ${found.name}`);
  });

  // Advanced selects
  const bindSelect = (id, key) => {
    $(id).addEventListener("change", (e) => {
      state.config[key] = e.target.value;
      pushHistory();
      schedulePreview(true);
    });
  };
  bindSelect("alg-demosaic", "demosaic");
  bindSelect("alg-hl", "highlight_recovery");
  bindSelect("alg-tm", "tone_map");
  bindSelect("alg-wb", "white_balance");
  bindSelect("alg-dn", "denoise_algorithm");

  // Reset all
  $("btn-reset-all").addEventListener("click", () => {
    state.config = defaultConfig();
    $("preset-select").value = "";
    syncControlsFromConfig();
    pushHistory();
    schedulePreview(true);
    showToast("Reset all adjustments");
  });

  // Undo / Redo
  const undo = () => {
    if (state.historyIdx <= 0) return;
    state.historyIdx -= 1;
    state.config = JSON.parse(state.history[state.historyIdx]);
    syncControlsFromConfig();
    updateUndoButtons();
    schedulePreview(true);
  };
  const redo = () => {
    if (state.historyIdx >= state.history.length - 1) return;
    state.historyIdx += 1;
    state.config = JSON.parse(state.history[state.historyIdx]);
    syncControlsFromConfig();
    updateUndoButtons();
    schedulePreview(true);
  };
  $("btn-undo").addEventListener("click", undo);
  $("btn-redo").addEventListener("click", redo);

  // Zoom & Pan
  $("btn-fit").addEventListener("click", () => { state.zoomMode = "fit"; applyViewportTransform(); });
  $("btn-100").addEventListener("click", () => { state.zoomMode = "custom"; state.zoom = 1; state.panX = 0; state.panY = 0; applyViewportTransform(); schedulePreview(true); });
  $("btn-zoom-in").addEventListener("click", () => { state.zoomMode = "custom"; state.zoom = Math.min(4, state.zoom * 1.25); applyViewportTransform(); });
  $("btn-zoom-out").addEventListener("click", () => { state.zoomMode = "custom"; state.zoom = Math.max(0.1, state.zoom / 1.25); applyViewportTransform(); });

  const vp = $("viewport");
  let dragging = false, lx = 0, ly = 0;
  vp.addEventListener("mousedown", (e) => {
    if (e.target.closest("#split-handle")) return;
    dragging = true; lx = e.clientX; ly = e.clientY;
    vp.classList.add("panning");
  });
  window.addEventListener("mousemove", (e) => {
    if (!dragging) return;
    state.zoomMode = "custom";
    state.panX += e.clientX - lx;
    state.panY += e.clientY - ly;
    lx = e.clientX; ly = e.clientY;
    applyViewportTransform();
  });
  window.addEventListener("mouseup", () => { dragging = false; vp.classList.remove("panning"); });
  vp.addEventListener("wheel", (e) => {
    e.preventDefault();
    state.zoomMode = "custom";
    const factor = e.deltaY < 0 ? 1.12 : 0.89;
    state.zoom = Math.max(0.1, Math.min(4, state.zoom * factor));
    applyViewportTransform();
  }, { passive: false });

  // Split curtain drag
  let splitDrag = false;
  $("split-handle").addEventListener("mousedown", () => { splitDrag = true; });
  window.addEventListener("mousemove", (e) => {
    if (!splitDrag) return;
    const rect = vp.getBoundingClientRect();
    state.splitPos = (e.clientX - rect.left) / Math.max(1, rect.width);
    updateSplitGeometry();
  });
  window.addEventListener("mouseup", () => { splitDrag = false; });

  // Clipping indicators
  $("btn-clip-highlight").addEventListener("click", () => {
    state.clipHighlight = !state.clipHighlight;
    $("btn-clip-highlight").classList.toggle("active", state.clipHighlight);
    renderCanvas();
  });
  $("btn-clip-shadow").addEventListener("click", () => {
    state.clipShadow = !state.clipShadow;
    $("btn-clip-shadow").classList.toggle("active", state.clipShadow);
    renderCanvas();
  });

  // Copy as CLI
  $("btn-copy-cli").addEventListener("click", async () => {
    try {
      await navigator.clipboard.writeText(state.lastCli);
      showToast("Copied CLI command");
    } catch (_) {
      showToast(state.lastCli);
    }
  });

  // Recipe export/import
  $("btn-export-recipe").addEventListener("click", () => {
    const blob = new Blob([state.lastRecipeToml], { type: "text/plain" });
    const a = document.createElement("a");
    a.href = URL.createObjectURL(blob);
    a.download = "luma-recipe.toml";
    a.click();
    showToast("Downloaded recipe.toml");
  });
  $("recipe-import-input").addEventListener("change", async (e) => {
    const file = e.target.files?.[0];
    if (!file) return;
    const text = await file.text();
    const res = await fetch("/api/recipe/parse", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ toml_text: text }),
    });
    if (!res.ok) { showToast(`Recipe error: ${await res.text()}`); return; }
    const recipe = await res.json();
    state.config = recipe.config;
    syncControlsFromConfig();
    pushHistory();
    schedulePreview(true);
    showToast("Imported recipe");
  });

  // Drag & drop + file inputs
  const dz = $("drop-zone");
  dz.addEventListener("dragover", (e) => { e.preventDefault(); dz.classList.add("drag-over"); });
  dz.addEventListener("dragleave", () => dz.classList.remove("drag-over"));
  dz.addEventListener("drop", (e) => {
    e.preventDefault();
    dz.classList.remove("drag-over");
    if (e.dataTransfer?.files?.length) uploadFiles(e.dataTransfer.files);
  });
  $("file-input").addEventListener("change", (e) => e.target.files && uploadFiles(e.target.files));
  $("file-input-strip").addEventListener("change", (e) => e.target.files && uploadFiles(e.target.files));

  // Export modal
  $("btn-open-export").addEventListener("click", () => { $("export-modal").hidden = false; });
  $("btn-close-export").addEventListener("click", () => { $("export-modal").hidden = true; });
  $("exp-quality").addEventListener("input", (e) => { $("val-exp-quality").textContent = e.target.value; });
  $("btn-export-current").addEventListener("click", async () => {
    if (!state.currentPath) return;
    const prog = $("export-progress");
    prog.hidden = false;
    prog.textContent = "Developing full-resolution output...";
    try {
      await exportFile(state.currentPath);
      prog.textContent = "Export complete.";
      showToast("Export complete");
    } catch (err) {
      prog.textContent = `Export failed: ${err.message}`;
    }
  });
  $("btn-export-batch").addEventListener("click", async () => {
    if (!state.files.length) return;
    const prog = $("export-progress");
    prog.hidden = false;
    for (let i = 0; i < state.files.length; i++) {
      prog.textContent = `Exporting ${i + 1}/${state.files.length}: ${state.files[i].name}...`;
      try { await exportFile(state.files[i].path); } catch (_) {}
    }
    prog.textContent = `Batch export finished (${state.files.length} files).`;
  });

  // Keyboard shortcuts
  window.addEventListener("keydown", (e) => {
    if (e.target.matches("input, select, textarea")) return;
    if ((e.metaKey || e.ctrlKey) && e.key.toLowerCase() === "z") {
      e.preventDefault();
      e.shiftKey ? redo() : undo();
    } else if (e.key === "0") {
      state.zoomMode = "fit"; applyViewportTransform();
    } else if (e.key === "1") {
      state.zoomMode = "custom"; state.zoom = 1; state.panX = 0; state.panY = 0; applyViewportTransform();
    } else if (e.key === "\\") {
      state.viewMode = state.viewMode === "before" ? "developed" : "before";
      document.querySelectorAll("[data-view]").forEach((b) => b.classList.toggle("active", b.dataset.view === state.viewMode));
      renderCanvas();
    } else if (e.key.toLowerCase() === "s") {
      state.viewMode = state.viewMode === "split" ? "developed" : "split";
      document.querySelectorAll("[data-view]").forEach((b) => b.classList.toggle("active", b.dataset.view === state.viewMode));
      renderCanvas();
    } else if (e.key.toLowerCase() === "k") {
      $("btn-clip-highlight").click();
    } else if (e.key.toLowerCase() === "j") {
      $("btn-clip-shadow").click();
    }
  });

  window.addEventListener("resize", () => applyViewportTransform());
}

init();
