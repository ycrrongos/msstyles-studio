// msstyles studio — 交互式控件预览。
//
// Rust 负责绘制与控件状态机：每次鼠标/键盘事件都发回服务端，服务端重绘并返回
// 新 PNG + 命中区域 + （按 E 后）Inspector 数据。这里只做坐标换算、文字叠加和面板渲染。

const tauriInvoke = window.__TAURI__?.core?.invoke || null;

async function call(command, args = {}) {
  if (tauriInvoke) return tauriInvoke(command, args);
  // Tauri 命令名映射到 `studio serve` 的 HTTP 端点。
  const endpoint = command === "open_style" ? "open" : command === "ui_event" ? "ui" : command;
  const query = new URLSearchParams(args).toString();
  const response = await fetch(`/api/${endpoint}${query ? "?" + query : ""}`);
  const text = await response.text();
  if (!response.ok) throw new Error(text);
  return text;
}

const el = (id) => document.getElementById(id);

const state = {
  summary: null,
  scene: "controls",
  frame: "modern",
  preset: "auto",
  payload: null,
  selected: null,
  inspect: null,
  loadPropsAfterUp: false,
  scale: 1,
  loadToken: 0,
  dirty: new Map(),
};

function toast(message) {
  const hint = el("hint");
  hint.textContent = message;
  hint.classList.add("toast");
  hint.classList.remove("hidden");
  clearTimeout(toast.timer);
  toast.timer = setTimeout(() => {
    if (state.payload) hint.classList.add("hidden");
  }, 3200);
}

// --- event queue -----------------------------------------------------------
//
// Events must never overtake each other (a mouse-up has to see its mouse-down),
// so one worker processes them in order. Moves are coalesced: only the newest
// pending move is kept, which keeps dragging smooth without flooding the server.

const eventQueue = [];
let draining = false;

function sendEvent(event, x, y, extra = {}) {
  if (event === "move") {
    if (eventQueue.some((item) => item.event === "move")) return;
  }
  eventQueue.push({ event, x, y, extra });
  if (!draining) {
    draining = true;
    void drainEvents();
  }
}

async function drainEvents() {
  while (eventQueue.length > 0) {
    const item = eventQueue.shift();
    try {
      const text = await call("ui_event", { event: item.event, x: item.x, y: item.y, ...item.extra });
      applyPayload(JSON.parse(text));
    } catch (error) {
      toast(String(error));
    }
  }
  draining = false;
}

// --- data flow -------------------------------------------------------------

let openQueue = Promise.resolve();

// Serialize opens: two concurrent `/api/open` calls can otherwise race on the
// server and leave the canvas showing the previous theme.
function openStyle(path) {
  const run = openQueue.then(() => doOpenStyle(path));
  openQueue = run.catch(() => {});
  return run;
}

async function doOpenStyle(path) {
  const token = ++state.loadToken;
  try {
    const summary = JSON.parse(await call("open_style", { path }));
    if (token !== state.loadToken) return;
    state.summary = summary;
    state.selected = null;
    state.inspect = null;
    el("path").value = summary.path;
    el("status-file").textContent = summary.path;
    const s = summary.stats;
    el("status-stats").textContent =
      `${summary.platform} · ${s.classes} 类 · ${s.parts} 部件 · ${s.states} 状态 · ${s.properties} 属性 · ${s.colors} 颜色 · ${s.uniqueImages} 图`;
    resetInspector();
    const data = JSON.parse(await call("preview", {}));
    if (token !== state.loadToken) return;
    applyPayload(data);
    markActivePath(summary.path);
  } catch (error) {
    toast(String(error));
  }
}

function applyPayload(data) {
  if (data.preview) {
    state.payload = data.preview;
    renderCanvas(data.preview);
    updateStageInfo();
  }
  state.inspect = data.inspect || null;
  if (data.scene && data.scene !== state.scene) {
    state.scene = data.scene;
    syncSceneTabs();
  }
  if (data.preset && data.preset !== state.preset) {
    state.preset = data.preset;
    el("preset-select").value = data.preset;
  }
  if (data.metrics) el("frame-metrics").textContent = data.metrics;
  if (data.frame && data.frame !== state.frame) {
    state.frame = data.frame;
    syncFrameTabs();
  }

  if (state.inspect) {
    const region = regionForWidget(state.inspect.widget);
    if (region) {
      state.selected = region;
      placeBox(el("selection"), region);
    }
    renderInspect(state.inspect);
  } else if (state.selected) {
    const region = findRegion(state.selected);
    if (region) {
      state.selected = region;
      placeBox(el("selection"), region);
    }
    el("states").classList.add("hidden");
    el("sel-title").textContent = `${state.selected.class}.${state.selected.partName}`;
    el("sel-sub").textContent = describe(state.selected);
    if (state.loadPropsAfterUp) {
      state.loadPropsAfterUp = false;
      loadProps(state.selected);
    }
  } else {
    el("selection").classList.add("hidden");
  }
}

// --- canvas ----------------------------------------------------------------

function renderCanvas(preview) {
  const img = el("canvas");
  img.src = preview.png;
  img.width = preview.width;
  img.height = preview.height;
  el("stage").style.width = preview.width + "px";
  el("stage").style.height = preview.height + "px";
  el("hint").classList.add("hidden");
  renderTexts(preview.texts || []);
  fitStage();
}

// Scale the whole stage to fit the pane. The canvas keeps its pixel size for
// hit testing (getBoundingClientRect already includes the transform).
function fitStage() {
  if (!state.payload) return;
  const wrap = el("stage-wrap");
  const availW = Math.max(240, wrap.clientWidth - 40);
  const availH = Math.max(240, wrap.clientHeight - 40);
  const scale = Math.min(1, availW / state.payload.width, availH / state.payload.height);
  state.scale = scale;
  el("stage").style.transform = `scale(${scale})`;
  const scaler = el("stage-scaler");
  scaler.style.width = Math.round(state.payload.width * scale) + "px";
  scaler.style.height = Math.round(state.payload.height * scale) + "px";
}

function renderTexts(texts) {
  const layer = el("text-layer");
  layer.innerHTML = "";
  for (const text of texts) {
    const div = document.createElement("div");
    div.className = "text";
    div.textContent = text.text;
    div.style.left = text.x + "px";
    div.style.top = text.y + "px";
    div.style.width = text.w + "px";
    div.style.height = text.h + "px";
    div.style.color = text.color;
    div.style.fontSize = text.size + "px";
    div.style.fontWeight = text.bold ? "600" : "400";
    div.style.textAlign = text.align || "left";
    div.style.lineHeight = text.h + "px";
    layer.appendChild(div);
  }
}

function updateStageInfo() {
  if (!state.summary || !state.payload) return;
  el("stage-info").textContent =
    `${state.summary.platform} · ${state.payload.regions.length} 个可点元素 · ${state.payload.texts.length} 段文字`;
}

// --- hit testing -----------------------------------------------------------

let holdTimer = null;
let holdInterval = null;

function stopHold() {
  clearTimeout(holdTimer);
  clearInterval(holdInterval);
  holdTimer = null;
  holdInterval = null;
}

// Holding a scrollbar arrow/page button auto-repeats, like Win32.
function startHold() {
  stopHold();
  holdTimer = setTimeout(() => {
    holdInterval = setInterval(() => sendEvent("repeat", -1, -1), 80);
  }, 450);
}

function canvasPoint(event) {
  const img = el("canvas");
  const rect = img.getBoundingClientRect();
  if (!state.payload || rect.width === 0) return null;
  const x = ((event.clientX - rect.left) / rect.width) * state.payload.width;
  const y = ((event.clientY - rect.top) / rect.height) * state.payload.height;
  return { x: Math.round(x), y: Math.round(y) };
}

function regionAt(x, y) {
  if (!state.payload) return null;
  const regions = state.payload.regions;
  for (let i = regions.length - 1; i >= 0; i--) {
    const r = regions[i];
    if (x >= r.x && x < r.x + r.w && y >= r.y && y < r.y + r.h) return r;
  }
  return null;
}

function regionForWidget(widgetId) {
  if (!state.payload || !widgetId) return null;
  return state.payload.regions.find((r) => r.widget === widgetId) || null;
}

function findRegion(previous) {
  if (!state.payload) return null;
  if (previous.widget) {
    const byWidget = regionForWidget(previous.widget);
    if (byWidget) return byWidget;
  }
  return (
    state.payload.regions.find(
      (r) => r.class === previous.class && r.part === previous.part && r.state === previous.state
    ) || previous
  );
}

function placeBox(box, region) {
  box.style.left = region.x + "px";
  box.style.top = region.y + "px";
  box.style.width = region.w + "px";
  box.style.height = region.h + "px";
  box.classList.remove("hidden");
}

function describe(region) {
  const stateName = region.stateName && region.stateName !== "State 0" ? region.stateName : `state ${region.state}`;
  const widget = region.widget ? ` · ${region.widget}` : "";
  return `${region.class}.${region.partName} · ${stateName}${widget} · part ${region.part} / state ${region.state}`;
}

// --- inspector -------------------------------------------------------------

function resetInspector() {
  el("sel-title").textContent = "未选中元素";
  el("sel-sub").textContent = "悬停高亮；点击按控件逻辑操作；按 E 查看全部样式";
  el("sel-help").textContent = "";
  el("states").classList.add("hidden");
  el("states").innerHTML = "";
  el("props").innerHTML =
    '<div class="empty">点击预览里的控件，按 Windows 逻辑操作（勾选、切页、拖滚动条…）。<br />光标停在某个控件上按 <b>E</b>，右侧会列出它的全部状态样式，点状态即可预览。</div>';
  el("selection").classList.add("hidden");
}

function renderInspect(inspect) {
  el("sel-title").textContent = `${inspect.class}.${inspect.partName}`;
  const current = inspect.states.find((s) => s.id === inspect.state);
  el("sel-sub").textContent =
    `${inspect.widget} · 当前样式 ${current ? current.name : inspect.state} (#${inspect.state}) · part ${inspect.part}`;
  el("sel-help").textContent = inspect.classHelp || "";

  const box = el("states");
  box.innerHTML = "";
  for (const st of inspect.states) {
    const chip = document.createElement("button");
    chip.className = "chip" + (st.current ? " current" : "");
    chip.textContent = st.zh ? `${st.name} · ${st.zh}` : st.name;
    chip.title = `预览 ${st.name}${st.zh ? "（" + st.zh + "）" : ""} (#${st.id})`;
    chip.addEventListener("click", () => sendEvent("state", -1, -1, { state: st.id }));
    box.appendChild(chip);
  }
  box.classList.remove("hidden");
  renderProps(inspect.properties, {
    class: inspect.class,
    part: inspect.part,
    state: inspect.state,
  });
}

function editorHtml(prop) {
  const raw = prop.raw;
  switch (prop.type) {
    case "color": {
      const hex = typeof raw === "string" ? raw : "#000000";
      const six = hex.length === 9 ? "#" + hex.slice(3) : hex;
      return `<label>颜色 <input type="color" data-role="color" value="${six}" /></label>
        <input type="text" data-role="hex" value="${hex}" spellcheck="false" />`;
    }
    case "bool":
      return `<label><input type="checkbox" data-role="bool" ${raw ? "checked" : ""} /> 启用</label>`;
    case "enum": {
      const options = prop.options || [];
      const current = options.find((item) => item.value === raw);
      const label = current ? `${current.name} (${current.value})` : String(raw);
      const items = options
        .map(
          (item) =>
            `<button type="button" data-value="${item.value}">${escapeHtml(item.name)} (${item.value})</button>`
        )
        .join("");
      return `<div class="enum-inline" data-role="enum">${options
        .map(
          (item) =>
            `<button type="button" class="enum-opt ${item.value === raw ? "active" : ""}" data-value="${item.value}">${escapeHtml(item.name)}</button>`
        )
        .join("")}</div>`;
    }
    case "margins":
    case "rect": {
      const labels = ["左", "上", "右", "下"];
      const values = Array.isArray(raw) ? raw : [0, 0, 0, 0];
      return labels
        .map((label, index) => `<label>${label} <input type="number" data-role="quad" data-index="${index}" value="${values[index] ?? 0}" /></label>`)
        .join("");
    }
    case "size":
    case "position": {
      const labels = prop.type === "size" ? ["宽", "高"] : ["X", "Y"];
      const values = Array.isArray(raw) ? raw : [0, 0];
      return labels
        .map((label, index) => `<label>${label} <input type="number" data-role="pair" data-index="${index}" value="${values[index] ?? 0}" /></label>`)
        .join("");
    }
    case "image":
      return `<input type="number" data-role="number" value="${raw ?? 0}" />
        <button class="edit-img" data-id="${raw ?? 0}">编辑图片</button>`;
    default:
      return `<input type="number" data-role="number" value="${raw ?? 0}" />`;
  }
}

function setDirty(ctx, prop, value) {
  const key = `${ctx.class}|${ctx.part}|${ctx.state}|${prop.nameId}`;
  state.dirty.set(key, {
    class: ctx.class,
    part: ctx.part,
    state: ctx.state,
    nameId: prop.nameId,
    type: prop.type,
    value,
  });
  const row = document.querySelector(`.prop[data-key="${CSS.escape(key)}"]`);
  if (row) row.classList.add("dirty");
  updateEditbar();
}

function wireEditor(row, ctx, prop) {
  const emit = (value) => setDirty(ctx, prop, value);
  const color = row.querySelector('[data-role="color"]');
  const hex = row.querySelector('[data-role="hex"]');
  if (color) {
    color.addEventListener("input", () => {
      hex.value = color.value;
      emit(color.value);
    });
    hex.addEventListener("change", () => {
      if (/^#[0-9a-fA-F]{6,8}$/.test(hex.value)) {
        color.value = hex.value.length === 9 ? "#" + hex.value.slice(3) : hex.value;
        emit(hex.value);
      }
    });
  }
  const bool = row.querySelector('[data-role="bool"]');
  if (bool) bool.addEventListener("change", () => emit(bool.checked));
  const enumBox = row.querySelector('[data-role="enum"]');
  if (enumBox) {
    enumBox.querySelectorAll(".enum-opt").forEach((option) => {
      option.addEventListener("click", () => {
        const next = Number(option.dataset.value);
        enumBox.querySelectorAll(".enum-opt").forEach((item) => item.classList.toggle("active", item === option));
        emit(next);
      });
    });
  }
  const quads = row.querySelectorAll('[data-role="quad"]');
  if (quads.length) {
    quads.forEach((input) =>
      input.addEventListener("change", () =>
        emit([...quads].map((item) => Number(item.value) || 0))
      )
    );
  }
  const pairs = row.querySelectorAll('[data-role="pair"]');
  if (pairs.length) {
    pairs.forEach((input) =>
      input.addEventListener("change", () =>
        emit([...pairs].map((item) => Number(item.value) || 0))
      )
    );
  }
  const number = row.querySelector('[data-role="number"]');
  if (number) number.addEventListener("change", () => emit(Number(number.value) || 0));
}

function renderProps(properties, ctx) {
  const box = el("props");
  if (!properties || properties.length === 0) {
    box.innerHTML = '<div class="empty">这个部件在当前状态没有属性。</div>';
    return;
  }
  box.innerHTML = "";
  for (const prop of properties) {
    const row = document.createElement("div");
    const key = `${ctx.class}|${ctx.part}|${ctx.state}|${prop.nameId}`;
    row.className = "prop " + (prop.source || "");
    row.dataset.key = key;
    if (state.dirty.has(key)) row.classList.add("dirty");
    const value = prop.valueZh || prop.value;
    const raw = prop.valueZh ? ` · ${prop.value}` : "";
    row.innerHTML = `
      <div class="name">${escapeHtml(prop.name || "#" + prop.nameId)}</div>
      <div class="value">${escapeHtml(value)}</div>
      <div class="meta">
        <span class="badge">${escapeHtml(prop.source)}</span>
        <span>#${prop.nameId}</span>
        <span>${escapeHtml(prop.typeZh || prop.type)}</span>
        ${raw ? `<span class="raw">${escapeHtml(raw)}</span>` : ""}
      </div>
      ${prop.help ? `<div class="help">${escapeHtml(prop.help)}</div>` : ""}
      ${prop.editable ? `<div class="prop-editor">${editorHtml(prop)}</div>` : ""}`;
    box.appendChild(row);
    if (prop.editable) wireEditor(row, ctx, prop);
  }
  updateEditbar();
}

function updateEditbar() {
  const count = state.dirty.size;
  el("props-save").disabled = count === 0;
  el("props-reset").disabled = count === 0;
  el("props-dirty").textContent = count ? `${count} 项未保存` : "";
}

async function saveProperties() {
  if (!state.dirty.size) return;
  const edits = [...state.dirty.values()];
  const button = el("props-save");
  button.disabled = true;
  button.textContent = "保存中…";
  try {
    const response = await fetch("/api/props_save", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ edits }),
    });
    const text = await response.text();
    if (!response.ok) throw new Error(text);
    const data = JSON.parse(text);
    state.dirty.clear();
    updateEditbar();
    applyPayload(data);
    if (!data.inspect && state.selected) await loadProps(state.selected);
    toast(`已保存 ${edits.length} 项属性，原文件备份为 .msstyles.bak`);
  } catch (error) {
    toast(String(error));
  } finally {
    button.textContent = "保存属性";
    updateEditbar();
  }
}

function resetProperties() {
  state.dirty.clear();
  updateEditbar();
  if (state.inspect) renderInspect(state.inspect);
  else if (state.selected) loadProps(state.selected);
}

async function loadProps(region) {
  try {
    const data = JSON.parse(
      await call("props", { class: region.class, part: region.part, stateId: region.state })
    );
    el("sel-help").textContent = data.classHelp || "";
    renderProps(data.properties, { class: region.class, part: region.part, state: region.state });
  } catch (error) {
    el("props").innerHTML = `<div class="empty">${escapeHtml(String(error))}</div>`;
  }
}

function escapeHtml(text) {
  return String(text).replace(/[&<>"']/g, (c) => ({
    "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;",
  })[c]);
}

// --- events ----------------------------------------------------------------

function syncSceneTabs() {
  document.querySelectorAll(".scene-tab").forEach((tab) => {
    tab.classList.toggle("active", tab.dataset.scene === state.scene);
  });
}

function syncFrameTabs() {
  document.querySelectorAll(".frame-tab").forEach((tab) => {
    tab.classList.toggle("active", tab.dataset.frame === state.frame);
  });
}

function bind() {
  el("open").addEventListener("click", () => {
    const path = el("path").value.trim();
    if (path) openStyle(path);
  });
  el("path").addEventListener("keydown", (event) => {
    if (event.key === "Enter") el("open").click();
  });
  document.querySelectorAll(".scene-tab").forEach((tab) => {
    tab.addEventListener("click", () => {
      if (!state.summary) return;
      state.selected = null;
      resetInspector();
      sendEvent("scene", -1, -1, { scene: tab.dataset.scene });
    });
  });

  el("props-save").addEventListener("click", saveProperties);
  el("props-reset").addEventListener("click", resetProperties);
  el("preset-select").addEventListener("change", (event) => {
    if (!state.summary) return;
    sendEvent("preset", -1, -1, { value: event.target.value });
  });
  document.querySelectorAll(".frame-tab").forEach((tab) => {
    tab.addEventListener("click", () => {
      if (!state.summary) return;
      state.selected = null;
      sendEvent("frame", -1, -1, { value: tab.dataset.frame });
    });
  });

  window.addEventListener("resize", () => {
    clearTimeout(state.resizeTimer);
    state.resizeTimer = setTimeout(fitStage, 120);
  });

  const stage = el("stage");
  stage.addEventListener("mousemove", (event) => {
    const point = canvasPoint(event);
    if (!point) return;
    const region = regionAt(point.x, point.y);
    if (region) {
      placeBox(el("hover"), region);
      el("status-hover").textContent = describe(region);
    } else {
      el("hover").classList.add("hidden");
      el("status-hover").textContent = "";
    }
    sendEvent("move", point.x, point.y);
  });
  stage.addEventListener("mouseleave", () => {
    el("hover").classList.add("hidden");
    el("status-hover").textContent = "";
    sendEvent("leave", -1, -1);
  });

  stage.addEventListener("mousedown", (event) => {
    const point = canvasPoint(event);
    if (!point) return;
    const region = regionAt(point.x, point.y);
    state.selected = region;
    if (region) placeBox(el("selection"), region);
    sendEvent("down", point.x, point.y);
    startHold();
    event.preventDefault();
  });

  stage.addEventListener("mouseup", (event) => {
    stopHold();
    const point = canvasPoint(event);
    if (!point) return;
    state.loadPropsAfterUp = true;
    sendEvent("up", point.x, point.y);
  });

  el("canvas").addEventListener(
    "wheel",
    (event) => {
      if (!state.payload) return;
      const point = canvasPoint(event);
      if (!point) return;
      event.preventDefault();
      sendEvent("wheel", point.x, point.y, { delta: Math.sign(event.deltaY) });
    },
    { passive: false }
  );

  stage.addEventListener("mouseleave", stopHold);
  window.addEventListener("mouseup", stopHold);

  window.addEventListener("keydown", (event) => {
    if (event.target && ["INPUT", "SELECT", "TEXTAREA"].includes(event.target.tagName)) return;
    if (event.key === "e" || event.key === "E") {
      event.preventDefault();
      sendEvent("key", -1, -1, { key: "e" });
    } else if (event.key === "Escape") {
      state.selected = null;
      resetInspector();
      sendEvent("key", -1, -1, { key: "Escape" });
    }
  });

  bindEditor();
}

function bindEditor() {
  el("open-editor").addEventListener("click", () => openEditor());
  el("editor-close").addEventListener("click", closeEditor);
  el("editor").addEventListener("mousedown", (event) => {
    if (event.target === el("editor")) closeEditor();
  });
  el("editor-select").addEventListener("change", (event) => {
    loadEditorImage(event.target.value).catch((error) => {
      el("editor-status").textContent = String(error);
    });
  });
  for (const key of ["brightness", "contrast", "saturate"]) {
    el(`adj-${key}`).addEventListener("input", () => {
      updateFilterLabels();
      drawEditor();
      drawPreview();
    });
  }
  el("editor-reset").addEventListener("click", () => {
    el("adj-brightness").value = 100;
    el("adj-contrast").value = 100;
    el("adj-saturate").value = 100;
    updateFilterLabels();
    drawEditor();
    drawPreview();
  });
  for (const key of ["m-left", "m-top", "m-right", "m-bottom"]) {
    el(key).addEventListener("change", () => {
      readMarginInputs();
      drawOverlay();
      drawPreview();
    });
  }
  el("editor-file").addEventListener("change", async (event) => {
    const file = event.target.files && event.target.files[0];
    if (!file) return;
    const image = new Image();
    image.src = URL.createObjectURL(file);
    await image.decode();
    editor.image = image;
    editor.width = image.width;
    editor.height = image.height;
    const canvas = el("editor-canvas");
    const overlay = el("editor-overlay");
    canvas.width = image.width;
    canvas.height = image.height;
    overlay.width = image.width;
    overlay.height = image.height;
    el("editor-size").textContent = `${image.width} × ${image.height}`;
    drawEditor();
    drawOverlay();
    drawPreview();
  });
  el("editor-export").addEventListener("click", exportEditorImage);
  el("editor-save").addEventListener("click", saveEditorImage);

  const overlay = el("editor-overlay");
  overlay.addEventListener("mousedown", (event) => {
    const point = editorPoint(event);
    if (!point) return;
    const { width, height } = editor;
    const distances = [
      ["left", point.x],
      ["right", width - point.x],
      ["top", point.y],
      ["bottom", height - point.y],
    ];
    distances.sort((a, b) => a[1] - b[1]);
    editor.drag = distances[0][0];
    event.preventDefault();
  });
  window.addEventListener("mousemove", (event) => {
    if (!editor.drag) return;
    const point = editorPoint(event);
    if (!point) return;
    const { width, height } = editor;
    if (editor.drag === "left") editor.margins.left = Math.max(0, Math.min(width, Math.round(point.x)));
    if (editor.drag === "right") editor.margins.right = Math.max(0, Math.min(width, Math.round(width - point.x)));
    if (editor.drag === "top") editor.margins.top = Math.max(0, Math.min(height, Math.round(point.y)));
    if (editor.drag === "bottom") editor.margins.bottom = Math.max(0, Math.min(height, Math.round(height - point.y)));
    syncMarginInputs();
    drawOverlay();
    drawPreview();
  });
  window.addEventListener("mouseup", () => {
    editor.drag = null;
  });
  el("props").addEventListener("click", (event) => {
    const button = event.target.closest(".edit-img");
    if (button) openEditor(Number(button.dataset.id));
  });
}

function editorPoint(event) {
  const overlay = el("editor-overlay");
  const rect = overlay.getBoundingClientRect();
  if (!rect.width || !rect.height) return null;
  return {
    x: ((event.clientX - rect.left) / rect.width) * overlay.width,
    y: ((event.clientY - rect.top) / rect.height) * overlay.height,
  };
}

async function boot() {
  bind();
  void initExplorer();
  syncSceneTabs();
  syncFrameTabs();
  if (!tauriInvoke && location.protocol === "file:") {
    toast("请用 cargo run 或 studio serve 启动，而不是直接打开 index.html");
    return;
  }
  try {
    const samples = JSON.parse(await call("samples"));
    const box = el("samples");
    for (const sample of samples) {
      const button = document.createElement("button");
      button.textContent = sample.name;
      button.title = sample.path;
      button.addEventListener("click", () => openStyle(sample.path));
      box.appendChild(button);
    }
    if (samples.length > 0) {
      await openStyle(samples[0].path);
    }
  } catch (error) {
    toast(String(error));
  }
}

boot();

// --- image editor ----------------------------------------------------------
//
// A small canvas editor tailored to msstyles: 9-slice margins with draggable
// guides, live 9-slice preview, colour adjustments and saving straight back
// into the IMAGE resource (server re-premultiplies and replaces one resource).

const editor = {
  id: null,
  image: null,
  width: 0,
  height: 0,
  margins: { left: 0, top: 0, right: 0, bottom: 0 },
  drag: null,
  images: null,
};

function editorFilter() {
  const b = el("adj-brightness").value;
  const c = el("adj-contrast").value;
  const s = el("adj-saturate").value;
  return `brightness(${b}%) contrast(${c}%) saturate(${s}%)`;
}

function updateFilterLabels() {
  el("adj-brightness-v").textContent = el("adj-brightness").value + "%";
  el("adj-contrast-v").textContent = el("adj-contrast").value + "%";
  el("adj-saturate-v").textContent = el("adj-saturate").value + "%";
}

async function openEditor(id) {
  el("editor").classList.remove("hidden");
  try {
    if (!editor.images) {
      const data = JSON.parse(await call("images"));
      editor.images = data.images || [];
      const select = el("editor-select");
      select.innerHTML = "";
      for (const image of editor.images) {
        const option = document.createElement("option");
        option.value = image.id;
        option.textContent = `IMAGE #${image.id} · ${image.width}×${image.height}`;
        select.appendChild(option);
      }
    }
    let target = id;
    if (!target && state.selected) {
      target = await imageIdForSelection();
    }
    if (!target) target = editor.images.length ? editor.images[0].id : null;
    if (!target) {
      el("editor-status").textContent = "这个主题没有可编辑的 IMAGE 资源";
      return;
    }
    el("editor-select").value = String(target);
    await loadEditorImage(target);
    if (state.selected) await marginsFromSelection();
  } catch (error) {
    el("editor-status").textContent = String(error);
  }
}

async function imageIdForSelection() {
  if (!state.selected) return null;
  const data = JSON.parse(
    await call("props", { class: state.selected.class, part: state.selected.part, stateId: state.selected.state })
  );
  const prop = (data.properties || []).find((p) => p.type === "image");
  if (!prop) return null;
  const value = String(prop.value || "").replace("#", "");
  return Number(value) || null;
}

async function marginsFromSelection() {
  if (!state.selected) return;
  const data = JSON.parse(
    await call("props", { class: state.selected.class, part: state.selected.part, stateId: state.selected.state })
  );
  const prop = (data.properties || []).find((p) => p.name === "SIZINGMARGINS" || p.name === "CONTENTMARGINS");
  if (!prop) return;
  const parts = String(prop.value).split(",").map((v) => parseInt(v.trim(), 10) || 0);
  if (parts.length !== 4) return;
  // raw order is left, top, right, bottom
  editor.margins = { left: parts[0], top: parts[1], right: parts[2], bottom: parts[3] };
  syncMarginInputs();
  drawOverlay();
  drawPreview();
}

async function loadEditorImage(id) {
  editor.id = Number(id);
  const data = JSON.parse(await call("image", { id: editor.id }));
  const image = new Image();
  image.src = data.png;
  await image.decode();
  editor.image = image;
  editor.width = data.width;
  editor.height = data.height;
  el("editor-title").textContent = `IMAGE #${editor.id}`;
  el("editor-size").textContent = `${data.width} × ${data.height}`;
  el("editor-canvas").width = data.width;
  el("editor-canvas").height = data.height;
  el("editor-overlay").width = data.width;
  el("editor-overlay").height = data.height;
  editor.margins = { left: 0, top: 0, right: 0, bottom: 0 };
  syncMarginInputs();
  drawEditor();
  drawOverlay();
  drawPreview();
  el("editor-status").textContent = "";
}

function drawEditor() {
  const canvas = el("editor-canvas");
  const ctx = canvas.getContext("2d");
  ctx.clearRect(0, 0, canvas.width, canvas.height);
  ctx.filter = editorFilter();
  ctx.drawImage(editor.image, 0, 0);
  ctx.filter = "none";
}

function syncMarginInputs() {
  el("m-left").value = editor.margins.left;
  el("m-top").value = editor.margins.top;
  el("m-right").value = editor.margins.right;
  el("m-bottom").value = editor.margins.bottom;
}

function readMarginInputs() {
  editor.margins = {
    left: Math.max(0, parseInt(el("m-left").value, 10) || 0),
    top: Math.max(0, parseInt(el("m-top").value, 10) || 0),
    right: Math.max(0, parseInt(el("m-right").value, 10) || 0),
    bottom: Math.max(0, parseInt(el("m-bottom").value, 10) || 0),
  };
}

function drawOverlay() {
  const canvas = el("editor-overlay");
  const ctx = canvas.getContext("2d");
  ctx.clearRect(0, 0, canvas.width, canvas.height);
  const { left, top, right, bottom } = editor.margins;
  ctx.strokeStyle = "#4aa3ff";
  ctx.lineWidth = 1;
  ctx.setLineDash([4, 3]);
  ctx.beginPath();
  if (left > 0) { ctx.moveTo(left + 0.5, 0); ctx.lineTo(left + 0.5, canvas.height); }
  if (right > 0) { ctx.moveTo(canvas.width - right - 0.5, 0); ctx.lineTo(canvas.width - right - 0.5, canvas.height); }
  if (top > 0) { ctx.moveTo(0, top + 0.5); ctx.lineTo(canvas.width, top + 0.5); }
  if (bottom > 0) { ctx.moveTo(0, canvas.height - bottom - 0.5); ctx.lineTo(canvas.width, canvas.height - bottom - 0.5); }
  ctx.stroke();
  ctx.setLineDash([]);
  ctx.fillStyle = "#4aa3ff";
  for (const [x, y] of [[left, top], [canvas.width - right, top], [left, canvas.height - bottom], [canvas.width - right, canvas.height - bottom]]) {
    ctx.fillRect(x - 2, y - 2, 4, 4);
  }
}

// Nine-slice the current image into the preview box.
function drawPreview() {
  const canvas = el("preview-canvas");
  const ctx = canvas.getContext("2d");
  const w = canvas.width;
  const h = canvas.height;
  ctx.clearRect(0, 0, w, h);
  ctx.fillStyle = "#f0f0f0";
  ctx.fillRect(0, 0, w, h);
  if (!editor.image) return;
  const m = editor.margins;
  const iw = editor.width;
  const ih = editor.height;
  const L = Math.min(m.left, iw), R = Math.min(m.right, iw), T = Math.min(m.top, ih), B = Math.min(m.bottom, ih);
  const dst = { x: 10, y: 10, w: w - 20, h: h - 20 };
  ctx.filter = editorFilter();
  const xs = [0, L, iw - R, iw];
  const ys = [0, T, ih - B, ih];
  const dxs = [dst.x, dst.x + L, dst.x + dst.w - R, dst.x + dst.w];
  const dys = [dst.y, dst.y + T, dst.y + dst.h - B, dst.y + dst.h];
  for (let r = 0; r < 3; r++) {
    for (let c = 0; c < 3; c++) {
      const sw = xs[c + 1] - xs[c];
      const sh = ys[r + 1] - ys[r];
      if (sw <= 0 || sh <= 0) continue;
      ctx.drawImage(editor.image, xs[c], ys[r], sw, sh, dxs[c], dys[r], dxs[c + 1] - dxs[c], dys[r + 1] - dys[r]);
    }
  }
  ctx.filter = "none";
}

function exportedPng() {
  const out = document.createElement("canvas");
  out.width = editor.width;
  out.height = editor.height;
  const ctx = out.getContext("2d");
  ctx.filter = editorFilter();
  ctx.drawImage(editor.image, 0, 0);
  ctx.filter = "none";
  return out.toDataURL("image/png");
}

async function saveEditorImage() {
  if (!editor.id) return;
  el("editor-status").textContent = "保存中…";
  try {
    const png = exportedPng();
    const data = JSON.parse(
      await fetch("/api/image_save", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ id: editor.id, png }),
      }).then((r) => {
        if (!r.ok) throw new Error("保存失败：" + r.status);
        return r.text();
      })
    );
    applyPayload(data);
    el("editor-status").textContent = `已保存 IMAGE #${editor.id}（原文件备份为 .msstyles.bak）`;
  } catch (error) {
    el("editor-status").textContent = String(error);
  }
}

function exportEditorImage() {
  const link = document.createElement("a");
  link.download = `image-${editor.id}.png`;
  link.href = exportedPng();
  link.click();
}

function closeEditor() {
  el("editor").classList.add("hidden");
}

// --- VSCode-like file explorer ---------------------------------------------

const fsState = { cache: new Map() };

async function fsList(path) {
  const data = JSON.parse(await call("fs", { path }));
  if (data.error) throw new Error(data.error);
  return data;
}

function iconFor(kind, isDir) {
  switch (kind) {
    case "msstyles": return "🎨";
    case "theme": return "🎨";
    case "dll": return "⚙";
    case "image": return "🖼";
    case "text": return "📄";
    default: return isDir ? "📁" : "📄";
  }
}

function renderEntries(entries, container, depth) {
  for (const entry of entries) {
    const row = document.createElement("div");
    row.className = "tree-row" + (entry.kind === "msstyles" ? " theme" : "");
    row.dataset.path = entry.path;
    row.style.paddingLeft = 6 + depth * 12 + "px";
    const chev = document.createElement("span");
    chev.className = "chev";
    chev.textContent = entry.isDir ? "▸" : "";
    const icon = document.createElement("span");
    icon.className = "icon";
    icon.textContent = iconFor(entry.kind, entry.isDir);
    const name = document.createElement("span");
    name.className = "name";
    name.textContent = entry.name;
    row.append(chev, icon, name);

    const children = document.createElement("div");
    children.className = "tree-children hidden";
    container.append(row, children);

    row.addEventListener("click", async (event) => {
      event.stopPropagation();
      if (entry.isDir) {
        if (!children.classList.contains("hidden")) {
          children.classList.add("hidden");
          chev.textContent = "▸";
          return;
        }
        if (!children.dataset.loaded) {
          try {
            const data = await fsList(entry.path);
            renderEntries(data.entries, children, depth + 1);
            children.dataset.loaded = "1";
          } catch (error) {
            toast(String(error));
            return;
          }
        }
        children.classList.remove("hidden");
        chev.textContent = "▾";
        el("explorer-path").textContent = entry.path;
      } else if (entry.kind === "msstyles") {
        openStyle(entry.path);
      } else if (entry.kind === "theme") {
        toast("这是 .theme 文件，请打开同目录下的 .msstyles 文件");
      }
    });
  }
}

async function loadRoots() {
  try {
    const data = await fsList("");
    el("explorer-tree").innerHTML = "";
    renderEntries(data.entries, el("explorer-tree"), 0);
    el("explorer-path").textContent = "此电脑";
  } catch (error) {
    toast(String(error));
  }
}

function markActivePath(path) {
  document.querySelectorAll(".tree-row.active").forEach((row) => row.classList.remove("active"));
  for (const row of document.querySelectorAll(".tree-row")) {
    if (row.dataset.path === path) {
      row.classList.add("active");
      row.scrollIntoView({ block: "nearest" });
      break;
    }
  }
}

async function initExplorer() {
  el("explorer-toggle").addEventListener("click", () => {
    el("layout").classList.toggle("explorer-hidden");
    setTimeout(fitStage, 60);
  });
  el("explorer-refresh").addEventListener("click", () => {
    fsState.cache.clear();
    void loadRoots();
  });
  await loadRoots();
}
