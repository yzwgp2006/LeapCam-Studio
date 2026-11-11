#!/bin/bash

set -euo pipefail

# 将 Apple Silicon OpenCode、FFmpeg 及其非系统动态库复制到 Tauri 资源目录。
ROOT_DIR="$(cd "$(dirname "$0")/.." && pwd)"
RESOURCE_DIR="$ROOT_DIR/src-tauri/resources/macos-arm64"
OPENCODE_SOURCE="${OPENCODE_SOURCE:-$(command -v opencode || true)}"
FFMPEG_SOURCE="${FFMPEG_SOURCE:-$(command -v ffmpeg || true)}"
FFPROBE_SOURCE="${FFPROBE_SOURCE:-$(command -v ffprobe || true)}"

if [[ -z "$OPENCODE_SOURCE" || ! -f "$OPENCODE_SOURCE" ]]; then
  echo "未找到 OpenCode，请通过 OPENCODE_SOURCE 指定 arm64 二进制。" >&2
  exit 1
fi
if [[ -z "$FFMPEG_SOURCE" || ! -f "$FFMPEG_SOURCE" ]]; then
  echo "未找到 FFmpeg，请通过 FFMPEG_SOURCE 指定 arm64 二进制。" >&2
  exit 1
fi
if [[ -z "$FFPROBE_SOURCE" || ! -f "$FFPROBE_SOURCE" ]]; then
  echo "未找到 FFprobe，请通过 FFPROBE_SOURCE 指定 arm64 二进制。" >&2
  exit 1
fi

for source_file in "$OPENCODE_SOURCE" "$FFMPEG_SOURCE" "$FFPROBE_SOURCE"; do
  if ! file "$source_file" | grep -q "arm64"; then
    echo "只允许打包 arm64 工具：$source_file" >&2
    exit 1
  fi
done

rm -rf "$RESOURCE_DIR"
mkdir -p \
  "$RESOURCE_DIR/opencode" \
  "$RESOURCE_DIR/ffmpeg/bin" \
  "$RESOURCE_DIR/ffmpeg/lib" \
  "$RESOURCE_DIR/licenses/ffmpeg-dependencies"

cp -L "$OPENCODE_SOURCE" "$RESOURCE_DIR/opencode/opencode"
cp -L "$FFMPEG_SOURCE" "$RESOURCE_DIR/ffmpeg/bin/ffmpeg"
cp -L "$FFPROBE_SOURCE" "$RESOURCE_DIR/ffmpeg/bin/ffprobe"
chmod 755 \
  "$RESOURCE_DIR/opencode/opencode" \
  "$RESOURCE_DIR/ffmpeg/bin/ffmpeg" \
  "$RESOURCE_DIR/ffmpeg/bin/ffprobe"

# 复制一个 Homebrew keg 根目录中的许可证，避免遗漏 FFmpeg 动态依赖声明。
copy_keg_licenses() {
  local dependency="$1"
  local relative formula version keg destination license
  case "$dependency" in
    /opt/homebrew/Cellar/*)
      relative="${dependency#/opt/homebrew/Cellar/}"
      formula="${relative%%/*}"
      relative="${relative#*/}"
      version="${relative%%/*}"
      keg="/opt/homebrew/Cellar/$formula/$version"
      ;;
    /opt/homebrew/opt/*)
      relative="${dependency#/opt/homebrew/opt/}"
      formula="${relative%%/*}"
      keg="/opt/homebrew/opt/$formula"
      ;;
    *)
      return
      ;;
  esac
  destination="$RESOURCE_DIR/licenses/ffmpeg-dependencies/$formula"
  mkdir -p "$destination"
  for license in "$keg"/LICENSE* "$keg"/COPYING* "$keg"/COPYRIGHT*; do
    if [[ -f "$license" ]]; then
      cp -L "$license" "$destination/$(basename "$license")"
    fi
  done
}

# 递归复制非系统 dylib，并把加载路径改为资源目录内的相对路径。
bundle_dependencies() {
  local source_file="$1"
  local destination_file="$2"
  local loader_prefix="$3"
  local dependency dependency_name dependency_destination

  while IFS= read -r dependency; do
    case "$dependency" in
      /System/*|/usr/lib/*|@loader_path/*)
        continue
        ;;
      @rpath/*|@executable_path/*)
        echo "发现无法自动解析的动态库路径：$dependency（$source_file）" >&2
        exit 1
        ;;
    esac
    if [[ ! -f "$dependency" ]]; then
      echo "动态库不存在：$dependency（$source_file）" >&2
      exit 1
    fi
    dependency_name="$(basename "$dependency")"
    dependency_destination="$RESOURCE_DIR/ffmpeg/lib/$dependency_name"
    if [[ ! -f "$dependency_destination" ]]; then
      cp -L "$dependency" "$dependency_destination"
      chmod 755 "$dependency_destination"
      copy_keg_licenses "$dependency"
      bundle_dependencies "$dependency" "$dependency_destination" "@loader_path"
      install_name_tool -id "@loader_path/$dependency_name" "$dependency_destination"
    fi
    install_name_tool -change "$dependency" "$loader_prefix/$dependency_name" "$destination_file"
  done < <(otool -L "$source_file" | tail -n +2 | while IFS= read -r line; do
    printf '%s\n' "${line%% (*}" | xargs
  done)
}

bundle_dependencies \
  "$FFMPEG_SOURCE" \
  "$RESOURCE_DIR/ffmpeg/bin/ffmpeg" \
  "@loader_path/../lib"
bundle_dependencies \
  "$FFPROBE_SOURCE" \
  "$RESOURCE_DIR/ffmpeg/bin/ffprobe" \
  "@loader_path/../lib"

FFMPEG_PREFIX="${FFMPEG_PREFIX:-$(brew --prefix ffmpeg)}"
cp "$ROOT_DIR/third-party-licenses/OPENCODE-LICENSE.txt" "$RESOURCE_DIR/licenses/"
cp "$ROOT_DIR/third-party-licenses/FFMPEG-SOURCE.md" "$RESOURCE_DIR/licenses/"
for license in "$FFMPEG_PREFIX"/LICENSE* "$FFMPEG_PREFIX"/COPYING*; do
  if [[ -f "$license" ]]; then
    cp -L "$license" "$RESOURCE_DIR/licenses/$(basename "$license")"
  fi
done

# 修改后的 Mach-O 必须重新签名；最终 App 签名仍由 Tauri 完成。
for library in "$RESOURCE_DIR"/ffmpeg/lib/*.dylib; do
  codesign --force --sign - "$library"
done
codesign --force --sign - "$RESOURCE_DIR/ffmpeg/bin/ffmpeg"
codesign --force --sign - "$RESOURCE_DIR/ffmpeg/bin/ffprobe"
codesign --force --sign - "$RESOURCE_DIR/opencode/opencode"

# 确保最终文件不再引用 Homebrew 或其它机器绝对路径。
for bundled_file in \
  "$RESOURCE_DIR/ffmpeg/bin/ffmpeg" \
  "$RESOURCE_DIR/ffmpeg/bin/ffprobe" \
  "$RESOURCE_DIR"/ffmpeg/lib/*.dylib; do
  if otool -L "$bundled_file" | tail -n +2 | grep -Evq \
    '^[[:space:]]+(/System/|/usr/lib/|@loader_path/)'; then
    echo "仍存在不可分发的动态库引用：$bundled_file" >&2
    otool -L "$bundled_file" >&2
    exit 1
  fi
done

echo "AI 工具已写入：$RESOURCE_DIR"
du -sh "$RESOURCE_DIR"
