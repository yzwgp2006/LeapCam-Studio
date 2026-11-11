# LeapCam Studio · 跃影相机电脑端

仓库：<https://github.com/yzwgp2006/LeapCam-Studio>

## 目录

- `common/SportCameraReceiver/`：Mac 与 Windows 共用的 Tauri 工程。
- `mac/`：Mac 平台说明及 `Design/MacStudioPrototype/` 交互 Demo。
- `windows/`：Windows 平台说明。

## 开发入口

```bash
cd common/SportCameraReceiver
pnpm install
pnpm build
```

原生开发、Apple Silicon AI 工具准备和 DMG 打包见 [共享工程 README](common/SportCameraReceiver/README.md)。
`src-tauri/resources/macos-arm64/` 由现有 `scripts/bundle-macos-ai-tools.sh` 生成，工具二进制及动态库不纳入版本管理；构建 Mac 安装包前须按共享工程说明生成这些资源。
依赖、构建产物和 Tauri 生成文件同样由 `.gitignore` 排除。

## 双端 Demo

手机端仓库：[LeapCam](https://github.com/yzwgp2006/LeapCam)。
将两个仓库分别放在同一父目录下的 `LeapCam/` 和 `LeapCam-Studio/`，在该父目录运行：

```bash
python3 -m http.server 8931 --bind 127.0.0.1
```

- 电脑端：<http://127.0.0.1:8931/LeapCam-Studio/mac/Design/MacStudioPrototype/index.html>
- 手机端：<http://127.0.0.1:8931/LeapCam/ios/Design/iPhonePrototype/index.html>

双端通过同源浏览器存储模拟发送队列，合辑目录管理和传输均为演示。
