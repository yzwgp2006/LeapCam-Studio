<div align="center">

<img src="common/SportCameraReceiver/src-tauri/icons/128x128@2x.png" width="96" height="96" alt="LeapCam Studio App Icon" />

# LeapCam Studio · 跃影素材站

**轻量级本地视频目录管理与手机无线无损接收站（macOS / Windows）**

*A lightweight, local-first video folder manager and lossless wireless receiver companion for LeapCam, built with Tauri 2, Rust, and React.*

<p>
  <a href="https://github.com/yzwgp2006/LeapCam-Studio/releases"><img src="https://img.shields.io/github/v/release/yzwgp2006/LeapCam-Studio?style=flat-square&color=4ee0c6&labelColor=0e171f&label=Release" alt="Latest Release" /></a>
  <img src="https://img.shields.io/badge/Platform-macOS%20%7C%20Windows-0e171f?style=flat-square&logo=apple&logoColor=4ee0c6" alt="macOS and Windows" />
  <img src="https://img.shields.io/badge/Built%20With-Tauri%202%20%7C%20Rust%20%7C%20React%2019-0e171f?style=flat-square&logo=tauri&logoColor=4ee0c6" alt="Tauri 2" />
  <img src="https://img.shields.io/badge/Storage-100%25%20Local%20Folders-0e171f?style=flat-square&color=15222d" alt="Local First" />
  <a href="https://github.com/yzwgp2006/LeapCam"><img src="https://img.shields.io/badge/Companion-LeapCam%20(iOS)-4ee0c6?style=flat-square&labelColor=0e171f" alt="LeapCam iOS" /></a>
  <a href="./LICENSE"><img src="https://img.shields.io/badge/License-Apache%202.0-4ee0c6?style=flat-square&labelColor=0e171f" alt="Apache-2.0 License" /></a>
</p>

<p>
  <a href="https://github.com/yzwgp2006/LeapCam-Studio/releases">
    <img src="https://img.shields.io/badge/%E2%AC%87%EF%B8%8F%20%E4%B8%8B%E8%BD%BD%E6%9C%80%E6%96%B0%E7%89%88%20macOS%20%2F%20Windows%20%E5%AE%89%E8%A3%85%E5%8C%85-GitHub%20Releases-4ee0c6?style=for-the-badge&labelColor=0e171f" alt="前往 GitHub Releases 下载最新版桌面安装包" />
  </a>
</p>

[📦 下载安装包](#-下载安装包) •
[界面预览](#-界面预览) •
[核心特性](#-核心特性) •
[双端协作](#-双端协作流程) •
[快速开始](#-快速开始) •
[项目结构](#-项目结构) •
[技术栈](#-技术栈与架构) •
[开源许可](#-开源许可)

</div>

---

## 为什么做 LeapCam Studio？

拍完一场运动赛事或外拍活动后，整理素材往往比拍摄更耗时：手机导片慢、断点要重来、各机位文件散落一地，而传统媒体管理软件又喜欢建封闭数据库，一旦卸载文件全乱。

**LeapCam Studio（跃影素材站）** 坚持「**轻量、极简、真实磁盘目录优先**」：

- **所见即磁盘**：每个合辑就是你磁盘上的真实文件夹，支持多级子目录自动扫描，不建黑盒库、不绑架你的原片，随时一键在 Finder 中定位拖入剪辑软件；
- **扫码即连、无损直传**：打开即亮局域网配对二维码，配套 **[LeapCam (iOS)](https://github.com/yzwgp2006/LeapCam)** 一扫即信任并自动存入指定子目录；
- **零臃肿外部依赖**：纯 Tauri + Rust 原生内核，不内置庞大的 FFmpeg 或 AI 工具包，启动秒开、安装包极小、100% 本地离线。

---

## 📦 下载安装包

> [!TIP]
> **免编译直接下载桌面客户端**：前往 👉 **[GitHub Releases 页面下载最新版本](https://github.com/yzwgp2006/LeapCam-Studio/releases)**

- **macOS (Apple Silicon / M 系列芯片)**：下载 `_aarch64.dmg` 打开后将「跃影素材站」拖入「应用程序」（约 6.7 MB）。
- **macOS (Intel 芯片)**：下载 `_x64.dmg` 打开后将「跃影素材站」拖入「应用程序」。
  - 本开源版本采用 ad-hoc 签名（未经过 Apple 公证），首次打开若提示无法验证开发者，请先点弹窗左边的「完成」（切勿点「移到废纸篓」），再到「系统设置 → 隐私与安全性」往下滑点击「仍要打开」。**`.dmg` 安装包根目录已内置 `macOS首次打不开看这里.txt`，照着操作即可。**
- **Windows (x64 / Intel & AMD)**：下载 `_x64-setup.exe` 安装包运行安装。
- **Windows (ARM64 / 高通骁龙)**：下载 `_arm64-setup.exe` 安装包运行安装。

---

## 📸 界面预览

<p align="center">
  <img src="docs/images/library-workspace.png" alt="合辑多级目录管理与原片预览" width="100%" /><br />
  <sub><b>合辑多级目录管理 · 原片流式预览 · 手机精彩标记精准跳转 · 一键在 Finder 中显示</b></sub>
</p>

<p align="center">
  <img src="docs/images/phone-receive.png" alt="手机扫码无线接收与断点续传" width="100%" /><br />
  <sub><b>手机扫码直连 · 指定子目录存入 · 并发断点续传 · 同版本免重复下载</b></sub>
</p>

---

## ✨ 核心特性

### 📁 真实磁盘多级目录管理
- **合辑与目录树隔离**：支持在默认工作空间新建空白合辑，或**原地导入已有文件夹**（保留你原有的目录结构，不复制不改结构）；支持安全移除合辑（默认仅移出列表保留磁盘文件，删除磁盘需显式勾选确认）。
- **直观的分目录整理**：每个合辑独立维护真实多级子目录（如 `素材/机位1`、`素材/机位2`、`成片/`）；「根目录」与各子目录严格隔离展示直属视频。
- **高效移动与归档**：
  - 支持单行移动、多选批量移动、以及直接**拖拽视频到左侧目录树**归档；
  - 支持「移入本地视频」，将电脑其他位置的素材真实移动到当前子目录（同盘原子重命名、跨盘复制校验后再删原文件、重名自动避让不覆盖）。
- **按来源快速筛选**：一键筛选「全部 / 手机接收 / 本地放入 / 含精彩标记」，支持 `⌘K` 全局快速搜索文件名，以及列表 / 网格双视图切换。

### 🎬 原片轻量预览与手机标记跳转
- **原生轻量播放**：安全开放当前合辑内原片本地预览，无需转码；macOS 下利用系统原生 `qlmanage` 后台按需生成并缓存视频缩略图。
- **手机精彩标记精准跳转**：无线接收自 LeapCam 的视频会完整保留拍摄时打下的精彩时间戳（持久化于 `.leapcam/phone-metadata.json`），在右侧检视栏点击标记标签即可一键精准定位回放。
- **无缝衔接剪辑软件**：右侧一键在 Finder 中显示原片，直接拖入 Final Cut Pro、Premiere、剪映或 DaVinci Resolve。

### 📡 扫码无线接收与全局自动接单
- **反向扫码直连（零配置）**：内嵌 `axum` 局域网一次性配对服务与零依赖纯 TypeScript 二维码生成器；手机扫码后自动完成双向信任、持久化密钥（macOS Keychain / Windows Credential Manager）并自动刷新下一枚配对码。
- **全局后台自动接单 & 无感重连**：无论桌面停留在「合辑素材」还是「手机接收」页，已信任手机发起上传后 2 秒内自动捕获并存入当前合辑指定子目录；支持 Bonjour（`_sportcamera._tcp`）自动发现并重连重启换端口后的已信任手机。
- **电脑端主动拉片**：直接浏览手机完整媒体库，按「未入库」一键筛选拉取，拉取完成后自动向手机发送回执，手机端实时同步 `✓ 已传` 状态。
- **工业级传输可靠性**：
  - 支持并发下载、HTTP `Range 206` + `.part` 断点续传与 `If-Match / ETag` 版本强校验；
  - 同合辑同版本自动复用（0 字节重下、秒完成）；
  - 同名不同源冲突严格拦截保护，绝不覆盖已有原片。

---

## 🔗 双端协作流程

```mermaid
flowchart LR
    iPhone["📱 LeapCam (iPhone)\n拍摄原片 · 精彩标记 · 私有媒体库"]
    Handshake["📷 局域网一次性二维码握手\naxum POST /api/v2/desktop/handshake"]
    Transfer["⚡ 无线无损传输 (/api/v2)\n并发流式下载 · Range 206 续传 · ETag 复用"]
    Disk["📁 真实本地磁盘合辑\n合辑根目录 / 多级子目录 / .leapcam/"]

    iPhone -- "扫码自动信任" --> Handshake --> Transfer
    iPhone <-- "手机主动推送 / 电脑按未入库拉片 / 已传回执" --> Transfer --> Disk
```

---

## 🚀 快速开始

### 环境要求
- **Node.js** 18+ 与 **pnpm**
- **Rust** 工具链（stable）与 [Tauri 2 系统前置依赖](https://v2.tauri.app/start/prerequisites/)

### 1. 克隆并安装依赖

```bash
git clone https://github.com/yzwgp2006/LeapCam-Studio.git
cd LeapCam-Studio/common/SportCameraReceiver
pnpm install
```

### 2. 启动本地开发模式

```bash
pnpm tauri dev
```

### 3. 运行测试与前端构建

```bash
# 运行前端 TypeScript 类型检查与 Vite 打包
pnpm build

# 运行 Rust 后端单元测试与真实 HTTP 端到端传输测试（16 项）
cargo test --manifest-path src-tauri/Cargo.toml --lib
```

### 4. 构建桌面安装包

```bash
# macOS 构建 .app / .dmg（无臃肿外部依赖，安装包仅约 6.7 MB）
pnpm tauri build --bundles dmg

# Windows 构建安装包
pnpm tauri build
```

---

## 📂 项目结构

```text
LeapCam-Studio/
├── common/SportCameraReceiver/          # macOS 与 Windows 共用的 Tauri 2 桌面工程
│   ├── src/                             # React 19 + TypeScript 前端
│   │   ├── App.tsx                      # 主工作台（合辑管理、目录树、预览检视、全局自动接单）
│   │   ├── ReceiverWorkspace.tsx        # 手机接收页（扫码面板、实时任务卡片、手机媒体库拉片）
│   │   ├── qr.ts                        # 零依赖纯 TypeScript ISO/IEC 18004 二维码生成器
│   │   ├── types.ts                     # 双端协议与合辑数据结构定义
│   │   └── studio.css                   # 「静速」深色设计体系样式
│   └── src-tauri/                       # Rust + Tauri 2 原生后端
│       ├── src/
│       │   ├── lib.rs                   # Tauri 命令注册、Bonjour 发现、配对与主机名读取
│       │   ├── library.rs               # 真实磁盘多级目录扫描、合辑/文件夹/文件移动与缩略图缓存
│       │   ├── receiving.rs             # 并发流式接收、HTTP 206 断点续传、ETag 复用与回执
│       │   └── pairing_qr.rs            # axum 局域网一次性扫码握手服务
│       └── icons/                       # macOS HIG 圆角图标与跨平台图标集
├── mac/                                 # macOS 平台说明与早期设计原型
└── windows/                             # Windows 平台说明
```

---

## 🛠️ 技术栈与架构

| 层级 | 技术选型 | 核心职责 |
| :--- | :--- | :--- |
| 桌面框架 | `Tauri 2` | 极小体积原生容器、系统对话框、安全 Asset 本地视频预览 |
| 后端内核 | `Rust` + `Tokio` + `Axum` + `Reqwest` | 磁盘目录扫描、并发流式下载、断点续传、扫码握手 HTTP 服务 |
| 局域网发现 | `mdns-sd` (Bonjour / mDNS) | 自动发现同 Wi-Fi 下 `_sportcamera._tcp` 已信任手机 |
| 凭据安全 | `keyring` | 跨平台安全持久化手机访问令牌（Keychain / Windows Credential Manager） |
| 前端界面 | `React 19` + `TypeScript` + `Vite` | 静速深色三栏素材管理台 + 零依赖 SVG 二维码渲染 |

---

## 📋 平台支持现状

| 平台 | 状态 | 说明 |
| :--- | :--- | :--- |
| **macOS (Apple Silicon / Intel)** | ✅ 已验证 | 完整支持目录管理、原片播放、`qlmanage` 缩略图与真机联调 |
| **Windows 10/11** | 🧪 共用核心代码 | 共用同一套 Tauri / Rust / React 代码与 `/api/v2` 协议，待独立实机打包验收 |

**数据存储约定**：
- 应用索引与传输任务记录存放于系统应用数据目录（`studio-library.json`、`receive-jobs.json`、`receiver.json`）；
- 每个合辑目录内的 `.leapcam/phone-metadata.json` 与 `.leapcam/previews/` 仅存手机接收原片的精彩标记、复用索引与缩略图缓存，不修改用户任何原始视频文件。

---

## 🤝 配套仓库与贡献

- 手机端配套仓库：**[LeapCam](https://github.com/yzwgp2006/LeapCam)**（iPhone 回溯录像、离线声纹与无线传输客户端）
- 欢迎提交 Issue（尤其欢迎 Windows 端实测反馈）或 Pull Request！

---

## 📄 开源许可

- 本仓库源代码基于 **[Apache License 2.0](./LICENSE)** 开源（Copyright © 2026 yzwgp2006）。
- 致谢 [Tauri](https://tauri.app/)、[React](https://react.dev/)、[Axum](https://github.com/tokio-rs/axum)、[mdns-sd](https://github.com/keepsimple1/mdns-sd) 等优秀开源社区项目。
