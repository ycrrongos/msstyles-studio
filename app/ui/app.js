(() => {
  "use strict";

  const $ = (sel) => document.querySelector(sel);
  const $$ = (sel) => Array.from(document.querySelectorAll(sel));

  // ---------- Transport (HTTP serve OR Tauri invoke) ----------
  const hasTauri = Boolean(window.__TAURI__ && window.__TAURI__.core && window.__TAURI__.core.invoke);
  async function tauriInvoke(cmd, args = {}) {
    const raw = await window.__TAURI__.core.invoke(cmd, args);
    return typeof raw === "string" ? JSON.parse(raw) : raw;
  }

  async function apiGet(path, params = {}) {
    if (hasTauri) {
      if (path === "/api/samples") return tauriInvoke("samples");
      if (path === "/api/open") return tauriInvoke("open_style", { path: params.path });
      if (path === "/api/preview") return tauriInvoke("preview", { scene: params.scene || null });
      if (path === "/api/ui") {
        return tauriInvoke("ui_event", {
          event: params.event,
          x: params.x ?? null,
          y: params.y ?? null,
          key: params.key ?? null,
          stateId: params.state ?? null,
          scene: params.scene ?? null,
          value: params.value ?? null,
          delta: params.delta ?? null,
        });
      }
      if (path === "/api/props") {
        return tauriInvoke("props", {
          class: params.class,
          part: params.part,
          stateId: params.stateId,
        });
      }
      if (path === "/api/fs") return tauriInvoke("fs_list", { path: params.path || "" });
      if (path === "/api/images") return tauriInvoke("images");
      if (path === "/api/image") {
        return tauriInvoke("image", { id: Number(params.id), kind: params.kind || "IMAGE" });
      }
    }
    const q = new URLSearchParams();
    for (const [k, v] of Object.entries(params)) {
      if (v !== undefined && v !== null && v !== "") q.set(k, String(v));
    }
    const url = q.toString() ? `${path}?${q}` : path;
    const res = await fetch(url);
    if (!res.ok) throw new Error(await res.text());
    return res.json();
  }

  async function apiPost(path, payload) {
    if (hasTauri) {
      if (path === "/api/props_save") {
        return tauriInvoke("props_save", { edits: JSON.stringify(payload) });
      }
      if (path === "/api/image_save") {
        return tauriInvoke("image_save", {
          id: Number(payload.id),
          png: payload.png,
          kind: payload.kind || "IMAGE",
        });
      }
    }
    const res = await fetch(path, {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify(payload),
    });
    if (!res.ok) throw new Error(await res.text());
    return res.json();
  }

  // ---------- App State ----------
  const state = {
    mode: "preview", // preview | studio | classes
    path: "",
    summary: null,
    preview: null,
    inspect: null,
    dirty: new Map(), // key -> edit object
    cbDirty: new Map(),
    pickMode: false,
    zoom: "fit",
    windowActive: true,
    dragX: 0,
    dragY: 0,
    previewScale: 1,
    images: [],
    assetKind: "ALL",
    selectedClass: null,
    selectedPart: null,
    selectedState: null,
    // Coalesced move event queue (Bug #18 fix)
    moveInFlight: false,
    pendingMove: null,
  };

  let toastTimer = null;
  function toast(msg, kind = "") {
    const el = $("#toast");
    el.textContent = msg;
    el.className = `toast ${kind}`;
    clearTimeout(toastTimer);
    toastTimer = setTimeout(() => el.classList.add("hidden"), 2600);
  }

  // ---------- Mode & Sidebar Switching ----------
  function setMode(mode) {
    state.mode = mode;
    $$(".mode-tab").forEach((b) => b.classList.toggle("active", b.dataset.mode === mode));
    $$(".stage-view").forEach((v) => v.classList.toggle("active", v.id === `view-${mode}`));
    if (mode === "studio" && !studio.loaded && state.images.length) {
      loadStudioAsset(state.images[0].id, state.images[0].kind);
    }
    if (mode === "preview") applyPreviewZoom();
  }

  $$(".mode-tab").forEach((b) => b.addEventListener("click", () => setMode(b.dataset.mode)));

  function setSideTab(side) {
    $$(".side-tab").forEach((b) => b.classList.toggle("active", b.dataset.side === side));
    $$(".side-panel").forEach((p) => p.classList.toggle("active", p.id === `side-${side}`));
  }
  $$(".side-tab").forEach((b) => b.addEventListener("click", () => setSideTab(b.dataset.side)));

  // ---------- File Explorer ----------
  async function loadFs(dirPath = "") {
    try {
      const data = await apiGet("/api/fs", { path: dirPath });
      if (data.error) {
        toast(data.error, "error");
        return;
      }
      $("#fs-path").value = data.path || "";
      const list = $("#fs-list");
      list.innerHTML = "";
      for (const entry of data.entries || []) {
        const el = document.createElement("div");
        el.className = "list-item";
        const icon = entry.isDir ? "📁" : entry.kind === "msstyles" ? "🎨" : "📄";
        el.innerHTML = `<span class="item-main"><span>${icon}</span><span class="item-name">${esc(entry.name)}</span></span>` +
          `<span class="item-meta">${entry.isDir ? "" : fmtBytes(entry.size)}</span>`;
        el.addEventListener("click", () => {
          if (entry.isDir) loadFs(entry.path);
          else if (entry.kind === "msstyles") openTheme(entry.path);
          else toast(`仅支持打开 .msstyles 文件：${entry.name}`);
        });
        list.appendChild(el);
      }
    } catch (e) {
      toast(`读取目录失败：${e.message}`, "error");
    }
  }

  $("#fs-go").addEventListener("click", () => loadFs($("#fs-path").value));
  $("#fs-path").addEventListener("keydown", (e) => { if (e.key === "Enter") loadFs($("#fs-path").value); });
  $("#fs-up").addEventListener("click", () => {
    const cur = $("#fs-path").value.replace(/[\\/]+$/, "");
    const idx = Math.max(cur.lastIndexOf("/"), cur.lastIndexOf("\\"));
    if (idx <= 0) loadFs("/");
    else loadFs(cur.slice(0, idx));
  });

  // ---------- Theme Open & Reset (Bug #17 fix) ----------
  async function openTheme(path) {
    const clean = (path || "").trim();
    if (!clean) return;
    try {
      const summary = await apiGet("/api/open", { path: clean });
      // Reset all stale state from previous theme!
      state.path = clean;
      state.summary = summary;
      state.dirty.clear();
      state.cbDirty.clear();
      state.inspect = null;
      state.images = [];
      state.selectedClass = null;
      state.selectedPart = null;
      state.selectedState = null;
      studio.resetAll();

      $("#path-input").value = clean;
      const fileName = clean.split(/[\\/]/).pop() || clean;
      $("#theme-name").textContent = fileName;
      $("#theme-pill").classList.remove("empty");
      $("#theme-meta").textContent = `${summary.platform || ""} · ${(summary.classes || []).length} 类`;
      $("#class-count").textContent = String((summary.classes || []).length);
      $("#empty-state").classList.add("hidden");
      $("#stage-wrap").classList.remove("hidden");

      renderClassList();
      const [prev, imgs] = await Promise.all([apiGet("/api/preview"), apiGet("/api/images")]);
      applyPreviewPayload(prev, true);
      state.images = imgs.images || [];
      $("#asset-count").textContent = String(state.images.length);
      renderAssetList();
      if (window.StudioBridge && window.StudioBridge.onThemeOpen) window.StudioBridge.onThemeOpen(clean, fileName, summary);
      toast(`已加载主题：${fileName}`, "ok");
    } catch (e) {
      toast(`打开主题失败：${e.message}`, "error");
    }
  }

  $("#btn-open").addEventListener("click", () => openTheme($("#path-input").value));
  $("#path-input").addEventListener("keydown", (e) => { if (e.key === "Enter") openTheme($("#path-input").value); });

  async function loadSamples() {
    try {
      const data = await apiGet("/api/samples");
      const sel = $("#sample-select");
      sel.innerHTML = `<option value="">样本主题...</option>`;
      const list = Array.isArray(data) ? data : (data.samples || []);
      for (const s of list) {
        const opt = document.createElement("option");
        opt.value = s.path;
        opt.textContent = s.name;
        sel.appendChild(opt);
      }
      sel.addEventListener("change", () => { if (sel.value) openTheme(sel.value); });
    } catch (_) {}
  }

  // ---------- Assets Gallery ----------
  function renderAssetList() {
    const q = ($("#asset-search").value || "").trim().toLowerCase();
    const list = $("#asset-list");
    list.innerHTML = "";
    const filtered = state.images.filter((img) => {
      if (state.assetKind !== "ALL" && img.kind !== state.assetKind) return false;
      if (!q) return true;
      return `${img.kind} #${img.id} ${img.width}x${img.height}`.toLowerCase().includes(q);
    });
    for (const img of filtered.slice(0, 600)) {
      const el = document.createElement("div");
      const isActive = studio.loaded && studio.id === img.id && studio.kind === img.kind;
      el.className = `list-item${isActive ? " active" : ""}`;
      const tag = img.kind === "STREAM"
        ? `<span class="tag-stream">ATLAS</span>`
        : `<span class="tag-image">IMG</span>`;
      el.innerHTML = `<span class="item-main">${tag}<span class="item-name">#${img.id}</span></span>` +
        `<span class="item-meta">${img.width}×${img.height}</span>`;
      el.addEventListener("click", () => {
        setMode("studio");
        loadStudioAsset(img.id, img.kind);
      });
      list.appendChild(el);
    }
  }

  $("#asset-search").addEventListener("input", renderAssetList);
  $$("#side-assets .chip").forEach((c) => {
    c.addEventListener("click", () => {
      $$("#side-assets .chip").forEach((x) => x.classList.remove("active"));
      c.classList.add("active");
      state.assetKind = c.dataset.kind;
      renderAssetList();
    });
  });

  // ---------- Class Tree & Classes Browser ----------
  function renderClassList() {
    const q = ($("#class-search").value || "").trim().toLowerCase();
    const list = $("#class-list");
    list.innerHTML = "";
    const classes = (state.summary && state.summary.classes) || [];
    for (const cls of classes) {
      if (q && !cls.name.toLowerCase().includes(q)) continue;
      const el = document.createElement("div");
      el.className = `list-item${state.selectedClass === cls.name ? " active" : ""}`;
      el.innerHTML = `<span class="item-main"><span class="item-name">${esc(cls.name)}</span></span>` +
        `<span class="item-meta">${(cls.parts || []).length}P</span>`;
      el.addEventListener("click", () => {
        state.selectedClass = cls.name;
        renderClassList();
        setMode("classes");
        renderClassParts(cls);
      });
      list.appendChild(el);
    }
  }
  $("#class-search").addEventListener("input", renderClassList);

  function renderClassParts(cls) {
    const partsEl = $("#cb-parts");
    const statesEl = $("#cb-states");
    partsEl.innerHTML = "";
    statesEl.innerHTML = "";
    $("#cb-props").innerHTML = `<div class="ins-empty">请选择部件与状态查看属性</div>`;
    for (const p of cls.parts || []) {
      const el = document.createElement("div");
      el.className = "list-item";
      el.innerHTML = `<span class="item-main"><span class="item-name">${esc(p.name || `Part ${p.id}`)}</span></span><span class="item-meta">#${p.id}</span>`;
      el.addEventListener("click", () => {
        $$("#cb-parts .list-item").forEach((x) => x.classList.remove("active"));
        el.classList.add("active");
        state.selectedPart = p.id;
        renderClassStates(cls.name, p);
      });
      partsEl.appendChild(el);
    }
  }

  function renderClassStates(className, part) {
    const statesEl = $("#cb-states");
    statesEl.innerHTML = "";
    for (const st of part.states || []) {
      const el = document.createElement("div");
      el.className = "list-item";
      el.innerHTML = `<span class="item-main"><span class="item-name">${esc(st.name || `State ${st.id}`)}</span></span><span class="item-meta">#${st.id}</span>`;
      el.addEventListener("click", async () => {
        $$("#cb-states .list-item").forEach((x) => x.classList.remove("active"));
        el.classList.add("active");
        state.selectedState = st.id;
        const data = await apiGet("/api/props", { class: className, part: part.id, stateId: st.id });
        $("#cb-props-title").textContent = `${className} · ${part.name || part.id} · ${st.name || st.id}`;
        state.cbDirty.clear();
        renderElementPreview($("#cb-preview"), className, part.id, st.id);
        renderPropertyList($("#cb-props"), className, part.id, st.id, data.properties || [], state.cbDirty, () => {
          $("#cb-save").classList.toggle("hidden", state.cbDirty.size === 0);
        });
      });
      statesEl.appendChild(el);
    }
  }

  $("#cb-save").addEventListener("click", async () => {
    if (!state.cbDirty.size) return;
    try {
      const data = await apiPost("/api/props_save", { edits: Array.from(state.cbDirty.values()) });
      state.cbDirty.clear();
      $("#cb-save").classList.add("hidden");
      applyPreviewPayload(data, true);
      toast("属性已保存到主题", "ok");
    } catch (e) {
      toast(`保存失败：${e.message}`, "error");
    }
  });

  // ---------- Interactive Preview ----------
  const previewCanvas = $("#preview-canvas");
  const previewCtx = previewCanvas.getContext("2d");

  function applyPreviewPayload(data, forceDraw = false) {
    if (!data) return;
    // Bug #22 fix: skip PNG decoding & DOM text rebuild when server says unchanged
    const changed = forceDraw || data.changed !== false;

    if (data.scene) {
      $$("[data-scene]").forEach((b) => b.classList.toggle("active", b.dataset.scene === data.scene));
    }
    if (data.frame) {
      $$("[data-frame]").forEach((b) => b.classList.toggle("active", b.dataset.frame === data.frame));
    }
    if (data.preset) $("#preset-select").value = data.preset;
    if (data.metrics) $("#status-metrics").textContent = data.metrics;
    if (data.widget !== undefined) {
      $("#status-hover").textContent = data.widget
        ? `当前控件：${data.widget}（按 E 键或开启「点选检查」编辑属性）`
        : "悬停控件查看部件，按 E 键或开启「点选检查」编辑属性";
    }

    if (changed && data.preview && data.preview.png) {
      state.preview = data.preview;
      const img = new Image();
      img.onload = () => {
        previewCanvas.width = data.preview.width;
        previewCanvas.height = data.preview.height;
        previewCtx.clearRect(0, 0, previewCanvas.width, previewCanvas.height);
        previewCtx.drawImage(img, 0, 0);
        renderTextLayer(data.preview.texts || []);
        applyPreviewZoom();
      };
      img.src = data.preview.png;
    }

    if (data.inspect !== undefined) {
      const prevKey = state.inspect ? `${state.inspect.class}:${state.inspect.part}:${state.inspect.state}` : "";
      const nextKey = data.inspect ? `${data.inspect.class}:${data.inspect.part}:${data.inspect.state}` : "";
      if (prevKey !== nextKey || forceDraw) {
        state.inspect = data.inspect;
        renderInspector();
      }
    }
    if (typeof data.windowActive === "boolean") {
      state.windowActive = data.windowActive;
      $$("[data-win-active]").forEach((b) => b.classList.toggle("active", (b.dataset.winActive === "true") === data.windowActive));
    }
    if (typeof data.windowMaximized === "boolean") {
      state.windowMaximized = data.windowMaximized;
    }
    if (window.StudioBridge && window.StudioBridge.onPreviewPayload) {
      window.StudioBridge.onPreviewPayload(data);
    }
  }

  function renderTextLayer(texts) {
    const layer = $("#text-layer");
    layer.innerHTML = "";
    for (const t of texts) {
      const span = document.createElement("span");
      span.className = "text-item";
      span.textContent = t.text;
      span.style.left = `${t.x}px`;
      span.style.top = `${t.y}px`;
      span.style.width = `${Math.max(1, t.w || 120)}px`;
      span.style.height = `${Math.max(1, t.h || 16)}px`;
      span.style.color = t.color;
      span.style.fontSize = `${t.size || 12}px`;
      if (t.bold) span.style.fontWeight = "600";
      span.style.justifyContent =
        t.align === "center" ? "center" : t.align === "right" ? "flex-end" : "flex-start";
      layer.appendChild(span);
    }
  }

  function applyPreviewZoom() {
    const wrap = $("#stage-wrap");
    const vp = $("#preview-viewport");
    if (!state.preview || wrap.classList.contains("hidden")) return;
    const tbH = $("#win-taskbar")?.offsetHeight || 40;
    wrap.classList.toggle("is-maximized", Boolean(state.windowMaximized));
    if (state.windowMaximized) {
      // Real Windows maximize: backend rendered at exact 1:1 work-area size with zero shadow/border.
      state.previewScale = 1;
      wrap.style.position = "absolute";
      wrap.style.left = "0px";
      wrap.style.top = "0px";
      wrap.style.transform = "none";
      if (window.StudioBridge && window.StudioBridge.onZoom) window.StudioBridge.onZoom(1);
      return;
    }
    wrap.style.position = "";
    wrap.style.left = "";
    wrap.style.top = "";
    let scale = 1;
    if (state.zoom === "fit") {
      const availW = Math.max(200, vp.clientWidth - 80);
      const availH = Math.max(200, vp.clientHeight - tbH - 20);
      scale = Math.min(1, availW / state.preview.width, availH / state.preview.height);
    } else {
      scale = Number(state.zoom) || 1;
    }
    state.previewScale = scale;
    wrap.style.transform = `translate(${state.dragX}px, ${state.dragY - Math.round(tbH / 2)}px) scale(${scale})`;
    if (window.StudioBridge && window.StudioBridge.onZoom) window.StudioBridge.onZoom(scale);
  }
  window.addEventListener("resize", applyPreviewZoom);

  function canvasCoords(evt) {
    const rect = previewCanvas.getBoundingClientRect();
    const sx = previewCanvas.width / rect.width;
    const sy = previewCanvas.height / rect.height;
    return {
      x: Math.round((evt.clientX - rect.left) * sx),
      y: Math.round((evt.clientY - rect.top) * sy),
    };
  }

  async function sendUi(params) {
    if (!state.path) return;
    try {
      const data = await apiGet("/api/ui", params);
      applyPreviewPayload(data);
    } catch (_) {}
  }

  // Bug #18 fix: coalesce move events so latest pointer position is never dropped
  async function sendMove(x, y) {
    if (!state.path) return;
    if (state.moveInFlight) {
      state.pendingMove = { x, y };
      return;
    }
    state.moveInFlight = true;
    try {
      const data = await apiGet("/api/ui", { event: "move", x, y });
      applyPreviewPayload(data);
    } catch (_) {
    } finally {
      state.moveInFlight = false;
      if (state.pendingMove) {
        const next = state.pendingMove;
        state.pendingMove = null;
        sendMove(next.x, next.y);
      }
    }
  }

  previewCanvas.addEventListener("mousemove", (e) => {
    const { x, y } = canvasCoords(e);
    sendMove(x, y);
  });
  previewCanvas.addEventListener("mouseleave", () => sendUi({ event: "leave" }));
  previewCanvas.addEventListener("mousedown", async (e) => {
    const { x, y } = canvasCoords(e);
    if (!state.pickMode && window.StudioBridge && window.StudioBridge.tryStartDrag && window.StudioBridge.tryStartDrag(e, x, y)) {
      return;
    }
    if (!state.windowActive) {
      sendUi({ event: "active", value: "true" });
    }
    if (state.pickMode) {
      await sendUi({ event: "move", x, y });
      await sendUi({ event: "key", key: "e" });
      return;
    }
    sendUi({ event: "down", x, y });
  });
  previewCanvas.addEventListener("mouseup", (e) => {
    if (state.pickMode) return;
    const { x, y } = canvasCoords(e);
    if (window.StudioBridge && window.StudioBridge.onCanvasMouseUp && window.StudioBridge.onCanvasMouseUp(x, y)) {
      sendUi({ event: "up", x, y });
      return;
    }
    sendUi({ event: "up", x, y });
  });
  previewCanvas.addEventListener("dblclick", (e) => {
    if (state.pickMode) return;
    const { x, y } = canvasCoords(e);
    if (window.StudioBridge && window.StudioBridge.onCanvasDblClick) {
      window.StudioBridge.onCanvasDblClick(x, y);
    }
  });
  previewCanvas.addEventListener("wheel", (e) => {
    if (!state.path) return;
    e.preventDefault();
    const { x, y } = canvasCoords(e);
    sendUi({ event: "wheel", x, y, delta: e.deltaY > 0 ? 1 : -1 });
  }, { passive: false });

  $$("[data-scene]").forEach((b) => b.addEventListener("click", () => sendUi({ event: "scene", scene: b.dataset.scene })));
  $$("[data-frame]").forEach((b) => b.addEventListener("click", () => sendUi({ event: "frame", value: b.dataset.frame })));
  $("#preset-select").addEventListener("change", (e) => sendUi({ event: "preset", value: e.target.value }));
  $("#btn-reset-ui").addEventListener("click", () => sendUi({ event: "reset" }));
  $("#btn-pick-mode").addEventListener("click", () => {
    state.pickMode = !state.pickMode;
    $("#btn-pick-mode").classList.toggle("active", state.pickMode);
    $("#stage-wrap").classList.toggle("pick-mode", state.pickMode);
  });
  $("#zoom-select").addEventListener("change", (e) => { state.zoom = e.target.value; applyPreviewZoom(); });
  $("#stage-bg").addEventListener("change", (e) => {
    $("#preview-viewport").className = `preview-viewport bg-${e.target.value}`;
  });

  // Keyboard shortcuts
  window.addEventListener("keydown", (e) => {
    if (e.target && (e.target.tagName === "INPUT" || e.target.tagName === "TEXTAREA" || e.target.tagName === "SELECT")) return;
    if (state.mode === "preview" && (e.key === "e" || e.key === "E" || e.key === "Escape")) {
      sendUi({ event: "key", key: e.key });
    } else if (state.mode === "studio" && (e.ctrlKey || e.metaKey)) {
      if (e.key.toLowerCase() === "z") { e.preventDefault(); studio.undo(); }
      if (e.key.toLowerCase() === "y") { e.preventDefault(); studio.redo(); }
    }
  });

  // ---------- Right Property Inspector ----------
  async function renderElementPreview(container, className, part, stateId) {
    if (!container || !state.path) return;
    container.classList.remove("hidden");
    container.innerHTML = `<div class="ins-prev-loading">正在加载元素贴图预览...</div>`;
    try {
      const data = await apiGet("/api/element_preview", { class: className, part, stateId });
      const resList = data.resources || [];
      let html = "";
      if (data.renderedPng) {
        html += `<div class="ins-prev-main">
          <div class="ins-prev-label">渲染效果 <span class="muted">${data.width}×${data.height}</span></div>
          <div class="ins-prev-checker"><img src="${data.renderedPng}" alt="preview" /></div>
        </div>`;
      }
      if (resList.length) {
        html += `<div class="ins-prev-res-list">`;
        for (const r of resList) {
          const badge = r.kind === "STREAM" ? `<span class="tag-stream">ATLAS</span>` : `<span class="tag-image">IMG</span>`;
          html += `<div class="ins-prev-res-item" data-open-kind="${r.kind}" data-open-id="${r.id}" title="点击在图像工坊中编辑 ${r.kind} #${r.id}">
            <div class="ins-prev-thumb"><img src="${r.png}" alt="#${r.id}" /></div>
            <div class="ins-prev-meta">${badge} <b>#${r.id}</b><div class="muted">${esc(r.propName)} · ${r.width}×${r.height}</div></div>
          </div>`;
        }
        html += `</div>`;
      }
      if (!html) {
        html = `<div class="ins-prev-empty">此元素无图像贴图（纯颜色 / 指标属性）</div>`;
      }
      container.innerHTML = html;
      container.querySelectorAll("[data-open-id]").forEach((el) => {
        el.addEventListener("click", () => {
          setMode("studio");
          loadStudioAsset(Number(el.dataset.openId), el.dataset.openKind || "IMAGE");
        });
      });
    } catch (_) {
      container.classList.add("hidden");
    }
  }

  function renderInspector() {
    const ins = state.inspect;
    const statesBox = $("#ins-states");
    const prevBox = $("#ins-preview");
    const propsBox = $("#ins-props");
    if (!ins) {
      $("#ins-title").textContent = "属性检查器";
      $("#ins-sub").textContent = "按 E 键或开启「点选检查」点击控件";
      $("#ins-close").classList.add("hidden");
      statesBox.classList.add("hidden");
      if (prevBox) { prevBox.classList.add("hidden"); prevBox.innerHTML = ""; }
      propsBox.innerHTML = `<div class="ins-empty"><p>将鼠标移到预览中的任意控件上，按 <code>E</code> 键，或点击工具栏的「点选检查」后直接点击控件，即可在此编辑颜色、边距、枚举与跳转编辑贴图。</p></div>`;
      updateDirtyFooter();
      return;
    }

    $("#ins-title").textContent = `${ins.class} · ${ins.partName || `Part ${ins.part}`}`;
    $("#ins-sub").textContent = ins.classHelp || `部件 #${ins.part} / 状态 #${ins.state}`;
    $("#ins-close").classList.remove("hidden");

    statesBox.classList.remove("hidden");
    statesBox.innerHTML = "";
    for (const st of ins.states || []) {
      const chip = document.createElement("button");
      chip.className = `chip${st.current ? " active" : ""}`;
      chip.textContent = st.zh ? `${st.name} (${st.zh})` : st.name;
      chip.addEventListener("click", () => sendUi({ event: "state", state: st.id }));
      statesBox.appendChild(chip);
    }

    renderElementPreview(prevBox, ins.class, ins.part, ins.state);
    renderPropertyList(propsBox, ins.class, ins.part, ins.state, ins.properties || [], state.dirty, updateDirtyFooter);
    updateDirtyFooter();
  }

  $("#ins-close").addEventListener("click", () => sendUi({ event: "key", key: "Escape" }));
  $("#ins-search").addEventListener("input", () => { if (state.inspect) renderInspector(); });

  function updateDirtyFooter() {
    const n = state.dirty.size;
    $("#ins-footer").classList.toggle("hidden", n === 0);
    $("#ins-dirty-count").textContent = `${n} 项未保存`;
  }

  $("#ins-discard").addEventListener("click", () => {
    state.dirty.clear();
    renderInspector();
  });

  $("#ins-save").addEventListener("click", async () => {
    if (!state.dirty.size) return;
    try {
      const data = await apiPost("/api/props_save", { edits: Array.from(state.dirty.values()) });
      state.dirty.clear();
      applyPreviewPayload(data, true);
      toast("属性修改已保存到主题", "ok");
    } catch (e) {
      toast(`保存属性失败：${e.message}`, "error");
    }
  });

  function renderPropertyList(container, className, part, stateId, props, dirtyMap, onDirtyChange) {
    const q = container.id === "ins-props" ? ($("#ins-search").value || "").trim().toLowerCase() : "";
    container.innerHTML = "";
    for (const p of props) {
      const helpText = p.help || p.valueZh || p.zh || "";
      if (q && !`${p.name} ${p.type} ${helpText}`.toLowerCase().includes(q)) continue;
      const key = `${className}:${part}:${stateId}:${p.nameId}`;
      const row = document.createElement("div");
      row.className = `prop-row${dirtyMap.has(key) ? " dirty" : ""}`;
      row.innerHTML = `<div class="prop-top"><span class="prop-name">${esc(p.name)}</span><span class="prop-src">${esc(p.source || p.type)}</span></div>` +
        (helpText ? `<div class="prop-help">${esc(helpText)}</div>` : "");

      const editor = document.createElement("div");
      editor.className = "prop-editor";

      const markDirty = (val) => {
        dirtyMap.set(key, { class: className, part, state: stateId, nameId: p.nameId, type: p.type, value: val });
        row.classList.add("dirty");
        onDirtyChange();
      };

      const rawVal = p.raw !== undefined && p.raw !== null ? p.raw : p.value;
      const curVal = dirtyMap.has(key) ? dirtyMap.get(key).value : rawVal;

      if (p.type === "color") {
        const hex = String(curVal || "#000000").slice(0, 7);
        const picker = document.createElement("input");
        picker.type = "color";
        picker.value = /^#[0-9a-fA-F]{6}$/.test(hex) ? hex : "#000000";
        const txt = document.createElement("input");
        txt.className = "input xs";
        txt.style.width = "88px";
        txt.value = hex;
        picker.addEventListener("input", () => { txt.value = picker.value; markDirty(picker.value); });
        txt.addEventListener("change", () => { picker.value = txt.value; markDirty(txt.value); });
        editor.append(picker, txt);
      } else if (p.type === "bool") {
        const chk = document.createElement("input");
        chk.type = "checkbox";
        chk.checked = Boolean(curVal);
        chk.addEventListener("change", () => markDirty(chk.checked));
        const lbl = document.createElement("span");
        lbl.textContent = chk.checked ? "开启 (true)" : "关闭 (false)";
        chk.addEventListener("change", () => { lbl.textContent = chk.checked ? "开启 (true)" : "关闭 (false)"; });
        editor.append(chk, lbl);
      } else if (p.type === "int" || p.type === "enum" || p.type === "font") {
        if (p.options && p.options.length) {
          const sel = document.createElement("select");
          sel.className = "select xs";
          for (const opt of p.options) {
            const o = document.createElement("option");
            o.value = opt.value;
            o.textContent = opt.label || opt.name || String(opt.value);
            if (Number(curVal) === Number(opt.value)) o.selected = true;
            sel.appendChild(o);
          }
          sel.addEventListener("change", () => markDirty(Number(sel.value)));
          editor.append(sel);
        } else {
          const num = document.createElement("input");
          num.className = "input xs num";
          num.type = "number";
          num.value = Number(curVal) || 0;
          num.addEventListener("change", () => markDirty(Number(num.value) || 0));
          editor.append(num);
        }
      } else if (p.type === "margins" || p.type === "rect") {
        const arr = Array.isArray(curVal) ? [...curVal] : [0, 0, 0, 0];
        const labels = ["左", "上", "右", "下"];
        labels.forEach((lb, idx) => {
          const inp = document.createElement("input");
          inp.className = "input xs num";
          inp.style.width = "50px";
          inp.type = "number";
          inp.title = lb;
          inp.value = arr[idx] ?? 0;
          inp.addEventListener("change", () => {
            arr[idx] = Number(inp.value) || 0;
            markDirty([...arr]);
          });
          editor.append(inp);
        });
      } else if (p.type === "image" || p.type === "stream") {
        const resId = Number(curVal) || 0;
        const kind = p.type === "stream" ? "STREAM" : "IMAGE";
        const exists = state.images.some((it) => it.id === resId && it.kind === kind);
        const num = document.createElement("input");
        num.className = "input xs num";
        num.type = "number";
        num.value = resId;
        num.addEventListener("change", () => markDirty(Number(num.value) || 0));
        const btn = document.createElement("button");
        if (exists) {
          btn.className = "btn xs primary";
          btn.textContent = `在图像工坊编辑 #${resId}`;
          btn.addEventListener("click", () => {
            setMode("studio");
            loadStudioAsset(resId, kind);
          });
        } else {
          btn.className = "btn xs";
          btn.disabled = true;
          btn.title = "此属性引用的高 DPI / 占位资源 ID 未打包在当前 .msstyles 文件中";
          btn.textContent = `未包含资源 #${resId}`;
        }
        editor.append(num, btn);
      } else {
        const span = document.createElement("span");
        span.className = "muted";
        span.style.fontFamily = "var(--mono)";
        span.textContent = typeof curVal === "object" ? JSON.stringify(curVal) : String(curVal ?? "");
        editor.append(span);
      }

      row.appendChild(editor);
      container.appendChild(row);
    }
    if (!container.children.length) {
      container.innerHTML = `<div class="ins-empty">没有匹配的属性</div>`;
    }
  }

  // =========================================================================
  // WEB IMAGE EDITING STUDIO
  // =========================================================================
  const stCanvas = $("#st-canvas");
  const stCtx = stCanvas.getContext("2d", { willReadFrequently: true });
  const stOverlay = $("#st-overlay");
  const stOctx = stOverlay.getContext("2d");

  const studio = {
    loaded: false,
    id: 0,
    kind: "IMAGE",
    origData: null, // ImageData of original theme image
    usage: null,
    zoom: 2,
    tool: "view", // view | wand | crop | brush | eraser | eyedrop | slice | frames | round
    history: [],
    histIdx: -1,
    // Tool settings
    wandTol: 32,
    wandFeather: 1,
    wandContiguous: true,
    brushSize: 6,
    brushColor: "#7cc7f8",
    brushAlpha: 1,
    cropRect: null, // {x, y, w, h}
    frameCount: 1,
    frameVertical: true,
    activeFrame: -1, // -1 means full image
    roundRadius: 8,
    roundBorder: 1,
    roundBorderColor: "#7cc7f8",
    // Dragging state
    dragging: false,
    dragStart: null,

    resetAll() {
      this.loaded = false;
      this.id = 0;
      this.kind = "IMAGE";
      this.origData = null;
      this.usage = null;
      this.history = [];
      this.histIdx = -1;
      this.cropRect = null;
      this.activeFrame = -1;
      stCanvas.width = 1;
      stCanvas.height = 1;
      stOverlay.width = 1;
      stOverlay.height = 1;
      $("#studio-title").textContent = "未选择图像资源";
      $("#studio-dims").textContent = "";
      $("#st-refs").textContent = "暂无引用信息";
      this.syncButtons();
    },

    pushHistory() {
      if (!this.loaded) return;
      const snap = stCtx.getImageData(0, 0, stCanvas.width, stCanvas.height);
      this.history = this.history.slice(0, this.histIdx + 1);
      this.history.push(snap);
      if (this.history.length > 30) this.history.shift();
      this.histIdx = this.history.length - 1;
      this.syncButtons();
      this.updateDims();
      draw9SlicePreview();
      drawOverlay();
    },

    restoreSnap(snap) {
      stCanvas.width = snap.width;
      stCanvas.height = snap.height;
      stOverlay.width = snap.width;
      stOverlay.height = snap.height;
      stCtx.putImageData(snap, 0, 0);
      this.updateDims();
      applyStudioZoom();
      draw9SlicePreview();
      drawOverlay();
    },

    undo() {
      if (this.histIdx > 0) {
        this.histIdx--;
        this.restoreSnap(this.history[this.histIdx]);
        this.syncButtons();
      }
    },

    redo() {
      if (this.histIdx < this.history.length - 1) {
        this.histIdx++;
        this.restoreSnap(this.history[this.histIdx]);
        this.syncButtons();
      }
    },

    syncButtons() {
      $("#st-undo").disabled = this.histIdx <= 0;
      $("#st-redo").disabled = this.histIdx < 0 || this.histIdx >= this.history.length - 1;
      $("#st-reset").disabled = !this.loaded;
      $("#st-export").disabled = !this.loaded;
      $("#st-save").disabled = !this.loaded;
    },

    updateDims() {
      if (!this.loaded) return;
      $("#studio-dims").textContent = `${stCanvas.width} × ${stCanvas.height} px`;
      $("#rs-w").value = stCanvas.width;
      $("#rs-h").value = stCanvas.height;
    },
  };

  async function loadStudioAsset(id, kind = "IMAGE") {
    try {
      const data = await apiGet("/api/image", { id, kind });
      const img = new Image();
      img.onload = () => {
        studio.loaded = true;
        studio.id = data.id;
        studio.kind = data.kind || kind;
        studio.usage = data.usage || null;
        studio.cropRect = null;
        studio.activeFrame = -1;

        stCanvas.width = img.width;
        stCanvas.height = img.height;
        stOverlay.width = img.width;
        stOverlay.height = img.height;
        stCtx.clearRect(0, 0, img.width, img.height);
        stCtx.drawImage(img, 0, 0);
        studio.origData = stCtx.getImageData(0, 0, img.width, img.height);
        studio.history = [stCtx.getImageData(0, 0, img.width, img.height)];
        studio.histIdx = 0;

        $("#studio-title").textContent = `${studio.kind} #${studio.id}`;
        studio.updateDims();
        studio.syncButtons();

        // Populate margins & frame layout from theme usage metadata
        if (studio.usage) {
          studio.frameCount = studio.usage.imageCount || 1;
          studio.frameVertical = studio.usage.vertical !== false;
          if (Array.isArray(studio.usage.margins)) {
            $("#m-l").value = studio.usage.margins[0];
            $("#m-t").value = studio.usage.margins[1];
            $("#m-r").value = studio.usage.margins[2];
            $("#m-b").value = studio.usage.margins[3];
          }
          const refsEl = $("#st-refs");
          const refs = studio.usage.refs || [];
          refsEl.innerHTML = refs.length
            ? refs.map((r) => `<div class="ref-pill">${esc(r.class)}.${esc(r.partName || r.part)} (${esc(r.stateName || r.state)})</div>`).join("")
            : "暂无引用信息";
        }

        fitStudioZoom();
        renderToolOptions();
        draw9SlicePreview();
        drawOverlay();
        renderAssetList();
        resetColorSliders();
      };
      img.src = data.png;
    } catch (e) {
      toast(`加载图像失败：${e.message}`, "error");
    }
  }

  function applyStudioZoom() {
    if (!studio.loaded) return;
    const w = Math.max(1, Math.round(stCanvas.width * studio.zoom));
    const h = Math.max(1, Math.round(stCanvas.height * studio.zoom));
    stCanvas.style.width = `${w}px`;
    stCanvas.style.height = `${h}px`;
    stOverlay.style.width = `${w}px`;
    stOverlay.style.height = `${h}px`;
    $("#st-zoom-lbl").textContent = `${Math.round(studio.zoom * 100)}%`;
  }

  function fitStudioZoom() {
    if (!studio.loaded) return;
    const vp = $("#st-viewport");
    const availW = Math.max(120, vp.clientWidth - 48);
    const availH = Math.max(120, vp.clientHeight - 48);
    const z = Math.min(8, Math.max(0.25, Math.min(availW / stCanvas.width, availH / stCanvas.height)));
    studio.zoom = z >= 1 ? Math.floor(z * 2) / 2 : Number(z.toFixed(2));
    applyStudioZoom();
  }

  $("#st-zoom-in").addEventListener("click", () => { studio.zoom = Math.min(16, studio.zoom * 1.5); applyStudioZoom(); });
  $("#st-zoom-out").addEventListener("click", () => { studio.zoom = Math.max(0.2, studio.zoom / 1.5); applyStudioZoom(); });
  $("#st-zoom-fit").addEventListener("click", fitStudioZoom);
  $("#st-bg").addEventListener("change", (e) => { $("#st-viewport").className = `st-viewport bg-${e.target.value}`; });
  $("#st-undo").addEventListener("click", () => studio.undo());
  $("#st-redo").addEventListener("click", () => studio.redo());
  $("#st-reset").addEventListener("click", () => {
    if (!studio.origData) return;
    studio.restoreSnap(new ImageData(new Uint8ClampedArray(studio.origData.data), studio.origData.width, studio.origData.height));
    studio.pushHistory();
    toast("已恢复原图");
  });

  // Import external image (Bug #20 fix: revokeObjectURL & reset input)
  $("#st-import").addEventListener("change", (e) => {
    const file = e.target.files && e.target.files[0];
    e.target.value = "";
    if (!file || !studio.loaded) return;
    const url = URL.createObjectURL(file);
    const img = new Image();
    img.onload = () => {
      URL.revokeObjectURL(url);
      const mode = $("#st-fit-mode").value;
      const targetRect = studio.activeFrame >= 0 ? getFrameRect(studio.activeFrame) : { x: 0, y: 0, w: stCanvas.width, h: stCanvas.height };
      if (mode === "native" && studio.activeFrame < 0) {
        stCanvas.width = img.width;
        stCanvas.height = img.height;
        stOverlay.width = img.width;
        stOverlay.height = img.height;
        stCtx.clearRect(0, 0, img.width, img.height);
        stCtx.drawImage(img, 0, 0);
      } else {
        stCtx.save();
        stCtx.beginPath();
        stCtx.rect(targetRect.x, targetRect.y, targetRect.w, targetRect.h);
        stCtx.clip();
        stCtx.clearRect(targetRect.x, targetRect.y, targetRect.w, targetRect.h);
        if (mode === "stretch") {
          stCtx.drawImage(img, targetRect.x, targetRect.y, targetRect.w, targetRect.h);
        } else if (mode === "contain") {
          const s = Math.min(targetRect.w / img.width, targetRect.h / img.height);
          const dw = img.width * s, dh = img.height * s;
          stCtx.drawImage(img, targetRect.x + (targetRect.w - dw) / 2, targetRect.y + (targetRect.h - dh) / 2, dw, dh);
        } else {
          // cover
          const s = Math.max(targetRect.w / img.width, targetRect.h / img.height);
          const dw = img.width * s, dh = img.height * s;
          stCtx.drawImage(img, targetRect.x + (targetRect.w - dw) / 2, targetRect.y + (targetRect.h - dh) / 2, dw, dh);
        }
        stCtx.restore();
      }
      studio.pushHistory();
      applyStudioZoom();
      toast(studio.activeFrame >= 0 ? `已导入到第 ${studio.activeFrame + 1} 帧` : "已导入外部图片", "ok");
    };
    img.onerror = () => { URL.revokeObjectURL(url); toast("图片读取失败", "error"); };
    img.src = url;
  });

  // Export PNG
  $("#st-export").addEventListener("click", () => {
    if (!studio.loaded) return;
    const a = document.createElement("a");
    a.href = stCanvas.toDataURL("image/png");
    a.download = `${studio.kind.toLowerCase()}_${studio.id}.png`;
    a.click();
  });

  // Save back to .msstyles
  $("#st-save").addEventListener("click", async () => {
    if (!studio.loaded) return;
    try {
      const png = stCanvas.toDataURL("image/png");
      const data = await apiPost("/api/image_save", { id: studio.id, kind: studio.kind, png });
      studio.origData = stCtx.getImageData(0, 0, stCanvas.width, stCanvas.height);
      applyPreviewPayload(data, true);
      toast(`已保存 ${studio.kind} #${studio.id} 到主题并刷新预览`, "ok");
    } catch (e) {
      toast(`保存图像失败：${e.message}`, "error");
    }
  });

  // Tool Selection
  $$(".tool-btn").forEach((b) => {
    b.addEventListener("click", () => {
      $$(".tool-btn").forEach((x) => x.classList.remove("active"));
      b.classList.add("active");
      studio.tool = b.dataset.tool;
      renderToolOptions();
      drawOverlay();
    });
  });

  const TOOL_HINTS = {
    view: "浏览模式：使用右侧缩放或滚动查看像素细节",
    wand: "魔棒抠图：在画布上点击背景色即可一键抠除透明（支持容差与羽化）",
    crop: "裁切工具：在画布上拖选保留区域，然后点击右侧「应用裁切」",
    brush: "画笔工具：按住左键在画布上绘制",
    eraser: "橡皮擦：按住左键将像素擦除为完全透明",
    eyedrop: "吸管工具：点击画布吸取颜色到画笔与着色器",
    slice: "九宫格边距：调整左/上/右/下边距实时查看不同尺寸拉伸效果",
    frames: "帧图切片：设置帧数与方向，点击某帧可单独导入、调色或抠图",
    round: "假圆角蒙版：一键裁出抗锯齿透明圆角与描边，专为 Win10 假圆角与圆角控件设计",
  };

  function renderToolOptions() {
    $("#tool-hint").textContent = TOOL_HINTS[studio.tool] || "";
    const box = $("#tool-opts-body");
    if (studio.tool === "wand") {
      box.innerHTML = `<div class="form-grid">
        <label>容差 <span id="opt-tol-v">${studio.wandTol}</span><input id="opt-tol" type="range" min="0" max="120" value="${studio.wandTol}" /></label>
        <label>边缘羽化 <span id="opt-fea-v">${studio.wandFeather}px</span><input id="opt-fea" type="range" min="0" max="6" value="${studio.wandFeather}" /></label>
        <label class="inline"><input id="opt-contig" type="checkbox" ${studio.wandContiguous ? "checked" : ""} /> 仅移除连续区域（关闭则全局色键抠图）</label>
        <button id="opt-auto-corner" class="btn sm">一键按四角背景色抠图</button>
      </div>`;
      $("#opt-tol").oninput = (e) => { studio.wandTol = Number(e.target.value); $("#opt-tol-v").textContent = studio.wandTol; };
      $("#opt-fea").oninput = (e) => { studio.wandFeather = Number(e.target.value); $("#opt-fea-v").textContent = `${studio.wandFeather}px`; };
      $("#opt-contig").onchange = (e) => { studio.wandContiguous = e.target.checked; };
      $("#opt-auto-corner").onclick = () => {
        if (!studio.loaded) return;
        magicWandCutout(0, 0);
        magicWandCutout(stCanvas.width - 1, 0);
        magicWandCutout(0, stCanvas.height - 1);
        magicWandCutout(stCanvas.width - 1, stCanvas.height - 1);
      };
    } else if (studio.tool === "crop") {
      const r = studio.cropRect || { x: 0, y: 0, w: stCanvas.width, h: stCanvas.height };
      box.innerHTML = `<div class="form-grid">
        <div class="margins-inputs">
          <label>X<input id="cr-x" class="input xs num" type="number" value="${r.x}" /></label>
          <label>Y<input id="cr-y" class="input xs num" type="number" value="${r.y}" /></label>
          <label>W<input id="cr-w" class="input xs num" type="number" value="${r.w}" /></label>
          <label>H<input id="cr-h" class="input xs num" type="number" value="${r.h}" /></label>
        </div>
        <button id="cr-apply" class="btn primary sm">应用裁切</button>
      </div>`;
      $("#cr-apply").onclick = () => {
        if (!studio.loaded) return;
        const x = Math.max(0, Number($("#cr-x").value) || 0);
        const y = Math.max(0, Number($("#cr-y").value) || 0);
        const w = Math.max(1, Math.min(stCanvas.width - x, Number($("#cr-w").value) || stCanvas.width));
        const h = Math.max(1, Math.min(stCanvas.height - y, Number($("#cr-h").value) || stCanvas.height));
        const sub = stCtx.getImageData(x, y, w, h);
        studio.cropRect = null;
        studio.restoreSnap(sub);
        studio.pushHistory();
        toast(`已裁切为 ${w}×${h}`, "ok");
      };
    } else if (studio.tool === "brush" || studio.tool === "eraser") {
      box.innerHTML = `<div class="form-grid">
        <label>笔刷大小 <span id="br-sz-v">${studio.brushSize}px</span><input id="br-sz" type="range" min="1" max="48" value="${studio.brushSize}" /></label>
        ${studio.tool === "brush" ? `<label class="inline">颜色 <input id="br-col" type="color" value="${studio.brushColor}" /></label>` : ""}
      </div>`;
      $("#br-sz").oninput = (e) => { studio.brushSize = Number(e.target.value); $("#br-sz-v").textContent = `${studio.brushSize}px`; };
      if ($("#br-col")) $("#br-col").oninput = (e) => { studio.brushColor = e.target.value; };
    } else if (studio.tool === "frames") {
      box.innerHTML = `<div class="form-grid">
        <div class="row-inline">
          <label class="inline">帧数 <input id="fr-cnt" class="input xs num" type="number" min="1" max="32" value="${studio.frameCount}" /></label>
          <select id="fr-dir" class="select xs">
            <option value="v" ${studio.frameVertical ? "selected" : ""}>纵向排列</option>
            <option value="h" ${!studio.frameVertical ? "selected" : ""}>横向排列</option>
          </select>
        </div>
        <div class="muted">当前选中：${studio.activeFrame < 0 ? "全部整图" : `第 ${studio.activeFrame + 1} 帧（导入/调色仅作用于此帧）`}</div>
        <div class="row-inline">
          <button id="fr-all" class="btn xs">选整图</button>
          <button id="fr-export" class="btn xs">导出当前帧</button>
        </div>
      </div>`;
      $("#fr-cnt").onchange = (e) => { studio.frameCount = Math.max(1, Number(e.target.value) || 1); studio.activeFrame = -1; drawOverlay(); renderToolOptions(); };
      $("#fr-dir").onchange = (e) => { studio.frameVertical = e.target.value === "v"; drawOverlay(); };
      $("#fr-all").onclick = () => { studio.activeFrame = -1; drawOverlay(); renderToolOptions(); };
      $("#fr-export").onclick = () => {
        if (!studio.loaded || studio.activeFrame < 0) return toast("请先在画布上点击选中一帧");
        const r = getFrameRect(studio.activeFrame);
        const tmp = document.createElement("canvas");
        tmp.width = r.w; tmp.height = r.h;
        tmp.getContext("2d").drawImage(stCanvas, r.x, r.y, r.w, r.h, 0, 0, r.w, r.h);
        const a = document.createElement("a");
        a.href = tmp.toDataURL("image/png");
        a.download = `${studio.kind.toLowerCase()}_${studio.id}_frame${studio.activeFrame + 1}.png`;
        a.click();
      };
    } else if (studio.tool === "round") {
      box.innerHTML = `<div class="form-grid">
        <label>圆角半径 <span id="rd-r-v">${studio.roundRadius}px</span><input id="rd-r" type="range" min="1" max="32" value="${studio.roundRadius}" /></label>
        <label>描边宽度 <span id="rd-b-v">${studio.roundBorder}px</span><input id="rd-b" type="range" min="0" max="6" value="${studio.roundBorder}" /></label>
        <label class="inline">描边颜色 <input id="rd-c" type="color" value="${studio.roundBorderColor}" /></label>
        <button id="rd-apply" class="btn primary sm">应用假圆角透明蒙版</button>
      </div>`;
      $("#rd-r").oninput = (e) => { studio.roundRadius = Number(e.target.value); $("#rd-r-v").textContent = `${studio.roundRadius}px`; drawOverlay(); };
      $("#rd-b").oninput = (e) => { studio.roundBorder = Number(e.target.value); $("#rd-b-v").textContent = `${studio.roundBorder}px`; };
      $("#rd-c").oninput = (e) => { studio.roundBorderColor = e.target.value; };
      $("#rd-apply").onclick = applyRoundedMask;
    } else {
      box.innerHTML = `<div class="muted">在左侧工具栏选择「抠图」「裁切」「九宫格」「帧切片」或「假圆角」开始编辑。</div>`;
    }
  }

  function getFrameRect(idx) {
    const n = Math.max(1, studio.frameCount);
    if (studio.frameVertical) {
      const fh = Math.floor(stCanvas.height / n);
      return { x: 0, y: idx * fh, w: stCanvas.width, h: fh };
    } else {
      const fw = Math.floor(stCanvas.width / n);
      return { x: idx * fw, y: 0, w: fw, h: stCanvas.height };
    }
  }

  function studioCoords(e) {
    const rect = stOverlay.getBoundingClientRect();
    return {
      x: Math.floor(((e.clientX - rect.left) / rect.width) * stCanvas.width),
      y: Math.floor(((e.clientY - rect.top) / rect.height) * stCanvas.height),
    };
  }

  stOverlay.addEventListener("mousedown", (e) => {
    if (!studio.loaded) return;
    const pt = studioCoords(e);
    studio.dragging = true;
    studio.dragStart = pt;

    if (studio.tool === "wand") {
      magicWandCutout(pt.x, pt.y);
      studio.dragging = false;
    } else if (studio.tool === "eyedrop") {
      const d = stCtx.getImageData(pt.x, pt.y, 1, 1).data;
      const hex = rgbToHex(d[0], d[1], d[2]);
      studio.brushColor = hex;
      $("#cg-tint").value = hex;
      toast(`已吸取颜色 ${hex} (Alpha ${d[3]})`);
      studio.dragging = false;
    } else if (studio.tool === "frames") {
      const n = Math.max(1, studio.frameCount);
      const idx = studio.frameVertical
        ? Math.min(n - 1, Math.floor((pt.y / stCanvas.height) * n))
        : Math.min(n - 1, Math.floor((pt.x / stCanvas.width) * n));
      studio.activeFrame = idx;
      renderToolOptions();
      drawOverlay();
      studio.dragging = false;
    } else if (studio.tool === "brush" || studio.tool === "eraser") {
      paintDot(pt.x, pt.y);
    }
  });

  stOverlay.addEventListener("mousemove", (e) => {
    if (!studio.dragging || !studio.loaded) return;
    const pt = studioCoords(e);
    if (studio.tool === "brush" || studio.tool === "eraser") {
      paintDot(pt.x, pt.y);
    } else if (studio.tool === "crop") {
      const x = Math.max(0, Math.min(studio.dragStart.x, pt.x));
      const y = Math.max(0, Math.min(studio.dragStart.y, pt.y));
      const w = Math.max(1, Math.abs(pt.x - studio.dragStart.x));
      const h = Math.max(1, Math.abs(pt.y - studio.dragStart.y));
      studio.cropRect = { x, y, w, h };
      renderToolOptions();
      drawOverlay();
    }
  });

  window.addEventListener("mouseup", () => {
    if (!studio.dragging) return;
    studio.dragging = false;
    if (studio.tool === "brush" || studio.tool === "eraser") {
      studio.pushHistory();
    }
  });

  function paintDot(x, y) {
    stCtx.save();
    if (studio.tool === "eraser") {
      stCtx.globalCompositeOperation = "destination-out";
      stCtx.fillStyle = "rgba(0,0,0,1)";
    } else {
      stCtx.globalCompositeOperation = "source-over";
      stCtx.fillStyle = studio.brushColor;
    }
    stCtx.beginPath();
    stCtx.arc(x + 0.5, y + 0.5, studio.brushSize / 2, 0, Math.PI * 2);
    stCtx.fill();
    stCtx.restore();
  }

  // Magic Wand / Chroma-Key Cutout with Feathering
  function magicWandCutout(sx, sy) {
    if (sx < 0 || sy < 0 || sx >= stCanvas.width || sy >= stCanvas.height) return;
    const img = stCtx.getImageData(0, 0, stCanvas.width, stCanvas.height);
    const { width: w, height: h, data: d } = img;
    const si = (sy * w + sx) * 4;
    const tr = d[si], tg = d[si + 1], tb = d[si + 2], ta = d[si + 3];
    if (ta === 0) return;

    const tol = studio.wandTol;
    const tolSq = tol * tol * 3;
    const feather = studio.wandFeather;
    const mask = new Uint8Array(w * h);

    const distSq = (i) => {
      const dr = d[i] - tr, dg = d[i + 1] - tg, db = d[i + 2] - tb;
      return dr * dr + dg * dg + db * db;
    };

    if (studio.wandContiguous) {
      const stack = [sy * w + sx];
      mask[sy * w + sx] = 1;
      while (stack.length) {
        const idx = stack.pop();
        const cx = idx % w, cy = (idx - cx) / w;
        const nbs = [
          cx > 0 ? idx - 1 : -1,
          cx + 1 < w ? idx + 1 : -1,
          cy > 0 ? idx - w : -1,
          cy + 1 < h ? idx + w : -1,
        ];
        for (const n of nbs) {
          if (n >= 0 && !mask[n] && d[n * 4 + 3] > 0 && distSq(n * 4) <= tolSq) {
            mask[n] = 1;
            stack.push(n);
          }
        }
      }
    } else {
      for (let p = 0; p < w * h; p++) {
        if (d[p * 4 + 3] > 0 && distSq(p * 4) <= tolSq) mask[p] = 1;
      }
    }

    for (let p = 0; p < w * h; p++) {
      if (mask[p]) {
        d[p * 4] = 0; d[p * 4 + 1] = 0; d[p * 4 + 2] = 0; d[p * 4 + 3] = 0;
      }
    }

    // Optional soft-edge alpha feathering around cutout boundary
    if (feather > 0) {
      const origA = new Uint8Array(w * h);
      for (let p = 0; p < w * h; p++) origA[p] = d[p * 4 + 3];
      for (let y = 0; y < h; y++) {
        for (let x = 0; x < w; x++) {
          const p = y * w + x;
          if (origA[p] === 0) continue;
          let nearZero = false;
          for (let dy = -feather; dy <= feather && !nearZero; dy++) {
            for (let dx = -feather; dx <= feather; dx++) {
              const nx = x + dx, ny = y + dy;
              if (nx >= 0 && nx < w && ny >= 0 && ny < h && mask[ny * w + nx]) {
                nearZero = true;
                break;
              }
            }
          }
          if (nearZero) {
            let sum = 0, cnt = 0;
            for (let dy = -feather; dy <= feather; dy++) {
              for (let dx = -feather; dx <= feather; dx++) {
                const nx = x + dx, ny = y + dy;
                if (nx >= 0 && nx < w && ny >= 0 && ny < h) {
                  sum += origA[ny * w + nx];
                  cnt++;
                }
              }
            }
            d[p * 4 + 3] = Math.round(sum / cnt);
          }
        }
      }
    }

    stCtx.putImageData(img, 0, 0);
    studio.pushHistory();
    toast("已完成抠图去背景", "ok");
  }

  // Fake Rounded Corner Mask Generator (Win10 fake rounded corners!)
  function applyRoundedMask() {
    if (!studio.loaded) return;
    const target = studio.activeFrame >= 0 ? getFrameRect(studio.activeFrame) : { x: 0, y: 0, w: stCanvas.width, h: stCanvas.height };
    const r = Math.min(studio.roundRadius, target.w / 2, target.h / 2);
    const tmp = document.createElement("canvas");
    tmp.width = target.w; tmp.height = target.h;
    const tctx = tmp.getContext("2d");
    tctx.beginPath();
    roundRectPath(tctx, 0, 0, target.w, target.h, r);
    tctx.clip();
    tctx.drawImage(stCanvas, target.x, target.y, target.w, target.h, 0, 0, target.w, target.h);
    if (studio.roundBorder > 0) {
      tctx.strokeStyle = studio.roundBorderColor;
      tctx.lineWidth = studio.roundBorder * 2;
      tctx.beginPath();
      roundRectPath(tctx, 0, 0, target.w, target.h, r);
      tctx.stroke();
    }
    stCtx.clearRect(target.x, target.y, target.w, target.h);
    stCtx.drawImage(tmp, target.x, target.y);
    studio.pushHistory();
    toast(`已应用 ${r}px 假圆角透明蒙版`, "ok");
  }

  function roundRectPath(ctx, x, y, w, h, r) {
    ctx.moveTo(x + r, y);
    ctx.arcTo(x + w, y, x + w, y + h, r);
    ctx.arcTo(x + w, y + h, x, y + h, r);
    ctx.arcTo(x, y + h, x, y, r);
    ctx.arcTo(x, y, x + w, y, r);
    ctx.closePath();
  }

  // Color Grading
  function resetColorSliders() {
    $("#cg-hue").value = 0; $("#cg-hue-v").textContent = "0°";
    $("#cg-sat").value = 0; $("#cg-sat-v").textContent = "0%";
    $("#cg-bri").value = 0; $("#cg-bri-v").textContent = "0%";
    $("#cg-con").value = 0; $("#cg-con-v").textContent = "0%";
    $("#cg-alp").value = 100; $("#cg-alp-v").textContent = "100%";
    $("#cg-tint-amt").value = 0; $("#cg-tint-v").textContent = "0%";
  }

  [
    ["#cg-hue", "#cg-hue-v", "°"],
    ["#cg-sat", "#cg-sat-v", "%"],
    ["#cg-bri", "#cg-bri-v", "%"],
    ["#cg-con", "#cg-con-v", "%"],
    ["#cg-alp", "#cg-alp-v", "%"],
    ["#cg-tint-amt", "#cg-tint-v", "%"],
  ].forEach(([inp, lbl, unit]) => {
    $(inp).addEventListener("input", () => { $(lbl).textContent = `${$(inp).value}${unit}`; });
  });

  $$(".cg-preset").forEach((b) => {
    b.addEventListener("click", () => {
      resetColorSliders();
      const p = b.dataset.preset;
      if (p === "ice") { $("#cg-tint").value = "#7cc7f8"; $("#cg-tint-amt").value = 45; $("#cg-tint-v").textContent = "45%"; $("#cg-bri").value = 8; $("#cg-bri-v").textContent = "8%"; }
      if (p === "sakura") { $("#cg-tint").value = "#f7b2c4"; $("#cg-tint-amt").value = 45; $("#cg-tint-v").textContent = "45%"; $("#cg-bri").value = 8; $("#cg-bri-v").textContent = "8%"; }
      if (p === "dark") { $("#cg-bri").value = -30; $("#cg-bri-v").textContent = "-30%"; $("#cg-con").value = 15; $("#cg-con-v").textContent = "15%"; }
      if (p === "gray") { $("#cg-sat").value = -100; $("#cg-sat-v").textContent = "-100%"; }
    });
  });

  $("#cg-apply").addEventListener("click", () => {
    if (!studio.loaded) return;
    const hue = Number($("#cg-hue").value);
    const sat = Number($("#cg-sat").value) / 100;
    const bri = Number($("#cg-bri").value) * 2.55;
    const con = Number($("#cg-con").value);
    const alp = Number($("#cg-alp").value) / 100;
    const tintAmt = Number($("#cg-tint-amt").value) / 100;
    const tintRgb = hexToRgb($("#cg-tint").value);
    const cf = (259 * (con + 255)) / (255 * (259 - con));

    const target = studio.activeFrame >= 0 ? getFrameRect(studio.activeFrame) : { x: 0, y: 0, w: stCanvas.width, h: stCanvas.height };
    const img = stCtx.getImageData(target.x, target.y, target.w, target.h);
    const d = img.data;
    for (let i = 0; i < d.length; i += 4) {
      if (d[i + 3] === 0) continue;
      let r = d[i], g = d[i + 1], b = d[i + 2];
      if (hue !== 0 || sat !== 0) {
        let [h, s, l] = rgbToHsl(r, g, b);
        h = (h + hue / 360 + 1) % 1;
        s = Math.max(0, Math.min(1, s * (1 + sat)));
        [r, g, b] = hslToRgb(h, s, l);
      }
      r = cf * (r + bri - 128) + 128;
      g = cf * (g + bri - 128) + 128;
      b = cf * (b + bri - 128) + 128;
      if (tintAmt > 0) {
        r = r * (1 - tintAmt) + tintRgb[0] * tintAmt;
        g = g * (1 - tintAmt) + tintRgb[1] * tintAmt;
        b = b * (1 - tintAmt) + tintRgb[2] * tintAmt;
      }
      d[i] = clampByte(r);
      d[i + 1] = clampByte(g);
      d[i + 2] = clampByte(b);
      d[i + 3] = clampByte(d[i + 3] * alp);
    }
    stCtx.putImageData(img, target.x, target.y);
    studio.pushHistory();
    resetColorSliders();
    toast("已应用调色与着色", "ok");
  });

  // Resize & Quick Fill
  $("#rs-apply").addEventListener("click", () => {
    if (!studio.loaded) return;
    const nw = Math.max(1, Math.min(4096, Number($("#rs-w").value) || stCanvas.width));
    const nh = Math.max(1, Math.min(4096, Number($("#rs-h").value) || stCanvas.height));
    const tmp = document.createElement("canvas");
    tmp.width = nw; tmp.height = nh;
    tmp.getContext("2d").drawImage(stCanvas, 0, 0, nw, nh);
    studio.restoreSnap(tmp.getContext("2d").getImageData(0, 0, nw, nh));
    studio.pushHistory();
    toast(`已缩放至 ${nw}×${nh}`, "ok");
  });

  $("#fill-solid").addEventListener("click", () => {
    if (!studio.loaded) return;
    const target = studio.activeFrame >= 0 ? getFrameRect(studio.activeFrame) : { x: 0, y: 0, w: stCanvas.width, h: stCanvas.height };
    stCtx.fillStyle = $("#fill-c1").value;
    stCtx.fillRect(target.x, target.y, target.w, target.h);
    studio.pushHistory();
  });

  $("#fill-grad").addEventListener("click", () => {
    if (!studio.loaded) return;
    const target = studio.activeFrame >= 0 ? getFrameRect(studio.activeFrame) : { x: 0, y: 0, w: stCanvas.width, h: stCanvas.height };
    const grad = stCtx.createLinearGradient(0, target.y, 0, target.y + target.h);
    grad.addColorStop(0, $("#fill-c1").value);
    grad.addColorStop(1, $("#fill-c2").value);
    stCtx.fillStyle = grad;
    stCtx.fillRect(target.x, target.y, target.w, target.h);
    studio.pushHistory();
  });

  // 9-Slice Overlay & Preview (Bug #21 fix: proportional clamping when L+R > iw or T+B > ih)
  ["#m-l", "#m-t", "#m-r", "#m-b"].forEach((s) => $(s).addEventListener("input", () => { draw9SlicePreview(); drawOverlay(); }));

  function draw9SlicePreview() {
    const pv = $("#slice-preview");
    const pctx = pv.getContext("2d");
    pctx.clearRect(0, 0, pv.width, pv.height);
    if (!studio.loaded) return;
    const src = studio.activeFrame >= 0 ? getFrameRect(studio.activeFrame) : { x: 0, y: 0, w: stCanvas.width, h: stCanvas.height };
    let L = Math.max(0, Number($("#m-l").value) || 0);
    let T = Math.max(0, Number($("#m-t").value) || 0);
    let R = Math.max(0, Number($("#m-r").value) || 0);
    let B = Math.max(0, Number($("#m-b").value) || 0);
    if (L + R > src.w) { const k = src.w / (L + R); L = Math.floor(L * k); R = Math.floor(R * k); }
    if (T + B > src.h) { const k = src.h / (T + B); T = Math.floor(T * k); B = Math.floor(B * k); }

    const boxes = [
      { x: 6, y: 10, w: 66, h: 24 },
      { x: 80, y: 8, w: 152, h: 28 },
      { x: 6, y: 40, w: 226, h: 26 },
    ];
    for (const dst of boxes) {
      let dL = L, dR = R, dT = T, dB = B;
      if (dL + dR > dst.w) { const k = dst.w / (dL + dR); dL = Math.floor(dL * k); dR = Math.floor(dR * k); }
      if (dT + dB > dst.h) { const k = dst.h / (dT + dB); dT = Math.floor(dT * k); dB = Math.floor(dB * k); }
      const sx = [src.x, src.x + L, src.x + src.w - R, src.x + src.w];
      const sy = [src.y, src.y + T, src.y + src.h - B, src.y + src.h];
      const dx = [dst.x, dst.x + dL, dst.x + dst.w - dR, dst.x + dst.w];
      const dy = [dst.y, dst.y + dT, dst.y + dst.h - dB, dst.y + dst.h];
      for (let r = 0; r < 3; r++) {
        for (let c = 0; c < 3; c++) {
          const sw = sx[c + 1] - sx[c], sh = sy[r + 1] - sy[r];
          const dw = dx[c + 1] - dx[c], dh = dy[r + 1] - dy[r];
          if (sw > 0 && sh > 0 && dw > 0 && dh > 0) {
            pctx.drawImage(stCanvas, sx[c], sy[r], sw, sh, dx[c], dy[r], dw, dh);
          }
        }
      }
    }
  }

  function drawOverlay() {
    stOctx.clearRect(0, 0, stOverlay.width, stOverlay.height);
    if (!studio.loaded) return;
    if (studio.tool === "slice") {
      const L = Number($("#m-l").value) || 0;
      const T = Number($("#m-t").value) || 0;
      const R = Number($("#m-r").value) || 0;
      const B = Number($("#m-b").value) || 0;
      stOctx.strokeStyle = "rgba(108, 184, 255, 0.9)";
      stOctx.lineWidth = 1;
      const lines = [
        [L + 0.5, 0, L + 0.5, stOverlay.height],
        [stOverlay.width - R - 0.5, 0, stOverlay.width - R - 0.5, stOverlay.height],
        [0, T + 0.5, stOverlay.width, T + 0.5],
        [0, stOverlay.height - B - 0.5, stOverlay.width, stOverlay.height - B - 0.5],
      ];
      stOctx.beginPath();
      for (const [x1, y1, x2, y2] of lines) { stOctx.moveTo(x1, y1); stOctx.lineTo(x2, y2); }
      stOctx.stroke();
    } else if (studio.tool === "frames" && studio.frameCount > 1) {
      stOctx.strokeStyle = "rgba(244, 164, 190, 0.85)";
      stOctx.lineWidth = 1;
      for (let i = 1; i < studio.frameCount; i++) {
        const r = getFrameRect(i);
        stOctx.beginPath();
        if (studio.frameVertical) { stOctx.moveTo(0, r.y + 0.5); stOctx.lineTo(stOverlay.width, r.y + 0.5); }
        else { stOctx.moveTo(r.x + 0.5, 0); stOctx.lineTo(r.x + 0.5, stOverlay.height); }
        stOctx.stroke();
      }
      if (studio.activeFrame >= 0) {
        const r = getFrameRect(studio.activeFrame);
        stOctx.strokeStyle = "#6cb8ff";
        stOctx.strokeRect(r.x + 0.5, r.y + 0.5, r.w - 1, r.h - 1);
      }
    } else if (studio.tool === "crop" && studio.cropRect) {
      const r = studio.cropRect;
      stOctx.fillStyle = "rgba(0,0,0,0.45)";
      stOctx.fillRect(0, 0, stOverlay.width, stOverlay.height);
      stOctx.clearRect(r.x, r.y, r.w, r.h);
      stOctx.strokeStyle = "#6cb8ff";
      stOctx.strokeRect(r.x + 0.5, r.y + 0.5, r.w - 1, r.h - 1);
    } else if (studio.tool === "round") {
      const t = studio.activeFrame >= 0 ? getFrameRect(studio.activeFrame) : { x: 0, y: 0, w: stOverlay.width, h: stOverlay.height };
      const r = Math.min(studio.roundRadius, t.w / 2, t.h / 2);
      stOctx.strokeStyle = "#6cb8ff";
      stOctx.beginPath();
      roundRectPath(stOctx, t.x + 0.5, t.y + 0.5, t.w - 1, t.h - 1, r);
      stOctx.stroke();
    }
  }

  // ---------- Helpers ----------
  function esc(s) {
    return String(s ?? "").replace(/[&<>"']/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" }[c]));
  }
  function fmtBytes(n) {
    if (!n) return "0 B";
    if (n < 1024) return `${n} B`;
    if (n < 1024 * 1024) return `${(n / 1024).toFixed(1)} KB`;
    return `${(n / 1024 / 1024).toFixed(2)} MB`;
  }
  function clampByte(v) { return Math.max(0, Math.min(255, Math.round(v))); }
  function hexToRgb(hex) {
    const h = hex.replace("#", "");
    return [parseInt(h.slice(0, 2), 16) || 0, parseInt(h.slice(2, 4), 16) || 0, parseInt(h.slice(4, 6), 16) || 0];
  }
  function rgbToHex(r, g, b) {
    return "#" + [r, g, b].map((v) => v.toString(16).padStart(2, "0")).join("");
  }
  function rgbToHsl(r, g, b) {
    r /= 255; g /= 255; b /= 255;
    const max = Math.max(r, g, b), min = Math.min(r, g, b);
    let h = 0, s = 0, l = (max + min) / 2;
    if (max !== min) {
      const d = max - min;
      s = l > 0.5 ? d / (2 - max - min) : d / (max + min);
      if (max === r) h = ((g - b) / d + (g < b ? 6 : 0)) / 6;
      else if (max === g) h = ((b - r) / d + 2) / 6;
      else h = ((r - g) / d + 4) / 6;
    }
    return [h, s, l];
  }
  function hslToRgb(h, s, l) {
    if (s === 0) return [l * 255, l * 255, l * 255];
    const q = l < 0.5 ? l * (1 + s) : l + s - l * s;
    const p = 2 * l - q;
    const f = (t) => {
      if (t < 0) t += 1;
      if (t > 1) t -= 1;
      if (t < 1 / 6) return p + (q - p) * 6 * t;
      if (t < 1 / 2) return q;
      if (t < 2 / 3) return p + (q - p) * (2 / 3 - t) * 6;
      return p;
    };
    return [f(h + 1 / 3) * 255, f(h) * 255, f(h - 1 / 3) * 255];
  }


  // ---------- Mode 4: Start Menu & Taskbar Studio (StartIsBack++ / StartAllBack) ----------
  const SHELL_PRESETS = {
    nekoha: {
      tbBg: "#b6e3fc", tbBorder: "#80ccf8", tbAlpha: 94,
      btnActive: "#ffffff", btnHover: "#eaf6fe", btnAccent: "#38a4e8", tbText: "#1e3a52", btnRadius: 6,
      smLeft: "#ffffff", smLText: "#243c52", smRight: "#d9f0fe", smRText: "#1e3a52",
      smBorder: "#80ccf8", smHover: "#e4f3fd", smSearch: "#edf7fe", smPower: "#f288a8", smRadius: 10,
      orbBg: "#38a4e8", orbHover: "#f288a8",
    },
    win11light: {
      tbBg: "#eef4fb", tbBorder: "#d5e0ec", tbAlpha: 88,
      btnActive: "#ffffff", btnHover: "#f7faff", btnAccent: "#0067c0", tbText: "#1b1b1b", btnRadius: 6,
      smLeft: "#f9fbfd", smLText: "#1b1b1b", smRight: "#eef3f9", smRText: "#1b1b1b",
      smBorder: "#d2dce8", smHover: "#e6eef8", smSearch: "#ffffff", smPower: "#0067c0", smRadius: 10,
      orbBg: "#0078d4", orbHover: "#1890f0",
    },
    win11dark: {
      tbBg: "#1c222b", tbBorder: "#323c4a", tbAlpha: 90,
      btnActive: "#2e3746", btnHover: "#262e3b", btnAccent: "#60cdff", tbText: "#f2f5fa", btnRadius: 6,
      smLeft: "#202630", smLText: "#f0f4fa", smRight: "#171c24", smRText: "#dce4f0",
      smBorder: "#384354", smHover: "#2c3545", smSearch: "#141820", smPower: "#e05a7a", smRadius: 10,
      orbBg: "#4cc2ff", orbHover: "#76d4ff",
    },
    win7aero: {
      tbBg: "#2e6ca8", tbBorder: "#7ec4f8", tbAlpha: 78,
      btnActive: "#5da6e8", btnHover: "#488fd0", btnAccent: "#9ee2ff", tbText: "#ffffff", btnRadius: 4,
      smLeft: "#ffffff", smLText: "#1c1c1c", smRight: "#2c5f94", smRText: "#ffffff",
      smBorder: "#7bc0f6", smHover: "#dceeff", smSearch: "#eaf4fc", smPower: "#3c7ec0", smRadius: 8,
      orbBg: "#1e88e5", orbHover: "#42a5f5",
    },
  };

  const shellState = { ...SHELL_PRESETS.nekoha, orbSize: 54, orbCircle: true, orbImg: null };

  function readShellInputs() {
    if (!$("#sh-tb-bg")) return;
    shellState.tbBg = $("#sh-tb-bg").value;
    shellState.tbBorder = $("#sh-tb-border").value;
    shellState.tbAlpha = Number($("#sh-tb-alpha").value);
    shellState.btnActive = $("#sh-btn-active").value;
    shellState.btnHover = $("#sh-btn-hover").value;
    shellState.btnAccent = $("#sh-btn-accent").value;
    shellState.tbText = $("#sh-tb-text").value;
    shellState.btnRadius = Number($("#sh-btn-radius").value);
    shellState.smLeft = $("#sh-sm-left").value;
    shellState.smLText = $("#sh-sm-ltext").value;
    shellState.smRight = $("#sh-sm-right").value;
    shellState.smRText = $("#sh-sm-rtext").value;
    shellState.smBorder = $("#sh-sm-border").value;
    shellState.smHover = $("#sh-sm-hover").value;
    shellState.smSearch = $("#sh-sm-search").value;
    shellState.smPower = $("#sh-sm-power").value;
    shellState.smRadius = Number($("#sh-sm-radius").value);
    shellState.orbBg = $("#sh-orb-bg").value;
    shellState.orbHover = $("#sh-orb-hover").value;
    shellState.orbSize = Number($("#sh-orb-size").value);
    shellState.orbCircle = $("#sh-orb-circle").checked;

    $("#sh-tb-alpha-v").textContent = `${shellState.tbAlpha}%`;
    $("#sh-btn-radius-v").textContent = `${shellState.btnRadius}px`;
    $("#sh-sm-radius-v").textContent = `${shellState.smRadius}px`;
    $("#sh-orb-size-lbl").textContent = `${shellState.orbSize}×${shellState.orbSize * 3}`;
  }

  function writeShellInputs(preset) {
    Object.assign(shellState, preset);
    if (!$("#sh-tb-bg")) return;
    $("#sh-tb-bg").value = shellState.tbBg;
    $("#sh-tb-border").value = shellState.tbBorder;
    $("#sh-tb-alpha").value = shellState.tbAlpha;
    $("#sh-btn-active").value = shellState.btnActive;
    $("#sh-btn-hover").value = shellState.btnHover;
    $("#sh-btn-accent").value = shellState.btnAccent;
    $("#sh-tb-text").value = shellState.tbText;
    $("#sh-btn-radius").value = shellState.btnRadius;
    $("#sh-sm-left").value = shellState.smLeft;
    $("#sh-sm-ltext").value = shellState.smLText;
    $("#sh-sm-right").value = shellState.smRight;
    $("#sh-sm-rtext").value = shellState.smRText;
    $("#sh-sm-border").value = shellState.smBorder;
    $("#sh-sm-hover").value = shellState.smHover;
    $("#sh-sm-search").value = shellState.smSearch;
    $("#sh-sm-power").value = shellState.smPower;
    $("#sh-sm-radius").value = shellState.smRadius;
    $("#sh-orb-bg").value = shellState.orbBg;
    $("#sh-orb-hover").value = shellState.orbHover;
    readShellInputs();
    renderShellStudio();
  }

  function rgbaStr(hex, alpha01) {
    const [r, g, b] = hexToRgb(hex);
    return `rgba(${r},${g},${b},${alpha01.toFixed(3)})`;
  }

  function rrPath(ctx, x, y, w, h, r) {
    const rad = Math.max(0, Math.min(r, w / 2, h / 2));
    ctx.beginPath();
    ctx.moveTo(x + rad, y);
    ctx.arcTo(x + w, y, x + w, y + h, rad);
    ctx.arcTo(x + w, y + h, x, y + h, rad);
    ctx.arcTo(x, y + h, x, y, rad);
    ctx.arcTo(x, y, x + w, y, rad);
    ctx.closePath();
  }

  function drawSingleOrb(ctx, x, y, size, stateIdx) {
    ctx.save();
    const cx = x + size / 2;
    const cy = y + size / 2;
    const scale = stateIdx === 2 ? 0.90 : stateIdx === 1 ? 1.04 : 1.0;
    const r = (size / 2 - 3) * scale;
    const bgHex = stateIdx === 0 ? shellState.orbBg : shellState.orbHover;

    if (stateIdx === 1) {
      ctx.fillStyle = rgbaStr(shellState.orbHover, 0.28);
      ctx.beginPath();
      ctx.arc(cx, cy, Math.min(size / 2 - 1, r + 3), 0, Math.PI * 2);
      ctx.fill();
    }

    if (shellState.orbImg) {
      ctx.save();
      if (shellState.orbCircle) {
        ctx.beginPath();
        ctx.arc(cx, cy, r, 0, Math.PI * 2);
        ctx.clip();
      }
      ctx.fillStyle = bgHex;
      ctx.fillRect(cx - r, cy - r, r * 2, r * 2);
      const iw = shellState.orbImg.naturalWidth || shellState.orbImg.width;
      const ih = shellState.orbImg.naturalHeight || shellState.orbImg.height;
      const s = Math.max((r * 2) / iw, (r * 2) / ih);
      ctx.drawImage(shellState.orbImg, cx - (iw * s) / 2, cy - (ih * s) / 2, iw * s, ih * s);
      ctx.restore();
      if (shellState.orbCircle) {
        ctx.strokeStyle = stateIdx === 1 ? "#ffffff" : rgbaStr("#ffffff", 0.65);
        ctx.lineWidth = Math.max(1.2, size * 0.04);
        ctx.beginPath();
        ctx.arc(cx, cy, r, 0, Math.PI * 2);
        ctx.stroke();
      }
    } else {
      ctx.fillStyle = bgHex;
      ctx.beginPath();
      ctx.arc(cx, cy, r, 0, Math.PI * 2);
      ctx.fill();
      // Minimal flat 4-pane window glyph inside orb
      const g = r * 0.48;
      const gap = Math.max(1.5, r * 0.09);
      const cell = (g * 2 - gap) / 2;
      ctx.fillStyle = "#ffffff";
      rrPath(ctx, cx - g, cy - g, cell, cell, 1.5); ctx.fill();
      rrPath(ctx, cx + gap / 2, cy - g, cell, cell, 1.5); ctx.fill();
      rrPath(ctx, cx - g, cy + gap / 2, cell, cell, 1.5); ctx.fill();
      rrPath(ctx, cx + gap / 2, cy + gap / 2, cell, cell, 1.5); ctx.fill();
    }
    ctx.restore();
  }

  function renderOrbStripCanvas(size) {
    const c = document.createElement("canvas");
    c.width = size;
    c.height = size * 3;
    const ctx = c.getContext("2d");
    drawSingleOrb(ctx, 0, 0, size, 0);
    drawSingleOrb(ctx, 0, size, size, 1);
    drawSingleOrb(ctx, 0, size * 2, size, 2);
    return c;
  }

  function renderShellStudio() {
    const cv = $("#sh-preview");
    if (!cv) return;
    const ctx = cv.getContext("2d");
    const W = cv.width, H = cv.height;

    // Desktop wallpaper gradient
    const bgGrad = ctx.createLinearGradient(0, 0, W, H);
    bgGrad.addColorStop(0, "#24374c");
    bgGrad.addColorStop(0.55, "#1b2838");
    bgGrad.addColorStop(1, "#141d28");
    ctx.fillStyle = bgGrad;
    ctx.fillRect(0, 0, W, H);

    // Decorative soft circles on wallpaper
    ctx.fillStyle = "rgba(124,199,248,0.08)";
    ctx.beginPath(); ctx.arc(580, 140, 140, 0, Math.PI * 2); ctx.fill();
    ctx.fillStyle = "rgba(242,136,168,0.07)";
    ctx.beginPath(); ctx.arc(640, 290, 100, 0, Math.PI * 2); ctx.fill();

    // Start Menu
    const tbH = 44;
    const menuX = 16, menuW = 376, menuH = 396;
    const menuY = H - tbH - menuH - 6;
    const leftW = 228, rightW = menuW - leftW;
    const smR = shellState.smRadius;

    ctx.save();
    ctx.shadowColor = "rgba(0,0,0,0.38)";
    ctx.shadowBlur = 20;
    ctx.shadowOffsetY = 6;
    rrPath(ctx, menuX, menuY, menuW, menuH, smR);
    ctx.fillStyle = shellState.smLeft;
    ctx.fill();
    ctx.restore();

    ctx.save();
    rrPath(ctx, menuX, menuY, menuW, menuH, smR);
    ctx.clip();

    // Left column (Program List + More + Search)
    ctx.fillStyle = shellState.smLeft;
    ctx.fillRect(menuX, menuY, leftW, menuH - 46);
    ctx.fillStyle = shellState.smSearch;
    ctx.fillRect(menuX, menuY + menuH - 46, leftW, 46);

    const apps = [
      ["文件资源管理器", "#5bbdf2"],
      ["msstyles Studio", "#38a4e8"],
      ["Edge 浏览器", "#f288a8"],
      ["系统设置", "#7cc7f8"],
      ["记事本", "#f6cc6a"],
      ["终端", "#4b6b8a"],
    ];
    ctx.font = "12.5px 'Segoe UI', 'Microsoft YaHei UI', sans-serif";
    apps.forEach(([name, col], idx) => {
      const ay = menuY + 12 + idx * 44;
      if (idx === 1) {
        rrPath(ctx, menuX + 10, ay, leftW - 20, 36, 6);
        ctx.fillStyle = shellState.smHover;
        ctx.fill();
      }
      rrPath(ctx, menuX + 18, ay + 6, 24, 24, 6);
      ctx.fillStyle = col;
      ctx.fill();
      ctx.fillStyle = shellState.smLText;
      ctx.fillText(name, menuX + 52, ay + 22);
    });

    // Separator + All Programs
    ctx.fillStyle = rgbaStr(shellState.smBorder, 0.45);
    ctx.fillRect(menuX + 14, menuY + menuH - 82, leftW - 28, 1);
    ctx.fillStyle = shellState.smLText;
    ctx.fillText("▸  所有程序", menuX + 20, menuY + menuH - 59);

    // Search input pill
    rrPath(ctx, menuX + 12, menuY + menuH - 36, leftW - 24, 26, 6);
    ctx.fillStyle = "#ffffff";
    ctx.fill();
    ctx.strokeStyle = shellState.smBorder;
    ctx.lineWidth = 1;
    ctx.stroke();
    ctx.fillStyle = "#7a8da0";
    ctx.font = "11.5px 'Segoe UI', 'Microsoft YaHei UI', sans-serif";
    ctx.fillText("搜索程序和文件...", menuX + 22, menuY + menuH - 19);

    // Right column (Place List + Avatar + Shut down)
    ctx.fillStyle = shellState.smRight;
    ctx.fillRect(menuX + leftW, menuY, rightW, menuH);

    // User avatar circle
    const avX = menuX + leftW + rightW / 2;
    const avY = menuY + 42;
    ctx.fillStyle = "#ffffff";
    ctx.beginPath(); ctx.arc(avX, avY, 24, 0, Math.PI * 2); ctx.fill();
    ctx.strokeStyle = shellState.smBorder;
    ctx.lineWidth = 2;
    ctx.stroke();
    ctx.fillStyle = shellState.orbBg;
    ctx.beginPath(); ctx.arc(avX, avY, 18, 0, Math.PI * 2); ctx.fill();

    const places = ["用户文档", "图片", "音乐", "此电脑", "控制面板", "默认程序", "设置"];
    ctx.font = "12px 'Segoe UI', 'Microsoft YaHei UI', sans-serif";
    places.forEach((p, idx) => {
      const py = menuY + 84 + idx * 34;
      if (idx === 0) {
        rrPath(ctx, menuX + leftW + 10, py - 15, rightW - 20, 26, 5);
        ctx.fillStyle = rgbaStr("#ffffff", 0.45);
        ctx.fill();
      }
      ctx.fillStyle = shellState.smRText;
      ctx.fillText(p, menuX + leftW + 18, py + 2);
    });

    // Shut down split button
    rrPath(ctx, menuX + leftW + 14, menuY + menuH - 36, rightW - 46, 26, 5);
    ctx.fillStyle = shellState.smPower;
    ctx.fill();
    rrPath(ctx, menuX + menuW - 30, menuY + menuH - 36, 18, 26, 5);
    ctx.fillStyle = rgbaStr(shellState.smPower, 0.85);
    ctx.fill();
    ctx.fillStyle = "#ffffff";
    ctx.font = "11.5px 'Segoe UI', 'Microsoft YaHei UI', sans-serif";
    ctx.fillText("关机", menuX + leftW + 46, menuY + menuH - 19);
    ctx.fillText("▸", menuX + menuW - 24, menuY + menuH - 19);

    ctx.restore();

    // Outer Start Menu border
    rrPath(ctx, menuX + 0.5, menuY + 0.5, menuW - 1, menuH - 1, smR);
    ctx.strokeStyle = shellState.smBorder;
    ctx.lineWidth = 1;
    ctx.stroke();

    // Taskbar
    const tbY = H - tbH;
    ctx.fillStyle = rgbaStr(shellState.tbBg, shellState.tbAlpha / 100);
    ctx.fillRect(0, tbY, W, tbH);
    ctx.fillStyle = shellState.tbBorder;
    ctx.fillRect(0, tbY, W, 1);

    // Start Orb
    drawSingleOrb(ctx, 8, tbY + 4, 36, 0);

    // Task buttons
    const tasks = [
      { name: "资源管理器", active: true, hover: false, col: "#5bbdf2" },
      { name: "msstyles Studio", active: false, hover: true, col: "#38a4e8" },
      { name: "浏览器", active: false, hover: false, col: "#f288a8" },
    ];
    let tx = 54;
    ctx.font = "12px 'Segoe UI', 'Microsoft YaHei UI', sans-serif";
    tasks.forEach((t) => {
      const bw = 132, bh = 34, by = tbY + 5;
      if (t.active || t.hover) {
        rrPath(ctx, tx, by, bw, bh, shellState.btnRadius);
        ctx.fillStyle = t.active ? shellState.btnActive : shellState.btnHover;
        ctx.fill();
      }
      if (t.active) {
        rrPath(ctx, tx + 18, by + bh - 3, bw - 36, 3, 2);
        ctx.fillStyle = shellState.btnAccent;
        ctx.fill();
      }
      rrPath(ctx, tx + 9, by + 9, 16, 16, 4);
      ctx.fillStyle = t.col;
      ctx.fill();
      ctx.fillStyle = shellState.tbText;
      ctx.fillText(t.name, tx + 32, by + 21);
      tx += bw + 6;
    });

    // System tray & clock & Show Desktop
    ctx.fillStyle = shellState.tbText;
    ctx.font = "600 11.5px 'Segoe UI', sans-serif";
    ctx.textAlign = "center";
    ctx.fillText("21:59", W - 52, tbY + 19);
    ctx.font = "10.5px 'Segoe UI', sans-serif";
    ctx.fillText("2026/12/11", W - 52, tbY + 34);
    ctx.textAlign = "left";

    // Show Desktop strip
    ctx.fillStyle = rgbaStr(shellState.tbBorder, 0.7);
    ctx.fillRect(W - 12, tbY + 1, 1, tbH - 1);

    // Update 3-state Orb Preview
    const orbPrev = $("#sh-orb-preview");
    if (orbPrev) {
      const octx = orbPrev.getContext("2d");
      octx.clearRect(0, 0, orbPrev.width, orbPrev.height);
      drawSingleOrb(octx, 8, 6, 52, 0);
      drawSingleOrb(octx, 70, 6, 52, 1);
      drawSingleOrb(octx, 132, 6, 52, 2);
    }
  }

  function canvasToBase64Png(canvas) {
    return canvas.toDataURL("image/png").split(",")[1];
  }

  function makeFlatCanvas(w, h, fillHex, alpha01, borderHex, radius, topOnlyBorder) {
    const c = document.createElement("canvas");
    c.width = w; c.height = h;
    const ctx = c.getContext("2d");
    if (radius > 0) {
      rrPath(ctx, 0, 0, w, h, radius);
      ctx.fillStyle = rgbaStr(fillHex, alpha01);
      ctx.fill();
      if (borderHex) {
        rrPath(ctx, 0.5, 0.5, w - 1, h - 1, radius);
        ctx.strokeStyle = borderHex;
        ctx.lineWidth = 1;
        ctx.stroke();
      }
    } else {
      ctx.fillStyle = rgbaStr(fillHex, alpha01);
      ctx.fillRect(0, 0, w, h);
      if (borderHex) {
        ctx.fillStyle = borderHex;
        if (topOnlyBorder) ctx.fillRect(0, 0, w, 1);
        else ctx.strokeRect(0.5, 0.5, w - 1, h - 1);
      }
    }
    return c;
  }

  function makeTaskItem10States() {
    const w = 60, fh = 40, c = document.createElement("canvas");
    c.width = w; c.height = fh * 10;
    const ctx = c.getContext("2d");
    const r = Math.min(shellState.btnRadius, 10);
    for (let i = 0; i < 10; i++) {
      const y = i * fh;
      const isHover = i === 1 || i === 4 || i === 7;
      const isPress = i === 2 || i === 5 || i === 8;
      const isOpen = i >= 3 && i <= 5;
      const isActive = i >= 6 && i <= 8;
      const isFlash = i === 9;
      if (i === 0) continue; // State 1 normal pinned = transparent
      rrPath(ctx, 2, y + 3, w - 4, fh - 6, r);
      if (isFlash) ctx.fillStyle = rgbaStr(shellState.smPower, 0.85);
      else if (isActive) ctx.fillStyle = rgbaStr(shellState.btnActive, isPress ? 0.82 : 0.96);
      else if (isHover || isPress) ctx.fillStyle = rgbaStr(shellState.btnHover, isPress ? 0.72 : 0.88);
      else if (isOpen) ctx.fillStyle = rgbaStr(shellState.btnHover, 0.48);
      ctx.fill();
      if (isActive || isOpen) {
        const barW = isActive ? 24 : 12;
        rrPath(ctx, (w - barW) / 2, y + fh - 6, barW, 3, 1.5);
        ctx.fillStyle = shellState.btnAccent;
        ctx.fill();
      }
    }
    return c;
  }

  async function applyShellStyleToTheme() {
    if (!state.path) {
      toast("请先打开一个 .msstyles 主题文件", "error");
      return;
    }
    readShellInputs();
    const existingIds = new Set(state.images.filter((i) => i.kind === "IMAGE").map((i) => i.id));
    const alpha = shellState.tbAlpha / 100;
    const jobs = [];

    const queueImg = (id, canvas) => {
      if (existingIds.has(id)) jobs.push({ id, png: canvasToBase64Png(canvas) });
    };

    // Taskbar backgrounds (horizontal & vertical)
    queueImg(788, makeFlatCanvas(180, 36, shellState.tbBg, alpha, shellState.tbBorder, 0, true));
    queueImg(794, makeFlatCanvas(1, 30, shellState.tbBg, alpha, shellState.tbBorder, 0, true));
    queueImg(789, makeFlatCanvas(30, 1, shellState.tbBg, alpha, null, 0, false));
    queueImg(795, makeFlatCanvas(30, 1, shellState.tbBg, alpha, null, 0, false));

    // Taskbar buttons (10-state vertical strip)
    queueImg(956, makeTaskItem10States());

    // Start Menu Left & Right & Search & Logoff
    queueImg(727, makeFlatCanvas(20, 360, shellState.smLeft, 0.98, null, 0, false));
    queueImg(765, makeFlatCanvas(20, 360, shellState.smLeft, 0.98, null, 0, false));
    queueImg(722, makeFlatCanvas(20, 23, shellState.smLeft, 0.98, null, 0, false));
    queueImg(764, makeFlatCanvas(20, 23, shellState.smLeft, 0.98, null, 0, false));
    queueImg(729, makeFlatCanvas(8, 427, shellState.smRight, 0.98, null, 0, false));
    queueImg(1084, makeFlatCanvas(8, 427, shellState.smRight, 0.98, null, 0, false));
    queueImg(736, makeFlatCanvas(14, 20, shellState.smSearch, 0.98, null, 0, false));
    queueImg(731, makeFlatCanvas(5, 3, shellState.smRight, 0.98, null, 0, false));
    queueImg(732, makeFlatCanvas(72, 24, shellState.smPower, 0.92, null, 5, false));
    queueImg(733, makeFlatCanvas(72, 24, shellState.smPower, 1.0, "#ffffff", 5, false));

    // Logoff split dropdown (3 states)
    const splitC = document.createElement("canvas");
    splitC.width = 23; splitC.height = 90;
    const sctx = splitC.getContext("2d");
    [0.85, 1.0, 0.75].forEach((a, idx) => {
      rrPath(sctx, 1, idx * 30 + 2, 21, 26, 4);
      sctx.fillStyle = rgbaStr(shellState.smPower, a);
      sctx.fill();
    });
    queueImg(742, splitC);

    // TrayNotify & ShowDesktop
    queueImg(1003, makeFlatCanvas(5, 30, shellState.tbBg, alpha, shellState.tbBorder, 0, true));
    const sdC = document.createElement("canvas");
    sdC.width = 17; sdC.height = 120;
    const sdctx = sdC.getContext("2d");
    [0.0, 0.45, 0.72].forEach((a, idx) => {
      if (a > 0) {
        sdctx.fillStyle = rgbaStr(shellState.btnHover, a);
        sdctx.fillRect(1, idx * 40, 16, 40);
      }
      sdctx.fillStyle = shellState.tbBorder;
      sdctx.fillRect(0, idx * 40, 1, 40);
    });
    queueImg(1038, sdC);

    // TaskbarPearl multi-DPI icons
    for (const [id, sz] of [[1058, 16], [1059, 20], [1060, 24], [1061, 32]]) {
      const oc = document.createElement("canvas");
      oc.width = sz; oc.height = sz;
      drawSingleOrb(oc.getContext("2d"), 0, 0, sz, 0);
      queueImg(id, oc);
    }

    toast(`正在写入 ${jobs.length} 项开始菜单与任务栏贴图...`);
    let okCount = 0;
    for (const job of jobs) {
      try {
        await apiPost("/api/image_save", { id: job.id, kind: "IMAGE", png: job.png });
        okCount++;
      } catch (_) {}
    }

    // Also update core text colors (TaskBand2, StartPanel, TrayNotify::Clock)
    try {
      await apiPost("/api/props_save", {
        edits: [
          { class: "TaskBand2", part: 5, state: 0, nameId: 3803, type: "color", value: shellState.tbText },
          { class: "TrayNotify::Clock", part: 1, state: 0, nameId: 3803, type: "color", value: shellState.tbText },
          { class: "StartPanel", part: 4, state: 0, nameId: 3803, type: "color", value: shellState.smLText },
          { class: "StartPanel", part: 6, state: 0, nameId: 3803, type: "color", value: shellState.smRText },
        ],
      });
    } catch (_) {}

    toast(`已写入 ${okCount} 项开始菜单与任务栏资源！可在「实时预览 → 开始菜单与任务栏」查看效果`, "ok");
    try {
      const prev = await apiGet("/api/ui?event=scene&scene=taskbar");
      applyPreviewPayload(prev, true);
    } catch (_) {}
  }

  // Bind Shell Studio events
  $$(".sh-preset").forEach((btn) => {
    btn.addEventListener("click", () => {
      $$(".sh-preset").forEach((b) => b.classList.remove("active"));
      btn.classList.add("active");
      const p = SHELL_PRESETS[btn.dataset.preset];
      if (p) writeShellInputs(p);
    });
  });

  [
    "#sh-tb-bg", "#sh-tb-border", "#sh-tb-alpha", "#sh-btn-active", "#sh-btn-hover",
    "#sh-btn-accent", "#sh-tb-text", "#sh-btn-radius", "#sh-sm-left", "#sh-sm-ltext",
    "#sh-sm-right", "#sh-sm-rtext", "#sh-sm-border", "#sh-sm-hover", "#sh-sm-search",
    "#sh-sm-power", "#sh-sm-radius", "#sh-orb-bg", "#sh-orb-hover", "#sh-orb-size", "#sh-orb-circle",
  ].forEach((sel) => {
    const el = $(sel);
    if (el) el.addEventListener("input", () => { readShellInputs(); renderShellStudio(); });
  });

  if ($("#sh-orb-file")) {
    $("#sh-orb-file").addEventListener("change", (e) => {
      const file = e.target.files && e.target.files[0];
      if (!file) return;
      const img = new Image();
      img.onload = () => { shellState.orbImg = img; renderShellStudio(); };
      img.src = URL.createObjectURL(file);
    });
  }
  if ($("#sh-orb-clear")) {
    $("#sh-orb-clear").addEventListener("click", () => {
      shellState.orbImg = null;
      if ($("#sh-orb-file")) $("#sh-orb-file").value = "";
      renderShellStudio();
    });
  }
  if ($("#sh-export-orb")) {
    $("#sh-export-orb").addEventListener("click", () => {
      readShellInputs();
      const strip = renderOrbStripCanvas(shellState.orbSize);
      const a = document.createElement("a");
      a.download = `StartOrb_${shellState.orbSize}x${shellState.orbSize * 3}.png`;
      a.href = strip.toDataURL("image/png");
      a.click();
      toast(`已导出 ${shellState.orbSize}×${shellState.orbSize * 3} 三态 Start Orb PNG`, "ok");
    });
  }
  if ($("#sh-apply")) {
    $("#sh-apply").addEventListener("click", applyShellStyleToTheme);
  }
  $$("#sh-quick-jumps [data-jump-img]").forEach((btn) => {
    btn.addEventListener("click", () => {
      const id = Number(btn.dataset.jumpImg);
      if (!state.path) { toast("请先打开一个 .msstyles 主题", "error"); return; }
      setMode("studio");
      loadStudioAsset(id, "IMAGE");
    });
  });

  renderShellStudio();

  // ---------- Extension Bridge ----------
  window.StudioBridge = {
    state,
    apiGet,
    apiPost,
    sendUi,
    applyPreviewZoom,
    renderTextLayer,
    toast,
    setMode,
    canvasCoords,
    onPreviewPayload: null,
    onThemeOpen: null,
    onZoom: null,
    tryStartDrag: null,
    onCanvasMouseUp: null,
    onCanvasDblClick: null,
  };

  // ---------- Init ----------
  loadFs("");
  loadSamples();
  // Auto-load already-opened session (including default Win10 theme on `studio serve`)
  Promise.all([apiGet("/api/summary"), apiGet("/api/preview"), apiGet("/api/images")])
    .then(([summary, prev, imgs]) => {
      const clean = summary.path || "(loaded)";
      const fileName = clean.split(/[\\/]/).pop() || clean;
      state.path = clean;
      state.summary = summary;
      $("#path-input").value = clean;
      $("#theme-name").textContent = fileName;
      $("#theme-pill").classList.remove("empty");
      $("#theme-meta").textContent = `${summary.platform || ""} · ${(summary.classes || []).length} 类`;
      $("#class-count").textContent = String((summary.classes || []).length);
      $("#empty-state").classList.add("hidden");
      $("#stage-wrap").classList.remove("hidden");
      renderClassList();
      state.images = imgs.images || [];
      $("#asset-count").textContent = String(state.images.length);
      renderAssetList();
      applyPreviewPayload(prev, true);
      if (window.StudioBridge && window.StudioBridge.onThemeOpen) {
        window.StudioBridge.onThemeOpen(clean, fileName, summary);
      }
    })
    .catch(() => {});
})();
