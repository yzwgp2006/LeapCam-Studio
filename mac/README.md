# SportCamera Mac

Mac 使用 `../common/SportCameraReceiver` 中的 Tauri 共享工程。

## Mac 专属能力

- Bonjour 手机发现、可信配对和断点续传。
- Apple Silicon 本地 OpenCode、FFmpeg 和 FFprobe。
- macOS Keychain 保存 AI API Key。
- 本地关键帧分析、AI 对话、时间线和独立 MP4 导出。

## 设计原型

Mac V4 交互原型位于 `Design/MacStudioPrototype/`。需要验证 iPhone 队列联动时，应按仓库根 `README.md` 的方式，从 `LeapCam` 与 `LeapCam-Studio` 的共同父目录启动同源静态服务。

## 构建

在 `../common/SportCameraReceiver` 中执行：

```bash
./scripts/bundle-macos-ai-tools.sh
pnpm build
PATH="$HOME/.cargo/bin:$PATH" pnpm tauri build --bundles dmg
```
