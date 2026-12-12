(() => {
  "use strict";

  const B = window.StudioBridge;
  if (!B) return;

  const $ = (sel) => document.querySelector(sel);
  const $$ = (sel) => Array.from(document.querySelectorAll(sel));

  // =========================================================================
  // 1. Default SVG Icons for the 5 Classic Windows Desktop Icons
  // =========================================================================
  const DEFAULT_ICON_SVGS = {
    computer: `<svg viewBox="0 0 48 48" fill="none"><rect x="4" y="6" width="40" height="27" rx="1.5" fill="#1e3a5f" stroke="#475569" stroke-width="1.5"/><rect x="6" y="8" width="36" height="23" fill="url(#w10pc)"/><path d="M12 19l11-2v10l-11-1.5V19zm12.5-2.2L36 15v13l-11.5-1.6v-9.6z" fill="rgba(255,255,255,0.22)"/><rect x="20" y="33" width="8" height="5" fill="#94a3b8"/><rect x="14" y="38" width="20" height="2.6" rx="1" fill="#cbd5e1"/><defs><linearGradient id="w10pc" x1="6" y1="8" x2="42" y2="31" gradientUnits="userSpaceOnUse"><stop stop-color="#0078d7"/><stop offset="1" stop-color="#004e8c"/></linearGradient></defs></svg>`,
    user: `<svg viewBox="0 0 48 48" fill="none"><path d="M4 11h14l3 4h23v24H4V11z" fill="#e5a93c"/><path d="M4 15h40v24H4V15z" fill="#f7ca57"/><rect x="4" y="15" width="40" height="1.5" fill="#fde68a"/><circle cx="24" cy="24" r="4.5" fill="#ffffff" fill-opacity="0.92"/><path d="M16 35c0-3.8 3.6-6.2 8-6.2s8 2.4 8 6.2" fill="#ffffff" fill-opacity="0.92"/></svg>`,
    network: `<svg viewBox="0 0 48 48" fill="none"><circle cx="24" cy="20" r="13" fill="url(#w10net)" stroke="#7dd3fc" stroke-width="1.2"/><ellipse cx="24" cy="20" rx="6.2" ry="13" stroke="#e0f2fe" stroke-width="1.3"/><path d="M11 20h26M13.5 13.5h21M13.5 26.5h21" stroke="#e0f2fe" stroke-width="1.2"/><path d="M24 33v6M12 39h24" stroke="#94a3b8" stroke-width="2.2"/><rect x="19" y="36" width="10" height="5" rx="1" fill="#0078d7" stroke="#bae6fd" stroke-width="1"/><defs><linearGradient id="w10net" x1="11" y1="7" x2="37" y2="33" gradientUnits="userSpaceOnUse"><stop stop-color="#38bdf8"/><stop offset="1" stop-color="#0284c7"/></linearGradient></defs></svg>`,
    recycle_empty: `<svg viewBox="0 0 48 48" fill="none"><path d="M12 11h24l-2.4 29a2 2 0 0 1-2 1.8H16.4a2 2 0 0 1-2-1.8L12 11z" fill="rgba(241,245,249,0.78)" stroke="#64748b" stroke-width="1.6"/><ellipse cx="24" cy="11" rx="12" ry="2.6" fill="#e2e8f0" stroke="#64748b" stroke-width="1.4"/><path d="M17.5 17l1 19M24 17v19M30.5 17l-1 19" stroke="#94a3b8" stroke-width="1.5" stroke-linecap="round"/></svg>`,
    recycle_full: `<svg viewBox="0 0 48 48" fill="none"><path d="M15 11l4-4 5 3 5-3 4 4" fill="#f8fafc" stroke="#94a3b8" stroke-width="1.3"/><path d="M12 11h24l-2.4 29a2 2 0 0 1-2 1.8H16.4a2 2 0 0 1-2-1.8L12 11z" fill="rgba(226,232,240,0.88)" stroke="#475569" stroke-width="1.6"/><path d="M16 17l5 2-2 6 6 1 4-5-3-4z" fill="#ffffff" stroke="#94a3b8" stroke-width="1.2"/><ellipse cx="24" cy="11" rx="12" ry="2.6" fill="#cbd5e1" stroke="#475569" stroke-width="1.4"/></svg>`,
    control: `<svg viewBox="0 0 48 48" fill="none"><rect x="6" y="8" width="36" height="32" rx="1.5" fill="#f1f5f9" stroke="#475569" stroke-width="1.6"/><rect x="6" y="8" width="36" height="7" fill="#0078d7"/><line x1="13" y1="22" x2="35" y2="22" stroke="#94a3b8" stroke-width="2.4" stroke-linecap="round"/><rect x="18" y="18.5" width="4.5" height="7" rx="1" fill="#0078d7"/><line x1="13" y1="31" x2="35" y2="31" stroke="#94a3b8" stroke-width="2.4" stroke-linecap="round"/><rect x="27" y="27.5" width="4.5" height="7" rx="1" fill="#10b981"/></svg>`,
  };

  // =========================================================================
  // 2. Shared State: Desktop Icons, Wallpaper, .theme Builder, OpenGlass
  // =========================================================================
  const DESKTOP_ICONS_META = [
    {
      key: "computer",
      label: "此电脑",
      clsid: "{20D04FE0-3AEA-1069-A2D8-08002B30309D}",
      field: "DefaultValue",
      defaultPath: "%SystemRoot%\\System32\\imageres.dll,-109",
    },
    {
      key: "user",
      label: "用户",
      clsid: "{59031A47-3F72-44A7-89C5-5595FE6B30EE}",
      field: "DefaultValue",
      defaultPath: "%SystemRoot%\\System32\\imageres.dll,-123",
    },
    {
      key: "network",
      label: "网络",
      clsid: "{F02C1A0D-BE21-4350-88B0-7367FC96EF3C}",
      field: "DefaultValue",
      defaultPath: "%SystemRoot%\\System32\\imageres.dll,-25",
    },
    {
      key: "recycle_empty",
      label: "回收站",
      clsid: "{645FF040-5081-101B-9F08-00AA002F954E}",
      field: "Empty",
      defaultPath: "%SystemRoot%\\System32\\imageres.dll,-55",
      fullDefaultPath: "%SystemRoot%\\System32\\imageres.dll,-54",
    },
    {
      key: "control",
      label: "控制面板",
      clsid: "{5399E694-6CE5-4D6C-8FCE-1D8870FDCBA0}",
      field: "DefaultValue",
      defaultPath: "%SystemRoot%\\System32\\imageres.dll,-27",
    },
  ];

  const desktopState = {
    selectedIcon: null,
    recycleFull: false,
    customWallpaperDataUrl: "",
    customWallpaperName: "",
    // key -> { dataUrl, filename, winPath }
    icons: {
      computer: { dataUrl: "", filename: "", winPath: "%SystemRoot%\\System32\\imageres.dll,-109" },
      user: { dataUrl: "", filename: "", winPath: "%SystemRoot%\\System32\\imageres.dll,-123" },
      network: { dataUrl: "", filename: "", winPath: "%SystemRoot%\\System32\\imageres.dll,-25" },
      recycle_empty: { dataUrl: "", filename: "", winPath: "%SystemRoot%\\System32\\imageres.dll,-55" },
      recycle_full: { dataUrl: "", filename: "", winPath: "%SystemRoot%\\System32\\imageres.dll,-54" },
      control: { dataUrl: "", filename: "", winPath: "%SystemRoot%\\System32\\imageres.dll,-27" },
    },
  };

  const themeCfg = {
    displayName: "Custom Theme",
    folderName: "CustomTheme",
    msstylesName: "CustomTheme.msstyles",
    setLogonBackground: 0,
    wallpaperPath: "%SystemRoot%\\web\\wallpaper\\Windows\\img0.jpg",
    wallpaperStyle: "10", // 10=Fill, 6=Fit, 2=Stretch, 0=Center/Tile, 22=Span
    tileWallpaper: "0",
    slideshowEnabled: false,
    slideshowInterval: 900000,
    slideshowShuffle: 1,
    colorStyle: "NormalColor",
    size: "NormalSize",
    autoColorization: 0,
    colorizationColor: "#4682b4",
    transparency: 1,
    systemMode: "Dark",
    appMode: "Light",
    cursorScheme: "Windows Default",
    cursorDir: "",
    soundScheme: "Default",
    screensaver: "",
  };

  // Authentic OpenGlass v3.1.0 configuration state (GUI + Hidden Registry-Only)
  const AERO_SWATCHES = [
    { name: "Sky", hex: "#74b8fc" },
    { name: "Twilight", hex: "#4a76b8" },
    { name: "Sea", hex: "#2e8b9c" },
    { name: "Leaf", hex: "#5a9c5a" },
    { name: "Lime", hex: "#8eb838" },
    { name: "Sun", hex: "#d6a62c" },
    { name: "Pumpkin", hex: "#d97732" },
    { name: "Ruby", hex: "#c74444" },
    { name: "Fuchsia", hex: "#c45698" },
    { name: "Blush", hex: "#e69cb8" },
    { name: "Violet", hex: "#7d5bbf" },
    { name: "Lavender", hex: "#9c8ce0" },
    { name: "Taupe", hex: "#8c7b70" },
    { name: "Chocolate", hex: "#6e4e3a" },
    { name: "Slate", hex: "#5c6b7a" },
    { name: "Frost", hex: "#b8cde0" },
  ];

  const OG_DEFAULTS = {
    enabled: false,
    scope: "hklm", // hklm | hkcu
    // Tab 1: Glass colors
    EnableTransparency: 1,
    ColorizationOpaqueBlend: 0,
    ColorizationColor: "#74b8fc",
    ColorizationColorInactive: "#9ec5e8",
    useSeparateInactiveColor: false,
    ColorizationAfterglow: "#74b8fc",
    GlassOpacity: 63,
    GlassOpacityInactive: 45,
    useSeparateInactiveOpacity: false,
    ColorizationColorBalance: 10,
    ColorizationAfterglowBalance: 10,
    ColorizationBlurBalance: 50,
    // Tab 2: Appearance
    GlassType: 1, // 0=Vista, 1=Win7
    BlurAmount: 9, // BlurDeviation = round(BlurAmount / 0.3), default 30 -> 9
    BlurOptimization: 0, // 0=speed, 1=balance, 2=quality
    RoundRectRadius: 6, // 0 default, 6 Win7
    ColorizationGlassReflectionIntensity: 38, // 0-100
    ColorizationGlassReflectionParallaxIntensity: 13, // 0-100
    CustomThemeReflection: "",
    customReflectionDataUrl: "",
    CustomThemeMaterial: "",
    customMaterialDataUrl: "",
    MaterialOpacity: 0,
    GlassOverrideAccent: 0,
    // Tab 3: Theme & Caption
    CaptionButtons: 2, // 0=vanilla, 1=Vista, 2=Win7, 3=Win8
    CenterCaption: 0, // 0=left, 1=centered, 2=Win8 centering
    TextGlowMode: 1, // 0=none, 1=atlas, 2=atlas opacity, 3=composited
    TextGlowSize: 12,
    ColorizationColorCaptionMode: "auto", // auto(0xFFFFFFFD) | windows(0xFFFFFFFF) | theme(0xFFFFFFFE) | custom
    ColorizationColorCaptionCustom: "#111111",
    ColorizationColorCaptionInactiveMode: "auto",
    ColorizationColorCaptionInactiveCustom: "#555555",
    CustomThemeAtlas: "",
    // Tab 4: System
    UseDirect3DRendering: 0, // 1 = D3D11 fixed sigma=3px
    DisableGlassOnBattery: 1,
    EnableUxMitigation: 1,
    // Tab 5: Hidden Registry-Only Settings (NOT in official OpenGlass GUI!)
    DisableModernBorders: 0,
    useColorOverride: false,
    ColorizationColorOverride: "#74b8fc",
    ColorizationAfterglowOverride: "#74b8fc",
    useBalanceOverride: false,
    ColorizationColorBalanceOverride: 10,
    ColorizationAfterglowBalanceOverride: 10,
    ColorizationBlurBalanceOverride: 50,
    ColorizationBaseTransparentMode: "auto", // auto(0xFFFFFFFE) | theme(0xFFFFFFFF) | custom
    ColorizationBaseTransparentCustom: "#000000",
    ColorizationBaseMaximizedMode: "auto",
    ColorizationBaseMaximizedCustom: "#000000",
    ColorizationBaseOpaqueMode: "auto",
    ColorizationBaseOpaqueCustom: "#d9e4f0",
    ColorizationOpaqueBlendPriority: "auto", // auto(0xFFFFFFFF) | vista(0) | win7(1)
    ColorizationOpacityMode: "auto", // auto(0xFFFFFFFE) | theme(0xFFFFFFFF) | custom
    ColorizationOpacityCustom: 80,
    ColorizationOpacityInactiveMode: "inherit",
    ColorizationOpacityInactiveCustom: 60,
    ColorizationGlassReflectionOpacityMode: "auto",
    ColorizationGlassReflectionOpacityCustom: 50,
    ColorizationGlassReflectionPolicyAll: true,
    policyWindowFrame: true,
    policyAeroPeek: true,
    policyAeroSnap: true,
    MINMAXBUTTONGLOWid: 93,
    CLOSEBUTTONGLOWid: 92,
    TOOLCLOSEBUTTONGLOWid: 94,
    GlassSafetyZoneMode: 1, // 0 | 1 | 2
    hookDisableCaptionText: false, // 0x1
    hookDisableAccent: false, // 0x2
    hookDisableGlassFrame: false, // 0x4
    hookDisableReflection: false, // 0x8
    hookDisableCaptionMetrics: false, // 0x10
  };

  const og = { ...OG_DEFAULTS };
  let activeOgTab = "colors";

  // =========================================================================
  // 3. Active / Inactive Window Toggle & Desktop Click
  // =========================================================================
  $$("[data-win-active]").forEach((btn) => {
    btn.addEventListener("click", () => {
      B.sendUi({ event: "active", value: btn.dataset.winActive });
    });
  });

  $("#preview-viewport").addEventListener("mousedown", (e) => {
    if (e.target === $("#preview-viewport") || e.target === $("#desktop-bg")) {
      desktopState.selectedIcon = null;
      renderDesktopIcons();
      if (B.state.path && B.state.windowActive) {
        B.sendUi({ event: "active", value: "false" });
      }
    }
  });

  // =========================================================================
  // 4. Real Desktop Icons + Wallpaper + Draggable Window
  // =========================================================================
  function renderDesktopIcons() {
    const host = $("#desktop-icons");
    if (!host) return;
    host.innerHTML = "";
    for (const meta of DESKTOP_ICONS_META) {
      const iconKey = meta.key === "recycle_empty" && desktopState.recycleFull ? "recycle_full" : meta.key;
      const custom = desktopState.icons[iconKey];
      const div = document.createElement("div");
      div.className = `desktop-icon${desktopState.selectedIcon === meta.key ? " selected" : ""}`;
      const imgHtml = custom && custom.dataUrl
        ? `<img src="${custom.dataUrl}" alt="${meta.label}" />`
        : DEFAULT_ICON_SVGS[iconKey];
      div.innerHTML =
        `<div class="desktop-icon-img">${imgHtml}</div>` +
        `<div class="desktop-icon-lbl">${meta.label}</div>` +
        `<button class="desktop-icon-edit" title="自定义「${meta.label}」图标">✎</button>`;

      div.addEventListener("mousedown", (e) => e.stopPropagation());
      div.addEventListener("click", (e) => {
        e.stopPropagation();
        if (e.target.classList.contains("desktop-icon-edit")) {
          B.setMode("theme");
          B.toast(`请在「桌面图标」卡片中替换「${meta.label}」图标`);
          return;
        }
        desktopState.selectedIcon = meta.key;
        renderDesktopIcons();
        if (B.state.path && B.state.windowActive) {
          B.sendUi({ event: "active", value: "false" });
        }
      });
      div.addEventListener("dblclick", (e) => {
        e.stopPropagation();
        if (meta.key === "recycle_empty") {
          desktopState.recycleFull = !desktopState.recycleFull;
          renderDesktopIcons();
          B.toast(`回收站已切换为：${desktopState.recycleFull ? "已满" : "空"}`);
        } else if (meta.key === "control") {
          openDesktopApp("controls");
        } else if (meta.key === "computer" || meta.key === "user" || meta.key === "network") {
          openDesktopApp("explorer");
        }
      });
      host.appendChild(div);
    }
  }

  function applyDesktopWallpaper() {
    const vp = $("#preview-viewport");
    const bgEl = $("#desktop-bg");
    const sel = $("#stage-bg");
    if (!vp || !bgEl || !sel) return;
    const val = sel.value;
    vp.className = `preview-viewport bg-${val}`;
    if (val === "wp-custom" && desktopState.customWallpaperDataUrl) {
      bgEl.style.backgroundImage = `url("${desktopState.customWallpaperDataUrl}")`;
      const styleMap = {
        "10": { size: "cover", repeat: "no-repeat" },
        "6": { size: "contain", repeat: "no-repeat" },
        "2": { size: "100% 100%", repeat: "no-repeat" },
        "22": { size: "cover", repeat: "no-repeat" },
        "0": themeCfg.tileWallpaper === "1"
          ? { size: "auto", repeat: "repeat" }
          : { size: "auto", repeat: "no-repeat" },
      };
      const st = styleMap[themeCfg.wallpaperStyle] || styleMap["10"];
      bgEl.style.backgroundSize = st.size;
      bgEl.style.backgroundRepeat = st.repeat;
    } else {
      bgEl.style.backgroundImage = "";
      bgEl.style.backgroundSize = "";
      bgEl.style.backgroundRepeat = "";
    }
  }

  function handleWallpaperFile(file) {
    if (!file) return;
    const reader = new FileReader();
    reader.onload = () => {
      desktopState.customWallpaperDataUrl = String(reader.result || "");
      desktopState.customWallpaperName = file.name;
      themeCfg.wallpaperPath = `%SystemRoot%\\Resources\\Themes\\${themeCfg.folderName}\\Wallpapers\\${file.name}`;
      $("#stage-bg").value = "wp-custom";
      applyDesktopWallpaper();
      renderThemeBuilder();
      B.toast(`已加载桌面壁纸：${file.name}`, "ok");
    };
    reader.readAsDataURL(file);
  }

  $("#stage-bg").addEventListener("change", applyDesktopWallpaper);
  $("#desktop-wp-upload").addEventListener("change", (e) => {
    handleWallpaperFile(e.target.files && e.target.files[0]);
    e.target.value = "";
  });

  // Draggable Preview Window (by titlebar)
  let dragSession = null;

  function isInTitlebarDragArea(x, y) {
    const prev = B.state.preview;
    if (!prev || !prev.captionRect) return false;
    const c = prev.captionRect;
    // Exclude right-side 3 caption buttons (~144px wide)
    const buttonsReserve = 144;
    return x >= c.x && x <= c.x + c.w - buttonsReserve && y >= c.y && y <= c.y + c.h;
  }

  B.tryStartDrag = (evt, x, y) => {
    if (evt.button !== 0) return false;
    if (!isInTitlebarDragArea(x, y)) return false;
    if (typeof focusWindowById === "function") focusWindowById("win-primary");
    else if (!B.state.windowActive) B.sendUi({ event: "active", value: "true" });

    // Authentic Windows Aero Snap: dragging a maximized titlebar restores it under the cursor
    if (B.state.windowMaximized && typeof unmaximizePrimaryForDrag === "function") {
      unmaximizePrimaryForDrag(evt);
    }
    dragSession = {
      startMouseX: evt.clientX,
      startMouseY: evt.clientY,
      startDragX: B.state.dragX,
      startDragY: B.state.dragY,
    };
    $("#stage-wrap").classList.add("dragging");
    evt.preventDefault();
    return true;
  };

  window.addEventListener("mousemove", (e) => {
    if (dragSession) {
      B.state.dragX = Math.round(dragSession.startDragX + (e.clientX - dragSession.startMouseX));
      B.state.dragY = Math.round(dragSession.startDragY + (e.clientY - dragSession.startMouseY));
      B.applyPreviewZoom();
      updateOpenGlassVisual();
    }
  });

  window.addEventListener("mouseup", () => {
    if (dragSession) {
      dragSession = null;
      $("#stage-wrap").classList.remove("dragging");
    }
  });

  $("#preview-canvas").addEventListener("mousemove", (e) => {
    if (dragSession || B.state.pickMode) return;
    const { x, y } = B.canvasCoords(e);
    $("#stage-wrap").classList.toggle("can-drag-title", isInTitlebarDragArea(x, y));
  });



  $("#btn-center-win").addEventListener("click", () => {
    B.state.dragX = 0;
    B.state.dragY = 0;
    B.applyPreviewZoom();
    updateOpenGlassVisual();
  });

  // =========================================================================
  // 5. OpenGlass Live Preview Renderer & Official-Style Config Drawer
  // =========================================================================
  function hexToRgb(hex) {
    const m = /^#?([0-9a-f]{2})([0-9a-f]{2})([0-9a-f]{2})$/i.exec(String(hex || "").trim());
    if (!m) return { r: 116, g: 184, b: 252 };
    return { r: parseInt(m[1], 16), g: parseInt(m[2], 16), b: parseInt(m[3], 16) };
  }

  function hexToArgbDword(hex, alphaHex = "ff") {
    const clean = String(hex || "#74b8fc").replace("#", "").padStart(6, "0").slice(0, 6).toLowerCase();
    return `${alphaHex}${clean}`;
  }

  function hexToBbggrrDword(hex) {
    const { r, g, b } = hexToRgb(hex);
    const h = (n) => n.toString(16).padStart(2, "0");
    return `00${h(b)}${h(g)}${h(r)}`;
  }

  function dwordHex(n) {
    return (n >>> 0).toString(16).padStart(8, "0");
  }

  // Built-in Aero diagonal reflection SVG data URL (authentic Win7/Vista glass streaks)
  const AERO_REFLECTION_SVG = "data:image/svg+xml;utf8," + encodeURIComponent(
    `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 800 400" preserveAspectRatio="none">
      <defs>
        <linearGradient id="g1" x1="0" y1="0" x2="1" y2="1">
          <stop offset="0%" stop-color="white" stop-opacity="0"/>
          <stop offset="22%" stop-color="white" stop-opacity="0.52"/>
          <stop offset="28%" stop-color="white" stop-opacity="0.06"/>
          <stop offset="52%" stop-color="white" stop-opacity="0"/>
          <stop offset="62%" stop-color="white" stop-opacity="0.40"/>
          <stop offset="72%" stop-color="white" stop-opacity="0.05"/>
          <stop offset="100%" stop-color="white" stop-opacity="0"/>
        </linearGradient>
      </defs>
      <rect width="800" height="400" fill="url(#g1)"/>
      <polygon points="90,0 190,0 70,400 -30,400" fill="white" fill-opacity="0.22"/>
      <polygon points="340,0 410,0 290,400 220,400" fill="white" fill-opacity="0.18"/>
      <polygon points="560,0 680,0 560,400 440,400" fill="white" fill-opacity="0.14"/>
    </svg>`
  );

  function updateOpenGlassVisual() {
    const layer = $("#openglass-layer");
    const canvas = $("#preview-canvas");
    const toggleBtn = $("#btn-openglass-toggle");
    if (!layer || !canvas) return;

    toggleBtn.classList.toggle("active", og.enabled);
    const cb = $("#og-enabled");
    if (cb) cb.checked = og.enabled;

    const prev = B.state.preview;
    if (!og.enabled || !prev || !prev.windowRect) {
      layer.classList.add("hidden");
      canvas.style.mixBlendMode = "";
      applyOpenGlassTextOverrides(false);
      return;
    }

    const w = prev.windowRect;
    const cap = prev.captionRect || { x: w.x, y: w.y, w: w.w, h: 32 };
    const isActive = B.state.windowActive;

    layer.classList.remove("hidden");
    layer.style.left = `${w.x}px`;
    layer.style.top = `${w.y}px`;
    layer.style.width = `${w.w}px`;
    layer.style.height = `${w.h}px`;

    const radius = og.DisableModernBorders ? 0 : Math.max(0, Number(og.RoundRectRadius) || 0);
    layer.style.borderRadius = `${radius}px`;

    // Determine effective blur (D3D11 uses fixed sigma=3px; non-D3D uses BlurAmount)
    const opaque = !og.EnableTransparency || og.ColorizationOpaqueBlend === 1;
    const blurPx = opaque
      ? 0
      : og.UseDirect3DRendering === 1
      ? 6
      : Math.max(0, Number(og.BlurAmount) || 0) * 1.35;

    const blurEl = layer.querySelector(".og-blur");
    const tintEl = layer.querySelector(".og-tint");
    const afterglowEl = layer.querySelector(".og-afterglow");
    const reflEl = layer.querySelector(".og-reflection");
    const matEl = layer.querySelector(".og-material");
    const rimEl = layer.querySelector(".og-rim");
    const glowEl = layer.querySelector(".og-caption-glow");

    const baseColorHex = og.useColorOverride
      ? og.ColorizationColorOverride
      : (!isActive && og.useSeparateInactiveColor ? og.ColorizationColorInactive : og.ColorizationColor);
    const afterglowHex = og.useColorOverride ? og.ColorizationAfterglowOverride : og.ColorizationAfterglow;
    const cRgb = hexToRgb(baseColorHex);
    const aRgb = hexToRgb(afterglowHex);

    if (opaque) {
      blurEl.style.backdropFilter = "none";
      blurEl.style.webkitBackdropFilter = "none";
      tintEl.style.background = `rgb(${cRgb.r}, ${cRgb.g}, ${cRgb.b})`;
      afterglowEl.style.background = "none";
    } else if (og.GlassType === 1) {
      // Windows 7 Aero Glass composition formula: ColorBalance + AfterglowBalance + BlurBalance
      const cBal = (og.useBalanceOverride ? og.ColorizationColorBalanceOverride : og.ColorizationColorBalance) / 100;
      const aBal = (og.useBalanceOverride ? og.ColorizationAfterglowBalanceOverride : og.ColorizationAfterglowBalance) / 100;
      const bBal = (og.useBalanceOverride ? og.ColorizationBlurBalanceOverride : og.ColorizationBlurBalance) / 100;
      const activeFactor = isActive ? 1.0 : 0.52;
      const sat = Math.round(110 + (1 - bBal) * 50);
      blurEl.style.backdropFilter = `blur(${blurPx.toFixed(1)}px) saturate(${sat}%) brightness(${isActive ? 1.04 : 0.98})`;
      blurEl.style.webkitBackdropFilter = blurEl.style.backdropFilter;

      const tintAlpha = Math.min(0.88, (0.14 + cBal * 0.72) * activeFactor);
      const glowAlpha = Math.min(0.65, aBal * 0.55 * activeFactor);
      tintEl.style.background = `linear-gradient(180deg, rgba(${cRgb.r},${cRgb.g},${cRgb.b},${(tintAlpha * 1.15).toFixed(3)}) 0%, rgba(${cRgb.r},${cRgb.g},${cRgb.b},${(tintAlpha * 0.85).toFixed(3)}) 100%)`;
      afterglowEl.style.background = `radial-gradient(ellipse at 50% 0%, rgba(${aRgb.r},${aRgb.g},${aRgb.b},${glowAlpha.toFixed(3)}) 0%, rgba(${aRgb.r},${aRgb.g},${aRgb.b},0) 75%)`;
    } else {
      // Windows Vista Glass composition formula: GlassOpacity / GlassOpacityInactive
      const opVal = !isActive && og.useSeparateInactiveOpacity ? og.GlassOpacityInactive : og.GlassOpacity;
      const alpha = Math.min(0.92, (opVal / 100) * (isActive ? 0.78 : 0.45));
      blurEl.style.backdropFilter = `blur(${blurPx.toFixed(1)}px) saturate(125%)`;
      blurEl.style.webkitBackdropFilter = blurEl.style.backdropFilter;
      tintEl.style.background = `linear-gradient(180deg, rgba(${cRgb.r},${cRgb.g},${cRgb.b},${alpha.toFixed(3)}) 0%, rgba(${Math.round(cRgb.r * 0.7)},${Math.round(cRgb.g * 0.7)},${Math.round(cRgb.b * 0.7)},${(alpha * 0.82).toFixed(3)}) 100%)`;
      afterglowEl.style.background = "none";
    }

    // Aero Reflection + Live Drag Parallax!
    const reflStrength = (og.ColorizationGlassReflectionPolicyAll || og.policyWindowFrame)
      ? Math.max(0, Math.min(100, Number(og.ColorizationGlassReflectionIntensity) || 0)) / 100
      : 0;
    if (reflStrength > 0) {
      const parallax = (Number(og.ColorizationGlassReflectionParallaxIntensity) || 0) / 100;
      // At 0% parallax, reflection stays screen-anchored (-dragX); at 100%, follows window (0)
      const shiftX = -B.state.dragX * (1 - parallax);
      const shiftY = -B.state.dragY * (1 - parallax) * 0.35;
      reflEl.style.backgroundImage = `url("${og.customReflectionDataUrl || AERO_REFLECTION_SVG}")`;
      reflEl.style.backgroundSize = "140% 140%";
      reflEl.style.backgroundPosition = `${Math.round(shiftX)}px ${Math.round(shiftY)}px`;
      reflEl.style.opacity = String((reflStrength * (isActive ? 0.85 : 0.5)).toFixed(2));
    } else {
      reflEl.style.backgroundImage = "none";
      reflEl.style.opacity = "0";
    }

    // Custom Material Texture
    if (og.MaterialOpacity > 0 && og.customMaterialDataUrl) {
      matEl.style.backgroundImage = `url("${og.customMaterialDataUrl}")`;
      matEl.style.backgroundRepeat = "repeat";
      matEl.style.opacity = String((og.MaterialOpacity / 100).toFixed(2));
    } else {
      matEl.style.backgroundImage = "none";
      matEl.style.opacity = "0";
    }

    rimEl.style.borderRadius = `${radius}px`;
    rimEl.style.borderColor = og.DisableModernBorders
      ? "transparent"
      : isActive
      ? "rgba(255,255,255,0.62)"
      : "rgba(255,255,255,0.34)";

    // Title Text Aero Glow Halo (TextGlowMode 1/2/3)
    const showGlow = og.TextGlowMode > 0 && !og.hookDisableCaptionText;
    glowEl.style.opacity = showGlow ? (isActive ? "0.95" : "0.55") : "0";
    glowEl.style.top = `${Math.max(0, Math.round((cap.h - 24) / 2))}px`;
    glowEl.style.left = og.CenterCaption > 0 ? `${Math.round(w.w / 2 - 95)}px` : "28px";

    // Make the top caption strip of the preview canvas semi-translucent so the live OpenGlass blur shines through!
    applyOpenGlassCanvasMask(cap);
    applyOpenGlassTextOverrides(true);
  }

  function applyOpenGlassCanvasMask(cap) {
    // Subtle translucent mask only on caption area via CSS mask-image is not needed if we keep client opaque;
    // instead, we draw a soft frosted glass overlay ABOVE the caption strip when needed OR lower caption opacity.
    // Even better: when OpenGlass is active, let the OpenGlass layer sit right behind the titlebar by blending
    // the caption band cleanly! Let's apply a vertical CSS linear-gradient mask ONLY when OpenGlass is ON,
    // keeping the client area 100% crisp opaque and the titlebar 28% theme-atlas + 72% live OpenGlass blur!
    const canvas = $("#preview-canvas");
    if (!canvas) return;
    if (!og.enabled || !cap) {
      canvas.style.webkitMaskImage = "";
      canvas.style.maskImage = "";
      return;
    }
    const capBottom = cap.y + cap.h;
    const h = canvas.height || 800;
    const pct = ((capBottom / h) * 100).toFixed(2);
    const topOp = og.ColorizationOpaqueBlend || !og.EnableTransparency ? 0.85 : 0.28;
    const grad = `linear-gradient(to bottom, rgba(0,0,0,${topOp}) 0%, rgba(0,0,0,${topOp}) ${pct}%, rgba(0,0,0,1) ${pct}%, rgba(0,0,0,1) 100%)`;
    canvas.style.webkitMaskImage = grad;
    canvas.style.maskImage = grad;
  }

  function applyOpenGlassTextOverrides(active) {
    const prev = B.state.preview;
    const layer = $("#text-layer");
    if (!layer || !prev || !prev.captionRect) return;
    const cap = prev.captionRect;
    const items = Array.from(layer.querySelectorAll(".text-item"));
    for (const el of items) {
      const top = parseFloat(el.style.top) || 0;
      const isTitle = top >= cap.y - 2 && top <= cap.y + cap.h + 2;
      if (!isTitle) continue;
      if (!active || og.hookDisableCaptionText) {
        el.style.textShadow = "";
        el.style.width = "";
        el.style.textAlign = "";
        continue;
      }
      const isWinActive = B.state.windowActive;
      if (og.TextGlowMode > 0) {
        const g = og.TextGlowMode === 3 ? Math.max(4, og.TextGlowSize) : 10;
        el.style.textShadow = `0 0 ${g}px rgba(255,255,255,0.92), 0 0 ${Math.round(g * 1.8)}px rgba(255,255,255,0.65)`;
      } else {
        el.style.textShadow = "";
      }
      const mode = isWinActive ? og.ColorizationColorCaptionMode : og.ColorizationColorCaptionInactiveMode;
      const custom = isWinActive ? og.ColorizationColorCaptionCustom : og.ColorizationColorCaptionInactiveCustom;
      if (mode === "custom") {
        el.style.color = custom;
      } else if (mode === "auto") {
        el.style.color = isWinActive ? "#0f172a" : "#334155";
      }
      if (og.CenterCaption > 0) {
        el.style.left = `${cap.x + Math.round(cap.w / 2)}px`;
        el.style.transform = "translate(-50%, -50%)";
      }
    }
  }

  // Render OpenGlass Official-Style Config Panel Tabs
  function renderOgDrawerBody() {
    const body = $("#og-body");
    if (!body) return;
    $("#og-scope-badge").textContent = og.scope.toUpperCase();

    if (activeOgTab === "colors") {
      const swatchesHtml = AERO_SWATCHES.map(
        (s) =>
          `<button class="og-swatch${og.ColorizationColor.toLowerCase() === s.hex.toLowerCase() ? " active" : ""}" style="background:${s.hex}" title="${s.name} (${s.hex})" data-og-swatch="${s.hex}"></button>`
      ).join("");

      body.innerHTML = `
        <div class="og-section">
          <div class="og-section-title">透明度 (Transparency)</div>
          <label class="og-field-row">
            <span>启用玻璃透明效果</span>
            <input type="checkbox" data-og-bool="EnableTransparency" ${og.EnableTransparency ? "checked" : ""} />
          </label>
          <label class="og-field-row">
            <span>强制不透明混合 (ColorizationOpaqueBlend)</span>
            <input type="checkbox" data-og-bool="ColorizationOpaqueBlend" ${og.ColorizationOpaqueBlend ? "checked" : ""} />
          </label>
        </div>

        <div class="og-section">
          <div class="og-section-title">玻璃调色板 (Glass Palette)</div>
          <div class="og-swatches">${swatchesHtml}</div>
          <div class="og-field-row" style="margin-top:4px">
            <span>自定义主色 (ColorizationColor)</span>
            <input type="color" data-og-key="ColorizationColor" value="${og.ColorizationColor}" />
          </div>
          <div class="og-field-row">
            <span>Win7 辉光色 (ColorizationAfterglow)</span>
            <input type="color" data-og-key="ColorizationAfterglow" value="${og.ColorizationAfterglow}" />
          </div>
          <label class="og-field-row">
            <span>非激活窗口单独配色 (Vista)</span>
            <input type="checkbox" data-og-rawbool="useSeparateInactiveColor" ${og.useSeparateInactiveColor ? "checked" : ""} />
          </label>
          ${og.useSeparateInactiveColor ? `<div class="og-field-row"><span>非激活色 (ColorizationColorInactive)</span><input type="color" data-og-key="ColorizationColorInactive" value="${og.ColorizationColorInactive}" /></div>` : ""}
        </div>

        <div class="og-section">
          <div class="og-section-title">颜色强度 (Color Intensity)</div>
          <label class="og-field">
            <div class="og-field-row"><span>颜色强度 (GlassOpacity)</span><span>${og.GlassOpacity}%</span></div>
            <input type="range" min="10" max="85" data-og-num="GlassOpacity" value="${og.GlassOpacity}" />
          </label>
          <label class="og-field-row">
            <span>非激活窗口单独强度</span>
            <input type="checkbox" data-og-rawbool="useSeparateInactiveOpacity" ${og.useSeparateInactiveOpacity ? "checked" : ""} />
          </label>
          ${og.useSeparateInactiveOpacity ? `<label class="og-field"><div class="og-field-row"><span>非激活强度 (GlassOpacityInactive)</span><span>${og.GlassOpacityInactive}%</span></div><input type="range" min="0" max="100" data-og-num="GlassOpacityInactive" value="${og.GlassOpacityInactive}" /></label>` : ""}
        </div>

        <div class="og-section">
          <div class="og-section-title">Windows 7 合成参数 (Composition Parameters)</div>
          <label class="og-field">
            <div class="og-field-row"><span>色彩平衡 (ColorBalance)</span><span>${og.ColorizationColorBalance}</span></div>
            <input type="range" min="0" max="100" data-og-num="ColorizationColorBalance" value="${og.ColorizationColorBalance}" />
          </label>
          <label class="og-field">
            <div class="og-field-row"><span>辉光平衡 (AfterglowBalance)</span><span>${og.ColorizationAfterglowBalance}</span></div>
            <input type="range" min="0" max="100" data-og-num="ColorizationAfterglowBalance" value="${og.ColorizationAfterglowBalance}" />
          </label>
          <label class="og-field">
            <div class="og-field-row"><span>模糊平衡 (BlurBalance)</span><span>${og.ColorizationBlurBalance}</span></div>
            <input type="range" min="0" max="100" data-og-num="ColorizationBlurBalance" value="${og.ColorizationBlurBalance}" />
          </label>
        </div>
      `;
    } else if (activeOgTab === "appearance") {
      const blurDev = Math.round(og.BlurAmount / 0.3);
      body.innerHTML = `
        <div class="og-section">
          <div class="og-section-title">玻璃类型与模糊 (Glass &amp; Blur)</div>
          <div class="og-field-row">
            <span>玻璃渲染模式 (GlassType)</span>
            <select class="select xs" data-og-num="GlassType">
              <option value="0" ${og.GlassType === 0 ? "selected" : ""}>0 — Windows Vista 玻璃</option>
              <option value="1" ${og.GlassType === 1 ? "selected" : ""}>1 — Windows 7 Aero</option>
            </select>
          </div>
          <label class="og-field">
            <div class="og-field-row"><span>模糊量 (BlurAmount / Deviation=${blurDev})</span><span>${og.BlurAmount}</span></div>
            <input type="range" min="0" max="30" data-og-num="BlurAmount" value="${og.BlurAmount}" />
          </label>
          <div class="og-field-row">
            <span>模糊优化 (BlurOptimization)</span>
            <select class="select xs" data-og-num="BlurOptimization">
              <option value="0" ${og.BlurOptimization === 0 ? "selected" : ""}>0 — 速度优先 (Speed)</option>
              <option value="1" ${og.BlurOptimization === 1 ? "selected" : ""}>1 — 平衡 (Balance)</option>
              <option value="2" ${og.BlurOptimization === 2 ? "selected" : ""}>2 — 画质优先 (Quality)</option>
            </select>
          </div>
          <label class="og-field">
            <div class="og-field-row"><span>玻璃圆角半径 (RoundRectRadius)</span><span>${og.RoundRectRadius}px</span></div>
            <input type="range" min="0" max="16" data-og-num="RoundRectRadius" value="${og.RoundRectRadius}" />
          </label>
          <label class="og-field-row">
            <span>替换系统 Accent/亚克力 (GlassOverrideAccent)</span>
            <input type="checkbox" data-og-bool="GlassOverrideAccent" ${og.GlassOverrideAccent ? "checked" : ""} />
          </label>
        </div>

        <div class="og-section">
          <div class="og-section-title">Aero 反光纹理 (Glass Reflection)</div>
          <label class="og-field">
            <div class="og-field-row"><span>反光强度 (ReflectionIntensity)</span><span>${og.ColorizationGlassReflectionIntensity}%</span></div>
            <input type="range" min="0" max="100" data-og-num="ColorizationGlassReflectionIntensity" value="${og.ColorizationGlassReflectionIntensity}" />
          </label>
          <label class="og-field">
            <div class="og-field-row"><span>拖动视差强度 (ReflectionParallax)</span><span>${og.ColorizationGlassReflectionParallaxIntensity}%</span></div>
            <input type="range" min="0" max="100" data-og-num="ColorizationGlassReflectionParallaxIntensity" value="${og.ColorizationGlassReflectionParallaxIntensity}" />
          </label>
          <div class="og-field">
            <span>自定义反光 PNG 绝对路径 (CustomThemeReflection)</span>
            <input class="input xs" type="text" data-og-key="CustomThemeReflection" value="${escAttr(og.CustomThemeReflection)}" placeholder="如 C:\\OpenGlass\\reflection.png" />
          </div>
          <div class="row-inline">
            <label class="btn ghost xs">预览本地反光图<input id="og-refl-file" type="file" accept="image/png,image/webp" hidden /></label>
            <button id="og-refl-clear" class="btn ghost xs">恢复默认反光</button>
          </div>
        </div>

        <div class="og-section">
          <div class="og-section-title">玻璃材质平铺 (Material Texture)</div>
          <label class="og-field">
            <div class="og-field-row"><span>材质不透明度 (MaterialOpacity)</span><span>${og.MaterialOpacity}%</span></div>
            <input type="range" min="0" max="100" data-og-num="MaterialOpacity" value="${og.MaterialOpacity}" />
          </label>
          <div class="og-field">
            <span>材质 PNG 绝对路径 (CustomThemeMaterial)</span>
            <input class="input xs" type="text" data-og-key="CustomThemeMaterial" value="${escAttr(og.CustomThemeMaterial)}" placeholder="如 C:\\OpenGlass\\material.png" />
          </div>
          <div class="row-inline">
            <label class="btn ghost xs">预览本地材质图<input id="og-mat-file" type="file" accept="image/png,image/webp" hidden /></label>
            <button id="og-mat-clear" class="btn ghost xs">清除材质</button>
          </div>
        </div>
      `;
    } else if (activeOgTab === "theme") {
      body.innerHTML = `
        <div class="og-section">
          <div class="og-section-title">标题栏与按钮 (Caption &amp; Buttons)</div>
          <div class="og-field-row">
            <span>三大金刚键风格 (CaptionButtons)</span>
            <select class="select xs" data-og-num="CaptionButtons">
              <option value="0" ${og.CaptionButtons === 0 ? "selected" : ""}>0 — 系统原版 (Vanilla)</option>
              <option value="1" ${og.CaptionButtons === 1 ? "selected" : ""}>1 — Windows Vista</option>
              <option value="2" ${og.CaptionButtons === 2 ? "selected" : ""}>2 — Windows 7</option>
              <option value="3" ${og.CaptionButtons === 3 ? "selected" : ""}>3 — Windows 8</option>
            </select>
          </div>
          <div class="og-field-row">
            <span>标题对齐方式 (CenterCaption)</span>
            <select class="select xs" data-og-num="CenterCaption">
              <option value="0" ${og.CenterCaption === 0 ? "selected" : ""}>0 — 居左 (Left)</option>
              <option value="1" ${og.CenterCaption === 1 ? "selected" : ""}>1 — 居中 (Centered)</option>
              <option value="2" ${og.CenterCaption === 2 ? "selected" : ""}>2 — Win8 居中</option>
            </select>
          </div>
          <div class="og-field-row">
            <span>标题文字辉光 (TextGlowMode)</span>
            <select class="select xs" data-og-num="TextGlowMode">
              <option value="0" ${og.TextGlowMode === 0 ? "selected" : ""}>0 — 无辉光</option>
              <option value="1" ${og.TextGlowMode === 1 ? "selected" : ""}>1 — 图集辉光 (Atlas)</option>
              <option value="2" ${og.TextGlowMode === 2 ? "selected" : ""}>2 — 遵循主题透明度</option>
              <option value="3" ${og.TextGlowMode === 3 ? "selected" : ""}>3 — 合成主题辉光</option>
            </select>
          </div>
          ${og.TextGlowMode === 3 ? `<label class="og-field"><div class="og-field-row"><span>合成辉光大小 (High Word)</span><span>${og.TextGlowSize}px</span></div><input type="range" min="0" max="24" data-og-num="TextGlowSize" value="${og.TextGlowSize}" /></label>` : ""}
        </div>

        <div class="og-section">
          <div class="og-section-title">标题文字颜色 (ColorizationColorCaption)</div>
          <div class="og-field-row">
            <span>激活标题色</span>
            <select class="select xs" data-og-key="ColorizationColorCaptionMode">
              <option value="auto" ${og.ColorizationColorCaptionMode === "auto" ? "selected" : ""}>OpenGlass 自动 (0xFFFFFFFD)</option>
              <option value="windows" ${og.ColorizationColorCaptionMode === "windows" ? "selected" : ""}>系统默认 (0xFFFFFFFF)</option>
              <option value="theme" ${og.ColorizationColorCaptionMode === "theme" ? "selected" : ""}>读取主题 TEXTCOLOR (0xFFFFFFFE)</option>
              <option value="custom" ${og.ColorizationColorCaptionMode === "custom" ? "selected" : ""}>自定义颜色</option>
            </select>
          </div>
          ${og.ColorizationColorCaptionMode === "custom" ? `<div class="og-field-row"><span>自定义激活标题色</span><input type="color" data-og-key="ColorizationColorCaptionCustom" value="${og.ColorizationColorCaptionCustom}" /></div>` : ""}
          <div class="og-field-row">
            <span>非激活标题色</span>
            <select class="select xs" data-og-key="ColorizationColorCaptionInactiveMode">
              <option value="auto" ${og.ColorizationColorCaptionInactiveMode === "auto" ? "selected" : ""}>OpenGlass 自动</option>
              <option value="windows" ${og.ColorizationColorCaptionInactiveMode === "windows" ? "selected" : ""}>系统默认</option>
              <option value="theme" ${og.ColorizationColorCaptionInactiveMode === "theme" ? "selected" : ""}>读取主题 TEXTCOLOR</option>
              <option value="custom" ${og.ColorizationColorCaptionInactiveMode === "custom" ? "selected" : ""}>自定义颜色</option>
            </select>
          </div>
          ${og.ColorizationColorCaptionInactiveMode === "custom" ? `<div class="og-field-row"><span>自定义非激活标题色</span><input type="color" data-og-key="ColorizationColorCaptionInactiveCustom" value="${og.ColorizationColorCaptionInactiveCustom}" /></div>` : ""}
        </div>

        <div class="og-section">
          <div class="og-section-title">自定义主题图集 (CustomThemeAtlas)</div>
          <div class="og-field">
            <span>PNG 图集绝对路径（可配套 .png.layout）</span>
            <input class="input xs" type="text" data-og-key="CustomThemeAtlas" value="${escAttr(og.CustomThemeAtlas)}" placeholder="如 C:\\OpenGlass\\win7atlas.png" />
          </div>
        </div>
      `;
    } else if (activeOgTab === "system") {
      body.innerHTML = `
        <div class="og-section">
          <div class="og-section-title">渲染引擎与电源 (Renderer &amp; Power)</div>
          <label class="og-field-row">
            <span>使用 Direct3D 11 渲染器 (固定 σ=3px)</span>
            <input type="checkbox" data-og-bool="UseDirect3DRendering" ${og.UseDirect3DRendering ? "checked" : ""} />
          </label>
          <div class="og-key-hint">UseDirect3DRendering=1 时忽略 BlurDeviation 与 BlurOptimization</div>
          <label class="og-field-row">
            <span>省电模式下关闭透明玻璃</span>
            <input type="checkbox" data-og-bool="DisableGlassOnBattery" ${og.DisableGlassOnBattery ? "checked" : ""} />
          </label>
          <div class="og-key-hint">DisableGlassOnBattery (默认 1)</div>
        </div>

        <div class="og-section">
          <div class="og-section-title">兼容性缓解 (Compatibility Mitigations)</div>
          <label class="og-field-row">
            <span>仅对支持的 Shell 窗口应用 Accent 覆盖</span>
            <input type="checkbox" data-og-bool="EnableUxMitigation" ${og.EnableUxMitigation ? "checked" : ""} />
          </label>
          <div class="og-key-hint">EnableUxMitigation (Bit 0x1，默认 1)</div>
        </div>
      `;
    } else if (activeOgTab === "registry") {
      body.innerHTML = `
        <div class="og-section">
          <div class="og-section-title">边框与现代圆角 <span class="og-reg-badge">仅注册表</span></div>
          <label class="og-field-row">
            <span>禁用 Win11 现代圆角边框 (DisableModernBorders)</span>
            <input type="checkbox" data-og-bool="DisableModernBorders" ${og.DisableModernBorders ? "checked" : ""} />
          </label>
          <div class="og-field-row">
            <span>不透明+最大化优先级 (OpaqueBlendPriority)</span>
            <select class="select xs" data-og-key="ColorizationOpaqueBlendPriority">
              <option value="auto" ${og.ColorizationOpaqueBlendPriority === "auto" ? "selected" : ""}>自动 (0xFFFFFFFF)</option>
              <option value="0" ${og.ColorizationOpaqueBlendPriority === "0" ? "selected" : ""}>0 — 优先 Maximized (Vista)</option>
              <option value="1" ${og.ColorizationOpaqueBlendPriority === "1" ? "selected" : ""}>1 — 优先 Opaque (Win7)</option>
            </select>
          </div>
        </div>

        <div class="og-section">
          <div class="og-section-title">强制色彩/平衡覆盖 (*Override) <span class="og-reg-badge">仅注册表</span></div>
          <label class="og-field-row">
            <span>强制覆盖系统主色/辉光 (*Override)</span>
            <input type="checkbox" data-og-rawbool="useColorOverride" ${og.useColorOverride ? "checked" : ""} />
          </label>
          ${og.useColorOverride ? `
            <div class="og-field-row"><span>ColorizationColorOverride</span><input type="color" data-og-key="ColorizationColorOverride" value="${og.ColorizationColorOverride}" /></div>
            <div class="og-field-row"><span>ColorizationAfterglowOverride</span><input type="color" data-og-key="ColorizationAfterglowOverride" value="${og.ColorizationAfterglowOverride}" /></div>
          ` : ""}
          <label class="og-field-row">
            <span>强制覆盖 Win7 三项平衡值</span>
            <input type="checkbox" data-og-rawbool="useBalanceOverride" ${og.useBalanceOverride ? "checked" : ""} />
          </label>
          ${og.useBalanceOverride ? `
            <label class="og-field"><div class="og-field-row"><span>ColorBalanceOverride</span><span>${og.ColorizationColorBalanceOverride}</span></div><input type="range" min="0" max="100" data-og-num="ColorizationColorBalanceOverride" value="${og.ColorizationColorBalanceOverride}" /></label>
            <label class="og-field"><div class="og-field-row"><span>AfterglowBalanceOverride</span><span>${og.ColorizationAfterglowBalanceOverride}</span></div><input type="range" min="0" max="100" data-og-num="ColorizationAfterglowBalanceOverride" value="${og.ColorizationAfterglowBalanceOverride}" /></label>
            <label class="og-field"><div class="og-field-row"><span>BlurBalanceOverride</span><span>${og.ColorizationBlurBalanceOverride}</span></div><input type="range" min="0" max="100" data-og-num="ColorizationBlurBalanceOverride" value="${og.ColorizationBlurBalanceOverride}" /></label>
          ` : ""}
        </div>

        <div class="og-section">
          <div class="og-section-title">混合基色与附加不透明度 <span class="og-reg-badge">仅注册表</span></div>
          <div class="og-field-row">
            <span>透明基色 (BaseTransparent)</span>
            <select class="select xs" data-og-key="ColorizationBaseTransparentMode">
              <option value="auto" ${og.ColorizationBaseTransparentMode === "auto" ? "selected" : ""}>Auto (0xFFFFFFFE)</option>
              <option value="theme" ${og.ColorizationBaseTransparentMode === "theme" ? "selected" : ""}>Theme (0xFFFFFFFF)</option>
              <option value="custom" ${og.ColorizationBaseTransparentMode === "custom" ? "selected" : ""}>自定义</option>
            </select>
          </div>
          ${og.ColorizationBaseTransparentMode === "custom" ? `<div class="og-field-row"><span>自定义透明基色</span><input type="color" data-og-key="ColorizationBaseTransparentCustom" value="${og.ColorizationBaseTransparentCustom}" /></div>` : ""}
          <div class="og-field-row">
            <span>最大化基色 (BaseMaximized)</span>
            <select class="select xs" data-og-key="ColorizationBaseMaximizedMode">
              <option value="auto" ${og.ColorizationBaseMaximizedMode === "auto" ? "selected" : ""}>Auto (0xFFFFFFFE)</option>
              <option value="theme" ${og.ColorizationBaseMaximizedMode === "theme" ? "selected" : ""}>Theme (0xFFFFFFFF)</option>
              <option value="custom" ${og.ColorizationBaseMaximizedMode === "custom" ? "selected" : ""}>自定义</option>
            </select>
          </div>
          ${og.ColorizationBaseMaximizedMode === "custom" ? `<div class="og-field-row"><span>自定义最大化基色</span><input type="color" data-og-key="ColorizationBaseMaximizedCustom" value="${og.ColorizationBaseMaximizedCustom}" /></div>` : ""}
          <div class="og-field-row">
            <span>附加玻璃系数 (ColorizationOpacity)</span>
            <select class="select xs" data-og-key="ColorizationOpacityMode">
              <option value="auto" ${og.ColorizationOpacityMode === "auto" ? "selected" : ""}>Auto (0xFFFFFFFE)</option>
              <option value="theme" ${og.ColorizationOpacityMode === "theme" ? "selected" : ""}>Theme (0xFFFFFFFF)</option>
              <option value="custom" ${og.ColorizationOpacityMode === "custom" ? "selected" : ""}>自定义 (%)</option>
            </select>
          </div>
          ${og.ColorizationOpacityMode === "custom" ? `<label class="og-field"><div class="og-field-row"><span>数值 (0-100%)</span><span>${og.ColorizationOpacityCustom}%</span></div><input type="range" min="0" max="100" data-og-num="ColorizationOpacityCustom" value="${og.ColorizationOpacityCustom}" /></label>` : ""}
        </div>

        <div class="og-section">
          <div class="og-section-title">反光策略位掩码 (ReflectionPolicy) <span class="og-reg-badge">仅注册表</span></div>
          <label class="og-field-row"><span>全部启用 (0xFFFFFFFF 默认)</span><input type="checkbox" data-og-rawbool="ColorizationGlassReflectionPolicyAll" ${og.ColorizationGlassReflectionPolicyAll ? "checked" : ""} /></label>
          ${!og.ColorizationGlassReflectionPolicyAll ? `
            <label class="og-field-row"><span>窗口边框 (1&lt;&lt;0 = 0x1)</span><input type="checkbox" data-og-rawbool="policyWindowFrame" ${og.policyWindowFrame ? "checked" : ""} /></label>
            <label class="og-field-row"><span>Aero Peek (1&lt;&lt;2 = 0x4)</span><input type="checkbox" data-og-rawbool="policyAeroPeek" ${og.policyAeroPeek ? "checked" : ""} /></label>
            <label class="og-field-row"><span>Legacy Aero Snap (1&lt;&lt;3 = 0x8)</span><input type="checkbox" data-og-rawbool="policyAeroSnap" ${og.policyAeroSnap ? "checked" : ""} /></label>
          ` : ""}
        </div>

        <div class="og-section">
          <div class="og-section-title">按钮辉光 Part ID &amp; 安全区 <span class="og-reg-badge">仅注册表</span></div>
          <div class="og-field-row"><span>MINMAXBUTTONGLOWid</span><input class="input xs num" type="number" data-og-num="MINMAXBUTTONGLOWid" value="${og.MINMAXBUTTONGLOWid}" /></div>
          <div class="og-field-row"><span>CLOSEBUTTONGLOWid</span><input class="input xs num" type="number" data-og-num="CLOSEBUTTONGLOWid" value="${og.CLOSEBUTTONGLOWid}" /></div>
          <div class="og-field-row"><span>TOOLCLOSEBUTTONGLOWid</span><input class="input xs num" type="number" data-og-num="TOOLCLOSEBUTTONGLOWid" value="${og.TOOLCLOSEBUTTONGLOWid}" /></div>
          <div class="og-field-row">
            <span>安全区保护 (GlassSafetyZoneMode)</span>
            <select class="select xs" data-og-num="GlassSafetyZoneMode">
              <option value="0" ${og.GlassSafetyZoneMode === 0 ? "selected" : ""}>0 — 禁用</option>
              <option value="1" ${og.GlassSafetyZoneMode === 1 ? "selected" : ""}>1 — 可见区域应用 (默认)</option>
              <option value="2" ${og.GlassSafetyZoneMode === 2 ? "selected" : ""}>2 — 全局绘制应用</option>
            </select>
          </div>
        </div>

        <div class="og-section">
          <div class="og-section-title">启动钩子禁用 (DisabledHooks) <span class="og-reg-badge">仅注册表</span></div>
          <label class="og-field-row"><span>0x01 禁用 CaptionTextHandler</span><input type="checkbox" data-og-rawbool="hookDisableCaptionText" ${og.hookDisableCaptionText ? "checked" : ""} /></label>
          <label class="og-field-row"><span>0x02 禁用 AccentOverrider</span><input type="checkbox" data-og-rawbool="hookDisableAccent" ${og.hookDisableAccent ? "checked" : ""} /></label>
          <label class="og-field-row"><span>0x04 禁用 GlassFrameHandler</span><input type="checkbox" data-og-rawbool="hookDisableGlassFrame" ${og.hookDisableGlassFrame ? "checked" : ""} /></label>
          <label class="og-field-row"><span>0x08 禁用 GlassReflectionHandler</span><input type="checkbox" data-og-rawbool="hookDisableReflection" ${og.hookDisableReflection ? "checked" : ""} /></label>
          <label class="og-field-row"><span>0x10 禁用 CaptionMetricsTweaker</span><input type="checkbox" data-og-rawbool="hookDisableCaptionMetrics" ${og.hookDisableCaptionMetrics ? "checked" : ""} /></label>
        </div>
      `;
    }

    // Bind interactive listeners inside #og-body
    body.querySelectorAll("[data-og-swatch]").forEach((btn) => {
      btn.addEventListener("click", () => {
        og.ColorizationColor = btn.dataset.ogSwatch;
        og.ColorizationAfterglow = btn.dataset.ogSwatch;
        renderOgDrawerBody();
        updateOpenGlassVisual();
      });
    });

    body.querySelectorAll("[data-og-key]").forEach((el) => {
      const ev = el.tagName === "SELECT" ? "change" : "input";
      el.addEventListener(ev, () => {
        og[el.dataset.ogKey] = el.value;
        if (el.tagName === "SELECT") renderOgDrawerBody();
        updateOpenGlassVisual();
      });
    });

    body.querySelectorAll("[data-og-num]").forEach((el) => {
      const ev = el.tagName === "SELECT" ? "change" : "input";
      el.addEventListener(ev, () => {
        og[el.dataset.ogNum] = Number(el.value);
        if (el.type === "range") {
          const valSpan = el.parentElement.querySelector(".og-field-row span:last-child");
          if (valSpan) {
            const unit = valSpan.textContent.endsWith("%") ? "%" : valSpan.textContent.endsWith("px") ? "px" : "";
            valSpan.textContent = `${og[el.dataset.ogNum]}${unit}`;
          }
        } else {
          renderOgDrawerBody();
        }
        updateOpenGlassVisual();
      });
    });

    body.querySelectorAll("[data-og-bool]").forEach((el) => {
      el.addEventListener("change", () => {
        og[el.dataset.ogBool] = el.checked ? 1 : 0;
        updateOpenGlassVisual();
      });
    });

    body.querySelectorAll("[data-og-rawbool]").forEach((el) => {
      el.addEventListener("change", () => {
        og[el.dataset.ogRawbool] = el.checked;
        renderOgDrawerBody();
        updateOpenGlassVisual();
      });
    });

    const reflFile = $("#og-refl-file");
    if (reflFile) {
      reflFile.addEventListener("change", (e) => {
        const f = e.target.files && e.target.files[0];
        if (!f) return;
        const r = new FileReader();
        r.onload = () => {
          og.customReflectionDataUrl = String(r.result || "");
          if (!og.CustomThemeReflection) og.CustomThemeReflection = `C:\\OpenGlass\\${f.name}`;
          renderOgDrawerBody();
          updateOpenGlassVisual();
          B.toast(`已加载自定义反光图：${f.name}`, "ok");
        };
        r.readAsDataURL(f);
      });
    }
    const reflClear = $("#og-refl-clear");
    if (reflClear) {
      reflClear.addEventListener("click", () => {
        og.customReflectionDataUrl = "";
        og.CustomThemeReflection = "";
        renderOgDrawerBody();
        updateOpenGlassVisual();
      });
    }

    const matFile = $("#og-mat-file");
    if (matFile) {
      matFile.addEventListener("change", (e) => {
        const f = e.target.files && e.target.files[0];
        if (!f) return;
        const r = new FileReader();
        r.onload = () => {
          og.customMaterialDataUrl = String(r.result || "");
          if (!og.CustomThemeMaterial) og.CustomThemeMaterial = `C:\\OpenGlass\\${f.name}`;
          if (og.MaterialOpacity === 0) og.MaterialOpacity = 25;
          renderOgDrawerBody();
          updateOpenGlassVisual();
          B.toast(`已加载自定义材质图：${f.name}`, "ok");
        };
        r.readAsDataURL(f);
      });
    }
    const matClear = $("#og-mat-clear");
    if (matClear) {
      matClear.addEventListener("click", () => {
        og.customMaterialDataUrl = "";
        og.CustomThemeMaterial = "";
        og.MaterialOpacity = 0;
        renderOgDrawerBody();
        updateOpenGlassVisual();
      });
    }
  }

  // Generate authentic Windows Registry Editor v5.00 `.reg` file for OpenGlass
  function generateOpenGlassReg() {
    const hive = og.scope === "hkcu" ? "HKEY_CURRENT_USER" : "HKEY_LOCAL_MACHINE";
    const lines = [
      "Windows Registry Editor Version 5.00",
      "; Generated by msstyles Studio — OpenGlass v3.1.0 Configuration",
      "",
      "[HKEY_CURRENT_USER\\SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize]",
      `"EnableTransparency"=dword:${dwordHex(og.EnableTransparency)}`,
      "",
      `[${hive}\\SOFTWARE\\Microsoft\\Windows\\DWM]`,
      `"GlassType"=dword:${dwordHex(og.GlassType)}`,
      `"ColorizationOpaqueBlend"=dword:${dwordHex(og.ColorizationOpaqueBlend)}`,
      `"ColorizationColor"=dword:${hexToArgbDword(og.ColorizationColor, "c4")}`,
      `"ColorizationAfterglow"=dword:${hexToArgbDword(og.ColorizationAfterglow, "c4")}`,
      `"GlassOpacity"=dword:${dwordHex(og.GlassOpacity)}`,
      `"ColorizationColorBalance"=dword:${dwordHex(og.ColorizationColorBalance)}`,
      `"ColorizationAfterglowBalance"=dword:${dwordHex(og.ColorizationAfterglowBalance)}`,
      `"ColorizationBlurBalance"=dword:${dwordHex(og.ColorizationBlurBalance)}`,
      `"BlurDeviation"=dword:${dwordHex(Math.round(og.BlurAmount / 0.3))}`,
      `"BlurOptimization"=dword:${dwordHex(og.BlurOptimization)}`,
      `"RoundRectRadius"=dword:${dwordHex(og.RoundRectRadius)}`,
      `"ColorizationGlassReflectionIntensity"=dword:${dwordHex(og.ColorizationGlassReflectionIntensity)}`,
      `"ColorizationGlassReflectionParallaxIntensity"=dword:${dwordHex(og.ColorizationGlassReflectionParallaxIntensity)}`,
      `"MaterialOpacity"=dword:${dwordHex(og.MaterialOpacity)}`,
      `"GlassOverrideAccent"=dword:${dwordHex(og.GlassOverrideAccent)}`,
      `"CaptionButtons"=dword:${dwordHex(og.CaptionButtons)}`,
      `"CenterCaption"=dword:${dwordHex(og.CenterCaption)}`,
      `"TextGlowMode"=dword:${dwordHex(og.TextGlowMode === 3 ? ((og.TextGlowSize << 16) | 3) : og.TextGlowMode)}`,
      `"UseDirect3DRendering"=dword:${dwordHex(og.UseDirect3DRendering)}`,
      `"DisableGlassOnBattery"=dword:${dwordHex(og.DisableGlassOnBattery)}`,
      `"EnableUxMitigation"=dword:${dwordHex(og.EnableUxMitigation)}`,
    ];

    if (og.useSeparateInactiveColor) {
      lines.push(`"ColorizationColorInactive"=dword:${hexToArgbDword(og.ColorizationColorInactive, "c4")}`);
    }
    if (og.useSeparateInactiveOpacity) {
      lines.push(`"GlassOpacityInactive"=dword:${dwordHex(og.GlassOpacityInactive)}`);
    }

    const capColor = (mode, custom) => {
      if (mode === "windows") return "ffffffff";
      if (mode === "theme") return "fffffffe";
      if (mode === "custom") return hexToBbggrrDword(custom);
      return "fffffffd";
    };
    lines.push(`"ColorizationColorCaption"=dword:${capColor(og.ColorizationColorCaptionMode, og.ColorizationColorCaptionCustom)}`);
    lines.push(`"ColorizationColorCaptionInactive"=dword:${capColor(og.ColorizationColorCaptionInactiveMode, og.ColorizationColorCaptionInactiveCustom)}`);

    if (og.CustomThemeReflection.trim()) {
      lines.push(`"CustomThemeReflection"="${escapeRegStr(og.CustomThemeReflection.trim())}"`);
    }
    if (og.CustomThemeMaterial.trim()) {
      lines.push(`"CustomThemeMaterial"="${escapeRegStr(og.CustomThemeMaterial.trim())}"`);
    }
    if (og.CustomThemeAtlas.trim()) {
      lines.push(`"CustomThemeAtlas"="${escapeRegStr(og.CustomThemeAtlas.trim())}"`);
    }

    // Registry-Only Advanced Keys
    lines.push("");
    lines.push("; --- Registry-Only Advanced Settings (Not exposed in OpenGlass GUI) ---");
    lines.push(`"DisableModernBorders"=dword:${dwordHex(og.DisableModernBorders)}`);

    if (og.useColorOverride) {
      lines.push(`"ColorizationColorOverride"=dword:${hexToArgbDword(og.ColorizationColorOverride, "ff")}`);
      lines.push(`"ColorizationAfterglowOverride"=dword:${hexToArgbDword(og.ColorizationAfterglowOverride, "ff")}`);
    }
    if (og.useBalanceOverride) {
      lines.push(`"ColorizationColorBalanceOverride"=dword:${dwordHex(og.ColorizationColorBalanceOverride)}`);
      lines.push(`"ColorizationAfterglowBalanceOverride"=dword:${dwordHex(og.ColorizationAfterglowBalanceOverride)}`);
      lines.push(`"ColorizationBlurBalanceOverride"=dword:${dwordHex(og.ColorizationBlurBalanceOverride)}`);
    }

    const baseVal = (mode, custom) => (mode === "theme" ? "ffffffff" : mode === "custom" ? hexToArgbDword(custom, "ff") : "fffffffe");
    lines.push(`"ColorizationBaseTransparent"=dword:${baseVal(og.ColorizationBaseTransparentMode, og.ColorizationBaseTransparentCustom)}`);
    lines.push(`"ColorizationBaseMaximized"=dword:${baseVal(og.ColorizationBaseMaximizedMode, og.ColorizationBaseMaximizedCustom)}`);
    lines.push(`"ColorizationBaseOpaque"=dword:${baseVal(og.ColorizationBaseOpaqueMode, og.ColorizationBaseOpaqueCustom)}`);

    const prio = og.ColorizationOpaqueBlendPriority === "0" ? 0 : og.ColorizationOpaqueBlendPriority === "1" ? 1 : 0xffffffff;
    lines.push(`"ColorizationOpaqueBlendPriority"=dword:${dwordHex(prio)}`);

    if (og.ColorizationOpacityMode === "theme") lines.push(`"ColorizationOpacity"=dword:ffffffff`);
    else if (og.ColorizationOpacityMode === "custom") lines.push(`"ColorizationOpacity"=dword:${dwordHex(og.ColorizationOpacityCustom)}`);
    else lines.push(`"ColorizationOpacity"=dword:fffffffe`);

    let policy = 0xffffffff;
    if (!og.ColorizationGlassReflectionPolicyAll) {
      policy = (og.policyWindowFrame ? 1 : 0) | (og.policyAeroPeek ? 4 : 0) | (og.policyAeroSnap ? 8 : 0);
    }
    lines.push(`"ColorizationGlassReflectionPolicy"=dword:${dwordHex(policy)}`);
    lines.push(`"MINMAXBUTTONGLOWid"=dword:${dwordHex(og.MINMAXBUTTONGLOWid)}`);
    lines.push(`"CLOSEBUTTONGLOWid"=dword:${dwordHex(og.CLOSEBUTTONGLOWid)}`);
    lines.push(`"TOOLCLOSEBUTTONGLOWid"=dword:${dwordHex(og.TOOLCLOSEBUTTONGLOWid)}`);
    lines.push(`"GlassSafetyZoneMode"=dword:${dwordHex(og.GlassSafetyZoneMode)}`);

    const hooks =
      (og.hookDisableCaptionText ? 0x1 : 0) |
      (og.hookDisableAccent ? 0x2 : 0) |
      (og.hookDisableGlassFrame ? 0x4 : 0) |
      (og.hookDisableReflection ? 0x8 : 0) |
      (og.hookDisableCaptionMetrics ? 0x10 : 0);
    lines.push(`"DisabledHooks"=dword:${dwordHex(hooks)}`);
    lines.push("");

    return lines.join("\r\n");
  }

  function escapeRegStr(s) {
    return String(s).replace(/\\/g, "\\\\").replace(/"/g, '\\"');
  }

  // Wire OpenGlass toolbar & drawer controls
  $("#btn-openglass-toggle").addEventListener("click", () => {
    og.enabled = !og.enabled;
    updateOpenGlassVisual();
    B.toast(og.enabled ? "已开启 OpenGlass 实时玻璃预览" : "已关闭 OpenGlass 玻璃预览");
  });

  $("#btn-openglass-panel").addEventListener("click", () => {
    const drawer = $("#openglass-drawer");
    drawer.classList.toggle("hidden");
    $("#btn-openglass-panel").classList.toggle("active", !drawer.classList.contains("hidden"));
    renderOgDrawerBody();
    B.applyPreviewZoom();
  });

  $("#og-close").addEventListener("click", () => {
    $("#openglass-drawer").classList.add("hidden");
    $("#btn-openglass-panel").classList.remove("active");
    B.applyPreviewZoom();
  });

  $("#og-enabled").addEventListener("change", (e) => {
    og.enabled = e.target.checked;
    updateOpenGlassVisual();
  });

  $("#og-scope").addEventListener("change", (e) => {
    og.scope = e.target.value;
    $("#og-scope-badge").textContent = og.scope.toUpperCase();
  });

  $("#og-preset").addEventListener("change", (e) => {
    const p = e.target.value;
    if (!p) return;
    if (p === "win7") {
      Object.assign(og, {
        enabled: true, GlassType: 1, ColorizationColor: "#74b8fc", ColorizationAfterglow: "#74b8fc",
        ColorizationColorBalance: 10, ColorizationAfterglowBalance: 10, ColorizationBlurBalance: 50,
        BlurAmount: 9, RoundRectRadius: 6, ColorizationGlassReflectionIntensity: 45,
        CaptionButtons: 2, TextGlowMode: 1, DisableModernBorders: 1, ColorizationOpaqueBlend: 0, EnableTransparency: 1,
      });
    } else if (p === "vista") {
      Object.assign(og, {
        enabled: true, GlassType: 0, ColorizationColor: "#3a5a78", GlassOpacity: 63,
        BlurAmount: 10, RoundRectRadius: 6, ColorizationGlassReflectionIntensity: 55,
        CaptionButtons: 1, TextGlowMode: 1, DisableModernBorders: 1, ColorizationOpaqueBlend: 0, EnableTransparency: 1,
      });
    } else if (p === "crystal") {
      Object.assign(og, {
        enabled: true, GlassType: 1, ColorizationColor: "#b8e4ff", ColorizationAfterglow: "#e6f6ff",
        ColorizationColorBalance: 6, ColorizationAfterglowBalance: 14, ColorizationBlurBalance: 72,
        BlurAmount: 14, RoundRectRadius: 8, ColorizationGlassReflectionIntensity: 62,
        CaptionButtons: 2, TextGlowMode: 1, DisableModernBorders: 0, ColorizationOpaqueBlend: 0, EnableTransparency: 1,
      });
    } else if (p === "dark") {
      Object.assign(og, {
        enabled: true, GlassType: 0, ColorizationColor: "#1b2434", GlassOpacity: 72,
        BlurAmount: 16, RoundRectRadius: 8, ColorizationGlassReflectionIntensity: 24,
        ColorizationColorCaptionMode: "custom", ColorizationColorCaptionCustom: "#f1f5f9",
        TextGlowMode: 0, ColorizationOpaqueBlend: 0, EnableTransparency: 1,
      });
    } else if (p === "default") {
      Object.assign(og, { ...OG_DEFAULTS, enabled: og.enabled });
    }
    e.target.value = "";
    renderOgDrawerBody();
    updateOpenGlassVisual();
    B.toast("已应用 OpenGlass 预设", "ok");
  });

  $$(".og-tab").forEach((tab) => {
    tab.addEventListener("click", () => {
      activeOgTab = tab.dataset.ogTab;
      $$(".og-tab").forEach((t) => t.classList.toggle("active", t === tab));
      renderOgDrawerBody();
    });
  });

  $("#og-export-reg").addEventListener("click", () => {
    const reg = generateOpenGlassReg();
    // Encode as UTF-16LE with BOM so Windows regedit imports Chinese comments/paths cleanly
    const buf = new Uint8Array(2 + reg.length * 2);
    buf[0] = 0xff;
    buf[1] = 0xfe;
    for (let i = 0; i < reg.length; i++) {
      const code = reg.charCodeAt(i);
      buf[2 + i * 2] = code & 0xff;
      buf[2 + i * 2 + 1] = code >> 8;
    }
    downloadBlob(new Blob([buf], { type: "application/octet-stream" }), `OpenGlass_${og.scope.toUpperCase()}.reg`);
    B.toast("已导出 OpenGlass 注册表配置文件 (.reg)", "ok");
  });

  $("#og-export-json").addEventListener("click", () => {
    const clean = { ...og, customReflectionDataUrl: "", customMaterialDataUrl: "" };
    downloadBlob(new Blob([JSON.stringify(clean, null, 2)], { type: "application/json" }), "OpenGlass_Preset.json");
    B.toast("已导出 OpenGlass JSON 预设", "ok");
  });

  $("#og-import-json").addEventListener("change", (e) => {
    const f = e.target.files && e.target.files[0];
    if (!f) return;
    const r = new FileReader();
    r.onload = () => {
      try {
        const parsed = JSON.parse(String(r.result || "{}"));
        Object.assign(og, parsed);
        renderOgDrawerBody();
        updateOpenGlassVisual();
        B.toast(`已导入 OpenGlass 预设：${f.name}`, "ok");
      } catch (err) {
        B.toast(`预设解析失败：${err.message}`, "error");
      }
    };
    r.readAsText(f);
    e.target.value = "";
  });

  // =========================================================================
  // 6. Visual .theme File Builder & Complete Theme Package Exporter
  // =========================================================================
  function generateThemeIni() {
    const dir = themeCfg.folderName.trim() || "CustomTheme";
    const ms = themeCfg.msstylesName.trim() || `${dir}.msstyles`;
    const colorHex = themeCfg.colorizationColor.replace("#", "").toUpperCase().padStart(6, "0");

    const lines = [
      "; Generated by msstyles Studio — Windows Theme File",
      "[Theme]",
      `DisplayName=${themeCfg.displayName.trim() || dir}`,
      `SetLogonBackground=${themeCfg.setLogonBackground ? 1 : 0}`,
      "",
      "; Computer - SHIDI_SERVER",
      "[CLSID\\{20D04FE0-3AEA-1069-A2D8-08002B30309D}\\DefaultIcon]",
      `DefaultValue=${desktopState.icons.computer.winPath}`,
      "",
      "; UsersFiles - SHIDI_USERFILES",
      "[CLSID\\{59031A47-3F72-44A7-89C5-5595FE6B30EE}\\DefaultIcon]",
      `DefaultValue=${desktopState.icons.user.winPath}`,
      "",
      "; Network - SHIDI_MYNETWORK",
      "[CLSID\\{F02C1A0D-BE21-4350-88B0-7367FC96EF3C}\\DefaultIcon]",
      `DefaultValue=${desktopState.icons.network.winPath}`,
      "",
      "; Recycle Bin - SHIDI_RECYCLERFULL / SHIDI_RECYCLER",
      "[CLSID\\{645FF040-5081-101B-9F08-00AA002F954E}\\DefaultIcon]",
      `Full=${desktopState.icons.recycle_full.winPath}`,
      `Empty=${desktopState.icons.recycle_empty.winPath}`,
      "",
      "; Control Panel",
      "[CLSID\\{5399E694-6CE5-4D6C-8FCE-1D8870FDCBA0}\\DefaultIcon]",
      `DefaultValue=${desktopState.icons.control.winPath}`,
      "",
      "[Control Panel\\Cursors]",
      `DefaultValue=${themeCfg.cursorScheme}`,
      `AppStarting=${themeCfg.cursorDir ? `${themeCfg.cursorDir}\\working.ani` : ""}`,
      `Arrow=${themeCfg.cursorDir ? `${themeCfg.cursorDir}\\arrow.cur` : ""}`,
      `Crosshair=${themeCfg.cursorDir ? `${themeCfg.cursorDir}\\cross.cur` : ""}`,
      `Hand=${themeCfg.cursorDir ? `${themeCfg.cursorDir}\\link.cur` : ""}`,
      `Help=${themeCfg.cursorDir ? `${themeCfg.cursorDir}\\help.cur` : ""}`,
      `IBeam=${themeCfg.cursorDir ? `${themeCfg.cursorDir}\\beam.cur` : ""}`,
      `No=${themeCfg.cursorDir ? `${themeCfg.cursorDir}\\no.cur` : ""}`,
      `SizeAll=${themeCfg.cursorDir ? `${themeCfg.cursorDir}\\move.cur` : ""}`,
      `SizeNESW=${themeCfg.cursorDir ? `${themeCfg.cursorDir}\\nesw.cur` : ""}`,
      `SizeNS=${themeCfg.cursorDir ? `${themeCfg.cursorDir}\\ns.cur` : ""}`,
      `SizeNWSE=${themeCfg.cursorDir ? `${themeCfg.cursorDir}\\nwse.cur` : ""}`,
      `SizeWE=${themeCfg.cursorDir ? `${themeCfg.cursorDir}\\we.cur` : ""}`,
      `UpArrow=${themeCfg.cursorDir ? `${themeCfg.cursorDir}\\up.cur` : ""}`,
      `Wait=${themeCfg.cursorDir ? `${themeCfg.cursorDir}\\busy.ani` : ""}`,
      "",
      "[Control Panel\\Desktop]",
      `Wallpaper=${themeCfg.wallpaperPath}`,
      `TileWallpaper=${themeCfg.tileWallpaper}`,
      `WallpaperStyle=${themeCfg.wallpaperStyle}`,
      "Pattern=",
      "",
      "[VisualStyles]",
      `Path=%ResourceDir%\\Themes\\${dir}\\${ms}`,
      `ColorStyle=${themeCfg.colorStyle}`,
      `Size=${themeCfg.size}`,
      `AutoColorization=${themeCfg.autoColorization ? 1 : 0}`,
      `ColorizationColor=0XFF${colorHex}`,
      `Transparency=${themeCfg.transparency ? 1 : 0}`,
      `SystemMode=${themeCfg.systemMode}`,
      `AppMode=${themeCfg.appMode}`,
      "",
      "[boot]",
      `SCRNSAVE.EXE=${themeCfg.screensaver}`,
      "",
      "[MasterThemeSelector]",
      "MTSM=RJSPBS",
      "",
      "[Sounds]",
      `SchemeName=${themeCfg.soundScheme}`,
    ];

    if (themeCfg.slideshowEnabled) {
      lines.push(
        "",
        "[Slideshow]",
        `Interval=${themeCfg.slideshowInterval}`,
        `Shuffle=${themeCfg.slideshowShuffle ? 1 : 0}`,
        `ImagesRootPath=%SystemRoot%\\Resources\\Themes\\${dir}\\Wallpapers\\`
      );
    }

    lines.push("");
    return lines.join("\r\n");
  }

  function updateThemeIniAndPkgTree() {
    const ini = generateThemeIni();
    const dir = themeCfg.folderName.trim() || "CustomTheme";
    const ms = themeCfg.msstylesName.trim() || `${dir}.msstyles`;
    const pre = $("#th-ini-preview");
    if (pre) pre.textContent = ini;
    const badge = $("#th-filename-badge");
    if (badge) badge.textContent = `${dir}.theme`;

    const files = [];
    if ($("#pkg-inc-theme")?.checked) files.push(`${dir}.theme`);
    if ($("#pkg-inc-msstyles")?.checked) files.push(`${dir}/${ms}${B.state.path ? "" : "  (未打开主题，请先加载 .msstyles)"}`);
    if ($("#pkg-inc-shell")?.checked) files.push(`${dir}/Shell/NormalColor/shellstyle.dll (如存在)`);
    if ($("#pkg-inc-wallpaper")?.checked && desktopState.customWallpaperDataUrl) {
      files.push(`${dir}/Wallpapers/${desktopState.customWallpaperName || "wallpaper.png"}`);
    }
    if ($("#pkg-inc-icons")?.checked) {
      for (const [k, ic] of Object.entries(desktopState.icons)) {
        if (ic.dataUrl) files.push(`${dir}/Icons/${ic.filename || `${k}.png`}`);
      }
    }
    if ($("#pkg-inc-openglass")?.checked) files.push("OpenGlass.reg");
    if ($("#pkg-inc-installer")?.checked) {
      files.push("Install_Theme.bat");
      files.push("README.txt");
    }

    const treeEl = $("#pkg-tree");
    if (treeEl) {
      treeEl.textContent = `${dir}_ThemePack.zip\n` + files.map((f, i) => `${i === files.length - 1 ? "└─ " : "├─ "}${f}`).join("\n");
    }
    const cnt = $("#pkg-file-count");
    if (cnt) cnt.textContent = `${files.length} 文件`;
  }

  function renderThemeBuilder() {
    const col = $("#th-form-col");
    if (!col) return;

    const iconCards = [
      { key: "computer", title: "此电脑 (Computer)", def: "%SystemRoot%\\System32\\imageres.dll,-109" },
      { key: "user", title: "用户 (UsersFiles)", def: "%SystemRoot%\\System32\\imageres.dll,-123" },
      { key: "network", title: "网络 (Network)", def: "%SystemRoot%\\System32\\imageres.dll,-25" },
      { key: "recycle_empty", title: "回收站 - 空", def: "%SystemRoot%\\System32\\imageres.dll,-55" },
      { key: "recycle_full", title: "回收站 - 满", def: "%SystemRoot%\\System32\\imageres.dll,-54" },
      { key: "control", title: "控制面板", def: "%SystemRoot%\\System32\\imageres.dll,-27" },
    ];

    const iconHtml = iconCards.map((c) => {
      const cur = desktopState.icons[c.key];
      const preview = cur.dataUrl ? `<img src="${cur.dataUrl}" alt="${c.title}" />` : DEFAULT_ICON_SVGS[c.key];
      return `
        <div class="icon-card">
          <div class="icon-card-top">
            <div class="icon-card-preview">${preview}</div>
            <div style="min-width:0;flex:1">
              <div style="font-size:12px;font-weight:600">${c.title}</div>
              <div class="row-inline" style="margin-top:4px">
                <label class="btn xs">上传图标<input type="file" data-icon-upload="${c.key}" accept=".ico,image/x-icon,image/png,image/svg+xml,image/webp" hidden /></label>
                <button class="btn ghost xs" data-icon-reset="${c.key}">默认</button>
              </div>
            </div>
          </div>
          <input class="input xs" type="text" data-icon-path="${c.key}" value="${escAttr(cur.winPath)}" placeholder="${escAttr(c.def)}" />
        </div>
      `;
    }).join("");

    col.innerHTML = `
      <div class="card">
        <div class="card-title">1. 基本信息 ([Theme])</div>
        <div class="card-body form-grid">
          <div class="row-inline">
            <label class="grow">主题显示名称 (DisplayName)<input class="input xs" type="text" data-th="displayName" value="${escAttr(themeCfg.displayName)}" /></label>
            <label class="grow">主题目录/包名<input class="input xs" type="text" data-th="folderName" value="${escAttr(themeCfg.folderName)}" /></label>
          </div>
          <div class="row-inline">
            <label class="grow">.msstyles 文件名<input class="input xs" type="text" data-th="msstylesName" value="${escAttr(themeCfg.msstylesName)}" /></label>
            <label class="inline" style="margin-top:14px"><input type="checkbox" data-th-bool="setLogonBackground" ${themeCfg.setLogonBackground ? "checked" : ""} /> 同步锁屏背景</label>
          </div>
        </div>
      </div>

      <div class="card">
        <div class="card-title">2. 桌面五大经典图标 ([CLSID\\...\\DefaultIcon]) <span class="badge">实时同步预览桌面</span></div>
        <div class="card-body">
          <div class="icon-grid-5">${iconHtml}</div>
        </div>
      </div>

      <div class="card">
        <div class="card-title">3. 桌面壁纸与幻灯片 ([Control Panel\\Desktop]) <span class="badge">实时同步预览壁纸</span></div>
        <div class="card-body form-grid">
          <div class="wp-thumb-bar">
            <div class="wp-thumb" style="${desktopState.customWallpaperDataUrl ? `background-image:url('${desktopState.customWallpaperDataUrl}')` : "background:linear-gradient(135deg,#cfd9e8,#d6dfec)"}"></div>
            <div class="form-grid" style="flex:1">
              <div class="row-inline">
                <label class="btn sm">上传主题壁纸<input id="th-wp-upload" type="file" accept="image/png,image/jpeg,image/webp,image/bmp" hidden /></label>
                <button id="th-wp-clear" class="btn ghost sm">清除自定义壁纸</button>
              </div>
              <input class="input xs" type="text" data-th="wallpaperPath" value="${escAttr(themeCfg.wallpaperPath)}" placeholder="壁纸路径" />
            </div>
          </div>
          <div class="row-inline">
            <label class="grow">壁纸适应方式 (WallpaperStyle)
              <select class="select xs" data-th="wallpaperStyle">
                <option value="10" ${themeCfg.wallpaperStyle === "10" ? "selected" : ""}>10 — 填充 (Fill)</option>
                <option value="6" ${themeCfg.wallpaperStyle === "6" ? "selected" : ""}>6 — 适应 (Fit)</option>
                <option value="2" ${themeCfg.wallpaperStyle === "2" ? "selected" : ""}>2 — 拉伸 (Stretch)</option>
                <option value="0" ${themeCfg.wallpaperStyle === "0" ? "selected" : ""}>0 — 居中 / 平铺</option>
                <option value="22" ${themeCfg.wallpaperStyle === "22" ? "selected" : ""}>22 — 跨区 (Span)</option>
              </select>
            </label>
            <label class="inline" style="margin-top:14px"><input type="checkbox" id="th-tile-wp" ${themeCfg.tileWallpaper === "1" ? "checked" : ""} /> 平铺壁纸 (TileWallpaper)</label>
            <label class="inline" style="margin-top:14px"><input type="checkbox" data-th-rawbool="slideshowEnabled" ${themeCfg.slideshowEnabled ? "checked" : ""} /> 启用壁纸幻灯片 ([Slideshow])</label>
          </div>
        </div>
      </div>

      <div class="card">
        <div class="card-title">4. 视觉样式与系统深浅色 ([VisualStyles])</div>
        <div class="card-body form-grid">
          <div class="row-inline">
            <label class="inline">主题色 (ColorizationColor)<input type="color" data-th="colorizationColor" value="${themeCfg.colorizationColor}" /></label>
            <label class="grow">系统模式 (SystemMode)
              <select class="select xs" data-th="systemMode">
                <option value="Dark" ${themeCfg.systemMode === "Dark" ? "selected" : ""}>Dark (深色)</option>
                <option value="Light" ${themeCfg.systemMode === "Light" ? "selected" : ""}>Light (浅色)</option>
              </select>
            </label>
            <label class="grow">应用模式 (AppMode)
              <select class="select xs" data-th="appMode">
                <option value="Light" ${themeCfg.appMode === "Light" ? "selected" : ""}>Light (浅色)</option>
                <option value="Dark" ${themeCfg.appMode === "Dark" ? "selected" : ""}>Dark (深色)</option>
              </select>
            </label>
          </div>
          <div class="row-inline">
            <label class="inline"><input type="checkbox" data-th-bool="transparency" ${themeCfg.transparency ? "checked" : ""} /> 开启系统透明效果 (Transparency=1)</label>
            <label class="inline"><input type="checkbox" data-th-bool="autoColorization" ${themeCfg.autoColorization ? "checked" : ""} /> 从壁纸自动取色 (AutoColorization)</label>
          </div>
        </div>
      </div>

      <div class="card">
        <div class="card-title">5. 指针、音效与屏保 ([Cursors] / [Sounds] / [boot])</div>
        <div class="card-body form-grid">
          <div class="row-inline">
            <label class="grow">指针方案名<input class="input xs" type="text" data-th="cursorScheme" value="${escAttr(themeCfg.cursorScheme)}" /></label>
            <label class="grow">自定义指针目录 (可选)<input class="input xs" type="text" data-th="cursorDir" value="${escAttr(themeCfg.cursorDir)}" placeholder="如 %SystemRoot%\\Resources\\Themes\\MyTheme\\Cursors" /></label>
          </div>
          <div class="row-inline">
            <label class="grow">音效方案 (SchemeName)<input class="input xs" type="text" data-th="soundScheme" value="${escAttr(themeCfg.soundScheme)}" /></label>
            <label class="grow">屏幕保护程序 (SCRNSAVE.EXE)<input class="input xs" type="text" data-th="screensaver" value="${escAttr(themeCfg.screensaver)}" placeholder="留空为无" /></label>
          </div>
        </div>
      </div>
    `;

    // Bind form events
    col.querySelectorAll("[data-th]").forEach((el) => {
      const ev = el.tagName === "SELECT" ? "change" : "input";
      el.addEventListener(ev, () => {
        themeCfg[el.dataset.th] = el.value;
        if (el.dataset.th === "wallpaperStyle") applyDesktopWallpaper();
        updateThemeIniAndPkgTree();
      });
    });

    col.querySelectorAll("[data-th-bool]").forEach((el) => {
      el.addEventListener("change", () => {
        themeCfg[el.dataset.thBool] = el.checked ? 1 : 0;
        updateThemeIniAndPkgTree();
      });
    });

    col.querySelectorAll("[data-th-rawbool]").forEach((el) => {
      el.addEventListener("change", () => {
        themeCfg[el.dataset.thRawbool] = el.checked;
        updateThemeIniAndPkgTree();
      });
    });

    const tileCb = $("#th-tile-wp");
    if (tileCb) {
      tileCb.addEventListener("change", () => {
        themeCfg.tileWallpaper = tileCb.checked ? "1" : "0";
        applyDesktopWallpaper();
        updateThemeIniAndPkgTree();
      });
    }

    const wpUp = $("#th-wp-upload");
    if (wpUp) wpUp.addEventListener("change", (e) => handleWallpaperFile(e.target.files && e.target.files[0]));
    const wpClr = $("#th-wp-clear");
    if (wpClr) {
      wpClr.addEventListener("click", () => {
        desktopState.customWallpaperDataUrl = "";
        desktopState.customWallpaperName = "";
        themeCfg.wallpaperPath = "%SystemRoot%\\web\\wallpaper\\Windows\\img0.jpg";
        $("#stage-bg").value = "wp-bokeh";
        applyDesktopWallpaper();
        renderThemeBuilder();
      });
    }

    col.querySelectorAll("[data-icon-upload]").forEach((inp) => {
      inp.addEventListener("change", (e) => {
        const key = inp.dataset.iconUpload;
        const f = e.target.files && e.target.files[0];
        if (!f) return;
        const r = new FileReader();
        r.onload = () => {
          const dir = themeCfg.folderName.trim() || "CustomTheme";
          desktopState.icons[key] = {
            dataUrl: String(r.result || ""),
            filename: f.name,
            winPath: `%SystemRoot%\\Resources\\Themes\\${dir}\\Icons\\${f.name}`,
          };
          renderDesktopIcons();
          renderThemeBuilder();
          B.toast(`已更新桌面图标：${f.name}`, "ok");
        };
        r.readAsDataURL(f);
      });
    });

    col.querySelectorAll("[data-icon-reset]").forEach((btn) => {
      btn.addEventListener("click", () => {
        const key = btn.dataset.iconReset;
        const defMap = {
          computer: "%SystemRoot%\\System32\\imageres.dll,-109",
          user: "%SystemRoot%\\System32\\imageres.dll,-123",
          network: "%SystemRoot%\\System32\\imageres.dll,-25",
          recycle_empty: "%SystemRoot%\\System32\\imageres.dll,-55",
          recycle_full: "%SystemRoot%\\System32\\imageres.dll,-54",
          control: "%SystemRoot%\\System32\\imageres.dll,-27",
        };
        desktopState.icons[key] = { dataUrl: "", filename: "", winPath: defMap[key] || "" };
        renderDesktopIcons();
        renderThemeBuilder();
      });
    });

    col.querySelectorAll("[data-icon-path]").forEach((inp) => {
      inp.addEventListener("input", () => {
        desktopState.icons[inp.dataset.iconPath].winPath = inp.value;
        updateThemeIniAndPkgTree();
      });
    });

    updateThemeIniAndPkgTree();
  }

  // Package checklist live updates
  ["#pkg-inc-theme", "#pkg-inc-msstyles", "#pkg-inc-shell", "#pkg-inc-wallpaper", "#pkg-inc-icons", "#pkg-inc-openglass", "#pkg-inc-installer"].forEach((sel) => {
    const el = $(sel);
    if (el) el.addEventListener("change", updateThemeIniAndPkgTree);
  });

  $("#th-copy-ini").addEventListener("click", async () => {
    try {
      await navigator.clipboard.writeText(generateThemeIni());
      B.toast("已复制 .theme 文件内容到剪贴板", "ok");
    } catch (_) {
      B.toast("复制失败，请手动选中复制", "error");
    }
  });

  $("#th-download-ini").addEventListener("click", () => {
    const dir = themeCfg.folderName.trim() || "CustomTheme";
    downloadBlob(new Blob([generateThemeIni()], { type: "text/plain;charset=utf-8" }), `${dir}.theme`);
    B.toast(`已下载 ${dir}.theme`, "ok");
  });

  $("#th-export-pkg").addEventListener("click", async () => {
    const dir = themeCfg.folderName.trim() || "CustomTheme";
    const payload = {
      folderName: dir,
      themeFileName: `${dir}.theme`,
      msstylesName: themeCfg.msstylesName.trim() || `${dir}.msstyles`,
      themeContent: $("#pkg-inc-theme").checked ? generateThemeIni() : "",
      includeMsstyles: $("#pkg-inc-msstyles").checked,
      includeShellDir: $("#pkg-inc-shell") ? $("#pkg-inc-shell").checked : true,
      includeInstaller: $("#pkg-inc-installer").checked,
      includeReadme: $("#pkg-inc-installer").checked,
      openglassReg: $("#pkg-inc-openglass").checked ? generateOpenGlassReg() : "",
      icons: [],
    };
    if ($("#pkg-inc-wallpaper").checked && desktopState.customWallpaperDataUrl) {
      payload.wallpaper = {
        filename: desktopState.customWallpaperName || "wallpaper.png",
        dataUrl: desktopState.customWallpaperDataUrl,
      };
    }
    if ($("#pkg-inc-icons").checked) {
      for (const [k, ic] of Object.entries(desktopState.icons)) {
        if (ic.dataUrl) {
          payload.icons.push({ filename: ic.filename || `${k}.png`, dataUrl: ic.dataUrl });
        }
      }
    }

    try {
      const btn = $("#th-export-pkg");
      btn.disabled = true;
      btn.textContent = "正在打包...";
      const res = await fetch("/api/export_package", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify(payload),
      });
      if (!res.ok) throw new Error(await res.text());
      const blob = await res.blob();
      downloadBlob(blob, `${dir}_ThemePack.zip`);
      B.toast(`已打包下载完整主题包：${dir}_ThemePack.zip`, "ok");
    } catch (e) {
      B.toast(`打包失败：${e.message}`, "error");
    } finally {
      const btn = $("#th-export-pkg");
      btn.disabled = false;
      btn.textContent = "📦 打包完整主题包 (.zip)";
    }
  });

  $("#btn-quick-export-pkg")?.addEventListener("click", () => {
    if (!B.state.path) {
      B.toast("请先打开一个 .msstyles 主题文件", "error");
      return;
    }
    $("#th-export-pkg")?.click();
  });

  // =========================================================================
  // 6.5 Authentic StartIsBack++ Desktop Shell + Multi-Window Windows Manager
  // =========================================================================
  const APP_META = {
    controls: { title: "控件预览", icon: "🎛️" },
    explorer: { title: "文件资源管理器", icon: "📁" },
    window: { title: "窗口框架测试", icon: "🪟" },
  };

  const osState = {
    startOpen: false,
    allProgramsOpen: false,
    powerMenuOpen: false,
    smallTaskbar: false,
    combineButtons: false,
    customOrb: null, // { normal, hover, pressed }
    shellAssets: null,
    zTop: 10,
    nextWinId: 2,
    activeWinId: "win-primary",
    primary: {
      id: "win-primary",
      scene: "controls",
      status: "open", // open | minimized | closed
      maximized: false,
      savedDragX: 0,
      savedDragY: 0,
      savedSize: null, // "WxH" or null
      z: 10,
    },
    secondary: [], // [{ id, scene, title, icon, status, maximized, x, y, w, h, savedRect, z, el, preview }]
  };

  function closeStartAndCtx() {
    osState.startOpen = false;
    osState.powerMenuOpen = false;
    $("#win-start-menu")?.classList.add("hidden");
    $("#wsm-power-menu")?.classList.add("hidden");
    $("#tb-start-btn")?.classList.remove("open");
    $("#desktop-ctx-menu")?.classList.add("hidden");
    updateStartOrbVisual(false, false);
  }

  function updateStartOrbVisual(hover, pressed) {
    const btn = $("#tb-start-btn");
    if (!btn) return;
    const srcOrb = osState.customOrb || osState.shellAssets;
    if (srcOrb && srcOrb.orbNormal) {
      btn.classList.add("has-orb");
      const url = (pressed || osState.startOpen) && srcOrb.orbPressed
        ? srcOrb.orbPressed
        : hover && srcOrb.orbHover
          ? srcOrb.orbHover
          : srcOrb.orbNormal;
      btn.style.backgroundImage = `url("${url}")`;
    } else {
      btn.classList.remove("has-orb");
      btn.style.backgroundImage = "";
    }
  }

  function setBgImg(el, dataUrl) {
    if (!el) return;
    el.style.backgroundImage = dataUrl ? `url("${dataUrl}")` : "";
  }

  function applyShellAssetsToDesktop() {
    const a = osState.shellAssets;
    const tb = $("#win-taskbar");
    const tbBg = $("#wtb-bg");
    const wsmLeft = $("#wsm-left");
    const wsmRight = $("#wsm-right");
    const wsmGlass = document.querySelector(".wsm-glass-bg");
    if (!tb || !tbBg) return;

    tb.classList.toggle("small-tb", osState.smallTaskbar);
    const smallLbl = $("#wsm-opt-small");
    if (smallLbl) smallLbl.textContent = `小任务栏图标：${osState.smallTaskbar ? "开" : "关"}`;
    const combLbl = $("#wsm-opt-combine");
    if (combLbl) combLbl.textContent = `任务栏合并：${osState.combineButtons ? "始终" : "从不"}`;

    if (a && a.taskbarBg) {
      tbBg.style.backgroundImage = `url("${a.taskbarBg}")`;
      tbBg.style.backgroundColor = og.enabled ? "rgba(255,255,255,0.08)" : "rgba(24,30,42,0.45)";
    } else {
      tbBg.style.backgroundImage = "";
      tbBg.style.backgroundColor = og.enabled ? "rgba(32,48,72,0.52)" : "rgba(24,30,42,0.84)";
    }

    if (a) {
      tb.style.setProperty("--wtb-text", a.taskbarText || "#ffffff");
      tb.style.setProperty("--wtb-accent", a.accentColor || "#58b4ff");
      setBgImg($("#wtb-tray"), a.trayBg);
      setBgImg($("#wtb-clock"), a.clockNormal);
      setBgImg($("#tb-show-desktop"), a.showDesktopNormal);

      // StartIsBack++ StartPanel parts
      setBgImg($("#wsm-userpane"), a.spUserPane);
      setBgImg($("#wsm-userpic"), a.spUserPicture);
      setBgImg(wsmLeft, a.startLeft);
      setBgImg(wsmRight, a.startRight);
      setBgImg($("#wsm-prog-sep"), a.spProgramSep);
      setBgImg($("#wsm-place-sep-1"), a.spPlaceSep);
      setBgImg($("#wsm-place-sep-2"), a.spPlaceSep);
      setBgImg($("#wsm-more-btn"), a.spMorePrograms);
      setBgImg($("#wsm-openbox"), a.spOpenBox);
      setBgImg($("#wsm-logoff"), a.spLogoff);
      setBgImg($("#wsm-logoff-btn"), a.spLogoffBtnNormal);
      setBgImg($("#wsm-logoff-split"), a.spLogoffSplitNormal);

      const arrow = $("#wsm-more-arrow");
      if (arrow) {
        const arrowUrl = osState.allProgramsOpen ? (a.spMoreArrowBack || a.spMoreArrow) : a.spMoreArrow;
        setBgImg(arrow, arrowUrl);
        arrow.classList.toggle("has-img", Boolean(arrowUrl));
      }

      const menu = $("#win-start-menu");
      if (menu) {
        menu.style.setProperty("--wsm-user-text", a.spUserText || "#ffffff");
        menu.style.setProperty("--wsm-left-text", a.startLeftText || "#1c1c1c");
        menu.style.setProperty("--wsm-right-text", a.startRightText || "#1c1c1c");
        menu.style.setProperty("--wsm-more-text", a.spMoreText || a.startLeftText || "#1c1c1c");
        menu.style.setProperty("--wsm-logoff-text", a.spLogoffText || a.startRightText || "#ffffff");
      }
      const badge = $("#wsm-sib-badge");
      if (badge) {
        badge.textContent = a.hasStartPanel ? `StartPanel (${a.platform || "Win"})` : "默认样式";
      }
    }

    const blurPx = og.enabled ? Math.max(4, Math.round((Number(og.BlurAmount) || 9) * 1.35)) : 12;
    tbBg.style.backdropFilter = `blur(${blurPx}px) saturate(1.3)`;
    tbBg.style.webkitBackdropFilter = `blur(${blurPx}px) saturate(1.3)`;
    if (wsmGlass) {
      wsmGlass.style.backdropFilter = `blur(${blurPx + 4}px) saturate(1.3)`;
      wsmGlass.style.webkitBackdropFilter = `blur(${blurPx + 4}px) saturate(1.3)`;
    }
    $("#tb-og-pill")?.classList.toggle("on", !!og.enabled);
    updateStartOrbVisual(false, false);
    applyTaskButtonTextures();
  }

  function applyTaskButtonTextures() {
    const a = osState.shellAssets;
    $$("#wtb-tasks .wtb-task").forEach((btn) => {
      const isAct = btn.classList.contains("active");
      const isRun = btn.classList.contains("running");
      if (a && (a.btnActive || a.btnOpen || a.btnNormal)) {
        const bg = isAct
          ? (a.btnActive || a.btnPressed || a.btnNormal)
          : isRun
            ? (a.btnOpen || a.btnNormal)
            : (a.btnNormal || "");
        btn.style.backgroundImage = bg ? `url("${bg}")` : "";
      } else {
        btn.style.backgroundImage = "";
      }
    });
  }

  async function refreshShellAssets() {
    if (!B.state.path || !B.apiGet) return;
    try {
      osState.shellAssets = await B.apiGet("/api/shell_assets");
      applyShellAssetsToDesktop();
    } catch (_) {}
  }

  // ---------- Dynamic Multi-Window Taskbar Rendering ----------
  function renderTaskbarButtons() {
    const host = $("#wtb-tasks");
    if (!host) return;
    host.innerHTML = "";

    const items = [];
    // Primary window
    if (osState.primary.status !== "closed") {
      const m = APP_META[osState.primary.scene] || APP_META.controls;
      items.push({
        id: "win-primary",
        scene: osState.primary.scene,
        title: m.title,
        icon: m.icon,
        running: true,
        active: osState.activeWinId === "win-primary" && osState.primary.status === "open" && B.state.windowActive !== false,
        minimized: osState.primary.status === "minimized",
      });
    }
    // Secondary windows
    for (const sw of osState.secondary) {
      if (sw.status === "closed") continue;
      items.push({
        id: sw.id,
        scene: sw.scene,
        title: sw.title,
        icon: sw.icon,
        running: true,
        active: osState.activeWinId === sw.id && sw.status === "open",
        minimized: sw.status === "minimized",
      });
    }
    // Pinned quick-launch shortcuts for apps not currently open
    for (const sc of ["controls", "explorer", "window"]) {
      if (!items.some((it) => it.scene === sc)) {
        const m = APP_META[sc];
        items.push({
          id: `pin-${sc}`,
          scene: sc,
          title: m.title,
          icon: m.icon,
          running: false,
          active: false,
          minimized: false,
        });
      }
    }

    const a = osState.shellAssets;
    for (const it of items) {
      const btn = document.createElement("button");
      btn.className = `wtb-task${it.running ? " running" : ""}${it.active ? " active" : ""}${osState.combineButtons ? " combined" : ""}`;
      btn.title = it.running
        ? `${it.title}${it.minimized ? "（已最小化，点击还原）" : it.active ? "（当前激活，点击最小化）" : "（点击前置激活）"}`
        : `启动 ${it.title}`;
      btn.innerHTML = `<span class="wtb-task-ico">${it.icon}</span><span class="wtb-task-lbl">${it.title}</span>`;
      btn.addEventListener("mouseenter", () => {
        if (!a) return;
        const hoverBg = it.active ? (a.btnActiveHover || a.btnHover) : it.running ? (a.btnOpenHover || a.btnHover) : a.btnHover;
        if (hoverBg) btn.style.backgroundImage = `url("${hoverBg}")`;
      });
      btn.addEventListener("mouseleave", () => applyTaskButtonTextures());
      btn.addEventListener("click", (e) => {
        e.stopPropagation();
        closeStartAndCtx();
        if (!B.state.path) {
          B.toast("请先打开一个 .msstyles 主题文件", "error");
          return;
        }
        if (!it.running) {
          if (osState.primary.status === "closed") {
            openDesktopApp(it.scene, false);
          } else {
            spawnSecondaryWindow(it.scene);
          }
          return;
        }
        if (it.id === "win-primary") {
          if (osState.primary.status === "minimized") {
            restorePrimaryWindow();
          } else if (osState.activeWinId === "win-primary" && B.state.windowActive !== false) {
            minimizePrimaryWindow();
          } else {
            focusWindowById("win-primary");
          }
        } else {
          const sw = osState.secondary.find((w) => w.id === it.id);
          if (!sw) return;
          if (sw.status === "minimized") {
            sw.status = "open";
            sw.el.classList.remove("win-minimized");
            focusWindowById(sw.id);
          } else if (osState.activeWinId === sw.id) {
            sw.status = "minimized";
            sw.el.classList.add("win-minimized");
            osState.activeWinId = null;
            renderTaskbarButtons();
          } else {
            focusWindowById(sw.id);
          }
        }
      });
      host.appendChild(btn);
    }
    applyTaskButtonTextures();
  }

  function syncTaskbarUI() {
    const wrap = $("#stage-wrap");
    if (wrap && B.state.path) {
      wrap.classList.toggle("win-minimized", osState.primary.status === "minimized");
      wrap.classList.toggle("win-closed", osState.primary.status === "closed");
      wrap.style.zIndex = String(osState.primary.z);
    }
    updateResizeHandlesRect();
    renderTaskbarButtons();
  }

  // ---------- Z-Order & Active/Inactive Focus Management ----------
  async function focusWindowById(winId) {
    osState.zTop += 1;
    osState.activeWinId = winId;

    if (winId === "win-primary") {
      osState.primary.z = osState.zTop;
      const wrap = $("#stage-wrap");
      if (wrap) wrap.style.zIndex = String(osState.primary.z);
      if (B.state.path && B.state.windowActive === false) {
        B.sendUi({ event: "active", value: "true" });
      }
      // Deactivate any previously active secondary windows
      for (const sw of osState.secondary) {
        if (sw.active && sw.status === "open") {
          sw.active = false;
          renderSecondaryWindow(sw);
        }
      }
    } else {
      // Deactivate primary window
      if (B.state.path && B.state.windowActive !== false) {
        B.sendUi({ event: "active", value: "false" });
      }
      for (const sw of osState.secondary) {
        const shouldAct = sw.id === winId;
        if (shouldAct) {
          sw.z = osState.zTop;
          sw.el.style.zIndex = String(sw.z);
        }
        if (sw.active !== shouldAct) {
          sw.active = shouldAct;
          renderSecondaryWindow(sw);
        }
      }
    }
    renderTaskbarButtons();
  }

  // ---------- Primary Window Operations (Real 1:1 Maximize, Restore, Resize) ----------
  function getWorkAreaSize() {
    const vp = $("#preview-viewport");
    const tbH = $("#win-taskbar")?.offsetHeight || 40;
    return {
      w: Math.max(400, (vp?.clientWidth || 1024)),
      h: Math.max(300, (vp?.clientHeight || 680) - tbH),
    };
  }

  function openDesktopApp(sceneName, asNewWindow = false) {
    closeStartAndCtx();
    if (!B.state.path) {
      B.toast("请先从左侧打开一个 .msstyles 主题文件", "error");
      return;
    }
    if (asNewWindow && osState.primary.status !== "closed") {
      spawnSecondaryWindow(sceneName);
      return;
    }
    osState.primary.scene = sceneName;
    osState.primary.status = "open";
    focusWindowById("win-primary");
    B.sendUi({ event: "scene", scene: sceneName });
    syncTaskbarUI();
  }

  function minimizePrimaryWindow() {
    if (!B.state.path) return;
    osState.primary.status = "minimized";
    if (osState.activeWinId === "win-primary") osState.activeWinId = null;
    if (B.state.windowActive) B.sendUi({ event: "active", value: "false" });
    syncTaskbarUI();
  }

  function restorePrimaryWindow() {
    if (!B.state.path) return;
    osState.primary.status = "open";
    focusWindowById("win-primary");
    syncTaskbarUI();
    B.applyPreviewZoom();
  }

  async function toggleMaximizePrimary() {
    if (!B.state.path) return;
    if (!B.state.windowMaximized) {
      osState.primary.savedDragX = B.state.dragX;
      osState.primary.savedDragY = B.state.dragY;
      const { w, h } = getWorkAreaSize();
      B.state.windowMaximized = true;
      osState.primary.maximized = true;
      await B.sendUi({ event: "resize", value: `${w}x${h}` });
      await B.sendUi({ event: "maximized", value: "true" });
    } else {
      B.state.windowMaximized = false;
      osState.primary.maximized = false;
      B.state.dragX = osState.primary.savedDragX;
      B.state.dragY = osState.primary.savedDragY;
      await B.sendUi({ event: "maximized", value: "false" });
      await B.sendUi({ event: "resize", value: osState.primary.savedSize || "auto" });
    }
    B.applyPreviewZoom();
    syncTaskbarUI();
  }

  function unmaximizePrimaryForDrag(evt) {
    B.state.windowMaximized = false;
    osState.primary.maximized = false;
    B.state.dragX = 0;
    B.state.dragY = -60;
    B.sendUi({ event: "maximized", value: "false" });
    B.sendUi({ event: "resize", value: osState.primary.savedSize || "auto" });
  }

  function closePrimaryWindow() {
    if (!B.state.path) return;
    osState.primary.status = "closed";
    osState.primary.maximized = false;
    B.state.windowMaximized = false;
    if (osState.activeWinId === "win-primary") osState.activeWinId = null;
    syncTaskbarUI();
  }

  // ---------- 8-Way Edge/Corner Resize Handles on Primary Window ----------
  function updateResizeHandlesRect() {
    const box = $("#resize-handles");
    const prev = B.state.preview;
    if (!box || !prev || !prev.windowRect) return;
    const wr = prev.windowRect;
    box.style.left = `${wr.x}px`;
    box.style.top = `${wr.y}px`;
    box.style.width = `${wr.w}px`;
    box.style.height = `${wr.h}px`;
  }

  let resizeSession = null;
  $$("#resize-handles .rh").forEach((handle) => {
    handle.addEventListener("mousedown", (e) => {
      if (e.button !== 0 || B.state.windowMaximized || !B.state.preview?.windowRect) return;
      e.stopPropagation();
      e.preventDefault();
      focusWindowById("win-primary");
      const wr = B.state.preview.windowRect;
      const vpRect = $("#preview-viewport").getBoundingClientRect();
      const canvasRect = $("#preview-canvas").getBoundingClientRect();
      const scale = B.state.previewScale || 1;
      const left = canvasRect.left - vpRect.left + wr.x * scale;
      const top = canvasRect.top - vpRect.top + wr.y * scale;
      const width = wr.w * scale;
      const height = wr.h * scale;
      resizeSession = {
        dir: handle.dataset.dir,
        startX: e.clientX,
        startY: e.clientY,
        origW: wr.w,
        origH: wr.h,
        left,
        top,
        width,
        height,
        scale,
        curW: wr.w,
        curH: wr.h,
      };
      const ghost = $("#resize-ghost");
      if (ghost) {
        ghost.style.left = `${left}px`;
        ghost.style.top = `${top}px`;
        ghost.style.width = `${width}px`;
        ghost.style.height = `${height}px`;
        ghost.classList.remove("hidden");
      }
    });
  });

  window.addEventListener("mousemove", (e) => {
    if (!resizeSession) return;
    const dx = (e.clientX - resizeSession.startX) / resizeSession.scale;
    const dy = (e.clientY - resizeSession.startY) / resizeSession.scale;
    const d = resizeSession.dir;
    let newW = resizeSession.origW;
    let newH = resizeSession.origH;
    let gLeft = resizeSession.left;
    let gTop = resizeSession.top;
    if (d.includes("e")) newW = Math.max(420, Math.min(1800, Math.round(resizeSession.origW + dx)));
    if (d.includes("w")) {
      newW = Math.max(420, Math.min(1800, Math.round(resizeSession.origW - dx)));
      gLeft = resizeSession.left + (resizeSession.origW - newW) * resizeSession.scale;
    }
    if (d.includes("s")) newH = Math.max(280, Math.min(1200, Math.round(resizeSession.origH + dy)));
    if (d.includes("n")) {
      newH = Math.max(280, Math.min(1200, Math.round(resizeSession.origH - dy)));
      gTop = resizeSession.top + (resizeSession.origH - newH) * resizeSession.scale;
    }
    resizeSession.curW = newW;
    resizeSession.curH = newH;
    const ghost = $("#resize-ghost");
    if (ghost) {
      ghost.style.left = `${gLeft}px`;
      ghost.style.top = `${gTop}px`;
      ghost.style.width = `${newW * resizeSession.scale}px`;
      ghost.style.height = `${newH * resizeSession.scale}px`;
    }
  });

  window.addEventListener("mouseup", () => {
    if (!resizeSession) return;
    const rs = resizeSession;
    resizeSession = null;
    $("#resize-ghost")?.classList.add("hidden");
    if (rs.curW !== rs.origW || rs.curH !== rs.origH) {
      osState.primary.savedSize = `${rs.curW}x${rs.curH}`;
      B.sendUi({ event: "resize", value: osState.primary.savedSize });
    }
  });

  // ---------- Secondary Simultaneous Windows (/api/render_window) ----------
  function hitWidgetInPreview(preview, x, y) {
    const regions = (preview && preview.regions) || [];
    for (let i = regions.length - 1; i >= 0; i--) {
      const rg = regions[i];
      if (rg.widget && x >= rg.x && x <= rg.x + rg.w && y >= rg.y && y <= rg.y + rg.h) {
        return rg.widget;
      }
    }
    return "";
  }

  async function renderSecondaryWindow(sw) {
    if (!B.state.path || sw.status === "closed") return;
    try {
      const params = {
        scene: sw.scene,
        active: sw.active ? "true" : "false",
        maximized: sw.maximized ? "true" : "false",
      };
      if (sw.maximized) {
        const wa = getWorkAreaSize();
        params.w = wa.w;
        params.h = wa.h;
      } else if (sw.w && sw.h) {
        params.w = sw.w;
        params.h = sw.h;
      }
      const prev = await B.apiGet("/api/render_window", params);
      sw.preview = prev;
      const cv = sw.el.querySelector("canvas");
      const ctx = cv.getContext("2d");
      const img = new Image();
      img.onload = () => {
        cv.width = prev.width;
        cv.height = prev.height;
        ctx.clearRect(0, 0, cv.width, cv.height);
        ctx.drawImage(img, 0, 0);
        const tl = sw.el.querySelector(".text-layer");
        if (tl) {
          tl.innerHTML = "";
          for (const t of prev.texts || []) {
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
            span.style.justifyContent = t.align === "center" ? "center" : t.align === "right" ? "flex-end" : "flex-start";
            tl.appendChild(span);
          }
        }
        if (sw.maximized) {
          sw.el.style.left = "0px";
          sw.el.style.top = "0px";
        } else {
          sw.el.style.left = `${sw.x}px`;
          sw.el.style.top = `${sw.y}px`;
        }
      };
      img.src = prev.png;
    } catch (_) {}
  }

  function spawnSecondaryWindow(sceneName) {
    if (!B.state.path) return;
    const layer = $("#multi-win-layer");
    if (!layer) return;
    const meta = APP_META[sceneName] || APP_META.window;
    const idx = osState.secondary.length;
    const id = `win-${osState.nextWinId++}`;
    const el = document.createElement("div");
    el.className = "sec-win";
    el.innerHTML = `<canvas></canvas><div class="text-layer"></div>`;
    layer.appendChild(el);

    const sw = {
      id,
      scene: sceneName,
      title: meta.title,
      icon: meta.icon,
      status: "open",
      active: true,
      maximized: false,
      x: 90 + (idx % 5) * 36,
      y: 26 + (idx % 5) * 30,
      w: sceneName === "window" ? 560 : 820,
      h: sceneName === "window" ? 380 : 540,
      savedRect: null,
      z: ++osState.zTop,
      el,
      preview: null,
    };
    el.style.zIndex = String(sw.z);
    osState.secondary.push(sw);

    const cv = el.querySelector("canvas");
    let secDrag = null;

    const getLocalCoords = (evt) => {
      const r = cv.getBoundingClientRect();
      return {
        x: Math.round((evt.clientX - r.left) * (cv.width / Math.max(1, r.width))),
        y: Math.round((evt.clientY - r.top) * (cv.height / Math.max(1, r.height))),
      };
    };

    cv.addEventListener("mousedown", (e) => {
      e.stopPropagation();
      closeStartAndCtx();
      focusWindowById(sw.id);
      if (e.button !== 0 || !sw.preview?.captionRect) return;
      const { x, y } = getLocalCoords(e);
      const c = sw.preview.captionRect;
      const w = hitWidgetInPreview(sw.preview, x, y);
      if (w === "cap_min" || w === "cap_max" || w === "cap_close") return;
      if (x >= c.x && x <= c.x + c.w - 140 && y >= c.y && y <= c.y + c.h) {
        if (sw.maximized) {
          sw.maximized = false;
          sw.x = Math.max(0, e.clientX - 240);
          sw.y = 12;
          renderSecondaryWindow(sw);
        }
        secDrag = { sx: e.clientX, sy: e.clientY, ox: sw.x, oy: sw.y };
        e.preventDefault();
      }
    });

    cv.addEventListener("mouseup", (e) => {
      if (secDrag) { secDrag = null; return; }
      const { x, y } = getLocalCoords(e);
      const w = hitWidgetInPreview(sw.preview, x, y);
      if (w === "cap_min") {
        sw.status = "minimized";
        sw.el.classList.add("win-minimized");
        osState.activeWinId = null;
        renderTaskbarButtons();
      } else if (w === "cap_max") {
        toggleMaximizeSecondary(sw);
      } else if (w === "cap_close") {
        sw.status = "closed";
        sw.el.remove();
        osState.secondary = osState.secondary.filter((item) => item.id !== sw.id);
        renderTaskbarButtons();
      }
    });

    cv.addEventListener("dblclick", (e) => {
      if (!sw.preview?.captionRect) return;
      const { x, y } = getLocalCoords(e);
      const c = sw.preview.captionRect;
      const w = hitWidgetInPreview(sw.preview, x, y);
      if (x >= c.x && x <= c.x + c.w && y >= c.y && y <= c.y + c.h && !w.startsWith("cap_")) {
        toggleMaximizeSecondary(sw);
      }
    });

    window.addEventListener("mousemove", (e) => {
      if (!secDrag) return;
      sw.x = Math.round(secDrag.ox + (e.clientX - secDrag.sx));
      sw.y = Math.round(secDrag.oy + (e.clientY - secDrag.sy));
      sw.el.style.left = `${sw.x}px`;
      sw.el.style.top = `${sw.y}px`;
    });
    window.addEventListener("mouseup", () => { secDrag = null; });

    focusWindowById(sw.id);
    renderSecondaryWindow(sw);
    renderTaskbarButtons();
  }

  function toggleMaximizeSecondary(sw) {
    if (!sw.maximized) {
      sw.savedRect = { x: sw.x, y: sw.y, w: sw.w, h: sw.h };
      sw.maximized = true;
    } else {
      sw.maximized = false;
      if (sw.savedRect) {
        sw.x = sw.savedRect.x;
        sw.y = sw.savedRect.y;
        sw.w = sw.savedRect.w;
        sw.h = sw.savedRect.h;
      }
    }
    renderSecondaryWindow(sw);
  }

  function refreshAllSecondaryWindows() {
    for (const sw of osState.secondary) {
      if (sw.status !== "closed") renderSecondaryWindow(sw);
    }
  }

  // Toolbar "+ 新窗口" cycles through Explorer / Window / Controls so multi-window testing is 1-click!
  let newWinCycle = 0;
  $("#btn-new-win")?.addEventListener("click", () => {
    if (!B.state.path) {
      B.toast("请先打开一个 .msstyles 主题", "error");
      return;
    }
    const order = ["explorer", "window", "controls"];
    const sc = order[newWinCycle++ % order.length];
    spawnSecondaryWindow(sc);
  });

  // ---------- StartIsBack++ Start Menu Interactive Events ----------
  const startBtn = $("#tb-start-btn");
  if (startBtn) {
    startBtn.addEventListener("mouseenter", () => updateStartOrbVisual(true, false));
    startBtn.addEventListener("mouseleave", () => updateStartOrbVisual(false, false));
    startBtn.addEventListener("mousedown", (e) => {
      e.stopPropagation();
      updateStartOrbVisual(true, true);
    });
    startBtn.addEventListener("click", (e) => {
      e.stopPropagation();
      $("#desktop-ctx-menu")?.classList.add("hidden");
      osState.startOpen = !osState.startOpen;
      osState.powerMenuOpen = false;
      $("#wsm-power-menu")?.classList.add("hidden");
      $("#win-start-menu")?.classList.toggle("hidden", !osState.startOpen);
      startBtn.classList.toggle("open", osState.startOpen);
      updateStartOrbVisual(true, osState.startOpen);
      if (osState.startOpen) {
        const inp = $("#wsm-search");
        if (inp) { inp.value = ""; inp.dispatchEvent(new Event("input")); }
      }
    });
  }

  // StartIsBack++ MOREPROGRAMS toggle ("所有程序" <-> "返回")
  $("#wsm-more-btn")?.addEventListener("click", (e) => {
    e.stopPropagation();
    osState.allProgramsOpen = !osState.allProgramsOpen;
    $("#wsm-app-list")?.classList.toggle("hidden", osState.allProgramsOpen);
    $("#wsm-all-programs")?.classList.toggle("hidden", !osState.allProgramsOpen);
    const lbl = $("#wsm-more-lbl");
    if (lbl) lbl.textContent = osState.allProgramsOpen ? "返回" : "所有程序";
    const arrow = $("#wsm-more-arrow");
    if (arrow && !arrow.classList.contains("has-img")) {
      arrow.textContent = osState.allProgramsOpen ? "◂" : "▸";
    }
    applyShellAssetsToDesktop();
  });

  // StartIsBack++ LOGOFFSPLITBUTTONDROPDOWN toggle & hover textures
  const logoffBtn = $("#wsm-logoff-btn");
  const logoffSplit = $("#wsm-logoff-split");
  if (logoffBtn) {
    logoffBtn.addEventListener("mouseenter", () => { if (osState.shellAssets?.spLogoffBtnHover) setBgImg(logoffBtn, osState.shellAssets.spLogoffBtnHover); });
    logoffBtn.addEventListener("mouseleave", () => { setBgImg(logoffBtn, osState.shellAssets?.spLogoffBtnNormal || ""); });
  }
  if (logoffSplit) {
    logoffSplit.addEventListener("mouseenter", () => { if (osState.shellAssets?.spLogoffSplitHover) setBgImg(logoffSplit, osState.shellAssets.spLogoffSplitHover); });
    logoffSplit.addEventListener("mouseleave", () => { setBgImg(logoffSplit, osState.shellAssets?.spLogoffSplitNormal || ""); });
    logoffSplit.addEventListener("click", (e) => {
      e.stopPropagation();
      osState.powerMenuOpen = !osState.powerMenuOpen;
      $("#wsm-power-menu")?.classList.toggle("hidden", !osState.powerMenuOpen);
    });
  }

  // Custom 3-state StartIsBack Orb PNG upload (slices vertical 3-state strip)
  $("#sib-orb-upload")?.addEventListener("change", (e) => {
    const file = e.target.files && e.target.files[0];
    if (!file) return;
    const img = new Image();
    img.onload = () => {
      const w = img.naturalWidth;
      const h = img.naturalHeight;
      if (h >= w * 2) {
        const sh = Math.floor(h / 3);
        const slice = (idx) => {
          const c = document.createElement("canvas");
          c.width = w; c.height = sh;
          c.getContext("2d").drawImage(img, 0, idx * sh, w, sh, 0, 0, w, sh);
          return c.toDataURL("image/png");
        };
        osState.customOrb = { orbNormal: slice(0), orbHover: slice(1), orbPressed: slice(2) };
      } else {
        const url = img.src;
        osState.customOrb = { orbNormal: url, orbHover: url, orbPressed: url };
      }
      updateStartOrbVisual(false, false);
      B.toast(`已加载 StartIsBack 自定义 Orb：${file.name}`, "ok");
    };
    img.src = URL.createObjectURL(file);
    e.target.value = "";
  });

  // Tray Clock & Show Desktop hover states
  const clkEl = $("#wtb-clock");
  if (clkEl) {
    clkEl.addEventListener("mouseenter", () => { if (osState.shellAssets?.clockHover) setBgImg(clkEl, osState.shellAssets.clockHover); });
    clkEl.addEventListener("mouseleave", () => { setBgImg(clkEl, osState.shellAssets?.clockNormal || ""); });
  }
  const sdEl = $("#tb-show-desktop");
  if (sdEl) {
    sdEl.addEventListener("mouseenter", () => { if (osState.shellAssets?.showDesktopHover) setBgImg(sdEl, osState.shellAssets.showDesktopHover); });
    sdEl.addEventListener("mouseleave", () => { setBgImg(sdEl, osState.shellAssets?.showDesktopNormal || ""); });
    sdEl.addEventListener("click", (e) => {
      e.stopPropagation();
      closeStartAndCtx();
      if (!B.state.path) return;
      const anyOpen = osState.primary.status === "open" || osState.secondary.some((w) => w.status === "open");
      if (anyOpen) {
        if (osState.primary.status === "open") minimizePrimaryWindow();
        for (const sw of osState.secondary) {
          if (sw.status === "open") { sw.status = "minimized"; sw.el.classList.add("win-minimized"); }
        }
        renderTaskbarButtons();
      } else {
        if (osState.primary.status === "minimized") restorePrimaryWindow();
        for (const sw of osState.secondary) {
          if (sw.status === "minimized") { sw.status = "open"; sw.el.classList.remove("win-minimized"); }
        }
        renderTaskbarButtons();
      }
    });
  }

  $("#tb-og-pill")?.addEventListener("click", (e) => {
    e.stopPropagation();
    $("#btn-openglass-toggle")?.click();
    applyShellAssetsToDesktop();
  });

  // Start Menu search filter (OPENBOX)
  $("#wsm-search")?.addEventListener("input", (e) => {
    const q = (e.target.value || "").trim().toLowerCase();
    $$("#wsm-app-list .wsm-item, #wsm-all-programs .wsm-item").forEach((it) => {
      const txt = (it.textContent || "").toLowerCase();
      it.style.display = !q || txt.includes(q) ? "" : "none";
    });
  });

  $("#win-start-menu")?.addEventListener("mousedown", (e) => e.stopPropagation());
  $$("#win-start-menu [data-launch-scene]").forEach((btn) => {
    btn.addEventListener("click", (e) => {
      e.stopPropagation();
      const asNew = btn.dataset.newWin === "true";
      openDesktopApp(btn.dataset.launchScene, asNew);
    });
  });

  $$("#win-start-menu [data-wsm-action]").forEach((btn) => {
    btn.addEventListener("click", (e) => {
      e.stopPropagation();
      const act = btn.dataset.wsmAction;
      if (act === "toggle-small-tb") {
        osState.smallTaskbar = !osState.smallTaskbar;
        applyShellAssetsToDesktop();
        B.applyPreviewZoom();
        return;
      }
      if (act === "toggle-combine") {
        osState.combineButtons = !osState.combineButtons;
        applyShellAssetsToDesktop();
        renderTaskbarButtons();
        return;
      }
      closeStartAndCtx();
      if (act === "openglass") {
        $("#btn-openglass-panel")?.click();
      } else if (act === "themebuilder") {
        B.setMode("theme");
      } else if (act === "shell-studio") {
        B.setMode("shell");
      } else if (act === "cascade") {
        B.state.dragX = 0; B.state.dragY = 0;
        if (B.state.windowMaximized) toggleMaximizePrimary();
        osState.secondary.forEach((sw, i) => {
          sw.maximized = false; sw.status = "open"; sw.el.classList.remove("win-minimized");
          sw.x = 70 + i * 36; sw.y = 24 + i * 30;
          renderSecondaryWindow(sw);
        });
        restorePrimaryWindow();
      } else if (act === "close-all") {
        closePrimaryWindow();
        for (const sw of osState.secondary) sw.el.remove();
        osState.secondary = [];
        renderTaskbarButtons();
      } else if (act === "reset") {
        B.state.dragX = 0; B.state.dragY = 0;
        B.state.windowMaximized = false;
        osState.primary.maximized = false;
        osState.primary.savedSize = null;
        osState.primary.status = "open";
        for (const sw of osState.secondary) sw.el.remove();
        osState.secondary = [];
        B.sendUi({ event: "maximized", value: "false" });
        B.sendUi({ event: "resize", value: "auto" });
        B.sendUi({ event: "reset" });
        focusWindowById("win-primary");
      } else if (act === "show-desktop") {
        $("#tb-show-desktop")?.click();
      }
    });
  });

  // Desktop right-click context menu
  const vpEl = $("#preview-viewport");
  if (vpEl) {
    vpEl.addEventListener("mousedown", (e) => {
      if (!e.target.closest("#win-start-menu") && !e.target.closest("#tb-start-btn") && !e.target.closest("#desktop-ctx-menu")) {
        closeStartAndCtx();
      }
      if (e.target === vpEl || e.target === $("#desktop-bg")) {
        osState.activeWinId = null;
        for (const sw of osState.secondary) {
          if (sw.active) { sw.active = false; renderSecondaryWindow(sw); }
        }
        renderTaskbarButtons();
      }
    });
    vpEl.addEventListener("contextmenu", (e) => {
      if (e.target.closest("#stage-wrap") || e.target.closest(".sec-win") || e.target.closest("#win-taskbar") || e.target.closest("#win-start-menu")) return;
      e.preventDefault();
      closeStartAndCtx();
      const ctx = $("#desktop-ctx-menu");
      if (!ctx) return;
      const r = vpEl.getBoundingClientRect();
      const left = Math.min(e.clientX - r.left, Math.max(8, r.width - 210));
      const top = Math.min(e.clientY - r.top, Math.max(8, r.height - 230));
      ctx.style.left = `${left}px`;
      ctx.style.top = `${top}px`;
      ctx.classList.remove("hidden");
    });
  }

  $$("#desktop-ctx-menu [data-ctx]").forEach((btn) => {
    btn.addEventListener("click", (e) => {
      e.stopPropagation();
      const act = btn.dataset.ctx;
      closeStartAndCtx();
      if (act === "controls" || act === "explorer") openDesktopApp(act, true);
      else if (act === "center") {
        B.state.dragX = 0; B.state.dragY = 0;
        if (B.state.windowMaximized) toggleMaximizePrimary();
        restorePrimaryWindow();
      }
      else if (act === "openglass") { $("#btn-openglass-toggle")?.click(); applyShellAssetsToDesktop(); }
      else if (act === "wallpaper") $("#desktop-wp-upload")?.click();
      else if (act === "themebuilder") B.setMode("theme");
    });
  });

  // Real Windows caption buttons & Titlebar double-click on Primary Window
  function hitWidgetAt(x, y) {
    return hitWidgetInPreview(B.state.preview, x, y);
  }

  B.onCanvasMouseUp = (x, y) => {
    const w = hitWidgetAt(x, y);
    if (w === "cap_min") { minimizePrimaryWindow(); return true; }
    if (w === "cap_max") { toggleMaximizePrimary(); return true; }
    if (w === "cap_close") { closePrimaryWindow(); return true; }
    return false;
  };

  B.onCanvasDblClick = (x, y) => {
    const cap = B.state.preview && B.state.preview.captionRect;
    if (!cap) return;
    if (x >= cap.x && x <= cap.x + cap.w && y >= cap.y && y <= cap.y + cap.h) {
      const w = hitWidgetAt(x, y);
      if (w !== "cap_min" && w !== "cap_max" && w !== "cap_close") {
        toggleMaximizePrimary();
      }
    }
  };

  // Live Taskbar Clock
  function tickTaskbarClock() {
    const now = new Date();
    const hh = String(now.getHours()).padStart(2, "0");
    const mm = String(now.getMinutes()).padStart(2, "0");
    const tEl = $("#wtb-time");
    const dEl = $("#wtb-date");
    if (tEl) tEl.textContent = `${hh}:${mm}`;
    if (dEl) dEl.textContent = `${now.getFullYear()}/${now.getMonth() + 1}/${now.getDate()}`;
  }
  tickTaskbarClock();
  setInterval(tickTaskbarClock, 15000);

  // =========================================================================
  // 7. Bridge Callbacks & Boot
  // =========================================================================
  B.onPreviewPayload = (data) => {
    if (data && data.scene && (data.scene === "controls" || data.scene === "explorer" || data.scene === "window")) {
      osState.primary.scene = data.scene;
      if (osState.primary.status === "closed") osState.primary.status = "open";
    }
    updateOpenGlassVisual();
    syncTaskbarUI();
  };

  B.onZoom = () => {
    updateOpenGlassVisual();
    updateResizeHandlesRect();
  };

  B.onThemeOpen = (fullPath, fileName) => {
    const stem = fileName.replace(/\.msstyles$/i, "") || "CustomTheme";
    themeCfg.displayName = stem;
    themeCfg.folderName = stem;
    themeCfg.msstylesName = fileName;
    B.state.dragX = 0;
    B.state.dragY = 0;
    B.state.windowMaximized = false;
    osState.primary.maximized = false;
    osState.primary.savedSize = null;
    osState.primary.status = "open";
    osState.customOrb = null;
    renderThemeBuilder();
    refreshShellAssets();
    refreshAllSecondaryWindows();
    syncTaskbarUI();
  };

  function escAttr(s) {
    return String(s ?? "").replace(/&/g, "&amp;").replace(/"/g, "&quot;").replace(/</g, "&lt;");
  }

  function downloadBlob(blob, filename) {
    const url = URL.createObjectURL(blob);
    const a = document.createElement("a");
    a.href = url;
    a.download = filename;
    document.body.appendChild(a);
    a.click();
    a.remove();
    setTimeout(() => URL.revokeObjectURL(url), 1000);
  }

  // Initial render
  renderDesktopIcons();
  applyDesktopWallpaper();
  renderOgDrawerBody();
  renderThemeBuilder();
  renderTaskbarButtons();
})();
