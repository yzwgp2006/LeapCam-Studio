# SportCamera Receiver

用于 macOS 和 Windows 的 SportCamera 无线接收端。

## 功能

- 通过 `_sportcamera._tcp` Bonjour 服务自动发现同一 Wi-Fi 中的手机。
- 首次连接等待手机确认，之后记住该电脑。
- 读取完整 App 媒体库、缩略图和录像参数。
- 最多并行下载两个原视频。
- 使用 `.part`、ETag 和 HTTP Range 在网络中断后续传。
- 双端同步使用 `/api/v2`；手机创建目标电脑发送清单，电脑确认时绑定合辑。
- 同一合辑的同来源同版本素材可复用；不同素材同名停止并提示冲突，最终文件独占放置，不覆盖。
- 任务与回执先保存到 `receive-jobs.json`；完成文件、来源和标记入库后才回传手机。切换合辑不改变接收归属。
- 接收记录使用手机提供的真实媒体信息，不依赖 AI 或 FFmpeg；没有精确画幅的数据保留质量标签，不推测横竖方向。
- 在 Mac 端通过内置 OpenCode 与 FFmpeg 对本地视频抽帧、对话和生成剪辑时间线。
- API Key 只保存到 macOS Keychain；本地代理和 OpenCode Server 只监听 `127.0.0.1`。
- 时间线在 Rust 后端校验后，逐段导出为独立 MP4，不上传完整 MOV。

## 本地高光与独立导出

在合辑中引用或接收素材后，进入“高光”：

1. 手机标记按前 10 秒、后 5 秒生成候选；同原片重叠或相隔不超过 2 秒的窗口合并，保留全部标记依据。
2. 预览原视频，调整入点／出点，保留或排除候选；无标记素材可手工建立片段。
3. 将保留的片段加入“导出清单”，跨素材调整标题、范围和顺序。移除清单项不删除候选或原片。
4. 导出多个独立 MP4。任务固定创建时的合辑“导出”目录与来源范围，逐项记录结果；失败项可单独重试，成功项可定位文件。

此流程不需要 API Key、不调用 AI；导出使用现有打包的 FFmpeg／FFprobe。候选、清单和任务保存到合辑内 `.leapcam/highlights.json`；重复生成保留人工决定，源文件离线或版本变化时阻止套用旧范围。重新启动后未完成项显示中断，等待手动重试；已有同名结果不覆盖，失败临时文件保留供核对。

视频预览使用 Tauri 内置 asset 协议，仅开放已确认可用的来源文件。启用 `protocol-asset` 新增传递依赖 `http-range 0.1.6`，未升级已有依赖。P4 已完成本地构建、定向单测和独立 Mac 隔离验收：横屏无音轨 Demo 的实际预览、标记／手工片段、跨素材独立导出及重启恢复通过。有声音轨、竖屏、实际失败重试与 Windows 未测；P3 真机接收尚待验收，整体里程碑 A 尚未完成。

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

手机须保持 App 在前台，可返回媒体库查看队列。锁屏、后台或 Wi-Fi 变化时停止服务并保留清单；恢复后从原电脑继续。
取消清单或停止接收均保留已完成文件与续传临时文件，不撤销可信电脑权限。Windows 共享新协议，需同步升级；原生运行尚待单独验证。
