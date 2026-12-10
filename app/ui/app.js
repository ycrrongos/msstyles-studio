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
  payload: null,
  selected: null,
  inspect: null,
  loadPropsAfterUp: false,
};

function toast(message) {
  const hint = el("hint");
  hint.textContent = message;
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

async function openStyle(path) {
  try {
    const summary = JSON.parse(await call("open_style", { path }));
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
    applyPayload(data);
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

  const box = el("states");
  box.innerHTML = "";
  for (const st of inspect.states) {
    const chip = document.createElement("button");
    chip.className = "chip" + (st.current ? " current" : "");
    chip.textContent = st.name;
    chip.title = `预览 ${st.name} (#${st.id})`;
    chip.addEventListener("click", () => sendEvent("state", -1, -1, { state: st.id }));
    box.appendChild(chip);
  }
  box.classList.remove("hidden");
  renderProps(inspect.properties);
}

function renderProps(properties) {
  const box = el("props");
  if (!properties || properties.length === 0) {
    box.innerHTML = '<div class="empty">这个部件在当前状态没有属性。</div>';
    return;
  }
  box.innerHTML = "";
  for (const prop of properties) {
    const row = document.createElement("div");
    row.className = "prop " + (prop.source || "");
    row.innerHTML = `
      <div class="name">${escapeHtml(prop.name || "#" + prop.nameId)}</div>
      <div class="value">${escapeHtml(prop.value)}</div>
      <div class="meta">
        <span class="badge">${escapeHtml(prop.source)}</span>
        <span>#${prop.nameId}</span>
        <span>${escapeHtml(prop.type)}</span>
      </div>`;
    box.appendChild(row);
  }
}

async function loadProps(region) {
  try {
    const data = JSON.parse(
      await call("props", { class: region.class, part: region.part, stateId: region.state })
    );
    renderProps(data.properties);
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
    event.preventDefault();
  });

  stage.addEventListener("mouseup", (event) => {
    const point = canvasPoint(event);
    if (!point) return;
    state.loadPropsAfterUp = true;
    sendEvent("up", point.x, point.y);
  });

  window.addEventListener("keydown", (event) => {
    if (event.target && event.target.tagName === "INPUT") return;
    if (event.key === "e" || event.key === "E") {
      event.preventDefault();
      sendEvent("key", -1, -1, { key: "e" });
    } else if (event.key === "Escape") {
      state.selected = null;
      resetInspector();
      sendEvent("key", -1, -1, { key: "Escape" });
    }
  });
}

async function boot() {
  bind();
  syncSceneTabs();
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
