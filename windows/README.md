# LeapCam Studio (Windows)

Windows 客户端与 macOS 共用 `../common/SportCameraReceiver` 中的 Tauri 2 共享工程。完整说明请查看仓库根目录 [README.md](../README.md)。

## 当前状态

- 共用完整的目录合辑管理、局域网扫码配对、Bonjour/mDNS 发现、`/api/v2` 并发下载、断点续传与系统凭据管理器（Windows Credential Manager）逻辑。
- 支持通过 Tauri 构建 Windows x64 安装包（NSIS）。
- Windows 原生实机打包与真机联调仍待独立环境验证，欢迎提交实测反馈或 PR。
