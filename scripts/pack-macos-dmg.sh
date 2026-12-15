#!/usr/bin/env bash
set -euo pipefail

# 将 Tauri 构建出的 .app、Applications 快捷方式与首次打开说明 .txt
# 一同封装进 macOS .dmg 安装包（兼容本地与 GitHub Actions macos-latest）。
#
# 用法：
#   bash scripts/pack-macos-dmg.sh <rust_target> <arch_label> [app_path] [output_dmg]
# 示例：
#   bash scripts/pack-macos-dmg.sh aarch64-apple-darwin aarch64

SCRIPT_DIR="$(cd "$(dirname "$0")" && pwd)"
REPO_ROOT="$(cd "$SCRIPT_DIR/.." && pwd)"
TAURI_DIR="$REPO_ROOT/common/SportCameraReceiver/src-tauri"
CONF_PATH="$TAURI_DIR/tauri.conf.json"
GUIDE_SRC="$TAURI_DIR/macOS首次打不开看这里.txt"

RUST_TARGET="${1:-}"
ARCH_LABEL="${2:-}"

if [[ -z "$RUST_TARGET" || -z "$ARCH_LABEL" ]]; then
  echo "用法: $0 <rust_target> <arch_label> [app_path] [output_dmg]" >&2
  exit 1
fi

if [[ ! -f "$GUIDE_SRC" ]]; then
  echo "错误: 找不到说明文件: $GUIDE_SRC" >&2
  exit 1
fi

# 从 tauri.conf.json 读取 productName 与 version（使用 macOS 自带 python3 处理 UTF-8）
read -r PRODUCT_NAME APP_VERSION < <(
  python3 - "$CONF_PATH" <<'PY'
import json, sys
with open(sys.argv[1], 'r', encoding='utf-8') as f:
    cfg = json.load(f)
print(cfg['productName'], cfg['version'])
PY
)

APP_PATH="${3:-$TAURI_DIR/target/$RUST_TARGET/release/bundle/macos/${PRODUCT_NAME}.app}"
DMG_DIR="$TAURI_DIR/target/$RUST_TARGET/release/bundle/dmg"
OUTPUT_DMG="${4:-$DMG_DIR/LeapCam-Studio_${APP_VERSION}_${ARCH_LABEL}.dmg}"

if [[ ! -d "$APP_PATH" ]]; then
  echo "错误: 找不到已构建的应用包: $APP_PATH" >&2
  exit 1
fi

mkdir -p "$(dirname "$OUTPUT_DMG")"

STAGE_DIR="$(mktemp -d "${TMPDIR:-/tmp}/leapcam-dmg-stage.XXXXXX")"
trap 'rm -rf "$STAGE_DIR"' EXIT

# 保留符号链接、权限和 ad-hoc 签名
ditto "$APP_PATH" "$STAGE_DIR/${PRODUCT_NAME}.app"
ln -s /Applications "$STAGE_DIR/Applications"
cp "$GUIDE_SRC" "$STAGE_DIR/macOS首次打不开看这里.txt"

rm -f "$OUTPUT_DMG"
hdiutil create \
  -volname "$PRODUCT_NAME" \
  -srcfolder "$STAGE_DIR" \
  -ov \
  -format UDZO \
  "$OUTPUT_DMG"

echo "DMG 已生成: $OUTPUT_DMG"
