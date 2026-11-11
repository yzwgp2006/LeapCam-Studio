import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { open } from "@tauri-apps/plugin-dialog";
import { useEffect, useMemo, useRef, useState } from "react";
import type {
  AiChatResponse,
  AiClip,
  AiMessage,
  AiSettingsStatus,
  AiTimeline,
  DiscoveredDevice,
  DownloadProgress,
  ExportClipsResult,
  LibraryPayload,
  TransferVideo,
  VideoAnalysis,
} from "./types";

const formatBytes = (value: number) => {
  const units = ["B", "KB", "MB", "GB", "TB"];
  let amount = value;
  let index = 0;
  while (amount >= 1024 && index < units.length - 1) {
    amount /= 1024;
    index += 1;
  }
  return `${amount.toFixed(index === 0 ? 0 : 1)} ${units[index]}`;
};

const formatDuration = (value: number) => {
  const seconds = Math.max(0, Math.round(value));
  const hours = Math.floor(seconds / 3600);
  const minutes = Math.floor((seconds % 3600) / 60);
  const remaining = seconds % 60;
  return hours
    ? `${hours}:${String(minutes).padStart(2, "0")}:${String(remaining).padStart(2, "0")}`
    : `${minutes}:${String(remaining).padStart(2, "0")}`;
};

const formatTimestamp = (value: number) => {
  const minutes = Math.floor(value / 60);
  const seconds = value - minutes * 60;
  return `${minutes}:${seconds.toFixed(1).padStart(4, "0")}`;
};

export default function App() {
  const [view, setView] = useState<"library" | "ai">("library");
  const [devices, setDevices] = useState<DiscoveredDevice[]>([]);
  const [connected, setConnected] = useState<DiscoveredDevice>();
  const [library, setLibrary] = useState<LibraryPayload>();
  const [selected, setSelected] = useState<Set<string>>(new Set());
  const [destination, setDestination] = useState<string>();
  const [progress, setProgress] = useState<Record<string, DownloadProgress>>({});
  const [thumbnails, setThumbnails] = useState<Record<string, string>>({});
  const [manualUrl, setManualUrl] = useState("");
  const [status, setStatus] = useState("正在搜索同一 Wi-Fi 中的手机…");
  const [busy, setBusy] = useState(false);

  const [aiSettings, setAiSettings] = useState<AiSettingsStatus>();
  const [showAiSettings, setShowAiSettings] = useState(false);
  const [upstreamUrl, setUpstreamUrl] = useState("");
  const [model, setModel] = useState("");
  const [apiKey, setApiKey] = useState("");
  const [aiSourcePath, setAiSourcePath] = useState("");
  const [analysis, setAnalysis] = useState<VideoAnalysis>();
  const [sessionId, setSessionId] = useState<string>();
  const [messages, setMessages] = useState<AiMessage[]>([]);
  const [prompt, setPrompt] = useState("");
  const [timelineInstruction, setTimelineInstruction] = useState("");
  const [timeline, setTimeline] = useState<AiTimeline>();
  const [exportDirectory, setExportDirectory] = useState<string>();
  const [aiBusy, setAiBusy] = useState<string>();
  const [aiStatus, setAiStatus] = useState("选择一段本地视频开始分析");
  const [chatElapsed, setChatElapsed] = useState(0);
  const [chatError, setChatError] = useState<string>();
  const [chatReplied, setChatReplied] = useState(false);
  const chatLogRef = useRef<HTMLDivElement>(null);

  const selectedVideos = useMemo(
    () => library?.videos.filter((video) => selected.has(video.id)) ?? [],
    [library, selected],
  );

  const aiConfigured = Boolean(
    aiSettings?.hasApiKey && aiSettings.upstreamUrl && aiSettings.model,
  );
  const aiToolsReady = Boolean(
    aiSettings?.tools.opencodeReady &&
      aiSettings.tools.ffmpegReady &&
      aiSettings.tools.ffprobeReady,
  );

  useEffect(() => {
    const unlisten = listen<DownloadProgress>("download-progress", ({ payload }) => {
      setProgress((current) => ({ ...current, [payload.id]: payload }));
    });
    void discover();
    void loadAiSettings();
    return () => {
      void unlisten.then((dispose) => dispose());
    };
  }, []);

  useEffect(() => {
    if (!connected || !library) return;
    library.videos.forEach((video) => {
      if (!video.thumbnailPath || thumbnails[video.id]) return;
      void invoke<string | null>("load_thumbnail", {
        device: connected,
        path: video.thumbnailPath,
      }).then((data) => {
        if (data) setThumbnails((current) => ({ ...current, [video.id]: data }));
      });
    });
  }, [connected, library, thumbnails]);

  useEffect(() => {
    if (aiBusy !== "chat") {
      setChatElapsed(0);
      return;
    }
    const startedAt = Date.now();
    const timer = window.setInterval(() => {
      setChatElapsed(Math.floor((Date.now() - startedAt) / 1000));
    }, 1000);
    return () => window.clearInterval(timer);
  }, [aiBusy]);

  useEffect(() => {
    const log = chatLogRef.current;
    if (!log) return;
    window.requestAnimationFrame(() => {
      log.scrollTo({ top: log.scrollHeight, behavior: "smooth" });
    });
  }, [messages, aiBusy, chatError]);

  async function loadAiSettings() {
    try {
      const value = await invoke<AiSettingsStatus>("get_ai_settings");
      setAiSettings(value);
      setUpstreamUrl(value.upstreamUrl);
      setModel(value.model);
      if (!value.hasApiKey || !value.upstreamUrl || !value.model) setShowAiSettings(true);
    } catch (error) {
      setAiStatus(String(error));
      setShowAiSettings(true);
    }
  }

  async function discover() {
    setStatus("正在搜索同一 Wi-Fi 中的手机…");
    try {
      const found = await invoke<DiscoveredDevice[]>("discover_devices", { timeoutMs: 2600 });
      setDevices(found);
      setStatus(found.length ? `发现 ${found.length} 台手机` : "未自动发现手机，可输入手机显示的地址");
    } catch (error) {
      setStatus(String(error));
    }
  }

  async function connect(device: DiscoveredDevice) {
    setBusy(true);
    setStatus("等待手机确认连接…");
    try {
      await invoke("pair_device", { device });
      const payload = await invoke<LibraryPayload>("load_library", { device });
      setConnected(device);
      setLibrary(payload);
      setSelected(new Set());
      setStatus(`已连接 ${payload.deviceName}`);
    } catch (error) {
      setStatus(String(error));
    } finally {
      setBusy(false);
    }
  }

  async function connectManual() {
    if (!manualUrl.trim()) return;
    setBusy(true);
    try {
      const device = await invoke<DiscoveredDevice>("resolve_manual_device", {
        baseUrl: manualUrl.trim(),
      });
      await connect(device);
    } catch (error) {
      setStatus(String(error));
      setBusy(false);
    }
  }

  async function chooseDestination() {
    const path = await open({ directory: true, multiple: false });
    if (typeof path === "string") setDestination(path);
  }

  async function downloadSelected() {
    if (!connected || !destination || !selectedVideos.length) return;
    setBusy(true);
    setStatus(`正在传输 ${selectedVideos.length} 个视频…`);
    let firstDownloadedPath = "";
    try {
      for (let index = 0; index < selectedVideos.length; index += 2) {
        const batch = selectedVideos.slice(index, index + 2);
        const paths = await Promise.all(
          batch.map((video) =>
            invoke<string>("download_video", {
              device: connected,
              video,
              destination,
            }),
          ),
        );
        firstDownloadedPath ||= paths[0] ?? "";
      }
      if (!aiSourcePath && firstDownloadedPath) setAiSourcePath(firstDownloadedPath);
      setStatus("所选视频已传输完成");
    } catch (error) {
      setStatus(`传输中断：${String(error)}。再次开始会从已完成位置续传。`);
    } finally {
      setBusy(false);
    }
  }

  async function saveAiSettings() {
    setAiBusy("settings");
    setAiStatus("正在保存 AI 配置…");
    try {
      const value = await invoke<AiSettingsStatus>("save_ai_settings", {
        request: {
          upstreamUrl: upstreamUrl.trim(),
          model: model.trim(),
          apiKey: apiKey.trim() || null,
        },
      });
      setAiSettings(value);
      setApiKey("");
      setShowAiSettings(false);
      setSessionId(undefined);
      setMessages([]);
      setTimeline(undefined);
      setChatError(undefined);
      setChatReplied(false);
      setAiStatus("AI 配置已保存，密钥位于系统凭据库");
    } catch (error) {
      setAiStatus(String(error));
    } finally {
      setAiBusy(undefined);
    }
  }

  async function chooseAiSource() {
    const path = await open({
      directory: false,
      multiple: false,
      filters: [{ name: "视频", extensions: ["mov", "mp4", "m4v"] }],
    });
    if (typeof path === "string") {
      setAiSourcePath(path);
      setAnalysis(undefined);
      setSessionId(undefined);
      setMessages([]);
      setTimeline(undefined);
      setChatError(undefined);
      setChatReplied(false);
      setAiStatus("已选择素材，等待本地抽帧");
    }
  }

  async function analyzeSource() {
    if (!aiSourcePath) return;
    setAiBusy("analysis");
    setAiStatus("FFprobe 正在读取媒体，FFmpeg 正在抽取关键帧…");
    try {
      const value = await invoke<VideoAnalysis>("analyze_video", { path: aiSourcePath });
      setAnalysis(value);
      setSessionId(undefined);
      setMessages([]);
      setTimeline(undefined);
      setChatError(undefined);
      setChatReplied(false);
      setAiStatus(`已抽取 ${value.frames.length} 张关键帧，素材不会整体上传`);
    } catch (error) {
      setAiStatus(String(error));
    } finally {
      setAiBusy(undefined);
    }
  }

  async function sendMessage() {
    if (!analysis || !prompt.trim() || !aiConfigured) return;
    const text = prompt.trim();
    setPrompt("");
    setMessages((current) => [...current, { role: "user", text }]);
    setChatError(undefined);
    setChatReplied(false);
    setAiBusy("chat");
    setAiStatus(sessionId ? "OpenCode 正在继续分析…" : "正在创建私有 OpenCode 会话并发送关键帧…");
    try {
      const response = await invoke<AiChatResponse>("ai_chat", {
        request: { sessionId: sessionId ?? null, analysisId: analysis.id, prompt: text },
      });
      setSessionId(response.sessionId);
      setMessages((current) => [...current, { role: "assistant", text: response.text }]);
      setChatReplied(true);
      setAiStatus("分析完成，可继续追问或生成剪辑时间线");
    } catch (error) {
      const message = String(error);
      setChatError(message);
      setAiStatus(message);
    } finally {
      setAiBusy(undefined);
    }
  }

  async function createTimeline() {
    if (!analysis || !sessionId) return;
    setAiBusy("timeline");
    setAiStatus("AI 正在生成结构化剪辑时间线…");
    try {
      const value = await invoke<AiTimeline>("generate_timeline", {
        request: {
          sessionId,
          analysisId: analysis.id,
          instruction: timelineInstruction.trim(),
        },
      });
      setTimeline(value);
      setAiStatus(`已生成 ${value.clips.length} 个片段，导出前可调整时间`);
    } catch (error) {
      setAiStatus(String(error));
    } finally {
      setAiBusy(undefined);
    }
  }

  function updateClip(index: number, patch: Partial<AiClip>) {
    setTimeline((current) => current
      ? {
          ...current,
          clips: current.clips.map((clip, clipIndex) =>
            clipIndex === index ? { ...clip, ...patch } : clip,
          ),
        }
      : current);
  }

  async function chooseExportDirectory() {
    const path = await open({ directory: true, multiple: false });
    if (typeof path === "string") setExportDirectory(path);
  }

  async function exportTimeline() {
    if (!analysis || !timeline || !exportDirectory) return;
    setAiBusy("export");
    setAiStatus("FFmpeg 正在逐段精确重编码…");
    try {
      const result = await invoke<ExportClipsResult>("export_clips", {
        request: {
          analysisId: analysis.id,
          outputDirectory: exportDirectory,
          clips: timeline.clips,
        },
      });
      setAiStatus(`导出完成：${result.files.length} 个独立 MP4 文件`);
    } catch (error) {
      setAiStatus(String(error));
    } finally {
      setAiBusy(undefined);
    }
  }

  const toggle = (video: TransferVideo) => {
    setSelected((current) => {
      const next = new Set(current);
      if (next.has(video.id)) next.delete(video.id);
      else next.add(video.id);
      return next;
    });
  };

  return (
    <main className="shell">
      <aside className="rail">
        <div className="brand-mark"><span>SC</span></div>
        <div>
          <p className="kicker">SPORTCAMERA / RECEIVER</p>
          <h1>无线<br />接收站</h1>
        </div>
        <div className="status-line"><i />{view === "library" ? status : aiStatus}</div>

        <nav className="workspace-nav" aria-label="工作区">
          <button className={view === "library" ? "active" : ""} onClick={() => setView("library")}>
            <span>01</span><b>素材接收</b><small>手机原片</small>
          </button>
          <button className={view === "ai" ? "active" : ""} onClick={() => setView("ai")}>
            <span>02</span><b>AI 剪辑</b><small>OpenCode + FFmpeg</small>
          </button>
        </nav>

        {view === "library" ? (
          <>
            <section className="device-panel">
              <div className="section-heading">
                <span>附近手机</span>
                <button className="text-button" onClick={() => void discover()}>重新扫描</button>
              </div>
              {devices.map((device) => (
                <button
                  className={`device ${connected?.deviceId === device.deviceId ? "active" : ""}`}
                  key={device.deviceId}
                  disabled={busy}
                  onClick={() => void connect(device)}
                >
                  <span className="device-icon">◉</span>
                  <span><b>{device.serviceName}</b><small>{device.baseUrl}</small></span>
                  <strong>→</strong>
                </button>
              ))}
              <div className="manual">
                <input value={manualUrl} onChange={(event) => setManualUrl(event.target.value)} placeholder="http://192.168.1.8:52000" />
                <button disabled={busy} onClick={() => void connectManual()}>连接</button>
              </div>
            </section>

            <div className="destination">
              <span>保存目录</span>
              <button onClick={() => void chooseDestination()}>{destination ?? "选择文件夹"}</button>
            </div>
          </>
        ) : (
          <section className="ai-rail-status">
            <div><i className={aiToolsReady ? "ready" : ""} /><span>内置工具</span><b>{aiToolsReady ? "READY" : "MISSING"}</b></div>
            <div><i className={aiConfigured ? "ready" : ""} /><span>上游模型</span><b>{aiConfigured ? "READY" : "SETUP"}</b></div>
            <button onClick={() => setShowAiSettings(true)}>AI 服务设置</button>
            <p>视频保留在本机，仅抽取的关键帧会通过本地代理发送给上游模型。</p>
          </section>
        )}
      </aside>

      {view === "library" ? (
        <section className="content">
          <header className="content-header">
            <div>
              <p className="kicker">DIRECT ORIGINAL FILES</p>
              <h2>{library ? library.deviceName : "等待连接手机"}</h2>
            </div>
            <div className="summary"><b>{library?.videos.length ?? 0}</b><span>个原视频</span></div>
          </header>

          {!library ? (
            <div className="empty-state"><span>⌁</span><h3>手机开启“电脑接收端”后，会在这里出现。</h3><p>首次连接请在手机上点击“允许并记住”。</p></div>
          ) : (
            <>
              <div className="library-tools">
                <button className="text-button" onClick={() => setSelected(new Set(library.videos.map((video) => video.id)))}>全选</button>
                <button className="text-button" onClick={() => setSelected(new Set())}>清空</button>
                <span>{selected.size} 个已选择 · {formatBytes(selectedVideos.reduce((sum, video) => sum + video.fileSize, 0))}</span>
              </div>
              <div className="video-grid">
                {library.videos.map((video) => {
                  const itemProgress = progress[video.id];
                  const percent = itemProgress?.total ? Math.min(100, itemProgress.transferred / itemProgress.total * 100) : 0;
                  return (
                    <button className={`video-card ${selected.has(video.id) ? "selected" : ""}`} key={video.id} onClick={() => toggle(video)}>
                      <div className="preview">
                        {thumbnails[video.id] ? <img src={thumbnails[video.id]} alt="录像缩略图" /> : <span>VIDEO</span>}
                        <i>{selected.has(video.id) ? "✓" : "+"}</i>
                      </div>
                      <div className="video-copy">
                        <b>{new Date(video.createdAt).toLocaleString("zh-CN", { hour12: false })}</b>
                        <small>{video.resolution} · {video.fps}fps · {formatDuration(video.duration)}</small>
                        <div className="file-meta"><span>{formatBytes(video.fileSize)}</span><span>{video.markerCount ? `${video.markerCount} 标记` : "原片"}</span></div>
                        {itemProgress && <div className="progress"><span style={{ width: `${percent}%` }} /></div>}
                      </div>
                    </button>
                  );
                })}
              </div>
            </>
          )}

          <footer className="action-dock">
            <div><b>{selected.size}</b><span>待传输</span></div>
            <button disabled={busy || !destination || !selected.size} onClick={() => void downloadSelected()}>
              {busy ? "正在传输…" : "开始传输到电脑"}
            </button>
          </footer>
        </section>
      ) : (
        <section className="content ai-workspace">
          <header className="content-header ai-header">
            <div>
              <p className="kicker">LOCAL VIDEO INTELLIGENCE</p>
              <h2>素材对话台</h2>
            </div>
            <button className="settings-trigger" onClick={() => setShowAiSettings((current) => !current)}>
              {showAiSettings ? "关闭设置" : "配置模型"}
            </button>
          </header>

          {showAiSettings && (
            <section className="ai-settings-panel">
              <div className="panel-title"><span>AI / 连接设置</span><small>API Key 只写入 macOS Keychain</small></div>
              <div className="settings-grid">
                <label><span>上游地址</span><input value={upstreamUrl} onChange={(event) => setUpstreamUrl(event.target.value)} placeholder="https://api.openai.com/v1" /></label>
                <label><span>模型名称</span><input value={model} onChange={(event) => setModel(event.target.value)} placeholder="gpt-5" /></label>
                <label><span>API Key</span><input type="password" value={apiKey} onChange={(event) => setApiKey(event.target.value)} placeholder={aiSettings?.hasApiKey ? "已安全保存，留空不修改" : "输入后保存到系统凭据库"} autoComplete="off" /></label>
                <button disabled={aiBusy === "settings"} onClick={() => void saveAiSettings()}>{aiBusy === "settings" ? "正在保存…" : "保存并重启 AI 会话"}</button>
              </div>
              <div className="tool-ledger">
                <span className={aiSettings?.tools.opencodeReady ? "ready" : ""}>OpenCode {aiSettings?.tools.opencodeVersion ?? "未打包"}</span>
                <span className={aiSettings?.tools.ffmpegReady ? "ready" : ""}>FFmpeg {aiSettings?.tools.ffmpegVersion ?? "未打包"}</span>
                <span className={aiSettings?.hasApiKey ? "ready" : ""}>Keychain {aiSettings?.hasApiKey ? "已保存" : "未配置"}</span>
              </div>
            </section>
          )}

          <div className="ai-studio">
            <div className="material-column">
              <section className="studio-card source-card">
                <div className="panel-title"><span>01 / 本地素材</span><small>原视频不上传</small></div>
                <div className="source-picker">
                  <button onClick={() => void chooseAiSource()}>选择视频</button>
                  <div><b>{aiSourcePath ? aiSourcePath.split(/[\\/]/).pop() : "尚未选择"}</b><small>{aiSourcePath || "支持 MOV / MP4 / M4V"}</small></div>
                  <button className="analyze-button" disabled={!aiSourcePath || !aiToolsReady || aiBusy === "analysis"} onClick={() => void analyzeSource()}>{aiBusy === "analysis" ? "抽帧中…" : "本地分析"}</button>
                </div>
                {analysis && (
                  <>
                    <div className="analysis-meta">
                      <span><b>{formatDuration(analysis.duration)}</b>时长</span>
                      <span><b>{analysis.width}×{analysis.height}</b>画面</span>
                      <span><b>{analysis.fps}</b>FPS</span>
                      <span><b>{analysis.frames.length}</b>关键帧</span>
                    </div>
                    <div className="storyboard">
                      {analysis.frames.map((frame) => (
                        <figure key={frame.timestamp}><img src={frame.previewUrl} alt={`${formatTimestamp(frame.timestamp)} 关键帧`} /><figcaption>{formatTimestamp(frame.timestamp)}</figcaption></figure>
                      ))}
                    </div>
                  </>
                )}
              </section>

              <section className="studio-card timeline-card">
                <div className="panel-title"><span>03 / 剪辑时间线</span><small>{timeline ? `${timeline.clips.length} 个片段` : "等待生成"}</small></div>
                <div className="timeline-command">
                  <input value={timelineInstruction} onChange={(event) => setTimelineInstruction(event.target.value)} placeholder="例如：保留射门、庆祝和快速攻防" />
                  <button disabled={!sessionId || aiBusy === "timeline"} onClick={() => void createTimeline()}>{aiBusy === "timeline" ? "生成中…" : "生成时间线"}</button>
                </div>
                {timeline ? (
                  <div className="clip-list">
                    {timeline.clips.map((clip, index) => (
                      <article key={`${index}-${clip.start}`}>
                        <span className="clip-number">{String(index + 1).padStart(2, "0")}</span>
                        <div className="clip-main">
                          <input className="clip-title" value={clip.title} onChange={(event) => updateClip(index, { title: event.target.value })} />
                          <p>{clip.reason}</p>
                        </div>
                        <label><span>IN</span><input type="number" min="0" max={analysis?.duration} step="0.1" value={clip.start} onChange={(event) => updateClip(index, { start: Number(event.target.value) })} /></label>
                        <label><span>OUT</span><input type="number" min="0" max={analysis?.duration} step="0.1" value={clip.end} onChange={(event) => updateClip(index, { end: Number(event.target.value) })} /></label>
                      </article>
                    ))}
                    <div className="export-row">
                      <button className="folder-button" onClick={() => void chooseExportDirectory()}>{exportDirectory ?? "选择导出目录"}</button>
                      <button className="export-button" disabled={!exportDirectory || aiBusy === "export"} onClick={() => void exportTimeline()}>{aiBusy === "export" ? "正在导出…" : `导出 ${timeline.clips.length} 个 MP4`}</button>
                    </div>
                  </div>
                ) : <div className="timeline-empty">先与素材对话，再让 AI 把判断转换为可执行时间线。</div>}
              </section>
            </div>

            <section className="studio-card chat-card">
              <div className="panel-title"><span>02 / OpenCode 对话</span><small>{sessionId ? "SESSION ACTIVE" : "NEW SESSION"}</small></div>
              <div
                className={`chat-activity ${aiBusy === "chat" ? "busy" : chatError ? "error" : chatReplied ? "success" : "idle"}`}
                role="status"
                aria-live="polite"
              >
                <i />
                <span>
                  {aiBusy === "chat"
                    ? sessionId
                      ? "请求已发送，模型正在继续分析"
                      : `请求已发送，正在建立会话并上传 ${analysis?.frames.length ?? 0} 张关键帧`
                    : chatError
                      ? "本次请求失败"
                      : chatReplied
                        ? "模型回复已收到"
                        : "等待发送消息"}
                </span>
                <time>{aiBusy === "chat" ? `${chatElapsed}s` : chatError ? "FAILED" : chatReplied ? "DONE" : "READY"}</time>
              </div>
              <div className="chat-log" ref={chatLogRef}>
                {!messages.length && <div className="chat-empty"><b>问这段素材。</b><p>首次提问会把本地抽取的关键帧发送给模型。后续对话复用同一个私有 OpenCode 会话。</p></div>}
                {messages.map((message, index) => (
                  <article className={message.role} key={`${message.role}-${index}`}><span>{message.role === "user" ? "YOU" : "AI"}</span><p>{message.text}</p></article>
                ))}
                {aiBusy === "chat" && (
                  <div className="chat-pending">
                    <span className="pending-signal"><i /><i /><i /></span>
                    <div>
                      <b>{sessionId ? "OpenCode 正在等待模型回复" : "首次请求正在发送素材画面"}</b>
                      <small>{aiStatus} · 已等待 {chatElapsed} 秒</small>
                    </div>
                  </div>
                )}
                {chatError && (
                  <div className="chat-request-error" role="alert">
                    <span>FAILED</span>
                    <p>{chatError}</p>
                  </div>
                )}
              </div>
              <div className="composer">
                <textarea value={prompt} onChange={(event) => setPrompt(event.target.value)} placeholder={analysis ? "描述你想寻找的动作、节奏或片段…" : "先完成本地素材分析"} disabled={!analysis || !aiConfigured} />
                <button disabled={!analysis || !prompt.trim() || !aiConfigured || aiBusy === "chat"} onClick={() => void sendMessage()}>{aiBusy === "chat" ? "分析中…" : "发送"}</button>
              </div>
            </section>
          </div>
        </section>
      )}
    </main>
  );
}
