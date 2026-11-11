# SportCamera Windows

Windows 使用 `../common/SportCameraReceiver` 中的 Tauri 共享工程。

## 当前能力

- 手机发现、可信配对和完整媒体库读取。
- 目标目录选择、并行下载和断点续传。
- Windows x64 NSIS 安装包构建。

## 当前边界

- 不打包 Apple Silicon OpenCode、FFmpeg 和 FFprobe。
- 不提供 AI 剪辑工作台。
- Windows 原生安装、启动和端到端传输仍需在 Windows 环境验收。

不复制 Mac 工程源码，平台差异通过 Tauri 配置和资源边界维护。
