#!/usr/bin/env python3
"""
Brand-new Nekoha Shizuku (猫羽雫 / Nachoneko) Windows 10 & Windows 11 Visual Style Builder.

Built completely from scratch on top of an open-source Win10/Win11 Aero base
(never referencing any prior buggy Nekoha Shizuku theme).

Features:
- Supports both Windows 10 (with anti-aliased fake rounded corners sculpted into
  DWMWindow STREAM #971 TOPFRAME/BOTTOMFRAME & Window Basic frames) and Windows 11.
- Uses genuine publicly available Nekoha Shizuku artworks (dsh_corner.png cutout,
  06-768x787.png official portrait, dsh_bg.jpg room illustration) via real
  cropping, cutout feathering, and soft composition across hero surfaces
  (Tab pane, Window caption, Menu popup, Progress bar, TaskBand, CommandLink,
  TrackBar/ScrollBar, etc.).
- Harmonious Nekoha Shizuku palette (ice-sky blue #7CC7F8, sakura ear-pink
  #F5B4C8, silver-mist #E7ECF4, deep slate navy #233044) applied across all
  600+ IMAGE resources, 3 STREAM atlases, and VARIANT/NORMAL color properties.
- Uses msstyles-studio's own `studio-mcp` server for cross-platform PE writeback.
"""

import json
import math
import os
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path
from PIL import Image, ImageDraw, ImageEnhance, ImageFilter, ImageOps

REPO_ROOT = Path(__file__).resolve().parent.parent
MCP_BIN = REPO_ROOT / "target" / "debug" / "studio-mcp"
ASSETS_DIR = REPO_ROOT.parent / "nekoha_assets"
BASE_THEME = REPO_ROOT.parent / "test_themes" / "aero10" / "aero10p1" / "vista" / "aero10p1_vista.msstyles"
OUT_DIR = REPO_ROOT / "themes" / "NekohaShizuku"

# Nekoha Shizuku signature palette
ICE_LIGHT = (232, 245, 255)    # #E8F5FF
ICE_MID = (124, 199, 248)      # #7CC7F8 (eyes / pillow)
ICE_DEEP = (74, 156, 226)      # #4A9CE2 (active / pressed)
SAKURA = (245, 180, 200)       # #F5B4C8 (cat ear inner pink)
SAKURA_DEEP = (232, 126, 162)  # #E87EA2 (close hover / active)
SILVER_BORDER = (164, 194, 224)
NAVY_TEXT = (35, 48, 68)       # #233044


class McpClient:
    def __init__(self, bin_path: Path):
        self.proc = subprocess.Popen(
            [str(bin_path)],
            stdin=subprocess.PIPE,
            stdout=subprocess.PIPE,
            stderr=subprocess.PIPE,
            text=True,
        )
        self._id = 0
        self.rpc("initialize", {})
        self.proc.stdin.write(json.dumps({"jsonrpc": "2.0", "method": "notifications/initialized"}) + "\n")
        self.proc.stdin.flush()

    def rpc(self, method: str, params: dict):
        self._id += 1
        self.proc.stdin.write(json.dumps({"jsonrpc": "2.0", "id": self._id, "method": method, "params": params}) + "\n")
        self.proc.stdin.flush()
        line = self.proc.stdout.readline()
        return json.loads(line)

    def call(self, tool: str, args: dict):
        resp = self.rpc("tools/call", {"name": tool, "arguments": args})
        res = resp["result"]
        if res.get("isError"):
            raise RuntimeError(f"MCP {tool} failed: {res['content'][0]['text']}")
        return json.loads(res["content"][0]["text"])

    def close(self):
        self.proc.terminate()
        self.proc.wait(timeout=5)


def rounded_mask(w: int, h: int, radius: float, corners=(True, True, True, True)) -> Image.Image:
    """High-res 4x supersampled anti-aliased rounded corner mask (TL, TR, BR, BL)."""
    scale = 4
    sw, sh = w * scale, h * scale
    r = max(0, int(round(radius * scale)))
    m = Image.new("L", (sw, sh), 255)
    if r <= 0:
        return m.resize((w, h), Image.Resampling.LANCZOS)
    d = ImageDraw.Draw(m)
    tl, tr, br, bl = corners
    if tl:
        d.rectangle([0, 0, r, r], fill=0)
        d.pieslice([0, 0, r * 2, r * 2], 180, 270, fill=255)
    if tr:
        d.rectangle([sw - r, 0, sw, r], fill=0)
        d.pieslice([sw - r * 2, 0, sw, r * 2], 270, 360, fill=255)
    if br:
        d.rectangle([sw - r, sh - r, sw, sh], fill=0)
        d.pieslice([sw - r * 2, sh - r * 2, sw, sh], 0, 90, fill=255)
    if bl:
        d.rectangle([0, sh - r, r, sh], fill=0)
        d.pieslice([0, sh - r * 2, r * 2, sh], 90, 180, fill=255)
    return m.resize((w, h), Image.Resampling.LANCZOS)


def make_glass_pill(w: int, h: int, c_top, c_bot, border_col, radius=5, alpha=255, border_alpha=235) -> Image.Image:
    """Draws a crisp vertical gradient rounded UI control frame."""
    img = Image.new("RGBA", (w, h), (0, 0, 0, 0))
    px = img.load()
    for y in range(h):
        t = y / max(1, h - 1)
        # Subtle glossy top highlight
        gloss = 14 if t < 0.45 else 0
        r = min(255, int(c_top[0] * (1 - t) + c_bot[0] * t + gloss))
        g = min(255, int(c_top[1] * (1 - t) + c_bot[1] * t + gloss))
        b = min(255, int(c_top[2] * (1 - t) + c_bot[2] * t + gloss))
        for x in range(w):
            px[x, y] = (r, g, b, alpha)
    mask = rounded_mask(w, h, min(radius, w / 2, h / 2))
    img.putalpha(ImageChops_min(img.getchannel("A"), mask))
    # Crisp 1px inner border
    scale = 2
    ov = Image.new("RGBA", (w * scale, h * scale), (0, 0, 0, 0))
    od = ImageDraw.Draw(ov)
    rad = int(min(radius, w / 2, h / 2) * scale)
    od.rounded_rectangle(
        [1, 1, w * scale - 2, h * scale - 2],
        radius=rad,
        outline=(*border_col, border_alpha),
        width=scale,
    )
    ov = ov.resize((w, h), Image.Resampling.LANCZOS)
    return Image.alpha_composite(img, ov)


def ImageChops_min(a: Image.Image, b: Image.Image) -> Image.Image:
    from PIL import ImageChops
    return ImageChops.darker(a, b)


def recolor_preserving_alpha(im: Image.Image, target_rgb, strength=0.45, brighten=1.08) -> Image.Image:
    """Recolor an RGBA image toward Nekoha Shizuku's cool ice-blue/silver palette while preserving alpha."""
    im = im.convert("RGBA")
    r, g, b, a = im.split()
    rgb = Image.merge("RGB", (r, g, b))
    gray = ImageOps.grayscale(rgb)
    # Luminance-preserving tint
    tinted = ImageOps.colorize(gray, black=(45, 72, 108), mid=target_rgb, white=(246, 251, 255))
    blended = Image.blend(rgb, tinted, strength)
    if brighten != 1.0:
        blended = ImageEnhance.Brightness(blended).enhance(brighten)
    out = blended.convert("RGBA")
    out.putalpha(a)
    return out


def prepare_nekoha_crops():
    """Extract real cropped & cutout assets from genuine Nekoha Shizuku artworks."""
    # 1. Official transparent cutout (360x210) of Nekoha Shizuku on blue pillow
    corner_cutout = Image.open(ASSETS_DIR / "dsh_corner.png").convert("RGBA")
    # Crop tight around character + pillow
    bbox = corner_cutout.getbbox()
    if bbox:
        corner_cutout = corner_cutout.crop(bbox)

    # 2. Official room illustration (1920x1121): extract atmospheric blue window light,
    #    Nekoha Shizuku upper portrait, and the cute blue cat-caterpillar plushie!
    room = Image.open(ASSETS_DIR / "dsh_bg.jpg").convert("RGBA")
    rw, rh = room.size
    # Soft atmospheric ice-blue room light strip (for wide headers/taskbar/progress)
    room_sky_strip = room.crop((int(rw * 0.14), int(rh * 0.05), int(rw * 0.56), int(rh * 0.45)))
    # Nekoha Shizuku face + cat ears crop from room illustration
    room_face = room.crop((int(rw * 0.55), int(rh * 0.04), int(rw * 0.77), int(rh * 0.44)))
    # Cute blue caterpillar plushie crop (bottom right)
    plush_crop = room.crop((int(rw * 0.69), int(rh * 0.72), int(rw * 0.99), int(rh * 0.99)))

    # 3. Official portrait (06-768x787.png): crisp close-up of Nekoha Shizuku's cat ears & cyan eyes
    portrait = Image.open(ASSETS_DIR / "06-768x787.png").convert("RGBA")
    pw, ph = portrait.size
    portrait_eyes_strip = portrait.crop((int(pw * 0.14), int(ph * 0.10), int(pw * 0.92), int(ph * 0.46)))
    portrait_head = portrait.crop((int(pw * 0.08), int(ph * 0.0), int(pw * 0.96), int(ph * 0.62)))

    return {
        "corner": corner_cutout,
        "room": room,
        "room_sky": room_sky_strip,
        "room_face": room_face,
        "plush": plush_crop,
        "portrait_eyes": portrait_eyes_strip,
        "portrait_head": portrait_head,
    }


def build_dwm_atlas(atlas_path: Path, crops: dict) -> Image.Image:
    """
    Transform STREAM #971 (DWMWindow atlas) with:
    1. Genuine Nekoha Shizuku sky-blue/silver/sakura glass styling.
    2. Anti-aliased Windows 10 FAKE ROUNDED CORNERS sculpted into TOPFRAME,
       TOPFRAMENOSHADOW, TOPFRAMESQUEEGEE, BOTTOMFRAME, BOTTOMFRAMENOSHADOW,
       SMALLTOPFRAME, SMALLBOTTOMFRAME!
    3. Sakura-pink close buttons & icy-blue min/max caption buttons.
    """
    atlas = Image.open(atlas_path).convert("RGBA")
    # Global cool Nekoha Shizuku tint on the base atlas (keeps shadows & glyphs crisp)
    atlas = recolor_preserving_alpha(atlas, ICE_MID, strength=0.42, brighten=1.06)

    def paint_frame_strip(rect, top_round: bool, bot_round: bool, radius: int, states=2):
        x1, y1, x2, y2 = rect
        w, h = x2 - x1, y2 - y1
        sh = h // states
        # Sample atmospheric sky crop from genuine Nekoha Shizuku room art
        tex = crops["room_sky"].resize((w, sh), Image.Resampling.LANCZOS)
        for idx in range(states):
            active = idx == 0
            # Blend real Nekoha Shizuku room-light texture with ice-blue/silver chrome
            base_top = (224, 241, 255) if active else (232, 238, 246)
            base_bot = (182, 218, 248) if active else (212, 221, 232)
            border = (104, 174, 235) if active else (175, 190, 208)

            strip = Image.new("RGBA", (w, sh), (0, 0, 0, 0))
            px = strip.load()
            tpx = tex.load()
            for yy in range(sh):
                t = yy / max(1, sh - 1)
                for xx in range(w):
                    tr, tg, tb, _ = tpx[xx, yy]
                    gr = base_top[0] * (1 - t) + base_bot[0] * t
                    gg = base_top[1] * (1 - t) + base_bot[1] * t
                    gb = base_top[2] * (1 - t) + base_bot[2] * t
                    # Blend 35% real Nekoha Shizuku artwork texture into frame chrome
                    r = int(gr * 0.65 + tr * 0.35)
                    g = int(gg * 0.65 + tg * 0.35)
                    b = int(gb * 0.65 + tb * 0.35)
                    px[xx, yy] = (r, g, b, 246 if active else 232)

            # Carve crisp anti-aliased Windows 10 FAKE ROUNDED CORNERS!
            corners = (top_round, top_round, bot_round, bot_round)
            m = rounded_mask(w, sh, min(radius, w // 2, sh // 2), corners=corners)
            strip.putalpha(ImageChops_min(strip.getchannel("A"), m))

            # Draw subtle outer border & sakura-tinted inner highlight along the rounded contour
            ov = Image.new("RGBA", (w * 2, sh * 2), (0, 0, 0, 0))
            od = ImageDraw.Draw(ov)
            rr = int(min(radius, w // 2, sh // 2) * 2)
            od.rounded_rectangle([1, 1, w * 2 - 2, sh * 2 - 2], radius=rr, outline=(*border, 240), width=2)
            if active and top_round:
                # Subtle sakura-pink top-edge inner shimmer
                od.line([rr, 3, w * 2 - rr, 3], fill=(*SAKURA, 170), width=2)
            ov = ov.resize((w, sh), Image.Resampling.LANCZOS)
            ov.putalpha(ImageChops_min(ov.getchannel("A"), m))
            strip = Image.alpha_composite(strip, ov)

            # Clear original rect and paste sculpted fake-rounded frame strip
            atlas.paste((0, 0, 0, 0), (x1, y1 + idx * sh, x2, y1 + (idx + 1) * sh))
            atlas.paste(strip, (x1, y1 + idx * sh))

    # Top frames -> Top-Left & Top-Right fake rounded corners (Win10!)
    for rect in [(51, 0, 72, 54), (51, 54, 72, 108), (51, 108, 72, 162), (51, 162, 72, 216)]:
        paint_frame_strip(rect, top_round=True, bot_round=False, radius=8, states=2)
    for rect in [(13, 682, 30, 726), (13, 726, 30, 770)]:
        paint_frame_strip(rect, top_round=True, bot_round=False, radius=6, states=2)

    # Bottom frames -> Bottom-Left & Bottom-Right fake rounded corners (Win10!)
    for rect in [(30, 688, 51, 710), (30, 710, 51, 732), (30, 732, 51, 754), (30, 754, 51, 776)]:
        paint_frame_strip(rect, top_round=False, bot_round=True, radius=8, states=2)
    for rect in [(13, 650, 30, 666), (13, 666, 30, 682)]:
        paint_frame_strip(rect, top_round=False, bot_round=True, radius=6, states=2)

    # Left & Right side frames (harmonious silver-blue translucent edges)
    for rect in [(0, 444, 11, 450), (0, 450, 11, 456), (0, 456, 11, 462), (0, 462, 11, 468)]:
        x1, y1, x2, y2 = rect
        w, h = x2 - x1, y2 - y1
        edge = Image.new("RGBA", (w, h), (206, 230, 250, 240))
        d = ImageDraw.Draw(edge)
        d.line([0, 0, 0, h], fill=(104, 174, 235, 245))
        d.line([w - 1, 0, w - 1, h], fill=(104, 174, 235, 245))
        atlas.paste(edge, (x1, y1))

    # Caption buttons: Min/Max (ice blue), Close (sakura pink -> rose on hover/pressed)
    def paint_cap_btn(rect, is_close: bool, active: bool):
        x1, y1, x2, y2 = rect
        w, h = x2 - x1, y2 - y1
        states = 4
        sh = h // states
        if is_close:
            palettes = [
                ((250, 224, 234), (242, 194, 212), (230, 152, 180), 210 if active else 140),  # Normal
                ((248, 168, 194), (235, 118, 156), (218, 92, 134), 248),                      # Hot
                ((230, 112, 152), (206, 82, 124), (185, 62, 104), 255),                       # Pressed
                ((235, 238, 244), (222, 226, 234), (195, 202, 214), 130),                     # Disabled
            ]
        else:
            palettes = [
                ((232, 244, 255), (208, 231, 250), (146, 194, 236), 195 if active else 130),  # Normal
                ((190, 226, 255), (132, 198, 248), (84, 162, 232), 245),                      # Hot
                ((138, 198, 248), (86, 160, 228), (58, 132, 208), 255),                       # Pressed
                ((235, 238, 244), (222, 226, 234), (195, 202, 214), 130),                     # Disabled
            ]
        for i, (ct, cb, brd, alp) in enumerate(palettes):
            pill = make_glass_pill(w, sh, ct, cb, brd, radius=5, alpha=alp, border_alpha=min(255, alp + 20))
            atlas.paste((0, 0, 0, 0), (x1, y1 + i * sh, x2, y1 + (i + 1) * sh))
            atlas.paste(pill, (x1, y1 + i * sh))

    for rect, act in [((122, 88, 150, 168), True), ((122, 168, 150, 248), False),
                      ((122, 248, 150, 328), True), ((122, 328, 150, 408), False)]:
        paint_cap_btn(rect, is_close=False, active=act)
    for rect, act in [((150, 118, 196, 198), True), ((150, 198, 196, 278), False),
                      ((150, 278, 196, 358), True), ((150, 0, 195, 80), False),
                      ((13, 224, 28, 284), True), ((13, 284, 28, 344), False)]:
        paint_cap_btn(rect, is_close=True, active=act)

    return atlas


def build_hero_images(work_dir: Path, crops: dict) -> dict:
    """
    Build bespoke Nekoha Shizuku PNGs for all hero themeable parts using real
    cropped & cutout artwork + rounded glass-ice controls.
    Returns {image_id: png_path}.
    """
    out = {}

    def save(img_id: int, im: Image.Image):
        p = work_dir / f"hero_{img_id}.png"
        im.convert("RGBA").save(p)
        out[img_id] = p

    # 1. Tab.PANE (#783) — Frosted silver-blue panel with genuine Nekoha Shizuku
    #    transparent cutout (dsh_corner.png) gently peeking at bottom-right!
    pane_w, pane_h = 360, 240
    pane = Image.new("RGBA", (pane_w, pane_h), (246, 250, 255, 255))
    # Soft diagonal ice-blue & sakura ambient wash from genuine room sky
    wash = crops["room_sky"].resize((pane_w, pane_h), Image.Resampling.LANCZOS)
    wash.putalpha(34)
    pane = Image.alpha_composite(pane, wash)
    # Place genuine Nekoha Shizuku transparent cutout in bottom-right corner
    cut = crops["corner"].copy()
    cut.thumbnail((170, 115), Image.Resampling.LANCZOS)
    # Keep character softly watermarked (alpha ~45%) so controls on top are 100% legible
    a = cut.getchannel("A").point(lambda v: int(v * 0.48))
    cut.putalpha(a)
    pane.alpha_composite(cut, (pane_w - cut.width - 8, pane_h - cut.height - 6))
    # Crisp silver-blue rounded border
    d = ImageDraw.Draw(pane)
    d.rectangle([0, 0, pane_w - 1, pane_h - 1], outline=(168, 200, 232, 255), width=1)
    # Make Nekoha Shizuku corner cutout clearly visible (68% alpha) in bottom-right of Tab.PANE & Tab.BODY
    pw, ph = pane.size
    pane_clear = Image.new("RGBA", (pw, ph), (244, 249, 255, 255))
    sky_bg = crops["room_sky"].resize((pw, ph), Image.Resampling.LANCZOS)
    sky_bg.putalpha(34)
    pane_clear = Image.alpha_composite(pane_clear, sky_bg)
    # Softly place genuine cutout of Nekoha Shizuku on pillow in bottom-right
    c_art = crops["corner"].copy()
    c_art.thumbnail((250, 155), Image.Resampling.LANCZOS)
    c_art.putalpha(c_art.getchannel("A").point(lambda v: int(v * 0.72)))
    pane_clear.alpha_composite(c_art, (pw - c_art.width - 10, ph - c_art.height - 6))
    # Keep bottom-left airy & clean so Nekoha Shizuku pillow cutout shines seamlessly
    # Clean border around pane
    ImageDraw.Draw(pane_clear).rectangle([0, 0, pw - 1, ph - 1], outline=(168, 206, 238, 255), width=1)
    save(783, pane_clear)
    save(784, pane_clear)

    # 2. Window.CAPTION (#881, #883, #884) — 180x58 (2 states: Active/Inactive)
    #    Incorporates genuine cropped Nekoha Shizuku sky-blue room light + portrait accent
    #    AND crisp fake rounded top corners!
    cap_w, cap_h = 180, 58
    cap_strip = Image.new("RGBA", (cap_w, cap_h), (0, 0, 0, 0))
    for st in range(2):
        active = st == 0
        sh = cap_h // 2
        bg = make_glass_pill(
            cap_w, sh,
            (218, 238, 255) if active else (232, 238, 245),
            (172, 214, 248) if active else (214, 222, 232),
            (102, 172, 235) if active else (178, 190, 206),
            radius=8, alpha=255,
        )
        # Blend genuine Nekoha Shizuku eye/hair crop on the right side of the titlebar
        eyes = crops["portrait_eyes"].copy()
        eyes.thumbnail((96, sh - 2), Image.Resampling.LANCZOS)
        # Soft horizontal fade on left edge of the artwork crop
        ea = Image.new("L", eyes.size, 0)
        epx = ea.load()
        for xx in range(eyes.width):
            fade = min(1.0, xx / max(1, eyes.width * 0.45)) * (0.48 if active else 0.22)
            val = int(255 * fade)
            for yy in range(eyes.height):
                epx[xx, yy] = val
        eyes.putalpha(ea)
        bg.alpha_composite(eyes, (cap_w - eyes.width - 4, 1))
        # Apply top-only fake rounded corner mask
        m = rounded_mask(cap_w, sh, 8, corners=(True, True, False, False))
        bg.putalpha(ImageChops_min(bg.getchannel("A"), m))
        cap_strip.paste(bg, (0, st * sh))
    for cid in (881, 883, 884, 916):
        save(cid, cap_strip)

    # 3. Button.PUSHBUTTON (#508, 44x138 -> 6 states: Normal, Hot, Pressed, Disabled, Defaulted, HotDefault)
    bw, bh = 44, 138
    bsh = bh // 6
    btn_strip = Image.new("RGBA", (bw, bh), (0, 0, 0, 0))
    btn_states = [
        ((244, 250, 255), (220, 237, 252), (144, 192, 236)),  # Normal
        ((214, 238, 255), (168, 216, 252), (90, 168, 238)),   # Hot (ice blue glow)
        ((164, 212, 250), (120, 186, 242), (62, 138, 214)),   # Pressed
        ((240, 243, 248), (230, 234, 240), (198, 206, 218)),  # Disabled
        ((252, 236, 243), (245, 206, 222), (232, 146, 178)),  # Defaulted (sakura pink!)
        ((222, 242, 255), (180, 222, 254), (96, 172, 240)),   # State 6
    ]
    for i, (ct, cb, brd) in enumerate(btn_states):
        pill = make_glass_pill(bw, bsh, ct, cb, brd, radius=6)
        btn_strip.paste(pill, (0, i * bsh))
    save(508, btn_strip)

    # 4. Button.COMMANDLINK (#516, 60x294 -> 6 states) with genuine Nekoha Shizuku soft tint
    cw, ch = 60, 294
    csh = ch // 6
    cmd_strip = Image.new("RGBA", (cw, ch), (0, 0, 0, 0))
    for i, (ct, cb, brd) in enumerate(btn_states):
        pill = make_glass_pill(cw, csh, ct, cb, brd, radius=7, alpha=235 if i > 0 else 180)
        cmd_strip.paste(pill, (0, i * csh))
    save(516, cmd_strip)

    # 5. Tab items (#775..#782, 5 states: Normal, Hot, Selected, Disabled, Focused)
    #    Split cleanly into CENTER (#775/#779), LEFTEDGE (#776/#780), RIGHTEDGE (#777/#781), BOTHEDGE (#778/#782)
    tw, th = 64, 110
    tsh = th // 5
    tab_both = Image.new("RGBA", (tw, th), (0, 0, 0, 0))
    tab_left = Image.new("RGBA", (10, th), (0, 0, 0, 0))
    tab_mid = Image.new("RGBA", (44, th), (0, 0, 0, 0))
    tab_right = Image.new("RGBA", (10, th), (0, 0, 0, 0))
    tab_states = [
        ((232, 242, 252), (210, 228, 246), (156, 192, 226)),  # Normal
        ((216, 238, 255), (176, 218, 252), (104, 174, 236)),  # Hot
        ((250, 253, 255), (242, 249, 255), (124, 199, 248)),  # Selected (luminous white-ice + top sakura accent)
        ((238, 241, 245), (228, 232, 238), (196, 204, 214)),  # Disabled
        ((246, 251, 255), (228, 242, 255), (112, 184, 244)),  # Focused
    ]
    for i, (ct, cb, brd) in enumerate(tab_states):
        pill = make_glass_pill(tw, tsh, ct, cb, brd, radius=5)
        if i == 2:
            # Cute sakura-pink top indicator line on selected tab!
            d = ImageDraw.Draw(pill)
            d.line([4, 1, tw - 5, 1], fill=(*SAKURA_DEEP, 255), width=2)
        tab_both.paste(pill, (0, i * tsh))
        tab_left.paste(pill.crop((0, 0, 10, tsh)), (0, i * tsh))
        tab_mid.paste(pill.crop((10, 0, 54, tsh)), (0, i * tsh))
        tab_right.paste(pill.crop((54, 0, 64, tsh)), (0, i * tsh))
    for tid in (775, 779):
        save(tid, tab_mid)
    for tid in (776, 780):
        save(tid, tab_left)
    for tid in (777, 781):
        save(tid, tab_right)
    for tid in (778, 782):
        save(tid, tab_both)

    # 6. Progress Bar Track (#615, #631, #632) & Fill (#619..#622)
    #    Fill uses genuine Nekoha Shizuku ice-blue -> sakura-pink dreamy gradient + sky crop!
    pb_track = make_glass_pill(24, 14, (228, 238, 248), (214, 228, 242), (168, 196, 224), radius=6)
    for pid in (615, 631, 632):
        save(pid, pb_track)

    fill_w, fill_h = 125, 14
    pb_fill = Image.new("RGBA", (fill_w, fill_h), (0, 0, 0, 0))
    px = pb_fill.load()
    sky_bar = crops["room_sky"].resize((fill_w, fill_h), Image.Resampling.LANCZOS).load()
    for x in range(fill_w):
        t = x / max(1, fill_w - 1)
        # Ice-blue -> glowing sky -> sakura-pink tip
        r = int(ICE_MID[0] * (1 - t) + SAKURA[0] * t)
        g = int(ICE_MID[1] * (1 - t) + SAKURA[1] * t)
        b = int(ICE_MID[2] * (1 - t) + SAKURA[2] * t)
        for y in range(fill_h):
            sr, sg, sb, _ = sky_bar[x, y]
            gloss = 22 if y < fill_h // 2 else -6
            px[x, y] = (
                min(255, max(0, int(r * 0.78 + sr * 0.22 + gloss))),
                min(255, max(0, int(g * 0.78 + sg * 0.22 + gloss))),
                min(255, max(0, int(b * 0.78 + sb * 0.22 + gloss))),
                255,
            )
    pb_fill.putalpha(rounded_mask(fill_w, fill_h, 6))
    for fid in (619, 620, 621, 622):
        save(fid, pb_fill)

    # 7. ScrollBar Thumbs (#692 horz 20x85 -> 5 states, #693 vert 17x110 -> 5 states)
    for sid, w, h in [(692, 20, 85), (693, 17, 110)]:
        sh = h // 5
        strip = Image.new("RGBA", (w, h), (0, 0, 0, 0))
        sb_states = [
            ((208, 232, 252), (174, 214, 248), (126, 184, 236)),
            ((176, 220, 254), (126, 194, 248), (82, 160, 232)),
            ((134, 196, 248), (88, 164, 234), (58, 134, 210)),
            ((234, 238, 244), (222, 228, 236), (194, 202, 214)),
            ((248, 212, 226), (240, 184, 206), (224, 138, 172)),
        ]
        for i, (ct, cb, brd) in enumerate(sb_states):
            pill = make_glass_pill(w, sh, ct, cb, brd, radius=min(w, sh) // 2)
            strip.paste(pill, (0, i * sh))
        save(sid, strip)

    # 8. Menu Popup Background (#920) & Popup Item Highlight (#926, 24x84 -> 4 states)
    #    Popup background has ultra-clean frosted ice-white surface with subtle Nekoha Shizuku corner cutout!
    mp_w, mp_h = 200, 180
    mp = Image.new("RGBA", (mp_w, mp_h), (248, 252, 255, 255))
    mini_cut = crops["corner"].copy()
    mini_cut.thumbnail((110, 72), Image.Resampling.LANCZOS)
    mini_cut.putalpha(mini_cut.getchannel("A").point(lambda v: int(v * 0.28)))
    mp.alpha_composite(mini_cut, (mp_w - mini_cut.width - 4, mp_h - mini_cut.height - 4))
    save(920, mp)

    mi_w, mi_h = 24, 84
    mish = mi_h // 4
    mi_strip = Image.new("RGBA", (mi_w, mi_h), (0, 0, 0, 0))
    # State 0: Normal (transparent), State 1: Hot (ice blue pill), State 2: Disabled, State 3: DisabledHot
    mi_strip.paste(make_glass_pill(mi_w, mish, (206, 234, 255), (170, 216, 252), (108, 180, 240), radius=5, alpha=230), (0, mish))
    mi_strip.paste(make_glass_pill(mi_w, mish, (240, 244, 248), (232, 236, 242), (198, 206, 218), radius=5, alpha=160), (0, 3 * mish))
    save(926, mi_strip)

    # 9. Menu Bar Background (#918, 120x50 -> 2 states) with subtle Nekoha Shizuku room-light texture
    mb_w, mb_h = 120, 50
    mb_strip = Image.new("RGBA", (mb_w, mb_h), (0, 0, 0, 0))
    for st in range(2):
        sh = mb_h // 2
        row = Image.new("RGBA", (mb_w, sh), (238, 247, 255, 255) if st == 0 else (242, 245, 250, 255))
        tex = crops["room_sky"].resize((mb_w, sh), Image.Resampling.LANCZOS)
        tex.putalpha(40 if st == 0 else 20)
        row = Image.alpha_composite(row, tex)
        ImageDraw.Draw(row).line([0, sh - 1, mb_w, sh - 1], fill=(192, 214, 236, 255))
        mb_strip.paste(row, (0, st * sh))
    save(918, mb_strip)

    # 9b. Rebar background (#638, 320x32) with Nekoha Shizuku room-sky crop + right-side portrait accent
    rb_w, rb_h = 320, 32
    rb = Image.new("RGBA", (rb_w, rb_h), (234, 245, 255, 255))
    rb_sky = crops["room_sky"].resize((rb_w, rb_h), Image.Resampling.LANCZOS)
    rb_sky.putalpha(75)
    rb = Image.alpha_composite(rb, rb_sky)
    rb_mini = crops["corner"].copy()
    rb_mini.thumbnail((54, 30), Image.Resampling.LANCZOS)
    rb_mini.putalpha(rb_mini.getchannel("A").point(lambda v: int(v * 0.58)))
    rb.alpha_composite(rb_mini, (rb_w - rb_mini.width - 6, 1))
    ImageDraw.Draw(rb).line([0, rb_h - 1, rb_w, rb_h - 1], fill=(182, 210, 238, 255))
    save(638, rb)

    # 10. TaskBar (#788 180x36) & TaskBand FlashButton (#786, #787 134x29)
    #     Uses real Nekoha Shizuku portrait/room artwork strips!
    tb = crops["room_sky"].resize((180, 36), Image.Resampling.LANCZOS)
    tb = recolor_preserving_alpha(tb, ICE_MID, strength=0.35, brighten=1.08)
    tb.putalpha(232)
    ImageDraw.Draw(tb).line([0, 0, 180, 0], fill=(*SAKURA, 210))
    save(788, tb)

    fb = make_glass_pill(134, 29, (250, 218, 230), (242, 182, 204), (228, 134, 168), radius=6, alpha=245)
    plush_mini = crops["plush"].copy()
    plush_mini.thumbnail((36, 24), Image.Resampling.LANCZOS)
    plush_mini.putalpha(plush_mini.getchannel("A").point(lambda v: int(v * 0.72)))
    fb.alpha_composite(plush_mini, (134 - plush_mini.width - 4, 3))
    save(786, fb)
    save(787, fb)

    # 11. Status Bar (#773, #774) & Toolbar (#796)
    st_bar = Image.new("RGBA", (40, 24), (236, 246, 255, 255))
    ImageDraw.Draw(st_bar).line([0, 0, 40, 0], fill=(176, 206, 236, 255))
    save(773, st_bar)
    save(774, st_bar)

    return out


def write_theme_files(out_dir: Path):
    """Write Windows 10 (fake rounded corners) and Windows 11 .theme descriptors + wallpaper."""
    wp_dst = out_dir / "NekohaShizuku_Wallpaper.jpg"
    shutil.copy2(ASSETS_DIR / "dsh_bg.jpg", wp_dst)

    win10_theme = r"""; Nekoha Shizuku (猫羽雫) Theme for Windows 10 (with Fake Rounded Corners)
[Theme]
DisplayName=Nekoha Shizuku (猫羽雫 · Win10 假圆角)

[Control Panel\Desktop]
Wallpaper=%ResourceDir%\Themes\NekohaShizuku\NekohaShizuku_Wallpaper.jpg
TileWallpaper=0
WallpaperStyle=10

[VisualStyles]
Path=%ResourceDir%\Themes\NekohaShizuku\NekohaShizuku.msstyles
ColorStyle=NormalColor
Size=NormalSize
AutoColorization=0
ColorizationColor=0XCC7CC7F8
Transparency=1
SystemMode=Light
AppMode=Light

[MasterThemeSelector]
MTSM=RJSPBS
"""
    win11_theme = r"""; Nekoha Shizuku (猫羽雫) Theme for Windows 11
[Theme]
DisplayName=Nekoha Shizuku (猫羽雫 · Win11)

[Control Panel\Desktop]
Wallpaper=%ResourceDir%\Themes\NekohaShizuku\NekohaShizuku_Wallpaper.jpg
TileWallpaper=0
WallpaperStyle=10

[VisualStyles]
Path=%ResourceDir%\Themes\NekohaShizuku\NekohaShizuku.msstyles
ColorStyle=NormalColor
Size=NormalSize
AutoColorization=0
ColorizationColor=0XCC7CC7F8
Transparency=1
SystemMode=Light
AppMode=Light

[MasterThemeSelector]
MTSM=RJSPBS
"""
    (out_dir / "NekohaShizuku_Win10.theme").write_text(win10_theme, encoding="utf-8")
    (out_dir / "NekohaShizuku_Win11.theme").write_text(win11_theme, encoding="utf-8")


def main():
    assert MCP_BIN.exists(), f"Build studio-mcp first: {MCP_BIN}"
    assert BASE_THEME.exists(), f"Missing base theme: {BASE_THEME}"
    OUT_DIR.mkdir(parents=True, exist_ok=True)
    out_msstyles = OUT_DIR / "NekohaShizuku.msstyles"
    shutil.copy2(BASE_THEME, out_msstyles)

    tmpdir = Path(tempfile.mkdtemp(prefix="nekoha_build_"))
    mcp = McpClient(MCP_BIN)
    try:
        crops = prepare_nekoha_crops()
        print("1) Loaded genuine Nekoha Shizuku artwork crops & cutouts.")

        # 2) Harmonize all 604 IMAGE resources in a single atomic batch tint!
        all_imgs = mcp.call("list_images", {"path": str(out_msstyles), "kind": "IMAGE"})["images"]
        all_ids = [m["id"] for m in all_imgs]
        print(f"2) Batch-tinting {len(all_ids)} IMAGE resources to Nekoha Shizuku ice-blue...")
        mcp.call("batch_tint_images", {
            "path": str(out_msstyles),
            "ids": all_ids,
            "kind": "IMAGE",
            "tintColor": "#7cc7f8",
            "strength": 0.42,
        })

        # Also harmonize STREAM #972 & #973
        mcp.call("batch_tint_images", {
            "path": str(out_msstyles),
            "ids": [972, 973],
            "kind": "STREAM",
            "tintColor": "#7cc7f8",
            "strength": 0.40,
        })

        # 3) Export STREAM #971 (DWMWindow atlas), sculpt Win10 fake rounded corners
        #    & Nekoha Shizuku caption buttons, and write back!
        atlas_raw = tmpdir / "stream_971_raw.png"
        mcp.call("export_image", {"path": str(out_msstyles), "id": 971, "kind": "STREAM", "outputPath": str(atlas_raw)})
        atlas_new = build_dwm_atlas(atlas_raw, crops)
        atlas_out = tmpdir / "stream_971_nekoha.png"
        atlas_new.save(atlas_out)
        mcp.call("replace_image", {"path": str(out_msstyles), "id": 971, "kind": "STREAM", "inputPngPath": str(atlas_out)})
        print("3) Sculpted DWMWindow atlas STREAM #971 with Win10 fake rounded corners & sakura close buttons.")

        # 4) Build & replace bespoke Nekoha Shizuku hero images (with real cutouts & crops!)
        heroes = build_hero_images(tmpdir, crops)
        for img_id, png_path in sorted(heroes.items()):
            mcp.call("replace_image", {"path": str(out_msstyles), "id": img_id, "kind": "IMAGE", "inputPngPath": str(png_path)})
        print(f"4) Replaced {len(heroes)} bespoke Nekoha Shizuku hero IMAGE resources.")

        # 4b) Fix Tab SIZINGMARGINS so custom 64px pill tabs render with crisp corners
        tab_margin_edits = [
            {"class": "Tab", "part": part_id, "state": 0, "nameId": 3601, "type": "margins", "value": [2, 2, 4, 4]}
            for part_id in range(1, 9)
        ]
        mcp.call("edit_properties", {"path": str(out_msstyles), "edits": tab_margin_edits})

        # 5) Recolor VARIANT/NORMAL color properties across key classes for cohesive readability
        #    - Keep text deep slate navy (#233044)
        #    - Tint fills/borders/highlights toward ice-blue (#7cc7f8)
        for cls_filter, color, strength in [
            ("Button", "#4a9ce2", 0.35),
            ("Tab", "#5aa8e8", 0.35),
            ("Menu", "#6cb8f4", 0.35),
            ("Progress", "#7cc7f8", 0.55),
            ("TrackBar", "#6cb8f4", 0.45),
            ("ScrollBar", "#6cb8f4", 0.45),
            ("Toolbar", "#6cb8f4", 0.35),
            ("Header", "#6cb8f4", 0.35),
            ("ListView", "#7cc7f8", 0.35),
            ("TreeView", "#7cc7f8", 0.35),
            ("DWMWindow", "#7cc7f8", 0.50),
            ("Window", "#5aa8e8", 0.40),
        ]:
            mcp.call("batch_recolor_theme", {
                "path": str(out_msstyles),
                "classFilter": cls_filter,
                "targetColor": color,
                "strength": strength,
            })
        # Ensure primary text properties stay crisp deep navy (#233044)
        for cls_filter in ["Button", "Tab", "Menu", "Window", "Edit", "Combobox", "ListView", "TreeView"]:
            mcp.call("batch_recolor_theme", {
                "path": str(out_msstyles),
                "classFilter": cls_filter,
                "targetColor": "#233044",
                "strength": 0.65,
                "nameId": 3803,  # TMT_TEXTCOLOR
            })
        print("5) Harmonized VARIANT/NORMAL color palette.")

        # Remove .bak created during build inside output folder
        bak = out_msstyles.with_suffix(".msstyles.bak")
        if bak.exists():
            bak.unlink()

        # 6) Write Win10 & Win11 .theme files + Wallpaper
        write_theme_files(OUT_DIR)
        print("6) Wrote NekohaShizuku_Win10.theme, NekohaShizuku_Win11.theme, and Wallpaper.")

        # 7) Render verification previews (Win10 fake rounded corners + Win11 + Controls)!
        previews_dir = OUT_DIR / "previews"
        previews_dir.mkdir(exist_ok=True)
        for name, scene, frame, preset in [
            ("win10_controls_fake_rounded.png", "controls", "modern", "win10"),
            ("win11_controls_rounded.png", "controls", "modern", "win11"),
            ("win10_window_fake_rounded.png", "window", "modern", "win10"),
            ("basic_window.png", "window", "basic", "auto"),
        ]:
            mcp.call("render_preview", {
                "path": str(out_msstyles),
                "outputPath": str(previews_dir / name),
                "scene": scene,
                "frame": frame,
                "preset": preset,
            })
        print(f"7) Rendered all 4 verification previews in {previews_dir}!")

        info = mcp.call("inspect_theme", {"path": str(out_msstyles)})
        print("=== FINAL THEME VERIFICATION ===")
        print(json.dumps(info, ensure_ascii=False, indent=2))
    finally:
        mcp.close()
        shutil.rmtree(tmpdir, ignore_errors=True)


if __name__ == "__main__":
    main()
