// msstyles studio — 预览前端。
// 数据全部来自 Rust：preview 返回一张 PNG（data URL）+ 命中区域 + 文字项，
// 点击/悬停只做坐标命中，不在前端重新解释主题。
//
// 同一份 UI 跑两种壳：Tauri（window.__TAURI__.core.invoke）与
// `studio serve` 的本地 HTTP 模式（fetch /api/<command>）。

const tauriInvoke = window.__TAURI__?.core?.invoke || null;

async function call(command, args = {}) {
  if (tauriInvoke) return tauriInvoke(command, args);
  // Tauri command names map to the HTTP endpoints of `studio serve`.
  const endpoint = command === "open_style" ? "open" : command;
  const query = new URLSearchParams(args).toString();
  const response = await fetch(`/api/${endpoint}${query ? "?" + query : ""}`);
  const text = await response.text();
  if (!response.ok) throw new Error(text);
  return text;
}

const el = (id) => document.getElementById(id);

const state = {
  summary: null,
  scene: "window",
  payload: null,
  selected: null,
};

function toast(message) {
  const hint = el("hint");
  hint.textContent = message;
  hint.classList.remove("hidden");
  clearTimeout(toast.timer);
  toast.timer = setTimeout(() => {
    if (state.payload) hint.classList.add("hidden");
  }, 2600);
}

async function openStyle(path) {
  try {
    const summary = JSON.parse(await call("open_style", { path }));
    state.summary = summary;
    state.selected = null;
    el("path").value = summary.path;
    el("status-file").textContent = summary.path;
    const s = summary.stats;
    el("status-stats").textContent =
      `${summary.platform} · ${s.classes} 类 · ${s.parts} 部件 · ${s.states} 状态 · ${s.properties} 属性 · ${s.colors} 颜色 · ${s.uniqueImages} 图`;
    el("stage-info").textContent = `${summary.platform} · ${s.properties} 条属性`;
    resetInspector();
    await loadScene(state.scene);
  } catch (error) {
    toast(String(error));
  }
}

async function loadScene(scene) {
  state.scene = scene;
  document.querySelectorAll(".scene-tab").forEach((tab) => {
    tab.classList.toggle("active", tab.dataset.scene === scene);
  });
  if (!state.summary) return;
  try {
    const payload = JSON.parse(await call("preview", { scene }));
    state.payload = payload;
    state.selected = null;
    resetInspector();

    const img = el("canvas");
    img.src = payload.png;
    img.width = payload.width;
    img.height = payload.height;
    el("stage").style.width = payload.width + "px";
    el("stage").style.height = payload.height + "px";
    el("hint").classList.add("hidden");
    renderTexts(payload.texts || []);
    el("hover").classList.add("hidden");
    el("selection").classList.add("hidden");
    el("stage-info").textContent =
      `${state.summary.platform} · ${payload.regions.length} 个可点元素 · ${payload.texts.length} 段文字`;
  } catch (error) {
    toast(String(error));
  }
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

function canvasPoint(event) {
  const img = el("canvas");
  const rect = img.getBoundingClientRect();
  if (!state.payload || rect.width === 0) return null;
  const x = ((event.clientX - rect.left) / rect.width) * state.payload.width;
  const y = ((event.clientY - rect.top) / rect.height) * state.payload.height;
  return { x, y };
}

// Topmost region wins: the Rust renderer appends in paint order.
function regionAt(x, y) {
  if (!state.payload) return null;
  const regions = state.payload.regions;
  for (let i = regions.length - 1; i >= 0; i--) {
    const r = regions[i];
    if (x >= r.x && x < r.x + r.w && y >= r.y && y < r.y + r.h) return r;
  }
  return null;
}

function placeBox(box, region) {
  box.style.left = region.x + "px";
  box.style.top = region.y + "px";
  box.style.width = region.w + "px";
  box.style.height = region.h + "px";
  box.classList.remove("hidden");
}

function label(region) {
  const stateName = region.stateName && region.stateName !== "State 0" ? region.stateName : `state ${region.state}`;
  return `${region.class}.${region.partName} · ${stateName}`;
}

async function selectRegion(region) {
  state.selected = region;
  placeBox(el("selection"), region);
  el("sel-title").textContent = `${region.class}.${region.partName}`;
  el("sel-sub").textContent = `${label(region)} · part ${region.part} / state ${region.state}`;
  try {
    const data = JSON.parse(
      await call("props", { class: region.class, part: region.part, stateId: region.state })
    );
    renderProps(data.properties);
  } catch (error) {
    el("props").innerHTML = `<div class="empty">${escapeHtml(String(error))}</div>`;
  }
}

function resetInspector() {
  el("sel-title").textContent = "未选中元素";
  el("sel-sub").textContent = "在预览里悬停高亮，点击选中";
  el("props").innerHTML =
    '<div class="empty">选择一个元素后，这里显示它的全部属性；来源标记表示值来自当前状态、部件状态 0，还是类的 Common 属性。</div>';
  el("selection").classList.add("hidden");
}

function renderProps(properties) {
  const box = el("props");
  if (!properties || properties.length === 0) {
    box.innerHTML = '<div class="empty">这个部件在当前状态没有任何属性。</div>';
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

function escapeHtml(text) {
  return String(text).replace(/[&<>"']/g, (c) => ({
    "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;",
  })[c]);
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
    tab.addEventListener("click", () => loadScene(tab.dataset.scene));
  });

  const stage = el("stage");
  stage.addEventListener("mousemove", (event) => {
    const point = canvasPoint(event);
    if (!point) return;
    const region = regionAt(point.x, point.y);
    if (region) {
      placeBox(el("hover"), region);
      el("status-hover").textContent = label(region);
    } else {
      el("hover").classList.add("hidden");
      el("status-hover").textContent = "";
    }
  });
  stage.addEventListener("mouseleave", () => {
    el("hover").classList.add("hidden");
    el("status-hover").textContent = "";
  });
  stage.addEventListener("click", (event) => {
    const point = canvasPoint(event);
    if (!point) return;
    const region = regionAt(point.x, point.y);
    if (region) selectRegion(region);
  });
}

async function boot() {
  bind();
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
