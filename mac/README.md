# LeapCam Studio (macOS)

macOS 客户端直接使用 `../common/SportCameraReceiver` 中的 Tauri 2 共享工程。完整说明请查看仓库根目录 [README.md](../README.md)。

## macOS 能力说明

- 本地多级文件夹合辑管理、合辑就地导入、移入本地视频与一键在 Finder 中显示。
- 原生 `qlmanage` 视频缩略图缓存、内置 Tauri Asset 原片播放与精彩标记跳转。
- 局域网扫码直连、Bonjour 自动重连、并发流式接收、断点续传与已传回执。
- 系统钥匙串（macOS Keychain）安全保存手机访问令牌，自动读取系统计算机名作为默认显示名称。

## 本地构建

在 `../common/SportCameraReceiver` 中执行：

```bash
pnpm install
pnpm build
PATH="$HOME/.cargo/bin:$PATH" pnpm tauri build --bundles dmg
```
