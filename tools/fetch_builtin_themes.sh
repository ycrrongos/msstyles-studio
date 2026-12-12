#!/usr/bin/env bash
set -euo pipefail

# Downloads stock Windows 10 and Windows 11 aero.msstyles into fixtures/
# so `studio serve` auto-loads the Win10 default theme and lists both in the sample picker.

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
FIX="$ROOT/fixtures"
mkdir -p "$FIX"

echo "-> 下载 Windows 10 默认主题 (aero-win10.msstyles)..."
curl -fL --retry 3 \
  "https://gist.github.com/rikka0w0/971e247871154427d5e62c7b3a7ac1d4/raw/colored.msstyles" \
  -o "$FIX/aero-win10.msstyles"

if [ ! -f "$FIX/aero-win11.msstyles" ]; then
  echo "-> 检查 Windows 11 默认主题 (aero-win11.msstyles)..."
  if [ -f "$ROOT/vanilla_base/aero11-24H2.7z" ] && command -v 7z >/dev/null 2>&1; then
    TMPDIR="$(mktemp -d)"
    7z x -y "$ROOT/vanilla_base/aero11-24H2.7z" -o"$TMPDIR" >/dev/null
    FOUND="$(find "$TMPDIR" -iname '*.msstyles' | head -n 1 || true)"
    if [ -n "$FOUND" ]; then
      cp "$FOUND" "$FIX/aero-win11.msstyles"
      echo "   已从 vanilla_base 提取 aero-win11.msstyles"
    fi
    rm -rf "$TMPDIR"
  else
    echo "   提示：若需内置 Win11 默认主题，可将 Windows 11 的 C:\\Windows\\Resources\\Themes\\aero\\aero.msstyles 复制为 fixtures/aero-win11.msstyles"
  fi
fi

ls -lh "$FIX"/*.msstyles 2>/dev/null || true
