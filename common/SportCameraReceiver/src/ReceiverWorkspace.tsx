import { invoke } from "@tauri-apps/api/core";
import { useEffect, useMemo, useState } from "react";
import { encodeQrMatrix, qrToSvgPath } from "./qr";
import type {
  DiscoveredDevice,
  LibraryPayload,
  PairingQrSession,
  ReceiveJob,
  SendQueue,
  StudioCollection,
  StudioCollectionReference,
  TransferVideo,
} from "./types";

interface ReceiverWorkspaceProps {
  collections: StudioCollectionReference[];
  collection: StudioCollection | null;
  connectedDevice: DiscoveredDevice | null;
  jobs: ReceiveJob[];
  qrRefreshSeq: number;
  onConnectedDeviceChange: (device: DiscoveredDevice | null) => void;
  onSelectCollection: (collectionId: string) => Promise<void>;
  onSelectReceiveFolder: (folderRelPath: string) => Promise<void>;
  onJobsChanged: () => Promise<void>;
  onClearCompletedJobs: () => Promise<void>;
  onCollectionChanged: () => Promise<void>;
  onToast: (text: string, isError?: boolean) => void;
}

export function formatBytes(value: number): string {
  const units = ["B", "KB", "MB", "GB", "TB"];
  let size = Math.max(0, value);
  let idx = 0;
  while (size >= 1024 && idx < units.length - 1) {
    size /= 1024;
    idx += 1;
  }
  return `${size.toFixed(idx === 0 ? 0 : 1)} ${units[idx]}`;
}

export function formatDuration(seconds: number): string {
  const total = Math.max(0, Math.round(seconds));
  const m = Math.floor(total / 60);
  const s = total % 60;
  return `${String(m).padStart(2, "0")}:${String(s).padStart(2, "0")}`;
}

export function formatDateTime(isoOrMs: string | number): string {
  const date = typeof isoOrMs === "number" ? new Date(isoOrMs) : new Date(isoOrMs);
  if (Number.isNaN(date.getTime())) return String(isoOrMs);
  return date.toLocaleString("zh-CN", {
    year: "numeric",
    month: "2-digit",
    day: "2-digit",
    hour: "2-digit",
    minute: "2-digit",
    second: "2-digit",
    hour12: false,
  });
}

export function JobCard({
  job,
  compact = false,
  onStop,
  onResume,
}: {
  job: ReceiveJob;
  compact?: boolean;
  onStop: (jobId: string) => void;
  onResume: (job: ReceiveJob) => void;
}) {
  const doneCount = job.items.filter((i) => i.state === "completed").length;
  const reusedCount = job.items.filter((i) => i.reused).length;
  const isDone = job.state === "completed";
  const isInterrupted = job.state === "interrupted";
  const folderLabel = job.folderRelPath || "根目录";
  // 已完成任务默认折叠，避免多段视频进度条把下方手机媒体库顶出屏幕。
  const [expanded, setExpanded] = useState(!isDone);

  useEffect(() => {
    if (!isDone) setExpanded(true);
  }, [isDone]);

  return (
    <article
      className={`job-card ${isDone ? "done" : ""}`}
      style={compact ? { padding: "14px" } : isDone && !expanded ? { padding: "13px 16px" } : undefined}
    >
      <div style={{ display: "flex", justifyContent: "space-between", alignItems: "center", gap: 12 }}>
        <div style={{ minWidth: 0 }}>
          <b style={{ fontSize: 13.5, display: "block" }}>
            {job.device.serviceName} → {job.collection.name} / {folderLabel}
          </b>
          <small className="muted" style={{ fontSize: 11 }}>
            {isDone
              ? reusedCount > 0
                ? `全部完成（含 ${reusedCount} 段已复用免重传）`
                : "全部原片与精彩标记已入库"
              : job.message || "固定目标目录 · 切换页面不影响传输"}
          </small>
        </div>
        <div style={{ display: "flex", alignItems: "center", gap: 8, flexShrink: 0 }}>
          <span className={`badge-chip ${isInterrupted ? "amber" : "mint"}`}>
            {isDone
              ? `已完成 (${doneCount}/${job.items.length})`
              : isInterrupted
                ? "已中断"
                : `接收中 (${doneCount}/${job.items.length})`}
          </span>
          {isDone && (
            <button
              type="button"
              className="btn subtle sm"
              onClick={() => setExpanded((v) => !v)}
            >
              {expanded ? "收起" : "明细"}
            </button>
          )}
        </div>
      </div>

      {expanded && (
        <div style={{ display: "grid", gap: 7, maxHeight: isDone ? 260 : undefined, overflowY: isDone ? "auto" : undefined }}>
          {job.items.map((it) => {
            const pct = Math.min(100, Math.round((it.transferred / Math.max(1, it.video.fileSize)) * 100));
            const isOk = it.state === "completed";
            const isFail = it.state === "failed";
            return (
              <div className="job-file" key={it.video.id}>
                <div style={{ display: "flex", justifyContent: "space-between", gap: 8 }}>
                  <span className="mono" style={{ overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap" }}>
                    {it.video.fileName}
                  </span>
                  <b
                    className={isOk ? "green" : isFail ? "amber" : "mint"}
                    style={{ whiteSpace: "nowrap", fontVariantNumeric: "tabular-nums" }}
                  >
                    {it.reused
                      ? "已存在 · 已复用"
                      : isOk
                        ? "已入库"
                        : isFail
                          ? "已中断"
                          : `${pct}%`}
                  </b>
                </div>
                <div className={`pbar ${isOk ? "done" : isFail ? "warn" : ""}`}>
                  <i style={{ width: `${pct}%` }} />
                </div>
                <small className="muted mono" style={{ fontSize: 10.5 }}>
                  {it.reused
                    ? "目录中版本一致，免重复下载"
                    : it.message || `${formatBytes(it.transferred)} / ${formatBytes(it.video.fileSize)}`}
                </small>
              </div>
            );
          })}
        </div>
      )}

      {!isDone && (
        <div style={{ display: "flex", gap: 8, justifyContent: "flex-end" }}>
          {job.state === "receiving" ? (
            <button className="btn danger-outline sm" onClick={() => onStop(job.id)}>
              停止并保留分片
            </button>
          ) : (
            <button className="btn primary sm" onClick={() => onResume(job)}>
              从断点继续
            </button>
          )}
        </div>
      )}
    </article>
  );
}

export default function ReceiverWorkspace({
  collections,
  collection,
  connectedDevice,
  jobs,
  qrRefreshSeq,
  onConnectedDeviceChange,
  onSelectCollection,
  onSelectReceiveFolder,
  onJobsChanged,
  onClearCompletedJobs,
  onCollectionChanged,
  onToast,
}: ReceiverWorkspaceProps) {
  const [qrSession, setQrSession] = useState<PairingQrSession | null>(null);
  const [qrLoading, setQrLoading] = useState(false);
  const [discovered, setDiscovered] = useState<DiscoveredDevice[]>([]);
  const [discovering, setDiscovering] = useState(false);
  const [manualUrl, setManualUrl] = useState("");
  const [busy, setBusy] = useState(false);

  const [phoneLibrary, setPhoneLibrary] = useState<LibraryPayload | null>(null);
  const [sendQueue, setSendQueue] = useState<SendQueue | null>(null);
  const [thumbs, setThumbs] = useState<Record<string, string>>({});
  const [selectedIds, setSelectedIds] = useState<Set<string>>(new Set());
  const [existingVideoIds, setExistingVideoIds] = useState<Set<string>>(new Set());

  const qrSvgData = useMemo(() => {
    if (!qrSession?.payloadJson) return null;
    try {
      return qrToSvgPath(encodeQrMatrix(qrSession.payloadJson), 3);
    } catch {
      return null;
    }
  }, [qrSession?.payloadJson]);

  const receiveFolderRel = collection?.receiveFolderRelPath ?? "";
  const receiveFolderLabel = receiveFolderRel || "合辑根目录";

  async function loadQr(forceRefresh = false, silent = false) {
    setQrLoading(true);
    try {
      const session = await invoke<PairingQrSession>(
        forceRefresh ? "refresh_pairing_qr_session" : "get_pairing_qr_session",
      );
      setQrSession(session);
      if (forceRefresh && !silent) onToast(`已刷新配对二维码（配对码 ${session.code}）`);
    } catch (error) {
      if (!silent) onToast(`无法生成配对二维码：${String(error)}`, true);
    } finally {
      setQrLoading(false);
    }
  }

  useEffect(() => {
    void loadQr(false, true);
  }, []);

  // 每次手机扫码消耗配对码后自动静默刷新下一枚新码，避免屏幕留着失效旧码。
  useEffect(() => {
    if (qrRefreshSeq > 0) {
      void loadQr(true, true);
    }
  }, [qrRefreshSeq]);

  // 停留在「手机接收」页时，同步刷新手机当前待发清单展示状态（自动接单已由 App 全局接管）。
  useEffect(() => {
    if (!connectedDevice) return;
    let cancelled = false;
    const refreshQueueOnly = async () => {
      try {
        const queue = await invoke<SendQueue | null>("load_send_queue", { device: connectedDevice });
        if (!cancelled) setSendQueue(queue);
      } catch {
        // 手机离线时静默等待自动重连。
      }
    };
    const timer = window.setInterval(() => {
      void refreshQueueOnly();
    }, 3000);
    return () => {
      cancelled = true;
      window.clearInterval(timer);
    };
  }, [connectedDevice?.deviceId, connectedDevice?.baseUrl, jobs]);

  useEffect(() => {
    if (!collection) {
      setExistingVideoIds(new Set());
      return;
    }
    let cancelled = false;
    invoke<string[]>("list_collection_phone_video_ids", { collectionId: collection.id })
      .then((ids) => {
        if (!cancelled) setExistingVideoIds(new Set(ids));
      })
      .catch(() => {});
    return () => {
      cancelled = true;
    };
  }, [collection?.id, jobs]);

  async function refreshPhoneContent(device: DiscoveredDevice) {
    setBusy(true);
    try {
      const [lib, queue] = await Promise.all([
        invoke<LibraryPayload>("load_library", { device }),
        invoke<SendQueue | null>("load_send_queue", { device }).catch(() => null),
      ]);
      setPhoneLibrary(lib);
      setSendQueue(queue);
      // 懒加载缩略图
      for (const v of lib.videos) {
        if (!v.thumbnailPath || thumbs[v.id]) continue;
        invoke<string | null>("load_thumbnail", { device, path: v.thumbnailPath })
          .then((url) => {
            if (url) setThumbs((prev) => ({ ...prev, [v.id]: url }));
          })
          .catch(() => {});
      }
    } catch (error) {
      onToast(`读取手机媒体库失败：${String(error)}`, true);
    } finally {
      setBusy(false);
    }
  }

  useEffect(() => {
    if (!connectedDevice) {
      setPhoneLibrary(null);
      setSendQueue(null);
      setSelectedIds(new Set());
      return;
    }
    void refreshPhoneContent(connectedDevice);
  }, [connectedDevice?.deviceId, connectedDevice?.baseUrl]);

  async function discoverPhones() {
    setDiscovering(true);
    try {
      const list = await invoke<DiscoveredDevice[]>("discover_devices", { timeoutMs: 2500 });
      setDiscovered(list);
      if (list.length === 0) onToast("局域网暂未发现已开启服务的手机");
    } catch (error) {
      onToast(`局域网发现失败：${String(error)}`, true);
    } finally {
      setDiscovering(false);
    }
  }

  async function connectDevice(device: DiscoveredDevice) {
    setBusy(true);
    try {
      await invoke("pair_device", { device });
      onConnectedDeviceChange(device);
      onToast(`已连接 ${device.serviceName}`);
    } catch (error) {
      onToast(`连接手机失败：${String(error)}`, true);
    } finally {
      setBusy(false);
    }
  }

  async function connectManual() {
    if (!manualUrl.trim()) return;
    setBusy(true);
    try {
      const device = await invoke<DiscoveredDevice>("resolve_manual_device", { baseUrl: manualUrl.trim() });
      await invoke("pair_device", { device });
      onConnectedDeviceChange(device);
      onToast(`已连接 ${device.serviceName}`);
    } catch (error) {
      onToast(`手动连接失败：${String(error)}`, true);
    } finally {
      setBusy(false);
    }
  }

  async function startPullSelected() {
    if (!connectedDevice || !collection || selectedIds.size === 0) return;
    setBusy(true);
    try {
      await invoke<ReceiveJob>("start_receive", {
        device: connectedDevice,
        collectionId: collection.id,
        folderRelPath: receiveFolderRel,
        queueId: null,
        videoIds: Array.from(selectedIds),
        jobId: null,
      });
      setSelectedIds(new Set());
      await onJobsChanged();
      onToast(`已开始拉取 ${selectedIds.size} 段视频到「${collection.name} / ${receiveFolderLabel}」`);
    } catch (error) {
      onToast(`启动接收失败：${String(error)}`, true);
    } finally {
      setBusy(false);
    }
  }

  async function startReceiveQueue(queue: SendQueue) {
    if (!connectedDevice || !collection) return;
    setBusy(true);
    try {
      await invoke<ReceiveJob>("start_receive", {
        device: connectedDevice,
        collectionId: collection.id,
        folderRelPath: receiveFolderRel,
        queueId: queue.queueId,
        videoIds: [],
        jobId: null,
      });
      await onJobsChanged();
      onToast(`已认领手机待发清单，正在存入「${collection.name} / ${receiveFolderLabel}」`);
    } catch (error) {
      onToast(`认领手机清单失败：${String(error)}`, true);
    } finally {
      setBusy(false);
    }
  }

  async function handleStopJob(jobId: string) {
    try {
      await invoke("stop_receive", { jobId });
      onToast("已发送停止指令，将保留断点分片（.part）");
    } catch (error) {
      onToast(String(error), true);
    }
  }

  async function handleResumeJob(job: ReceiveJob) {
    setBusy(true);
    try {
      await invoke("start_receive", {
        device: connectedDevice ?? job.device,
        collectionId: job.collection.id,
        folderRelPath: job.folderRelPath,
        queueId: job.queueId,
        videoIds: [],
        jobId: job.id,
      });
      await onJobsChanged();
      await onCollectionChanged();
      onToast("已从断点继续接收");
    } catch (error) {
      onToast(`断点续传失败：${String(error)}`, true);
    } finally {
      setBusy(false);
    }
  }

  const phoneVideos: TransferVideo[] = phoneLibrary?.videos ?? [];
  const unsentVideos = phoneVideos.filter((v) => !existingVideoIds.has(v.id));

  function toggleSelect(id: string) {
    setSelectedIds((prev) => {
      const next = new Set(prev);
      if (next.has(id)) next.delete(id);
      else next.add(id);
      return next;
    });
  }

  return (
    <main className="workspace-pad">
      <div className="receive-layout">
        {/* 左侧：本机扫码直传固定面板 */}
        <aside className="qr-panel">
          <div style={{ display: "flex", justifyContent: "space-between", alignItems: "center" }}>
            <b style={{ fontSize: 15 }}>手机扫码直传</b>
            <span className="badge-chip mint">局域网直连</span>
          </div>

          <div className="target-select-box">
            <small>目标合辑</small>
            <select
              value={collection?.id ?? ""}
              disabled={collections.length === 0}
              onChange={(e) => void onSelectCollection(e.target.value)}
            >
              {collections.length === 0 ? (
                <option value="">请先创建或导入合辑</option>
              ) : (
                collections.map((c) => (
                  <option value={c.id} key={c.id}>
                    {c.name}
                  </option>
                ))
              )}
            </select>
          </div>

          <div className="target-select-box">
            <small>存入子目录（随当前合辑切换）</small>
            <select
              value={receiveFolderRel}
              disabled={!collection}
              onChange={(e) => void onSelectReceiveFolder(e.target.value)}
            >
              <option value="">合辑根目录</option>
              {(collection?.folders ?? []).map((f) => (
                <option value={f.relPath} key={f.relPath}>
                  {f.relPath}
                </option>
              ))}
            </select>
          </div>

          <div className="qr-white">
            {qrSvgData ? (
              <svg viewBox={qrSvgData.viewBox} aria-label="电脑接收端配对二维码">
                <rect width="100%" height="100%" fill="#ffffff" />
                <path d={qrSvgData.path} fill="#061218" />
              </svg>
            ) : (
              <span className="muted" style={{ fontSize: 12 }}>
                {qrLoading ? "生成二维码…" : "二维码不可用"}
              </span>
            )}
          </div>

          <div style={{ textAlign: "center", display: "grid", gap: 4 }}>
            <small style={{ fontSize: 12, color: "var(--text-primary)", fontWeight: 600 }}>
              iPhone 打开媒体库 → 扫此二维码
            </small>
            <small className="muted" style={{ fontSize: 11 }}>
              自动存入「{collection ? `${collection.name} / ${receiveFolderLabel}` : "请先创建合辑"}」
            </small>
            {qrSession && (
              <small className="mono mint" style={{ fontSize: 11, marginTop: 2 }}>
                配对码 {qrSession.code} · {qrSession.lanIp}
              </small>
            )}
          </div>

          <button className="btn subtle sm" disabled={qrLoading} onClick={() => void loadQr(true)}>
            刷新二维码
          </button>

          <details className="fold-box">
            <summary>
              <span>备用：局域网发现 / 手动地址</span>
              <span>▾</span>
            </summary>
            <div style={{ marginTop: 10, display: "grid", gap: 8 }}>
              <button className="btn subtle sm" disabled={discovering} onClick={() => void discoverPhones()}>
                {discovering ? "正在扫描局域网…" : "搜索局域网中的 iPhone"}
              </button>
              {discovered.map((dev) => (
                <button
                  key={dev.deviceId}
                  className="btn subtle sm"
                  style={{ justifyContent: "space-between" }}
                  disabled={busy}
                  onClick={() => void connectDevice(dev)}
                >
                  <span>{dev.serviceName}</span>
                  <span className="mint">
                    {connectedDevice?.deviceId === dev.deviceId ? "已连接" : "连接"}
                  </span>
                </button>
              ))}
              <div style={{ display: "flex", gap: 6 }}>
                <input
                  value={manualUrl}
                  onChange={(e) => setManualUrl(e.target.value)}
                  style={{
                    flex: 1,
                    minWidth: 0,
                    padding: "6px 8px",
                    borderRadius: 7,
                    border: "1px solid var(--border-subtle)",
                    background: "var(--bg-canvas)",
                    fontSize: 11,
                  }}
                  placeholder="http://192.168.x.x:52000"
                />
                <button className="btn sm" disabled={busy || !manualUrl.trim()} onClick={() => void connectManual()}>
                  连
                </button>
              </div>
            </div>
          </details>
        </aside>

        {/* 右侧：实时接收任务与手机完整媒体库 */}
        <section className="receive-main">
          {(() => {
            const activeOrInterrupted = jobs.filter((j) => j.state !== "completed");
            const completed = jobs.filter((j) => j.state === "completed");
            const visibleJobs = [...activeOrInterrupted, ...completed.slice(0, 1)];
            return (
              <>
                {visibleJobs.map((j) => (
                  <JobCard
                    key={j.id}
                    job={j}
                    onStop={(id) => void handleStopJob(id)}
                    onResume={(jb) => void handleResumeJob(jb)}
                  />
                ))}
                {completed.length > 0 && (
                  <div style={{ display: "flex", justifyContent: "flex-end", marginTop: -8 }}>
                    <button
                      type="button"
                      className="btn subtle sm"
                      onClick={() => void onClearCompletedJobs()}
                    >
                      清理已完成记录 ({completed.length})
                    </button>
                  </div>
                )}
              </>
            );
          })()}

          {!connectedDevice ? (
            <div className="wait-scan-card">
              <h2 style={{ margin: 0, fontSize: 20 }}>等待手机扫码接入</h2>
              <p className="muted" style={{ margin: 0, maxWidth: 440, fontSize: 13, lineHeight: 1.6 }}>
                在 iPhone 媒体库选好视频，点击右上角「连接电脑」并扫描左侧二维码；手机信任后将直接开始向「
                {collection ? `${collection.name} / ${receiveFolderLabel}` : "当前合辑"}」传输原片与精彩标记。
              </p>
            </div>
          ) : (
            <>
              {sendQueue &&
                (sendQueue.state === "ready" || sendQueue.state === "interrupted") &&
                !jobs.some((j) => j.queueId === sendQueue.queueId) &&
                (!collection || sendQueue.state === "interrupted") && (
                <article className="job-card">
                  <div style={{ display: "flex", justifyContent: "space-between", alignItems: "center", gap: 12 }}>
                    <div>
                      <b style={{ fontSize: 14.5 }}>
                        {connectedDevice.serviceName} 有待发送清单（{sendQueue.items.length} 段）
                      </b>
                      <small className="muted" style={{ display: "block", fontSize: 11.5, marginTop: 2 }}>
                        点击接收后存入「{collection ? `${collection.name} / ${receiveFolderLabel}` : "请先创建合辑"}」
                      </small>
                    </div>
                    <button
                      className="btn primary sm"
                      disabled={busy || !collection}
                      onClick={() => void startReceiveQueue(sendQueue)}
                    >
                      立即接收清单
                    </button>
                  </div>
                </article>
              )}

              <section className="panel-card">
                <div className="panel-toolbar">
                  <div>
                    <b style={{ fontSize: 14.5 }}>{connectedDevice.serviceName} · 完整媒体库</b>
                    <small className="muted" style={{ display: "block", fontSize: 11.5, marginTop: 2 }}>
                      拉取到「{collection ? `${collection.name} / ${receiveFolderLabel}` : "请先创建合辑"}」，手机原片保留
                    </small>
                  </div>
                  <div style={{ display: "flex", alignItems: "center", gap: 8, flexWrap: "wrap" }}>
                    <button
                      className="btn subtle sm"
                      disabled={busy}
                      onClick={() => void refreshPhoneContent(connectedDevice)}
                    >
                      刷新
                    </button>
                    <button
                      className="btn subtle sm"
                      disabled={unsentVideos.length === 0}
                      onClick={() => setSelectedIds(new Set(unsentVideos.map((v) => v.id)))}
                    >
                      选未入库 ({unsentVideos.length})
                    </button>
                    <button
                      className="btn subtle sm"
                      disabled={phoneVideos.length === 0}
                      onClick={() => setSelectedIds(new Set(phoneVideos.map((v) => v.id)))}
                    >
                      全选
                    </button>
                    <button
                      className="btn subtle sm"
                      disabled={selectedIds.size === 0}
                      onClick={() => setSelectedIds(new Set())}
                    >
                      清空
                    </button>
                    <button
                      className="btn primary sm"
                      disabled={busy || !collection || selectedIds.size === 0}
                      onClick={() => void startPullSelected()}
                    >
                      拉取 ({selectedIds.size}) 到 {receiveFolderLabel}
                    </button>
                  </div>
                </div>

                {phoneVideos.length === 0 ? (
                  <div style={{ padding: "48px 20px", textAlign: "center" }} className="muted">
                    手机媒体库暂无可接收视频。
                  </div>
                ) : (
                  <div className="phone-grid">
                    {phoneVideos.map((v) => {
                      const sel = selectedIds.has(v.id);
                      const inCol = existingVideoIds.has(v.id);
                      return (
                        <button
                          key={v.id}
                          type="button"
                          className={`phone-card ${sel ? "selected" : ""}`}
                          onClick={() => toggleSelect(v.id)}
                        >
                          <div className="pthumb">
                            {thumbs[v.id] ? <img src={thumbs[v.id]} alt={v.fileName} /> : <span>▶</span>}
                            <span className="pcheck">{sel ? "✓" : ""}</span>
                            {inCol && (
                              <span
                                className="badge-chip mint"
                                style={{ position: "absolute", top: 8, left: 8 }}
                              >
                                ✓ 已在合辑
                              </span>
                            )}
                            <span
                              style={{
                                position: "absolute",
                                right: 8,
                                bottom: 7,
                                padding: "2px 6px",
                                borderRadius: 5,
                                background: "rgba(4,9,13,0.82)",
                                color: "#fff",
                                fontSize: 10,
                                fontWeight: 700,
                              }}
                            >
                              {formatDuration(v.duration)}
                            </span>
                          </div>
                          <div className="pbody">
                            <b>{formatDateTime(v.createdAt)}</b>
                            <small>
                              {v.resolution} · {v.fps}fps · {formatBytes(v.fileSize)}
                            </small>
                            {v.markers.length > 0 && (
                              <span className="badge-chip amber" style={{ width: "fit-content" }}>
                                {v.markers.length} 个标记
                              </span>
                            )}
                          </div>
                        </button>
                      );
                    })}
                  </div>
                )}
              </section>
            </>
          )}
        </section>
      </div>
    </main>
  );
}
