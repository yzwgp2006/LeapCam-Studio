# LeapCam Studio（共享桌面端工程）

用于 macOS 和 Windows 的 **LeapCam Studio** 桌面端共享工程（Tauri 2 + Rust + React 19）。完整项目介绍请查看仓库根目录 [README.md](../../README.md)。

## 核心能力

- **本地磁盘目录优先**：合辑即真实文件夹，支持新建或就地导入已有合辑、多级子目录管理、根目录独立隔离与单选/批量跨目录移动。
- **原片预览与精彩标记**：支持列表/网格切换、原片流式播放、手机拍摄精彩标记时间点精准跳转与一键在 Finder 中定位。
- **局域网无线接收（`/api/v2`）**：
  - 打开即展示局域网一次性配对二维码，支持 iPhone 扫码自动信任并回传连接；
  - 通过 `_sportcamera._tcp` Bonjour/mDNS 自动发现并静默重连已信任手机；
  - 支持最多双并发流式下载、`.part` + `ETag` + `HTTP Range 206` 断点续传、同版本素材自动复用、冲突拦截以及入库回执回传。
- **纯原生零臃肿依赖**：不内置 FFmpeg 或 AI 工具链，所有凭据保存于系统钥匙串/凭据管理器。

## 本地开发与构建

需要 Node.js 18+、pnpm 与 Rust 工具链：

```bash
pnpm install
pnpm tauri dev
```

构建与单元测试：

```bash
pnpm build
cargo test --manifest-path src-tauri/Cargo.toml --lib
PATH="$HOME/.cargo/bin:$PATH" pnpm tauri build --bundles dmg
```
