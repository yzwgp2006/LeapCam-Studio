# SportCamera Receiver

用于 macOS 和 Windows 的 SportCamera 无线接收端。

## 功能

- 通过 `_sportcamera._tcp` Bonjour 服务自动发现同一 Wi-Fi 中的手机。
- 首次连接等待手机确认，之后记住该电脑。
- 读取完整 App 媒体库、缩略图和录像参数。
- 最多并行下载两个原视频。
- 使用 `.part`、ETag 和 HTTP Range 在网络中断后续传。
- 下载完成前不覆盖目标文件，完整接收后原子改名。
- 在 Mac 端通过内置 OpenCode 与 FFmpeg 对本地视频抽帧、对话和生成剪辑时间线。
- API Key 只保存到 macOS Keychain；本地代理和 OpenCode Server 只监听 `127.0.0.1`。
- 时间线在 Rust 后端校验后，逐段导出为独立 MP4，不上传完整 MOV。

## AI 剪辑

首版 AI 工作台支持 Apple Silicon Mac。上游服务必须兼容 OpenAI
`/v1/chat/completions`，所选模型需要支持图片输入和工具调用。

1. 在“AI 剪辑”中填写上游 URL、模型名和 API Key。
2. 选择已经下载到 Mac 的 MOV、MP4 或 M4V，执行本地抽帧。
3. 围绕关键帧继续对话，再生成并调整结构化时间线。
4. 选择输出目录，将每个时间段导出为独立 MP4。

OpenCode 使用 App 私有配置和数据目录，不读取或覆盖用户的全局 OpenCode
配置。FFmpeg 8.1 及其动态依赖许可证位于 App 的 `Resources/tools/licenses/`。

## 开发

需要 Node.js、pnpm、Rust、Tauri 2 系统依赖，以及 Homebrew 安装的 arm64
OpenCode、FFmpeg 和 FFprobe。

```bash
pnpm install
./scripts/bundle-macos-ai-tools.sh
pnpm build
PATH="$HOME/.cargo/bin:$PATH" pnpm tauri build --bundles dmg
```

工具打包脚本会递归复制 FFmpeg 非系统 dylib、改写加载路径、复制许可证并进行
ad-hoc 签名。公开分发前还必须按 `third-party-licenses/FFMPEG-SOURCE.md`
提供对应源码并完成许可证复核。

手机必须停留在 SportCamera 的“电脑接收端”页面。手机锁屏、进入后台或 Wi-Fi 变化时服务会停止。
